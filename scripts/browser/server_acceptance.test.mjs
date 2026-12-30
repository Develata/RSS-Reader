// Replay the driver's error classification and orchestration without launching a browser.
// Load the actual functions: importing the CLI would start a real acceptance run.
import assert from 'node:assert/strict';
import childProcess from 'node:child_process';
import { EventEmitter } from 'node:events';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import vm from 'node:vm';
import { closeTestPage } from './cdp_session.mjs';
import { startHarness } from './server_harness.mjs';

// Control the two sides of the fixture completion race without sleeping or launching a browser.
for (const phase of ['preparing', 'prepared']) {
  test(`closing the harness while a library is ${phase} cannot launch rssr-web later`, async t => {
    const root = mkdtempSync(path.join(tmpdir(), 'rssr-harness-'));
    const harness = await startHarness({
      artifactDir: root, workDir: path.join(root, 'work'), fixtureBin: 'prepare', serverBin: 'serve',
    });
    t.after(async () => {
      await harness.close();
      rmSync(root, { recursive: true, force: true });
    });
    const fixture = Object.assign(new EventEmitter(), {
      stdout: new EventEmitter(), stderr: new EventEmitter(), signalCode: null, exitCode: null,
      kill: t.mock.fn(() => finish(null, 'SIGTERM')),
    });
    function finish(code, signal) {
      fixture.exitCode = code;
      fixture.signalCode = signal;
      fixture.emit('exit', code, signal);
      fixture.emit('close', code, signal);
    }
    const spawned = Promise.withResolvers();
    const launch = t.mock.method(childProcess, 'spawn', program => {
      assert.equal(program, 'prepare');
      spawned.resolve();
      return fixture;
    });
    const pending = harness.server.useSeed(null);
    await spawned.promise;
    await assert.rejects(harness.server.useSeed(null), /already preparing/);
    if (phase === 'prepared') {
      fixture.stdout.emit('data', '{"feeds":[]}');
      finish(0, null);
    }
    const closing = harness.close();
    assert.equal(fixture.kill.mock.callCount(), phase === 'preparing' ? 1 : 0);
    await assert.rejects(pending, /closed|SIGTERM/);
    await closing;
    await assert.rejects(harness.server.useSeed(null), /closed/);
    assert.equal(launch.mock.callCount(), 1);
  });
}

test('close only the owned tab once and wait for it to leave the browser target list', async t => {
  const calls = [];
  t.mock.method(globalThis, 'fetch', async url => {
    calls.push(url);
    if (calls.length === 1) return new Response('Target is closing');
    return Response.json(calls.length === 2 ? [{id: 'mine'}, {id: 'other'}] : [{id: 'other'}]);
  });
  await closeTestPage('http://localhost', 'mine');
  assert.deepEqual(calls, ['http://localhost/json/close/mine', 'http://localhost/json/list', 'http://localhost/json/list']);
});

test('a tab that stays open past the deadline fails without a second close', async t => {
  const controller = new AbortController();
  t.mock.method(AbortSignal, 'timeout', () => controller.signal);
  const request = t.mock.method(globalThis, 'fetch', async url => {
    if (url.endsWith('/json/close/mine')) return new Response('closing');
    controller.abort(new Error('deadline'));
    return Response.json([{id: 'mine'}]);
  });
  await assert.rejects(closeTestPage('http://localhost', 'mine'), /deadline/);
  assert.equal(request.mock.callCount(), 2);
});

test('a missing page, rejected close or failed target list is still a failure', async t => {
  const responses = [new Response('', {status: 404}), new Response('closing'), new Response('', {status: 500})];
  t.mock.method(globalThis, 'fetch', async () => responses.shift());
  await assert.rejects(closeTestPage('http://localhost', ''), /Missing/);
  await assert.rejects(closeTestPage('http://localhost', 'gone'), /404/);
  await assert.rejects(closeTestPage('http://localhost', 'owned'), /500/);
  assert.equal(responses.length, 0);
});

const source = readFileSync(new URL('./rssr_server_acceptance.mjs', import.meta.url), 'utf8');
const classification = source.slice(source.indexOf('const networkEntry ='), source.indexOf('async function run()'));
const runner = source.slice(source.indexOf('async function run()'), source.indexOf('\nrun().catch('));
assert.ok(classification && runner, 'driver entry points must be present');
const classify = vm.runInNewContext(`${classification}\nignoredBecause`, { URL });
const expected = { expected: [{ status: 401, path: '/api/v1/settings' }] };
const network = {
  type: 'log.error', source: 'network', page: 'http://localhost:8091',
  url: 'http://localhost:8091/api/v1/settings',
  text: 'Failed to load resource: the server responded with a status of 401 (Unauthorized)',
};

test('only the expected HTTP origin and browser network source may be ignored', () => {
  assert.ok(classify(expected, new Set(), network));
  for (const change of [
    { url: 'https://localhost:8091/api/v1/settings' },
    { url: 'http://localhost:8092/api/v1/settings' },
    { url: 'http://unrelated.example:8091/api/v1/settings' },
    { url: 'http://localhost:8091/api/v1/other' },
    { type: 'exception' }, { type: 'console.error' }, { source: 'javascript' },
  ]) assert.equal(classify(expected, new Set(), { ...network, ...change }), undefined);
});

test('live reload matches the HTTP/WebSocket scheme pair and rejects malformed URLs', () => {
  for (const [page, socket, ignored] of [
    ['http://localhost:8091', 'ws://localhost:8091/_dioxus?build_id=a', true],
    ['https://localhost:8091', 'wss://localhost:8091/_dioxus?build_id=a', true],
    ['http://localhost:8091', 'wss://localhost:8091/_dioxus?build_id=a', false],
    ['https://localhost:8091', 'ws://localhost:8091/_dioxus?build_id=a', false],
    ['http://localhost:8091', 'ws://other.example:8091/_dioxus?build_id=a', false],
    ['http://localhost:8091', 'not-a-url', false],
  ]) {
    const error = { type: 'log.error', source: 'network', page,
      text: `WebSocket connection to '${socket}' failed: closed` };
    assert.equal(Boolean(classify(expected, new Set(), error)), ignored, socket);
    assert.equal(classify(expected, new Set(), { ...error, type: 'console.error' }), undefined);
  }
});

test('a provoked request still needs the browser network source and its page origin', () => {
  const error = { ...network, networkRequestId: 'injected-request' };
  const provoked = new Set(['injected-request']);
  assert.ok(classify({ expected: [] }, provoked, error));
  assert.equal(classify(expected, provoked, { ...error, source: 'javascript' }), undefined);
  assert.equal(classify(expected, provoked, { ...error, url: 'https://localhost:8091/api/v1/settings' }), undefined);
});

async function replay({ initializeFails = false, scenarioCleanupFails = false, finalCleanupFails = false } = {}) {
  let report;
  const closed = [];
  const main = {
    target: { id: 'test' }, client: { send: async () => {} },
    faults: { reset: async () => {} },
    close: async () => { closed.push('page'); if (finalCleanupFails) throw new Error('page close failed'); },
  };
  const run = vm.runInNewContext(`let harness, browser, main, current; const results = []; ${runner}; run`, {
    only: undefined, long: false, artifactDir: 'unused', serverOptions: {}, cdpBase: 'unused', base: 'unused',
    mkdir: async () => {}, writeFile: async (_path, text) => { report = JSON.parse(text); },
    path: { join: (...parts) => parts.join('/') },
    startHarness: async () => {
      if (initializeFails) throw new Error('initialization failed');
      return { close: async () => { closed.push('harness'); } };
    },
    fetch: async () => ({ json: async () => ({ webSocketDebuggerUrl: 'unused' }) }), AbortSignal,
    connect: () => ({ close: () => { closed.push('browser'); } }), openPage: async () => main,
    process: { once: () => {}, stdout: { write: () => {} } }, activate: async () => {},
    Scenario: class { constructor() { Object.assign(this, { checks: [], pages: [], cleanups: [] }); } },
    scenarios: [{ name: 'test', body: async (s) => {
      s.cleanups.push(async () => { closed.push('scenario-last'); });
      s.cleanups.push(async () => { closed.push('scenario-first'); if (scenarioCleanupFails) throw new Error('scenario cleanup failed'); });
    } }],
    sortConsole: () => ({ unexpected: [], ignored: [] }),
  });
  let error;
  try { await run(); } catch (caught) { error = String(caught); }
  return { report, error, closed };
}

test('initialization and final cleanup failures cannot produce a pass report', async () => {
  for (const options of [{ initializeFails: true }, { finalCleanupFails: true }]) {
    const { report, error, closed } = await replay(options);
    assert.equal(report.status, 'fail');
    assert.ok(error);
    if (options.finalCleanupFails) assert.deepEqual(closed.slice(-3), ['page', 'browser', 'harness']);
  }
  const { report, error } = await replay();
  assert.equal(report.status, 'pass');
  assert.equal(error, undefined);
});

test('a rejected scenario cleanup fails the run and remaining cleanup still runs', async () => {
  const { report, error, closed } = await replay({ scenarioCleanupFails: true });
  assert.equal(report.status, 'fail');
  assert.match(error, /scenario cleanup failed/);
  assert.deepEqual(closed, ['scenario-first', 'scenario-last', 'page', 'browser', 'harness']);
});
