// Controlled input for the production listener. Only the installed Android suite can satisfy B08.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright/test');
const { observeSearchTap } = require('./android_search_tap.cjs');
const { tapVisible } = require('./reader_controls_scenarios.cjs');

test('Android tap queues release before the start receipt and awaits both receipts', async () => {
  const point = {x: 196.55, y: 365.2};
  const paragraph = {evaluate: async () => point};
  const sent = [];
  const start = Promise.withResolvers();
  const end = Promise.withResolvers();
  const session = {
    send(method, params) {
      assert.equal(method, 'Input.dispatchTouchEvent');
      sent.push(params);
      return params.type === 'touchStart' ? start.promise : end.promise;
    },
  };
  let finished = false;
  const trace = {};
  const tap = tapVisible(null, paragraph, session, trace).then(() => { finished = true; });
  await new Promise(setImmediate);
  assert.deepEqual(sent, [
    {type: 'touchStart', touchPoints: [point]},
    {type: 'touchEnd', touchPoints: []},
  ]);
  end.resolve();
  await new Promise(setImmediate);
  assert.equal(finished, false);
  start.resolve();
  await tap;
  const {touchStart, touchEnd} = trace.dispatch;
  assert.ok(touchStart.sent <= touchEnd.sent && touchEnd.sent <= touchEnd.ack && touchEnd.ack <= touchStart.ack);
});

test('Android tap reports either protocol failure without retrying', async () => {
  for (const fail of ['touchStart', 'touchEnd']) {
    const sent = [];
    const session = {async send(method, {type}) {
      sent.push(type);
      if (type === fail) throw new Error(fail);
    }};
    await assert.rejects(tapVisible(null, {evaluate: async () => ({x: 2, y: 3})}, session), {message: fail});
    assert.deepEqual(sent, ['touchStart', 'touchEnd']);
  }
});

test('reader tap after search dismissal', async t => {
  const script = await fs.readFile(path.join(__dirname,
    '../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js'), 'utf8');
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());

  for (const [name, elapsed, hidden, interrupt] of [
    ['early tap after Escape', 30.8, true],
    ['same target with a delayed release', 461.9, false],
    ['observed in-range click', 219.4, true],
    ['inclusive limit', 450, true],
    ['late click after a quick pointerup', 450.1, false, 'late-click'],
    ['observed late click', 738.1, false],
    ['movement at the limit', 30, true, 'edge'],
    ['drag back to the same point', 30, false, 'drag'],
    ['platform cancelled the touch', 30, false, 'cancel'],
    ['context menu interrupted the touch', 30, false, 'menu'],
    ['selection before the timer', 30, false, 'selection'],
    ['search takes focus back before the timer', 30, false, 'focus'],
    ['visit changes before the timer', 30, false, 'navigate'],
  ]) {
    await t.test(name, async t => {
      const page = await browser.newPage();
      t.after(() => page.close());
      await page.clock.install({time: new Date('2026-01-01T00:00:00Z')});
      await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'));
      await page.setContent(`<article data-page="reader" data-position-ready="true" data-position-key="reader:100">
        <nav data-layout="app-nav-shell"><button data-action="toggle-search">Search</button>
        <div data-layout="app-nav-search"><input></div></nav>
        <section data-layout="reader-shortcut-scope" tabindex="-1"><p>Paragraph</p></section>
      </article>`);
      await page.evaluate(source => {
        // Like document::eval, keep the listener mounted while dioxus.recv() is pending.
        const AsyncFunction = (async () => {}).constructor;
        new AsyncFunction('dioxus', source)({recv: () => new Promise(() => {})});
        document.querySelector('input').focus();
      }, script);

      const trace = {};
      const bars = () => page.locator('article').getAttribute('data-reader-controls');
      await observeSearchTap(page.locator('p'), trace, async () => {
        await page.evaluate(({elapsed, interrupt}) => {
          document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}));
          document.querySelector('input').parentElement.remove();
          const button = document.querySelector('button');
          button.focus();
          const p = document.querySelector('p');
          const box = p.getBoundingClientRect();
          function send(type, delta, dx = 0) {
            const event = new PointerEvent(type, {
              bubbles: true, pointerType: 'touch', pointerId: 6, isPrimary: true,
              clientX: box.x + 12 + dx, clientY: box.y + 6, detail: type === 'click' ? 1 : 0,
            });
            Object.defineProperty(event, 'timeStamp', {value: 47692 + delta});
            p.dispatchEvent(event);
          }
          send('pointerdown', 0);
          if (interrupt === 'edge' || interrupt === 'drag') send('pointermove', 5, interrupt === 'edge' ? 8 : 9);
          if (interrupt === 'menu') send('contextmenu', 10);
          send(interrupt === 'cancel' ? 'pointercancel' : 'pointerup', interrupt === 'late-click' ? 10 : elapsed);
          p.parentElement.focus();
          send('click', elapsed);
          if (interrupt === 'focus') button.focus();
          if (interrupt === 'selection') getSelection().selectAllChildren(p);
          if (interrupt === 'navigate') document.querySelector('article').dataset.positionKey = 'reader:99';
        }, {elapsed, interrupt});
        await page.clock.runFor(279);
        assert.equal(await bars(), 'visible');
        await page.clock.runFor(1);
        assert.equal(await bars(), hidden ? 'hidden' : 'visible');
        await page.clock.runFor(500);
        assert.equal(await bars(), hidden ? 'hidden' : 'visible');
      });
      assert.ok(trace.events, trace.captureError);
      const down = trace.events.find(e => e.type === 'pointerdown');
      assert.equal(down.hitParagraph, true);
      assert.equal(down.focus, 'toggle-search');
      assert.equal(down.trusted, false);
      assert.deepEqual(down.overlays, []);
      assert.equal(trace.events.filter(e => e.type === 'data-reader-controls').length, Number(hidden));
    });
  }
});
