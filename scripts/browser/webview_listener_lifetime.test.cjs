// Exercise the actual listener bodies. Native Dioxus closes a query when its
// AsyncFunction resolves, while Rust sends one final null on scope disposal.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright/test');

const directory = 'entries_page/directory/adapter.js';
const virtual = 'entries_page/directory/window_adapter.js';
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
    const source = await fs.readFile(path.join(__dirname, '../../crates/rssr-app/src/pages', file), 'utf8');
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
