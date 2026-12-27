const assert = require('node:assert/strict');
const test = require('node:test');
const {guard, inFocus} = require('./android_installed_relaunch.cjs');

const app = 'io.github.develata.rssreader.cold1a0c';
const apk = '/data/app/~~Id_1==/' + app + '-Qw==/base.apk';
const digest = 'ab'.repeat(32);
const home = 'com.android.launcher3/.Home';
const policy = 'showing=false\ninputRestricted=false\ninteractiveState=INTERACTIVE_STATE_AWAKE';
const state = {
  'am get-current-user': '0',
  'dumpsys window policy': policy,
  ['pm path --user 0 ' + app]: 'package:' + apk,
  ['sha256sum ' + apk]: digest + '  ' + apk,
  'dumpsys activity activities': 'ACTIVITY MANAGER ACTIVITIES\ntopResumedActivity=ActivityRecord{abc u0 ' + home + ' t6}',
  'dumpsys activity recents': 'ACTIVITY MANAGER RECENT TASKS',
  'cmd package resolve-activity --brief --user 0 -a android.intent.action.MAIN -c android.intent.category.HOME': home,
  'ps -A -o NAME': 'NAME\ninit\nlauncher',
};

function device(change = {}) {
  const map = {...state, ...change};
  return (...args) => {
    const key = args.join(' ');
    assert.ok(Object.hasOwn(map, key), 'unexpected device command: ' + key);
    return map[key];
  };
}

test('only a known isolated APK at the unlocked launcher is eligible', () => {
  guard(device(), app, digest);
  for (const pkg of ['io.github.develata.rssreader', app + '.other', app + ';']) {
    assert.throws(() => guard(device(), pkg, digest), /regular expression/);
  }
  assert.throws(() => guard(device(), app, 'cd'.repeat(32)), /wrong installed APK/);
  for (const lock of [policy.replace('showing=false', 'showing=true'), '', policy + '\nshowing=true']) {
    assert.throws(() => guard(device({'dumpsys window policy': lock}), app, digest), /unlocked/);
  }
  assert.throws(() => guard(device({['pm path --user 0 ' + app]: ''}), app, digest), /installed APK/);
  assert.throws(() => guard(device({'ps -A -o NAME': ''}), app, digest), /process list/);
  assert.throws(() => guard(device({'ps -A -o NAME': 'NAME\ninit\n' + app}), app, digest), /already running/);
  const activities = 'dumpsys activity activities';
  assert.throws(() => guard(device({[activities]: state[activities].replace(home, 'other/.Activity')}),
    app, digest), /return to the launcher/);
});

test('the launcher or reader must own the sole focused window of user zero', () => {
  const expanded = 'com.android.launcher3/com.android.launcher3.Home';
  const focus = name => '  mCurrentFocus=Window{deadbeef u0 ' + name + '}';
  const check = text => inFocus(device({'dumpsys window displays': text}), home);
  assert.ok(check(focus(home)));
  assert.ok(check(focus(expanded)));
  assert.ok(!check(focus(home + 'Extension')));
  assert.ok(!check(focus(home).replace(' u0 ', ' u10 ')));
  assert.ok(!check(focus(home) + '\n' + focus('other/.Window')));
  assert.ok(!check('mCurrentFocus=null'));
});

test('a new PID or loss of foreground blocks the second Back', () => {
  const reader = {pid: '123', task: {foreground: app + '/dev.dioxus.main.MainActivity',
    foregroundTask: 7, activities: [7], recents: [7]}};
  const owner = 'pidof -s ' + app;
  const appState = {
    [owner]: reader.pid,
    'dumpsys activity activities': 'ACTIVITY MANAGER ACTIVITIES\ntopResumedActivity=ActivityRecord{a u0 ' +
      reader.task.foreground + ' t7}\n* Hist #0: ActivityRecord{a u0 ' + reader.task.foreground + ' t7}',
    'dumpsys activity recents': 'ACTIVITY MANAGER RECENT TASKS\n* Recent #0: Task{abc #7 A=10148:' + app + ' U=0}',
  };
  guard(device(appState), app, digest, reader);
  assert.throws(() => guard(device({...appState, [owner]: '124'}), app, digest, reader), assert.AssertionError);
  assert.throws(() => guard(device({[owner]: reader.pid}), app, digest, reader), assert.AssertionError);
});
