const assert = require('node:assert/strict');
const test = require('node:test');
const {launchReader} = require('./android_launcher.cjs');

const pkg = 'io.github.develata.rssreader.backpolicytest';
const missing = () => Object.assign(new Error('pidof'), {status: 1, stdout: '', stderr: '', signal: null});

function device(results, launch = 'Status: ok\nLaunchState: COLD\nComplete') {
  const calls = [];
  function adb(...args) {
    calls.push(args);
    if (args[1] === 'am') {
      assert.deepEqual(args, ['shell', 'am', 'start', '-W', '-a', 'android.intent.action.MAIN',
        '-c', 'android.intent.category.LAUNCHER', '-n', pkg + '/dev.dioxus.main.MainActivity']);
      return launch;
    }
    assert.deepEqual(args, ['shell', 'pidof', '-s', pkg]);
    const result = results.shift();
    if (result instanceof Error) throw result;
    return result;
  }
  return {calls, adb};
}

test('the first visible PID is used without starting the app twice', async () => {
  for (const misses of [0, 2]) {
    const {calls, adb} = device([...Array.from({length: misses}, missing), '6742\n']);
    const result = await launchReader(adb, pkg, {intervalMs: 0});
    assert.equal(result.pid, '6742');
    assert.equal(result.launchState, 'COLD');
    assert.equal(result.probes, misses + 1);
    assert.deepEqual(calls.map(args => args[1]), ['am', ...Array(misses + 1).fill('pidof')]);
  }
});

test('no process by the deadline leaves the relaunch failed', async () => {
  const {calls, adb} = device([missing()]);
  await assert.rejects(launchReader(adb, pkg, {timeoutMs: 0}), /No reader process/);
  assert.equal(calls.length, 2);
});

test('launch errors, disconnected devices and invalid PID output are never retried', async () => {
  const rejected = device([], 'Status: timeout');
  await assert.rejects(launchReader(rejected.adb, pkg), /did not confirm launch/);
  assert.equal(rejected.calls.length, 1);
  for (const error of [Object.assign(missing(), {stderr: 'device offline'}), Object.assign(missing(), {status: 2}),
    Object.assign(missing(), {signal: 'SIGTERM'}), '0', '17 23']) {
    const {calls, adb} = device([error, '123']);
    await assert.rejects(launchReader(adb, pkg, {intervalMs: 0}), error instanceof Error ? e => e === error : /invalid Android PID/);
    assert.equal(calls.length, 2);
  }
});
