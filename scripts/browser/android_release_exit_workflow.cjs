// A non-debuggable release APK is exercised through Android's launcher, input and accessibility tree.
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const fs = require('node:fs/promises');
const path = require('node:path');
const {expect} = require('playwright/test');
const {launchHome, emptyInstall, packageFlags} = require('./android_release_home.cjs');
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
  const install = emptyInstall(shell, pkg);
  await fs.mkdir(output, {recursive: true});
  const report = {suite: 'android_release_exit', status: 'failed', checks: [], install, identity: {
    platform: 'android', package: pkg, source: build.commit, artifactSha256: digest, r8MappingSha256: build.release.mapping,
  }};
  report.launches = {};
  const screen = () => execFileSync('adb', ['-s', serial, 'exec-out', 'screencap', '-p'],
    {maxBuffer: 16 * 1024 * 1024, timeout: 10000});
  const launch = label => launchHome({
    adb, pkg, label, record: report.launches[label] = {}, screen,
    freshInstall: label === 'release-home',
    write: (file, bytes) => fs.writeFile(path.join(output, file), bytes),
  });
  const hint = '再按一次返回键退出';
  const screenshotText = async label => {
    const png = screen();
    const text = execFileSync('tesseract', ['stdin', 'stdout', '-l', 'chi_sim', '--psm', '11'], {
      input: png, encoding: 'utf8', timeout: 15000, stdio: ['pipe', 'pipe', 'pipe'],
    });
    await fs.writeFile(path.join(output, label + '.png'), png);
    await fs.writeFile(path.join(output, label + '.ocr.txt'), text);
    return text.split(/\r?\n/).map(line => line.replace(/\s+/gu, ''));
  };
  const back = (...keys) => {
    assert.equal(state().foreground, component);
    shell('input', 'keyevent', ...keys);
  };
  const check = async (name, run) => {
    try {
      const facts = await run();
      report.checks.push({name, pass: true, facts});
      console.log(name, JSON.stringify(facts));
    } catch (error) {
      report.checks.push({name, pass: false, error: String(error.stack)});
      throw error;
    }
  };
  assert.match(adb('install', '-R', '--user', '0', apk), /^Success$/m);
  try {
    const installed = /^package:(\/data\/app\/[^\n]+\/base\.apk)$/.exec(shell('pm', 'path', pkg));
    assert.ok(installed);
    assert.equal(shell('sha256sum', installed[1]).split(/\s+/)[0], digest);
    const flags = shell('dumpsys', 'package', pkg).split('\n').find(l => /^\s*(?:pkgFlags|flags)=\[/.test(l));
    assert.ok(flags && !/\bDEBUGGABLE\b/.test(flags), 'installed APK must be non-debuggable: ' + flags);
    report.identity.debuggable = false;
    install.before = packageFlags(shell, pkg);
    assert.deepEqual(install.before, {stopped: true, notLaunched: true});
    const before = await launch('release-home');
    report.initialTask = before;
    report.identity.pid = Number(report.launches['release-home'].launch.pid);
    install.after = packageFlags(shell, pkg);
    assert.deepEqual(install.after, {stopped: false, notLaunched: false});
    assert.equal(report.launches['release-home'].launch.launchState, 'COLD');
    await check('release-first-back-shows-exit-hint', async () => {
      assert.ok(!(await screenshotText('release-before-back')).includes(hint));
      back('4');
      // A cold UIAutomator dump can outlast the prompt. Read the actual screen frames from this one press.
      await expect.poll(() => screenshotText('release-first-back'), {timeout: 8000, intervals: [100, 200]})
        .toContain(hint);
      const shown = state();
      assert.deepEqual(shown, before);
      return {...shown, visibleText: hint};
    });
    await check('release-confirmed-exit-removes-task', async () => {
      // Start a fresh confirmation so evidence collection cannot consume its five-second window.
      shell('input', 'keyevent', '3');
      await expect.poll(() => state().foreground).not.toBe(component);
      report.resumedTask = await launch('release-resume');
      assert.deepEqual(report.resumedTask, before);
      assert.equal(Number(shell('pidof', '-s', pkg)), report.identity.pid);
      back('4');
      assert.deepEqual(state(), before);
      back('4');
      return await expectTaskRemoved(shell, pkg, report.identity.pid, {report, taskId: before.foregroundTask});
    });
    await check('release-relaunch-and-immediate-double-back', async () => {
      const fresh = await launch('release-relaunch');
      assert.notEqual(fresh.foregroundTask, before.foregroundTask);
      report.launcher = report.launches['release-relaunch'].launch;
      back('4', '4');
      const after = await expectTaskRemoved(shell, pkg, report.launcher.pid, {report, taskId: fresh.foregroundTask});
      return {fresh, after};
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
