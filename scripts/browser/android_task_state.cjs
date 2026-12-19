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

// Task removal can precede a native crash. Capture the system records before
// relaunch or uninstall, then let the matrix grader check each exit separately.
async function processExit(shell, pkg, pid) {
  assert.ok(Number.isSafeInteger(pid) && pid > 0);
  let exitInfo = '';
  for (let i = 0; i < 16 && !exitInfo; i++) {
    await sleep(250);
    exitInfo = exitInfoForPid(shell, pkg, pid);
  }
  // am_crash can be logged by system_server. Only the native crash buffer
  // can be filtered by the app PID at the source.
  const events = shell('logcat', '-b', 'events', '-d', '-v', 'threadtime', '-s',
    'am_proc_start:I', 'wm_finish_activity:I', 'am_crash:I', 'am_anr:I', 'am_proc_died:I')
    .split(/\r?\n/).filter(line => line.includes(',' + pkg + ',') || line.includes(',' + pkg + '/'))
    .map(line => line.replace(/^.*?\b(am_proc_start|wm_finish_activity|am_crash|am_anr|am_proc_died)\s*:/, '$1:'));
  const start = events.findIndex(line => line.startsWith('am_proc_start: [0,' + pid + ','));
  const crash = shell('logcat', '-b', 'crash', '-d', '--pid=' + pid, '-v', 'threadtime')
    .split(/\r?\n/).filter(line => !line.startsWith('--------- beginning of ')).join('\n').trim();
  return {pid, events: start < 0 ? [] : events.slice(start), exitInfo, crash};
}

async function expectTaskRemoved(shell, pkg, pid) {
  let observed;
  await expect.poll(() => {
    observed = taskState(shell, pkg);
    return observed;
  }, {timeout: 8000, message: 'old Activity and recent-task entry must both disappear'}).toMatchObject({
    foreground: expect.stringMatching(/.+\/.+/), activities: [], recents: [],
  });
  assert.ok(!observed.foreground.startsWith(pkg + '/'), 'another activity is in the foreground');
  return {...observed, processExit: await processExit(shell, pkg, Number(pid))};
}

module.exports = { taskState, expectTaskRemoved, exitInfoForPid };
