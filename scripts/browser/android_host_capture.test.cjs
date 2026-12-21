const assert = require('node:assert/strict');
const {test} = require('node:test');
const {inputTree} = require('./android_accessibility_tree.cjs');
const {captureAndroidScreen} = require('./android_screen.cjs');

const empty = 'ERROR: null root node returned by UiTestAutomationBridge.\r\n';
const xml = '<hierarchy><node bounds="[0,0][32,64]"/></hierarchy>';

function bridge(dumps, content = xml) {
  const files = [], read = [], removed = [];
  const adb = (transport, command, ...args) => {
    if (command === 'uiautomator') {
      assert.equal(transport, 'shell');
      assert.equal(args.at(-1), '2>&1');
      files.push(args.at(-2));
      const next = dumps.shift();
      if (next instanceof Error) throw next;
      return next;
    }
    if (command === 'cat') { read.push(args[0]); return content; }
    assert.equal(command, 'rm');
    removed.push(args.at(-1));
  };
  return {adb, files, read, removed};
}

for (const menu of [false, true]) {
  test('explicit null root gets a fresh dump without replaying input, menu=' + menu, async () => {
    const {adb, files, read, removed} = bridge([empty, 'dumped']);
    const samples = [];
    let observations = 0;
    assert.equal(await inputTree(adb, () => observations++, 73, menu, samples), xml);
    assert.deepEqual(samples, ['null-root', 'ready']);
    assert.equal(observations, 4);
    assert.equal(new Set(files).size, 2);
    assert.deepEqual(read, [files[1]]);
    assert.deepEqual(removed, files);
  });
}

test('persistent null root fails without reading stale files', async () => {
  const {adb, files, read, removed} = bridge([empty, empty, empty, 'dumped']);
  await assert.rejects(inputTree(adb, () => {}, 71, false, []), /null root three times/);
  assert.equal(files.length, 3);
  assert.deepEqual(removed, files);
  assert.deepEqual(read, []);
});

test('malformed XML, bridge errors and changed owners are terminal', async () => {
  for (const result of ['dumped', new Error('offline')]) {
    const {adb, files, removed} = bridge([result, 'dumped'], '<hierarchy><node ');
    await assert.rejects(inputTree(adb, () => {}, 79, true, []), /complete fresh|offline/);
    assert.equal(files.length, 1);
    assert.deepEqual(removed, files);
  }
  const {adb, files} = bridge([empty, 'dumped']);
  await assert.rejects(inputTree(adb, () => {
    if (files.length) throw Error('restarted');
  }, 79, false, []), /restarted/);
  assert.equal(files.length, 1);
});

const state = {visible: true, width: 393, navigation: 9, article: 'reader:100', bars: 'visible'};
const frame = Buffer.from('89504e470d0a1a0a0000000049454e44ae426082', 'hex');

test('native capture brackets one system frame with the original foreground WebView', async () => {
  const ops = [];
  const page = {evaluate: async () => { ops.push('cdp'); return state; }};
  const result = await captureAndroidScreen({page, owner: () => ops.push('pid'),
    screen: () => {ops.push('screen'); return frame;}}, 'visible');
  assert.deepEqual(ops, ['pid', 'cdp', 'screen', 'pid', 'cdp']);
  assert.equal(result.png, frame);
  assert.match(result.frame.sha256, /^[a-f0-9]{64}$/);
});

test('a screenshot cannot rescue a lost CDP target or a changed screen', async () => {
  for (const after of [new Error('target closed'), {visible: false}, {navigation: 10},
      {width: 400}, {article: 'reader:20'}, {bars: 'hidden'}]) {
    let taken = 0;
    const page = {evaluate: async () => {
      if (!taken) return state;
      if (after instanceof Error) throw after;
      return {...state, ...after};
    }};
    await assert.rejects(captureAndroidScreen({page, owner() {}, screen() {taken++; return frame;}}, 'visible'),
      /target closed|changed during capture/);
    assert.equal(taken, 1);
  }
});

test('foreground change, wrong initial state and truncated screenshots fail', async () => {
  const page = {evaluate: async () => state};
  const ok = {page, owner() {}, screen: () => frame};
  await assert.rejects(captureAndroidScreen({...ok, screen: () => frame.subarray(0, 14)}), /incomplete/);
  await assert.rejects(captureAndroidScreen(ok, 'hidden'), /visible/);
  let calls = 0;
  await assert.rejects(captureAndroidScreen({...ok, owner() {
    if (++calls > 1) throw Error('foreground lost');
  }}), /foreground lost/);
});

test('picker probe associates only acknowledged clicks on this button and detaches', async () => {
  const {observeImportEvent} = await import('./android_import_event.mjs');
  const listeners = new Map();
  const client = {on(name, callback) {listeners.set(name, callback); return () => listeners.delete(name);}};
  const finish = observeImportEvent(client, 81);
  const send = (requestId, name, element) => listeners.get('Network.requestWillBeSent')({
    requestId, request: {url: 'http://dioxus.localhost/__events',
      headers: {'Dioxus-Data': Buffer.from(JSON.stringify({name, element})).toString('base64')}},
  });
  send(1, 'click', 82);
  send(2, 'focus', 81);
  send(3, 'click', 81);
  send(4, 'click', 81);
  send(5, 'click', 81);
  for (const requestId of [4, 3, 2, 1]) {
    listeners.get('Network.responseReceived')({requestId, response: {status: requestId === 4 ? 500 : 200}});
  }
  assert.deepEqual(finish(), [200, 500, null]);
  assert.equal(listeners.size, 0);
});
