const assert = require('node:assert/strict');
const test = require('node:test');
const {requireInputOwner, sendSystemBack} = require('./android_input_owner.cjs');
const {readImeShown} = require('./android_ime_state.cjs');

const identity = {package: 'io.example.reader', pid: 2998};
const stack = 'ACTIVITY MANAGER ACTIVITIES (dumpsys activity activities)\n';
const component = identity.package + '/.Main';
const active = 'topResumedActivity=ActivityRecord{abc u0 ' + component + ' t5}';
const focused = 'mCurrentFocus=Window{abc u0 ' + component + '}';
const never = () => assert.fail('unexpected operation');

function driver(frames, {pid = () => '2998', focus = focused, send = () => {}} = {}) {
  const report = {}, keys = [], waits = [];
  const shell = (...args) => {
    if (args[0] === 'input') {
      keys.push(args);
      return send();
    }
    switch (args.join(' ')) {
      case 'pidof ' + identity.package: return pid();
      case 'dumpsys activity activities': return frames.shift() ?? never();
      case 'dumpsys window': return focus;
      default: never();
    }
  };
  const context = {shell, identity, report};
  const back = (burst = false) => sendSystemBack(context, burst, ms => waits.push(ms));
  return {back, report, keys, waits, context};
}

test('B02 missing resumed records require fresh PID, activity and window before one burst', async () => {
  const d = driver([stack, stack + 'mResumedActivity: null', stack + active]);
  await d.back(true);
  assert.deepEqual(d.keys, [['input', 'keyevent', '4', '4', '4']]);
  assert.deepEqual(d.waits, [100, 200]);
  assert.deepEqual(d.report.foregroundReads.map(r => r.resumed), [[], ['mResumedActivity: null'], [active]]);
  assert.deepEqual(d.report.foregroundReads[2].focus, [focused]);
});

test('B02 does not wait away another owner, an invalid dump, or conflicting records', async () => {
  for (const frame of [
    '', 'permission denied', stack + active.replace('io.example', 'other.io.example'),
    stack + active.replace('u0', 'u10'), stack + active + '\nmResumedActivity: ActivityRecord{abc u0 other/.Main t9}',
    stack + 'topResumedActivity=malformed',
  ]) {
    const d = driver([frame, stack + active]);
    await assert.rejects(d.back(), /foreground/);
    assert.deepEqual(d.waits, []);
    assert.deepEqual(d.keys, []);
    assert.equal(d.report.foregroundReads.length, 1);
  }
});

test('B02 missing foreground is bounded and cannot authorize a different PID or window', async () => {
  let pid = 2998;
  for (const [options, attempts] of [[{}, 3], [{pid: () => String(pid++)}, 2],
    [{focus: 'mCurrentFocus=null'}, 2], [{focus: focused.replace(component, 'other/.Main')}, 2]]) {
    const d = driver([stack, attempts === 3 ? stack : stack + active, stack, stack + active], options);
    await assert.rejects(d.back(), /foreground/);
    assert.equal(d.report.foregroundReads.length, attempts);
    assert.deepEqual(d.keys, []);
  }
});

test('B02 legacy activity works and a failed key delivery is never repeated', async () => {
  const d = driver([stack + active.replace('topResumedActivity=', 'mResumedActivity: ')],
    {send: () => { throw Error('offline during key'); }});
  await assert.rejects(d.back(), /offline during key/);
  assert.deepEqual(d.keys, [['input', 'keyevent', '4']]);
  assert.deepEqual(d.waits, []);
});

test('B02/B05 ordinary owner checks never wait or reuse the last successful snapshot', () => {
  const d = driver([stack + active, stack, stack + active]);
  requireInputOwner(d.context);
  assert.throws(() => requireInputOwner(d.context), /missing foreground/);
  assert.deepEqual(d.keys, []);
  assert.equal(d.report.foregroundReads.length, 1);
});

const partial = () => Object.assign(Error('partial IME dump'), {
  status: 255, stderr: '', signal: null, stdout: 'Current Input Method Manager state:\nmInputShown=true',
});

test('B05 discards partial exit 255, confirms offline, then revalidates before a fresh IME read', async () => {
  for (const probe of [() => 'offline', () => { throw Object.assign(Error(), {stderr: 'adb: error: device offline\n'}); }]) {
    const calls = [], failures = [];
    const read = (...args) => {
      assert.deepEqual(args, ['dumpsys', 'input_method']);
      calls.push('read');
      if (calls.length === 1) throw partial();
      return 'mInputShown=false';
    };
    assert.equal(await readImeShown(read, () => calls.push('owner'), failures,
      () => { calls.push('probe'); return probe(); }, ms => calls.push(ms)), false);
    assert.deepEqual(calls, ['read', 'probe', 250, 'owner', 'read']);
    assert.equal(failures[0].status, 255);
    assert.equal(failures[0].transport, 'offline');
    assert.ok(failures[0].stdoutBytes > 0);
    assert.ok(!JSON.stringify(failures).includes('mInputShown'));
  }
});

test('B05 preserves the original failure without positive offline evidence', async () => {
  for (const state of ['device', 'unauthorized', 'unknown', null]) {
    const error = partial(), failures = [];
    await assert.rejects(readImeShown(() => { throw error; }, never, failures,
      () => { if (state === null) throw Error('probe failed'); return state; }, never), e => e === error);
    assert.equal(failures[0].transport, state ?? 'probe failed');
  }
  for (const change of [{signal: 'SIGTERM'}, {stderr: 'permission denied'}, {status: 2},
    {code: 'ETIMEDOUT'}, {stderr: 'adb: device offline\npermission denied'}]) {
    const error = Object.assign(partial(), change);
    await assert.rejects(readImeShown(() => { throw error; }, never, [], never, never), e => e === error);
  }
});

test('B05 offline does not excuse lost WebView focus or reset the retry budget', async () => {
  let reads = 0;
  const read = () => { reads++; throw partial(); };
  await assert.rejects(readImeShown(read, () => { throw Error('lost WebView focus'); },
    [], () => 'offline', () => {}), /lost WebView focus/);
  assert.equal(reads, 1);
  const waits = [];
  await assert.rejects(readImeShown(read, () => {}, [], () => 'offline', ms => waits.push(ms)), /partial/);
  assert.deepEqual(waits, [250, 500, 1000]);
  assert.equal(reads, 5);
});
