const assert = require('node:assert/strict');
const test = require('node:test');
const vm = require('node:vm');
const { setImmediate } = require('node:timers/promises');
const { installCaptureProbe } = require('./reader_capture_probe.cjs');

function fixture(android = true) {
  const returns = [];
  const ipc = { postMessage(raw) { returns.push(JSON.parse(raw).params.data); } };
  const window = { ipc };
  const dispatch = event => { event.detail.fact = { offset: 42 }; return true; };
  const document = { dispatchEvent: dispatch };
  const MutationObserver = class { observe() {} disconnect() {} };
  vm.runInNewContext('(' + installCaptureProbe.toString() + ')(android)',
    { android, window, document, performance, MutationObserver, queueMicrotask });
  let closed = 0;
  // The reader returns event.detail.fact from an AsyncFunction. Dioxus 0.7.9
  // closes the query before posting its return value (desktop/src/query.rs).
  async function evaluate() {
    const event = { type: 'rssr-capture-position', detail: { fact: null } };
    document.dispatchEvent(event);
    return event.detail.fact;
  }
  function capture() {
    return evaluate().then(data => {
      closed++;
      window.ipc.postMessage(JSON.stringify({ method: 'query', params: { data: { method: 'return', data } } }));
    });
  }
  function restore() {
    window.__restoreBackProbe();
    assert.equal(document.dispatchEvent, dispatch);
    assert.equal(window.ipc, ipc);
  }
  return { probe: window.__backProbe, capture, returns, restore, closed: () => closed, original: () => ipc === window.ipc };
}

test('B02 holds the query open until observation ends, then permits a fresh capture', async () => {
  const f = fixture();
  f.probe.mode = 'hold';
  let clicked = 0;
  f.probe.onHeld = () => { clicked++; };
  const pending = f.capture();
  await setImmediate();
  assert.equal(f.closed(), 0, 'discarding the return after close can drop the live query');
  assert.equal(f.probe.intercepted, 1);
  assert.equal(f.probe.held, 1);
  assert.equal(clicked, 1);
  assert.deepEqual(f.returns, []);
  f.probe.releaseHeld();
  f.probe.releaseHeld();
  await pending;
  assert.equal(f.closed(), 1);
  assert.equal(f.probe.mode, 'normal');
  assert.equal(f.probe.held, 0);
  assert.equal(f.probe.onHeld, undefined);
  await f.capture();
  assert.deepEqual(f.returns, Array(2).fill({ method: 'return', data: { offset: 42 } }));
  f.restore();
});

test('B02 failure cleanup releases even unexpected duplicate captures', async () => {
  const f = fixture();
  f.probe.mode = 'hold';
  const pending = [f.capture(), f.capture()];
  await setImmediate();
  assert.equal(f.closed(), 0);
  assert.equal(f.probe.count, 2);
  assert.equal(f.probe.intercepted, 2);
  f.restore();
  await Promise.all(pending);
  assert.equal(f.closed(), 2);
});

test('B02 error injection still replies and Windows keeps its original IPC', async () => {
  const f = fixture();
  f.probe.mode = 'fail';
  await f.capture();
  assert.equal(f.closed(), 1);
  assert.equal(f.probe.intercepted, 1);
  assert.equal(f.returns[0].method, 'return_error');
  f.restore();
  const windows = fixture(false);
  assert.equal(windows.original(), true);
  await windows.capture();
  assert.equal(windows.probe.count, 1);
  assert.equal(windows.probe.intercepted, 0);
  windows.restore();
});
