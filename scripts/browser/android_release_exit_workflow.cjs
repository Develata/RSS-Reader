// A non-debuggable release APK is exercised through Android's launcher, input and accessibility tree.
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');
const {setTimeout: delay} = require('node:timers/promises');
const {expect} = require('playwright/test');
const {readAndroidTree} = require('./android_accessibility_tree.cjs');
const {taskState, expectTaskRemoved} = require('./android_task_state.cjs');

async function main() {
  const [serial, input, output] = process.argv.slice(2);
  assert.match(serial, /^emulator-\d+$/);
  const pkg = 'io.github.develata.rssreader';
  const component = pkg + '/dev.dioxus.main.MainActivity';
  const adb = (...args) => execFileSync('adb', ['-s', serial, ...args], {encoding: 'utf8', timeout: 30000}).trim();
  const shell = (...args) => adb('shell', ...args);
  const state = () => taskState(shell, pkg);
  const build = JSON.parse(await fs.readFile(path.join(input, 'build.json'), 'utf8'));
  const apk = path.join(input, 'release.apk');
  assert.equal(build.commit, execFileSync('git', ['rev-parse', 'HEAD'], {encoding: 'utf8'}).trim());
  const digest = createHash('sha256').update(await fs.readFile(apk)).digest('hex');
  assert.equal(digest, build.release.apk);
  assert.match(build.release.mapping, /^[a-f0-9]{64}$/);
  assert.equal(shell('getprop', 'ro.kernel.qemu'), '1');
  assert.ok(!shell('pm', 'list', 'packages', pkg).split('\n').includes('package:' + pkg), 'install only on a fresh emulator');
  await fs.mkdir(output, {recursive: true});
  const report = {suite: 'android_release_exit', status: 'failed', checks: [], identity: {
    platform: 'android', package: pkg, source: build.commit, artifactSha256: digest, r8MappingSha256: build.release.mapping,
  }};
  let sequence = 0;
  const tree = async label => {
    const remote = '/data/local/tmp/rssr-release-' + process.pid + '-' + ++sequence + '.xml';
    const xml = readAndroidTree(adb, remote);
    await fs.writeFile(path.join(output, label + '.xml'), xml);
    return xml;
  };
  const launch = async label => {
    shell('am', 'start', '-W', '-a', 'android.intent.action.MAIN', '-c', 'android.intent.category.LAUNCHER', '-n', component);
    await expect.poll(async () => /(?:text|content-desc)="文章"/.test(await tree(label)),
      {timeout: 30000, message: 'visible home page after launcher start'}).toBe(true);
    await expect.poll(() => shell('dumpsys', 'window').split('\n')
      .some(line => line.includes('mCurrentFocus=Window') && line.includes(component))).toBe(true);
    const observed = state();
    assert.equal(observed.foreground, component);
    assert.deepEqual(observed.activities, [observed.foregroundTask]);
    assert.deepEqual(observed.recents, [observed.foregroundTask]);
    return observed;
  };
  const back = (...keys) => {
    assert.equal(state().foreground, component);
    shell('input', 'keyevent', ...keys);
  };
  const check = async (name, run) => {
    const facts = await run();
    report.checks.push({name, pass: true, facts});
  };
  adb('install', apk);
  try {
    const installed = /^package:(\/data\/app\/[^\n]+\/base\.apk)$/.exec(shell('pm', 'path', pkg));
    assert.ok(installed);
    assert.equal(shell('sha256sum', installed[1]).split(/\s+/)[0], digest);
    const flags = shell('dumpsys', 'package', pkg).split('\n').find(l => /^\s*(?:pkgFlags|flags)=\[/.test(l));
    assert.ok(flags && !/\bDEBUGGABLE\b/.test(flags), 'installed APK must be non-debuggable: ' + flags);
    report.identity.debuggable = false;
    const before = await launch('release-home');
    await check('release-first-back-shows-exit-hint', async () => {
      back('4');
      // A tree dump takes an accessibility snapshot at the start of its synchronous device call.
      // Allow the WebView's first rendered frame to reach the system before capturing it.
      await delay(500);
      await fs.writeFile(path.join(output, 'release-first-back.png'),
        execFileSync('adb', ['-s', serial, 'exec-out', 'screencap', '-p'], {maxBuffer: 16 * 1024 * 1024}));
      await expect.poll(async () => (await tree('release-exit-hint')).includes('再按一次返回键退出'),
        {timeout: 12000, message: 'visible exit confirmation in the Android accessibility tree'}).toBe(true);
      assert.deepEqual(state(), before);
      return before;
    });
    await check('release-confirmed-exit-removes-task', async () => {
      // Inspecting accessibility can consume the first round. Start a fresh confirmation.
      shell('input', 'keyevent', '3');
      await expect.poll(() => state().foreground).not.toBe(component);
      assert.equal((await launch('release-resume')).foregroundTask, before.foregroundTask);
      back('4');
      assert.deepEqual(state(), before);
      back('4');
      return await expectTaskRemoved(shell, pkg);
    });
    await check('release-relaunch-and-immediate-double-back', async () => {
      const fresh = await launch('release-relaunch');
      assert.notEqual(fresh.foregroundTask, before.foregroundTask);
      back('4', '4');
      return {fresh, after: await expectTaskRemoved(shell, pkg)};
    });
    report.status = 'passed';
  } catch (error) {
    report.error = String(error.stack);
    throw error;
  } finally {
    try { await fs.writeFile(path.join(output, 'acceptance.json'), JSON.stringify(report, null, 2)); }
    finally { adb('uninstall', pkg); }
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
