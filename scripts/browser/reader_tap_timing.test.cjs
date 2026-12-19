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

test('reader tap during and after search dismissal', async t => {
  const script = await fs.readFile(path.join(__dirname,
    '../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js'), 'utf8');
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());

  for (const [name, elapsed, hidden, interrupt] of [
    ['early tap after Escape', 30.8, true],
    ['same-timestamp touch after search is gone', 0, true],
    ['search is removed after pointerdown but toolbar focus returned earlier', 0, true, 'closing-early'],
    ['search is removed before pointerup and toolbar focus returns later', 0, false, 'closing-removed'],
    ['Escape returns toolbar focus between pointerup and click', 0, false, 'closing-up'],
    ['Escape returns toolbar focus just after click', 0, false, 'closing-click'],
    ['touching the icon without a click leaves the search open during the paragraph tap', 0, false, 'icon-no-click'],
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

      const closing = interrupt?.startsWith('closing-') ?? false;
      const trace = {};
      const bars = () => page.locator('article').getAttribute('data-reader-controls');
      await observeSearchTap(page.locator('p'), trace, async () => {
        await page.evaluate(({elapsed, interrupt, closing}) => {
          const search = document.querySelector('[data-layout="app-nav-search"]');
          const button = document.querySelector('button');
          // ADB can deliver the body touch before the host has closed the field.
          // Retain the real event order so a cancelled tap cannot cross a toolbar focus change.
          const icon = interrupt === 'icon-no-click';
          if (icon) {
            // Paired WebView touches can produce down/up on the icon but only a paragraph click.
            const b = button.getBoundingClientRect();
            for (const type of ['pointerdown', 'pointerup']) {
              button.dispatchEvent(new PointerEvent(type, {bubbles: true, pointerType: 'touch', pointerId: 5,
                isPrimary: true, clientX: b.x + 2, clientY: b.y + 2}));
            }
          } else {
            document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}));
            if (!closing) search.remove();
            if (!closing || interrupt === 'closing-early') button.focus();
          }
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
          if (interrupt === 'closing-removed') search.remove();
          if (interrupt === 'edge' || interrupt === 'drag') send('pointermove', 5, interrupt === 'edge' ? 8 : 9);
          if (interrupt === 'menu') send('contextmenu', 10);
          send(interrupt === 'cancel' ? 'pointercancel' : 'pointerup', interrupt === 'late-click' ? 10 : elapsed);
          if (interrupt === 'closing-up' || interrupt === 'closing-removed') button.focus();
          if (interrupt === 'closing-early') search.remove();
          p.parentElement.focus();
          send('click', elapsed);
          if (interrupt === 'focus' || interrupt === 'closing-click') button.focus();
          if (!icon && search.isConnected) search.remove();
          if (interrupt === 'selection') getSelection().selectAllChildren(p);
          if (interrupt === 'navigate') document.querySelector('article').dataset.positionKey = 'reader:99';
        }, {elapsed, interrupt, closing});
        await page.clock.runFor(279);
        assert.equal(await bars(), 'visible');
        await page.clock.runFor(1);
        assert.equal(await bars(), hidden ? 'hidden' : 'visible');
        await page.clock.runFor(500);
        assert.equal(await bars(), hidden ? 'hidden' : 'visible');
      });
      assert.ok(trace.events, trace.captureError);
      const icon = interrupt === 'icon-no-click';
      if (icon) {
        const input = trace.events.filter(e => ['pointerdown', 'pointerup', 'click', 'escape'].includes(e.type));
        assert.deepEqual(input.map(e => [e.type, e.id, e.paragraph]), [
          ['pointerdown', 5, false], ['pointerup', 5, false], ['pointerdown', 6, true],
          ['pointerup', 6, true], ['click', 6, true],
        ]);
        assert.ok(trace.events.every(e => e.search));
      }
      const down = trace.events.find(e => e.type === 'pointerdown' && e.paragraph);
      assert.equal(down.hitParagraph, true);
      assert.equal(down.focus, icon || (closing && interrupt !== 'closing-early') ? 'INPUT' : 'toggle-search');
      assert.equal(down.trusted, false);
      assert.deepEqual(down.overlays, icon || closing ? ['app-nav-search'] : []);
      assert.equal(trace.events.at(-1).search, icon);
      const removals = trace.events.filter(e => e.type === 'search-removed');
      assert.equal(removals.length, icon ? 0 : 1);
      if (!icon) assert.equal(removals[0].search, false);
      if (closing) {
        const returned = trace.events.findIndex(e => e.type === 'focusin' && e.focus === 'toggle-search');
        const click = trace.events.findIndex(e => e.type === 'click');
        const up = trace.events.findIndex(e => e.type === 'pointerup');
        const press = trace.events.indexOf(down);
        assert.ok(returned > 0 && press < up && up < click);
        assert.equal(trace.events[up].search, interrupt !== 'closing-removed');
        assert.equal(trace.events[click].search, interrupt === 'closing-up' || interrupt === 'closing-click');
        if (interrupt === 'closing-early') assert.ok(returned < press);
        else if (interrupt === 'closing-click') assert.ok(returned > click);
        else assert.ok(up < returned && returned < click);
      }
      assert.equal(trace.events.filter(e => e.type === 'data-reader-controls').length, Number(hidden));
    });
  }
});
