// Android logcat -v threadtime. Only compare times on the same date.
const stamp = /^(\d\d-\d\d) (\d\d:\d\d:\d\d\.\d{3})\s+(\d+)\s+(\d+)\s+/;
const time = clock => Date.parse('2000-01-01T' + clock + 'Z');

// system_server owns finish, the app's main thread owns destroy. Join by the
// Activity token, not just by adjacency in a buffer shared by all apps.
function exitTiming(shell, pkg, task, end) {
  if (!Number.isSafeInteger(task) || task <= 0) return null;
  const pid = end[3], until = time(end[2]);
  const activity = 'dev.dioxus.main.MainActivity';
  let started, token, finish, destroy;
  try {
    const events = shell('logcat', '-b', 'events', '-d', '-v', 'threadtime', '-s',
      'am_proc_start:I', 'wm_finish_activity:I', 'wm_on_destroy_called:I', 'am_proc_died:I');
    for (const line of events.split(/\r?\n/)) {
      const at = line.match(stamp);
      if (!at || at[1] !== end[1]) continue;
      const ms = time(at[2]);
      if (!(ms <= until)) continue;
      const event = line.slice(at[0].length).match(/^I (\w+)\s*:\s*\[(.*)\]$/);
      if (!event) continue;
      const [first, second, third, fourth, reason] = event[2].split(',', 5);
      if (event[1] === 'am_proc_start' && second === pid) {
        if (started !== undefined || first !== '0' || fourth !== pkg) return null;
        started = ms;
      }
      if (started === undefined) continue;
      if (event[1] === 'am_proc_died' && second === pid) return null;
      if (event[1] === 'wm_finish_activity' && first === '0' && third === String(task)
          && fourth === pkg + '/' + activity && reason === 'finish-activity') {
        if (finish !== undefined || !/^\d+$/.test(second)) return null;
        finish = ms;
        token = second;
      }
      if (event[1] === 'wm_on_destroy_called' && at[3] === pid && at[4] === pid
          && first === token && second === activity && third === 'performDestroy') {
        if (destroy !== undefined) return null;
        destroy = ms;
      }
    }
  } catch {
    return null;
  }
  if (!(started <= finish && finish <= destroy && destroy < until)) return null;
  return {task, finishToDestroyMs: destroy - finish, destroyToSignalMs: until - destroy};
}

// Keep a bounded timeline, never raw main-buffer text. Chromium can mirror
// the same diagnostics on the Rust logging thread. Do not join those copies.
function graphicsBeforeSignal(shell, end, timing) {
  const pid = end[3], tid = end[4], until = time(end[2]);
  const graphics = [], otherThreadGraphics = [];
  try {
    const log = shell('logcat', '-b', 'main', '-d', '--pid=' + pid, '-v', 'threadtime', '-s', 'chromium:E');
    for (const line of log.split(/\r?\n/)) {
      const at = line.match(stamp);
      if (!at || at[1] !== end[1] || at[3] !== pid) continue;
      const beforeSignalMs = until - time(at[2]);
      if (!(beforeSignalMs > 0 && beforeSignalMs <= 2000)) continue;
      const message = line.slice(at[0].length);
      if (!/^E chromium\s*:/.test(message)) continue;
      let kind;
      if (message.includes('eglMakeCurrent: Context can only be current on one thread')) kind = 'context-busy';
      else if (message.includes('eglMakeCurrent failed with error EGL_BAD_ACCESS')) kind = 'egl-bad-access';
      else if (message.includes('SkiaRenderer detected lost context')) kind = 'skia-context-lost';
      if (!kind) continue;
      if (at[4] === tid) {
        graphics.push({kind, beforeSignalMs});
      } else if (timing && beforeSignalMs < timing.destroyToSignalMs) {
        // A peer can lose its EGL context before RenderThread faults. Only
        // connect it to this exit if we know the Activity's destroy boundary.
        otherThreadGraphics.push({tid: Number(at[4]), kind, beforeSignalMs});
      }
    }
  } catch {
    return {graphics: null};
  }
  return otherThreadGraphics.length ? {graphics, otherThreadGraphics} : {graphics};
}

// logcat --pid spans PID reuse. A different fatal signal is also a competing
// process lifetime, even when there is exactly one SIGSEGV in the buffer.
function uniqueFatal(lines, pid) {
  let found;
  for (const line of lines) {
    if (!line.includes('Fatal signal ')) continue;
    const entry = line.match(stamp);
    if (entry?.[3] !== String(pid)) continue;
    if (!/^F libc\s*:\s*Fatal signal \d+\b/.test(line.slice(entry[0].length))) continue;
    if (found) return;
    found = line;
  }
  return found;
}

// debuggerd writes the stack under its own PID. Start at the exact application
// fatal line (including timestamp), then follow only that crash's reporter.
function nativeFault(shell, pkg, pid, crash, taskId) {
  if (!crash) return;
  const fatal = uniqueFatal(crash.split(/\r?\n/), pid);
  if (!fatal?.includes('Fatal signal 11 (SIGSEGV)')) return;
  const signal = fatal.match(/fault addr (0x[\da-f]+) in tid (\d+) \(([^)]+)\), pid (\d+) /i);
  if (!signal || signal[4] !== String(pid)) return;
  const [, address, tid, thread] = signal;
  const end = fatal.match(stamp);
  if (!end || end[3] !== String(pid) || end[4] !== tid || !Number.isFinite(time(end[2]))) return;
  const lines = shell('logcat', '-b', 'crash', '-d', '-v', 'threadtime', '-s', 'libc:F', 'DEBUG:F')
    .split(/\r?\n/);
  if (uniqueFatal(lines, pid) !== fatal) return;
  const start = lines.indexOf(fatal);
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
      if (!matchedSignal) return;
      const timing = exitTiming(shell, pkg, taskId, end);
      return {tid: Number(tid), thread, address, frame: message,
        ...graphicsBeforeSignal(shell, end, timing), exitTiming: timing};
    }
  }
}

function captureFault(shell, pkg, pid, record, taskId) {
  try {
    const fault = nativeFault(shell, pkg, pid, record.crash, taskId);
    if (fault) record.nativeFault = fault;
  } catch {
    // Never include unfiltered logcat output from an exception.
    record.nativeFaultError = 'native stack unavailable';
  }
}

module.exports = {captureFault};
