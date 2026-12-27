// One round on an already installed, dedicated empty-library test app.
// No install, unlock, force-stop or recovery gestures. Grade before starting the next round.
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const {setTimeout: sleep} = require('node:timers/promises');
const {expect} = require('playwright/test');
const {taskState, expectTaskRemoved} = require('./android_task_state.cjs');
const {launchHome, packageFlags} = require('./android_release_home.cjs');

function guard(shell, pkg, digest, launched) {
  assert.match(pkg, /^io\.github\.develata\.rssreader\.cold[a-f0-9]{4,12}$/);
  assert.match(digest, /^[a-f0-9]{64}$/);
  assert.equal(shell('am', 'get-current-user'), '0');
  const policy = shell('dumpsys', 'window', 'policy');
  const fieldsOf = policy.split(/\r?\n/).map(s => s.trim());
  for (const line of ['showing=false', 'inputRestricted=false', 'interactiveState=INTERACTIVE_STATE_AWAKE']) {
    const fields = fieldsOf.filter(s => s.startsWith(line.split('=')[0] + '='));
    assert.deepEqual(fields, [line], 'expected an awake, unlocked device');
  }
  const apk = shell('pm', 'path', '--user', '0', pkg);
  assert.match(apk, /^package:\/data\/app\/[A-Za-z0-9~_+=.\/-]+\/base\.apk$/, 'expected a single installed APK');
  const file = apk.slice('package:'.length);
  assert.equal(shell('sha256sum', file), digest + '  ' + file, 'wrong installed APK');
  const state = taskState(shell, pkg);
  if (launched) {
    assert.equal(shell('pidof', '-s', pkg), launched.pid);
    assert.deepEqual(state, launched.task);
  } else {
    const home = shell('cmd', 'package', 'resolve-activity', '--brief', '--user', '0',
      '-a', 'android.intent.action.MAIN', '-c', 'android.intent.category.HOME').split(/\r?\n/).at(-1);
    assert.match(home, /^[\w.]+\/[\w.$]+$/);
    assert.equal(state.foreground, home, 'return to the launcher first');
    assert.deepEqual(state.activities, []);
    assert.deepEqual(state.recents, []);
    const processes = shell('ps', '-A', '-o', 'NAME').split(/\s+/);
    assert.ok(processes[0] === 'NAME' && processes.includes('init'), 'missing Android process list');
    assert.ok(!processes.includes(pkg), 'reader is already running');
  }
  return state;
}

function inFocus(shell, component) {
  const [owner, activity] = component.split('/');
  const full = activity.startsWith('.') ? owner + '/' + owner + activity : component;
  const windows = shell('dumpsys', 'window', 'displays').split('\n').filter(l => l.includes('mCurrentFocus=Window'));
  return windows.length === 1 && [component, full].some(name => windows[0].includes(' u0 ' + name + '}'));
}

async function run(serial, pkg, digest, output, option) {
  assert.ok(option === undefined || option === '--resume-before-exit');
  const exec = (args, encoding) => execFileSync('adb', ['-s', serial, ...args],
    {encoding, maxBuffer: 16 * 1024 * 1024, timeout: 35000, stdio: 'pipe'});
  const adb = (...args) => exec(args, 'utf8').trim();
  const shell = (...args) => adb('shell', ...args);
  const write = (name, data) => fs.writeFileSync(path.join(output, name), data);
  const visit = {};
  const report = {identity: {package: pkg, artifactSha256: digest}, launches: {'release-home': visit}};
  fs.mkdirSync(output);
  try {
    const launcher = guard(shell, pkg, digest);
    report.before = packageFlags(shell, pkg);
    const launch = (label, record) => launchHome({adb, pkg, label, record, write,
      screen: () => exec(['exec-out', 'screencap', '-p'], null)});
    report.task = await launch('release-home', visit);
    const {pid, launchState} = visit.launch;
    report.identity.pid = Number(pid);
    assert.equal(launchState, 'COLD');
    const xml = fs.readFileSync(path.join(output, 'release-home.xml'), 'utf8');
    assert.ok(xml.split('<node ').some(node => {
      const tag = node.split('>')[0];
      const b = / bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(tag);
      return tag.includes(' package="' + pkg + '"') &&
        / (text|content-desc)="还没有订阅，前往订阅页添加订阅并刷新。"/.test(tag) &&
        b && +b[1] < +b[3] && +b[2] < +b[4];
    }), 'expected visible empty library');
    const press = key => {
      guard(shell, pkg, digest, {pid, task: report.task});
      assert.ok(inFocus(shell, report.task.foreground), 'reader lost window focus');
      shell('input', 'keyevent', key);
    };
    if (option === '--resume-before-exit') {
      report.launcherBefore = launcher.foreground;
      press('4');
      press('3');
      await expect.poll(() => taskState(shell, pkg).foreground).toBe(launcher.foreground);
      await expect.poll(() => inFocus(shell, launcher.foreground)).toBe(true);
      const background = {...report.task, foreground: launcher.foreground, foregroundTask: launcher.foregroundTask};
      report.background = guard(shell, pkg, digest, {pid, task: background});
      assert.ok(inFocus(shell, launcher.foreground), 'launcher lost window focus');
      const resume = report.launches['release-resume'] = {};
      report.resumedTask = await launch('release-resume', resume);
      assert.deepEqual(report.resumedTask, report.task);
      assert.equal(resume.launch.pid, pid);
      assert.notEqual(resume.launch.launchState, 'COLD');
      assert.ok(!resume.samples.some(sample => sample.hint), 'old confirmation survived resume');
    }
    press('4');
    press('4');
    report.removed = await expectTaskRemoved(shell, pkg, pid, {report, taskId: report.task.foregroundTask});
    // Native crash reporting can lag behind the first ApplicationExitInfo.
    const first = performance.now();
    await sleep(1501);
    report.recheckDelayMs = Math.floor(performance.now() - first);
    report.rechecked = await expectTaskRemoved(shell, pkg, pid, {report, taskId: report.task.foregroundTask});
  } catch (error) {
    report.error = error.message;
    throw error;
  } finally {
    write('round.json', JSON.stringify(report, null, 2));
  }
}

if (require.main === module) run(...process.argv.slice(2)).catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
module.exports = {guard, inFocus};
