// Exercise the actual listener bodies. Native Dioxus closes a query when its
// AsyncFunction resolves, while Rust sends one final null on scope disposal.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright/test');

const directory = 'directory/adapter.js';
const virtual = 'directory/window_adapter.js';
const listeners = [
  'reader_page/webview/reading_controls.js',
  'reader_page/webview/image_events.js',
  'reader_page/webview/image_dialog.js',
  'entries_page/pull_refresh.js',
  directory,
  virtual,
];

test('WebView listeners stay reachable until Rust releases their scope', async t => {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());

  async function exercise(t, file, retire) {
    const src = path.join(__dirname, '../../crates/rssr-app/src');
    const helpers = file === directory ? await fs.readFile(path.join(src, 'ui/readable_viewport.js'), 'utf8') : '';
    const source = helpers + '\n' + await fs.readFile(path.join(src, 'pages', file), 'utf8');
    const page = await browser.newPage();
    t.after(() => page.close());
    const errors = [];
    page.on('pageerror', error => errors.push(String(error)));
    if (retire) {
      await page.setContent('<main data-page="entries"><div data-directory-consumer="rail">' +
        '<div id="rows"></div></div></main>');
    }
    const result = await page.evaluate(async ({source, retire, virtual}) => {
      const frame = () => new Promise(requestAnimationFrame);
      const messages = [];
      let closed = false, receive;
      const channel = {
        recv() { return new Promise(resolve => { receive = resolve; }); },
        send(value) { messages.push(value); },
      };
      function deliver(command) {
        if (closed || !receive) throw new Error('Rust send after listener returned');
        const resolve = receive;
        receive = null;
        resolve(command);
      }
      const AsyncFunction = (async () => {}).constructor;
      const run = new AsyncFunction('dioxus', 'windowId', 'jumpTransitions', source);
      const done = run(channel, 'rows', {}).then(() => { closed = true; });
      if (retire) {
        const owner = virtual ? document.getElementById('rows').__rssrVirtualWindow
          : window.__rssrEntryDirectoryTracker;
        owner.cleanup();
        // A reply already in flight must not end the channel or revive the DOM.
        deliver({rejected: true});
      }
      await frame();
      await frame();
      deliver(null);
      await done;
      return {closed, messages, tracker: Boolean(window.__rssrEntryDirectoryTracker),
        rows: Boolean(document.getElementById('rows')?.__rssrVirtualWindow)};
    }, {source, retire, virtual: file === virtual});
    assert.deepEqual(result, {closed: true, messages: [], tracker: false, rows: false});
    assert.deepEqual(errors, []);
  }

  for (const file of listeners) {
    await t.test('missing owner: ' + file, {timeout: 10000}, t => exercise(t, file, false));
  }
  for (const file of [directory, virtual]) {
    await t.test('reply after DOM cleanup: ' + file, {timeout: 10000}, t => exercise(t, file, true));
  }
});

test('a mounted page initializes and changes placement without painting a background WebView', async t => {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());
  const page = await browser.newPage();
  const source = await fs.readFile(path.join(__dirname, '../../crates/rssr-app/src/ui/page_layout.js'), 'utf8');
  await page.setContent(`<main data-layout="app-workspace">
    <section data-page="entries" style="--rssr-default-directory:rail"></section></main>`);
  const actual = await page.evaluate(async source => {
    const section = document.querySelector('[data-page]');
    let stop, hidden = true;
    const seen = [];
    Object.defineProperty(document, 'hidden', {get: () => hidden});
    // In a background WKWebView resize can arrive without a single animation frame.
    window.requestAnimationFrame = () => 1;
    const run = new ((async () => {}).constructor)('dioxus', source)({
      send([placement]) { seen.push(placement); },
      recv() { return new Promise(resolve => {stop = resolve;}); },
    });
    const resize = placement => {
      section.style.setProperty('--rssr-default-directory', placement);
      window.dispatchEvent(new Event('resize'));
    };
    resize('drawer');
    resize('drawer');
    hidden = false;
    resize('rail');
    // A foreground resize may have queued a frame just before being hidden.
    hidden = true;
    document.dispatchEvent(new Event('visibilitychange'));
    if (stop) {
      stop(null);
      await run;
    }
    resize('drawer');
    document.dispatchEvent(new Event('visibilitychange'));
    return seen;
  }, source);
  assert.deepEqual(actual, ['rail', 'drawer', 'rail']);
});

test('page layout observes the cascade, live preview and rollback once, then disconnects', async t => {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());
  const page = await browser.newPage();
  const source = await fs.readFile(path.join(__dirname, '../../crates/rssr-app/src/ui/page_layout.js'), 'utf8');
  await page.setContent(`<style>[data-page]{--rssr-default-directory:drawer}</style>
    <main data-layout="app-workspace"><section data-page="entries"></section></main>`);
  const observed = await page.evaluate(async source => {
    const frames = async () => { for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame); };
    let stop;
    const seen = [];
    const run = new ((async () => {}).constructor)('dioxus', source)({
      send(value) { seen.push(value); }, recv() { return new Promise(resolve => {stop = resolve;}); },
    });
    await frames();
    const theme = document.createElement('style');
    theme.id = 'user-custom-css';
    document.body.prepend(theme);
    theme.textContent = '[data-page]{--rssr-search:inline;--rssr-filters:popover;--rssr-quick-filters:unread-starred;--rssr-directory:rail;--rssr-navigation:joined}';
    await frames();
    theme.textContent = '[data-page]{--rssr-directory: off;--rssr-filters:unknown;--rssr-quick-filters:unread-starred}';
    await frames();
    theme.textContent = '[data-page]{--rssr-directory: rail;--rssr-filters:inline}';
    await frames();
    theme.remove();
    await frames();
    const input = document.createElement('input');
    document.querySelector('[data-page]').append(input);
    const compose = () => input.dispatchEvent(new CompositionEvent('compositionstart', {bubbles:true}));
    input.focus();
    compose();
    document.head.append(theme);
    await frames();
    theme.textContent = '[data-page]{--rssr-directory:rail;--rssr-filters:drawer}';
    await frames();
    // An editor can be blurred without receiving compositionend. Only
    // the final layout is applied and a late end cannot restart a disposed host.
    input.blur();
    await frames();
    input.focus();
    compose();
    theme.remove();
    await frames();
    stop(null);
    await run;
    input.dispatchEvent(new CompositionEvent('compositionend', {bubbles:true}));
    input.blur();
    document.head.append(theme);
    window.dispatchEvent(new Event('resize'));
    await frames();
    return seen;
  }, source);
  const original = ['drawer', {mode: 'split', quick: false}, false, false];
  assert.deepEqual(observed, [
    original, ['rail', {mode: 'popover', quick: true}, true, true], original,
    ['rail', {mode: 'inline', quick: false}, false, false], original,
    ['rail', {mode: 'drawer', quick: false}, false, false],
  ]);
});

test('reading anchors exclude a covering bar but keep the original line beside a rail', async t => {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());
  const page = await browser.newPage({viewport: {width: 1200, height: 936}});
  const load = name => fs.readFile(path.join(__dirname, '../../crates/rssr-app/src/ui', name), 'utf8');
  const common = await load('readable_viewport.js');
  const capture = await load('reading_position.js');
  const directoryAdapter = await load('../pages/' + directory);
  await page.setContent(`<style>
      nav { position:fixed;inset:0 0 auto;height:184px;background:Canvas;z-index:2 }
      main { width:520px;margin:73px auto }
      p { height:72px;margin:0 }
    </style>
    <main data-page="entries" data-position-key="list:test" data-position-ready="true">
      <nav data-layout="app-nav-shell"></nav>
      <section data-directory-controller data-directory-epoch="1" data-entry-scroll-anchor="group" data-layout="reader-body">
        <p id="row1" data-position-entry="1">First</p><p id="row2" data-position-entry="2">Second</p>
      </section>
    </main>`);
  const results = await page.evaluate(async ({common, capture, directoryAdapter}) => {
    // Use both production adapters. Only the local return channel is a fixture.
    const AsyncFunction = (async () => {}).constructor;
    const nav = document.querySelector('nav');
    let stop;
    const end = new Promise(resolve => { stop = resolve; });
    const channel = {send() {}, recv: () => end};
    const script = new AsyncFunction('dioxus', common + '\n' + capture)(channel);
    const directory = new AsyncFunction('dioxus', common + '\n' + directoryAdapter);
    // Keep the observation channel mounted, inspect the first path delivered by it.
    const observations = {};
    for (const [name, css] of Object.entries({
      normal: 'height:46px', tall: '', side: 'right:auto;width:164px;height:100vh',
      hidden: 'opacity:0;pointer-events:none', bottom: 'inset:auto 0 0;height:800px',
      invisible: 'visibility:hidden', short: 'height:135px',
    })) {
      nav.style.cssText = css;
      const messages = [];
      let release;
      const run = directory({
        send(message) { messages.push(message); queueMicrotask(() => release(message)); },
        recv() { return new Promise(resolve => { release = resolve; }); },
      });
      await new Promise(requestAnimationFrame);
      const capture = new CustomEvent('rssr-capture-position', {detail: {}});
      document.dispatchEvent(capture);
      release(null);
      await run;
      observations[name] = [capture.detail.fact.point.anchor, messages.find(m => m.kind === 'observe')?.leaf];
    }
    stop(null);
    await script;
    return observations;
  }, {common, capture, directoryAdapter});
  for (const [name, observed] of Object.entries(results)) {
    const expected = name === 'tall' ? ['entry:2', 'row2'] : ['entry:1', 'row1'];
    assert.deepEqual(observed, expected, name);
  }
});
