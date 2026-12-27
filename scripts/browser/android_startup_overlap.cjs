// Only for the instrumented archive from native_ui/android_startup_overlap.py.
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const {emptyInstall, launchHome} = require('./android_release_home.cjs');
const {expectTaskRemoved, taskState} = require('./android_task_state.cjs');

function phases(log) {
  return [...log.matchAll(/rssr-probe-(hold|focus|initialize|release|timeout)\b/g)].map(match => match[1]);
}

function checkOverlap(log) {
  const order = phases(log);
  assert.ok(!order.includes('timeout'), 'probe timed out before overlap');
  for (const phase of ['hold', 'initialize', 'release']) {
    assert.equal(order.filter(value => value === phase).length, 1, 'expected one ' + phase);
  }
  const start = order.indexOf('hold'), end = order.indexOf('release');
  const during = order.slice(start + 1, end);
  assert.ok(during.includes('initialize') && during.includes('focus'),
    'focus and initialize did not overlap the held poll');
  return order;
}

async function main(serial, output, apk) {
  assert.match(serial, /^emulator-\d+$/);
  const pkg = 'io.github.develata.rssreader.startupoverlap';
  const adb = (...args) => execFileSync('adb', ['-s', serial, ...args], {encoding: 'utf8', timeout: 30000}).trim();
  const shell = (...args) => adb('shell', ...args);
  const screen = () => execFileSync('adb', ['-s', serial, 'exec-out', 'screencap', '-p'],
    {maxBuffer: 16 * 1024 * 1024, timeout: 10000});
  const write = (name, data) => fs.writeFileSync(path.join(output, name), data);
  const build = JSON.parse(fs.readFileSync(path.join(output, 'probe.json')));
  assert.equal(shell('getprop', 'ro.kernel.qemu'), '1');
  emptyInstall(shell, pkg);
  const report = {build, status: 'failed', launches: []};
  assert.match(adb('install', '-R', '--user', '0', apk), /^Success$/m);
  try {
    const installed = shell('pm', 'path', pkg).match(/^package:(\/data\/app\/\S+\/base\.apk)$/);
    assert.ok(installed);
    assert.equal(shell('sha256sum', installed[1]).split(' ')[0], build.apk);
    for (const label of ['first', 'relaunch']) {
      const record = {label};
      report.launches.push(record);
      // The library is still empty on relaunch. Require the complete empty state on both visits.
      record.home = await launchHome({adb, pkg, label, record, write, screen, freshInstall: true});
      const {pid, launchState} = record.launch;
      assert.equal(launchState, 'COLD');
      if (label === 'relaunch') {
        assert.notEqual(pid, report.launches[0].launch.pid);
        assert.notEqual(record.home.foregroundTask, report.launches[0].home.foregroundTask);
      }
      record.order = checkOverlap(shell('logcat', '-b', 'main', '-d', '--pid=' + pid));
      for (let press = 0; press < 2; press++) {
        assert.equal(shell('pidof', '-s', pkg), pid);
        assert.deepEqual(taskState(shell, pkg), record.home);
        shell('input', 'keyevent', '4');
      }
      record.exit = await expectTaskRemoved(shell, pkg, pid, {
        report: record, taskId: record.home.foregroundTask,
      });
      assert.match(record.exit.processExit.exitInfo, /\(EXIT_SELF\).* status=0\b/);
      assert.equal(record.exit.processExit.crash, '');
    }
    report.status = 'passed';
  } catch (error) {
    const record = report.launches.at(-1);
    if (record?.failure?.main) record.order = phases(record.failure.main);
    report.error = error.message;
    throw error;
  } finally {
    try { write('overlap.json', JSON.stringify(report, null, 2)); }
    finally { adb('uninstall', pkg); }
  }
}

module.exports = {checkOverlap};
if (require.main === module) main(...process.argv.slice(2)).catch(error => {
  console.error(error);
  process.exitCode = 1;
});
