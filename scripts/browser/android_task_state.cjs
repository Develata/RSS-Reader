// Observe Android's live activities and its separate recent-task list for a single package.
const assert = require('node:assert/strict');
const {expect} = require('playwright/test');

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

async function expectTaskRemoved(shell, pkg) {
  let observed;
  await expect.poll(() => {
    observed = taskState(shell, pkg);
    return observed;
  }, {timeout: 8000, message: 'old Activity and recent-task entry must both disappear'}).toMatchObject({
    foreground: expect.stringMatching(/.+\/.+/), activities: [], recents: [],
  });
  assert.ok(!observed.foreground.startsWith(pkg + '/'), 'another activity is in the foreground');
  return observed;
}

module.exports = { taskState, expectTaskRemoved };
