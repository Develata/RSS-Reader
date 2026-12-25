// Observe Android's live activities and its separate recent-task list for a single package.
const assert = require('node:assert/strict');
const {expect} = require('playwright/test');
const {setTimeout: sleep} = require('node:timers/promises');

function taskState(shell, pkg) {
  const activities = shell('dumpsys', 'activity', 'activities');
  const recents = shell('dumpsys', 'activity', 'recents');
  const resumed = /(?:topResumedActivity|mResumedActivity)[:=]\s*ActivityRecord\{[^}\n]* u\d+ (\S+) t(\d+)/.exec(activities);
  assert.ok(activities.includes('ACTIVITY MANAGER ACTIVITIES') && recents.includes('ACTIVITY MANAGER RECENT TASKS'),
    'Android returned the activity stack and recent task list');
  const activityIds = [...activities.matchAll(/^\s*\*?\s*Hist\s+#\d+:\s*ActivityRecord\{[^}\n]* u\d+ (\S+) t(\d+)/gm)]
    .filter(([, component]) => component.startsWith(pkg + '/')).map(match => Number(match[2]));
  const recentIds = [...recents.matchAll(/^\s*\* Recent #\d+: Task\{[^}\n]*? #(\d+)\b[^}\n]*?\bA=(?:\d+:)?([^\s}]+)/gm)]
    .filter(([, , owner]) => owner === pkg).map(match => Number(match[1]));
  return {
    foreground: resumed?.[1] ?? null, foregroundTask: resumed ? Number(resumed[2]) : null,
    activities: activityIds, recents: recentIds,
  };
}

function exitInfoForPid(shell, pkg, pid) {
  return shell('dumpsys', 'activity', 'exit-info', pkg)
    .split(/ApplicationExitInfo #\d+:|Historical Process Exit for uid=\d+/)
    .filter(block => block.includes(' pid=' + pid + ' ')).join('\n').trim();
}

function processEvents(shell, pkg, pid) {
  // am_crash can be logged by system_server. Only the native crash buffer
  // can be filtered by the app PID at the source.
  const events = shell('logcat', '-b', 'events', '-d', '-v', 'threadtime', '-s',
    'am_proc_start:I', 'wm_finish_activity:I', 'am_crash:I', 'am_anr:I', 'am_proc_died:I')
    .split(/\r?\n/).filter(line => line.includes(',' + pkg + ',') || line.includes(',' + pkg + '/'))
    .map(line => line.replace(/^.*?\b(am_proc_start|wm_finish_activity|am_crash|am_anr|am_proc_died)\s*:/, '$1:'));
  const start = events.findIndex(line => line.startsWith('am_proc_start: [0,' + pid + ','));
  return start < 0 ? [] : events.slice(start);
}

function crashLog(shell, pid) {
  return shell('logcat', '-b', 'crash', '-d', '--pid=' + pid, '-v', 'threadtime')
    .split(/\r?\n/).filter(line => !line.startsWith('--------- beginning of ')).join('\n').trim();
}

// Keep a bounded timeline, never raw main-buffer text. Chromium can mirror
// the same diagnostics on the Rust logging thread. Do not join those copies.
function graphicsBeforeSignal(shell, pid, tid, fatal) {
  const stamp = /^(\d\d-\d\d) (\d\d:\d\d:\d\d\.\d{3})\s+(\d+)\s+(\d+)\s+/;
  const end = fatal.match(stamp);
  if (!end || end[3] !== String(pid) || end[4] !== tid) return null;
  const time = clock => Date.parse('2000-01-01T' + clock + 'Z');
  const until = time(end[2]);
  if (!Number.isFinite(until)) return null;
  const markers = [];
  try {
    const log = shell('logcat', '-b', 'main', '-d', '--pid=' + pid, '-v', 'threadtime', '-s', 'chromium:E');
    for (const line of log.split(/\r?\n/)) {
      const at = line.match(stamp);
      if (!at || at[1] !== end[1] || at[3] !== end[3] || at[4] !== tid) continue;
      const beforeSignalMs = until - time(at[2]);
      if (!(beforeSignalMs > 0 && beforeSignalMs <= 2000)) continue;
      const message = line.slice(at[0].length);
      if (!/^E chromium\s*:/.test(message)) continue;
      let kind;
      if (message.includes('eglMakeCurrent: Context can only be current on one thread')) kind = 'context-busy';
      else if (message.includes('eglMakeCurrent failed with error EGL_BAD_ACCESS')) kind = 'egl-bad-access';
      else if (message.includes('SkiaRenderer detected lost context')) kind = 'skia-context-lost';
      if (kind) markers.push({kind, beforeSignalMs});
    }
  } catch {
    return null;
  }
  return markers;
}

// debuggerd writes the stack under its own PID. Start at the exact application
// fatal line (including timestamp), then follow only that crash's reporter.
function nativeFault(shell, pkg, pid, crash) {
  const fatal = crash?.split(/\r?\n/).find(line => line.includes('Fatal signal 11 (SIGSEGV)'));
  const signal = fatal?.match(/fault addr (0x[\da-f]+) in tid (\d+) \(([^)]+)\), pid (\d+) /i);
  if (!signal || signal[4] !== String(pid)) return;
  const [, address, tid, thread] = signal;
  const lines = shell('logcat', '-b', 'crash', '-d', '-v', 'threadtime', '-s', 'libc:F', 'DEBUG:F')
    .split(/\r?\n/);
  const start = lines.indexOf(fatal);
  if (start < 0) return;
  let reporter, matchedSignal = false;
  for (const line of lines.slice(start + 1)) {
    const entry = line.match(/^\S+\s+\S+\s+(\d+)\s+(\d+)\s+F DEBUG\s*:\s*(.*)$/);
    if (!entry) continue;
    const writer = entry[1] + '/' + entry[2], message = entry[3];
    if (!reporter) {
      const header = message.match(/^pid: (\d+), tid: (\d+), name: (.+?)\s+>>> (.+) <<</);
      if (header && header[1] === String(pid) && header[2] === tid && header[3] === thread && header[4] === pkg) {
        reporter = writer;
      }
      continue;
    }
    if (writer !== reporter) continue;
    if (/^(?:pid:|\*\*\*)/.test(message)) return;
    if (message.startsWith('signal ')) {
      const fault = message.match(/^signal 11 \(SIGSEGV\).*fault addr (0x[\da-f]+)\b/i);
      if (!fault || BigInt(fault[1]) !== BigInt(address)) return;
      matchedSignal = true;
    }
    if (/^#00 pc /.test(message)) {
      if (matchedSignal) return {tid: Number(tid), thread, address, frame: message,
        graphics: graphicsBeforeSignal(shell, pid, tid, fatal)};
      return;
    }
  }
}

function captureFault(shell, pkg, pid, record) {
  try {
    const fault = nativeFault(shell, pkg, pid, record.crash);
    if (fault) record.nativeFault = fault;
  } catch {
    // Never include unfiltered logcat output from an exception.
    record.nativeFaultError = 'native stack unavailable';
  }
}

async function expectTaskRemoved(shell, pkg, rawPid, {report, timeoutMs = 8000} = {}) {
  const pid = Number(rawPid);
  assert.ok(Number.isSafeInteger(pid) && pid > 0);
  let observed;
  try {
    await expect.poll(() => {
      observed = taskState(shell, pkg);
      return observed;
    }, {timeout: timeoutMs, message: 'old Activity and recent-task entry must both disappear'}).toMatchObject({
      foreground: expect.stringMatching(/.+\/.+/), activities: [], recents: [],
    });
    assert.ok(!observed.foreground.startsWith(pkg + '/'), 'another activity is in the foreground');
    // Removal can precede native shutdown. Wait for this PID before reading both logs.
    let exitInfo = '';
    for (let i = 0; i < 16 && !exitInfo; i++) {
      await sleep(250);
      exitInfo = exitInfoForPid(shell, pkg, pid);
    }
    const processExit = {pid, exitInfo, events: processEvents(shell, pkg, pid), crash: crashLog(shell, pid)};
    captureFault(shell, pkg, pid, processExit);
    return {...observed, processExit};
  } catch (error) {
    // Never let a missing system record prevent collecting a native crash before uninstall.
    if (report) {
      const failure = report.exitFailure = {...observed, processExit: {pid}, errors: {}};
      const keep = (name, read) => {
        try { failure.processExit[name] = read(); }
        catch (cause) { failure.errors[name] = String(cause); }
      };
      keep('crash', () => crashLog(shell, pid));
      keep('events', () => processEvents(shell, pkg, pid));
      keep('exitInfo', () => exitInfoForPid(shell, pkg, pid));
      captureFault(shell, pkg, pid, failure.processExit);
    }
    throw error;
  }
}

module.exports = { taskState, expectTaskRemoved, exitInfoForPid, captureFault };
