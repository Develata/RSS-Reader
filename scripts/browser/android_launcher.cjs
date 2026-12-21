// One launcher intent. Only the read-only pidof probe may repeat, as in native_ui/android.py.
const assert = require('node:assert/strict');
const {setTimeout: sleep} = require('node:timers/promises');

async function launchReader(adb, pkg, {timeoutMs = 30000, intervalMs = 250} = {}) {
  const launch = adb('shell', 'am', 'start', '-W', '-a', 'android.intent.action.MAIN', '-c', 'android.intent.category.LAUNCHER',
    '-n', pkg + '/dev.dioxus.main.MainActivity').trim();
  assert.match(launch, /^Status:\s*ok\s*$/m, 'Android did not confirm launch: ' + launch);
  const launchState = /^LaunchState:\s*(\S+)/m.exec(launch)?.[1];
  const start = performance.now();
  let probes = 0;
  do {
    probes++;
    try {
      const pid = adb('shell', 'pidof', '-s', pkg).trim();
      assert.match(pid, /^[1-9]\d*$/, 'invalid Android PID');
      return {pid, probes, launchState, waitMs: Math.round(performance.now() - start)};
    } catch (error) {
      // A missing process produces status 1 with empty output. Never retry a transport error.
      if (error.status !== 1 || error.signal || error.stdout !== '' || error.stderr !== '') throw error;
    }
    const remaining = timeoutMs - (performance.now() - start);
    if (remaining <= 0) break;
    await sleep(Math.min(intervalMs, remaining));
  } while (performance.now() - start < timeoutMs);
  throw new Error('No reader process after one launcher intent and ' + probes + ' pidof probes: ' + launch);
}

module.exports = {launchReader};
