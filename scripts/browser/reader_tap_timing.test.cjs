// Controlled input for the production listener. Only the installed Android suite can satisfy B08.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright/test');
const { observeSearchTap } = require('./android_search_tap.cjs');
const { tapVisible, observePageScrollEnd } = require('./reader_controls_scenarios.cjs');

for (const [key, from, to] of [['PageUp', 16432, 15905], ['PageDown', 0, 652]]) {
  test(key + ' waits for a trusted document scroll end before Home', () => {
    let listener;
    const doc = {
      defaultView: {scrollY: from},
      addEventListener(type, fn) {
        assert.equal(type, 'scrollend');
        listener = fn;
      },
      removeEventListener(type, fn) {
        assert.equal(type, 'scrollend');
        assert.equal(fn, listener);
        listener = undefined;
      },
    };
    const end = observePageScrollEnd(key, doc);
    for (const y of [from, from + Math.sign(to - from) * 2, from - Math.sign(to - from) * 10]) {
      doc.defaultView.scrollY = y;
      listener({target: doc, isTrusted: true});
      assert.equal(end.read(), null, 'previous edge, rounding and reverse motion cannot release Home');
    }
    doc.defaultView.scrollY = to;
    assert.equal(end.read(), null, 'the last frame alone cannot release Home');
    listener({target: {}, isTrusted: true});
    listener({target: doc, isTrusted: false});
    assert.equal(end.read(), null);
    listener({target: doc, isTrusted: true});
    assert.deepEqual(end.read(), {from, to});
    end.stop();
    assert.equal(listener, undefined);
  });
}

function visiblePoint(layout) {
  return {evaluate: async () => ({layout, hit: true, viewport: {left: 0, top: 0, width: 393, height: 754, scale: 1}})};
}

test('Android tap queues release before the start receipt and awaits both receipts', async () => {
  const point = {x: 196.55, y: 365.2};
  const paragraph = visiblePoint(point);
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
    await assert.rejects(tapVisible(null, visiblePoint({x: 2, y: 3}), session), {message: fail});
    assert.deepEqual(sent, ['touchStart', 'touchEnd']);
  }
});

test('reader tap during and after search dismissal', async t => {
  // This job downloads the Web build without a Rust toolchain. A Rust test
  // compares this fixed input to the exact policy projected by the application.
  const controls = require('./fixtures/reader-controls.json');
  const script = 'const controls = ' + JSON.stringify(controls) + ';\n' + await fs.readFile(path.join(__dirname,
    '../../crates/rssr-app/src/pages/reader_page/webview/reading_controls.js'), 'utf8');
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN});
  t.after(() => browser.close());

  await t.test('B08 distinguishes repeated image setup from a changed touch target', async t => {
    const {watchSearchBody} = require('./android_search_guard.cjs');
    const imageEvents = await fs.readFile(path.join(__dirname,
      '../../crates/rssr-app/src/pages/reader_page/webview/image_events.js'), 'utf8');
    const page = await browser.newPage();
    t.after(() => page.close());
    await page.setContent('<main data-page="reader"><nav></nav><section data-layout="reader-body">' +
      '<article data-slot="reader-body-html"><p>target</p>' + '<img alt="private">'.repeat(4) + '</article></section></main>');
    await page.evaluate(source => {
      const AsyncFunction = (async () => {}).constructor;
      return new Promise(ready => {
        new AsyncFunction('dioxus', source)({recv: () => { ready(); return new Promise(() => {}); }});
      });
    }, imageEvents);
    const target = page.locator('p');
    const quiet = await target.evaluateHandle(watchSearchBody);
    assert.deepEqual(await quiet.evaluate(guard => guard.finish()),
      {delivered: 0, pending: 0, repeated: 0, stable: true});
    await assert.rejects(quiet.evaluate(guard => guard.finish()), /already consumed/);
    await quiet.dispose();
    const cancelled = await target.evaluateHandle(watchSearchBody);
    await cancelled.evaluate(guard => guard.cancel());
    await assert.rejects(cancelled.evaluate(guard => guard.finish()), /already consumed/);
    await cancelled.dispose();
    for (const mode of ['pending', 'delivered', 'changed', 'roundtrip', 'src', 'missing', 'empty',
      'attribute', 'text', 'subtree', 'inside', 'detached', 'replaced']) {
      await page.evaluate(mode => {
        const p = document.querySelector('p'), image = document.querySelector('img');
        if (mode === 'inside') p.append(image);
        if (mode === 'missing') image.removeAttribute('aria-label');
        if (mode === 'empty') image.setAttribute('aria-label', '');
      }, mode);
      const guard = await target.evaluateHandle(watchSearchBody);
      const sample = await page.evaluate(async ({guard, mode}) => {
        const p = document.querySelector('p'), image = document.querySelector('img');
        if (mode === 'pending' || mode === 'delivered') {
          // The production observer runs before the dismissal callback and queues 4×4 image writes.
          const nav = document.querySelector('nav');
          return new Promise(resolve => {
            const observer = new MutationObserver(() => {
              observer.disconnect();
              if (mode === 'pending') resolve(guard.finish());
              else queueMicrotask(() => resolve(guard.finish()));
            });
            observer.observe(nav, {childList: true});
            nav.replaceChildren(document.createElement('form'));
          });
        }
        if (mode === 'changed' || mode === 'roundtrip') image.setAttribute('role', 'link');
        if (mode === 'roundtrip') image.setAttribute('role', 'button');
        if (mode === 'src') image.setAttribute('src', 'data:,');
        if (mode === 'missing') image.setAttribute('aria-label', 'new');
        if (mode === 'empty') image.setAttribute('aria-label', '');
        if (mode === 'attribute') p.setAttribute('role', 'paragraph');
        if (mode === 'text') p.firstChild.data = 'new text';
        if (mode === 'subtree') p.after(document.createElement('span'));
        if (mode === 'inside') image.setAttribute('role', 'button');
        if (mode === 'detached') image.remove();
        if (mode === 'replaced') p.replaceWith(p.cloneNode(true));
        const sample = guard.finish();
        if (mode === 'inside') p.after(image);
        return sample;
      }, {guard, mode});
      assert.equal(sample.stable, ['pending', 'delivered'].includes(mode), mode);
      if (sample.stable) {
        assert.equal(sample[mode], 16);
        assert.equal(sample.repeated, 16);
      }
      assert.ok(!JSON.stringify(sample).includes('private'));
      await guard.dispose();
    }
  });

  await t.test('Android CDP uses the current visible viewport while hit testing stays in layout coordinates', async t => {
    const page = await browser.newPage({viewport: {width: 392, height: 818}});
    t.after(() => page.close());
    await page.setContent('<p style="position:absolute;margin:0;left:176px;top:530px;width:40px;height:32px">Text</p>');
    const paragraph = page.locator('p');
    const sent = [];
    const session = {async send(method, params) {
      assert.equal(method, 'Input.dispatchTouchEvent');
      sent.push(params);
    }};
    // The phone reported a 520px viewport with a 298.18px top inset before IME dismissal.
    // Keep the actual DOM hit test and control only the viewport geometry in this test.
    const viewport = (offsetLeft, offsetTop, width, height) => page.evaluate(bounds => {
      Object.defineProperty(window, 'visualViewport', {configurable: true, value: bounds});
    }, {offsetLeft, offsetTop, width, height, scale: 1});
    const trace = {};
    await viewport(4, 298.1875, 388, 520);
    await tapVisible(page, paragraph, session, trace);
    assert.deepEqual(sent[0].touchPoints, [{x: 192, y: 247.8125}]);
    assert.deepEqual(trace.aim.layout, {x: 196, y: 546});
    assert.deepEqual(trace.aim.cdp, sent[0].touchPoints[0]);
    assert.equal(trace.aim.viewport.height, 520);
    const mouse = [];
    await tapVisible({mouse: {click: (...args) => mouse.push(args)}}, paragraph, null);
    assert.deepEqual(mouse, [[196, 546]]);
    await viewport(0, 0, 392, 818);
    await tapVisible(page, paragraph, session);
    assert.deepEqual(sent[2].touchPoints, [{x: 196, y: 546}]);
    for (const bounds of [[0, 547, 392, 200], [0, 0, 392, 546], [197, 0, 195, 818], [0, 0, 196, 818]]) {
      await viewport(...bounds);
      const rejected = {};
      await assert.rejects(tapVisible(page, paragraph, session, rejected), /outside the visual viewport/);
      assert.deepEqual(rejected.aim.layout, {x: 196, y: 546});
    }
    await viewport(0, 298.1875, 392, 520);
    await page.locator('body').evaluate(el => el.insertAdjacentHTML('beforeend',
      '<div style="position:fixed;inset:525px 0 245px"></div>'));
    await assert.rejects(tapVisible(page, paragraph, session), /covered/);
    assert.equal(sent.length, 4, 'never retry, clamp or tap through an overlay');
  });

  await t.test('Escape keyup without keydown is visible but never proves search dismissal', async t => {
    const page = await browser.newPage();
    t.after(() => page.close());
    await page.setContent(`<article data-page="reader"><div data-layout="app-nav-search"><input></div><p>Text</p></article>`);
    await page.locator('input').focus();
    const trace = {};
    await observeSearchTap(page.locator('p'), trace, () => page.evaluate(() => {
      for (const key of ['a', 'Escape']) {
        document.activeElement.dispatchEvent(new KeyboardEvent('keyup', {key, bubbles: true}));
      }
    }));
    assert.deepEqual(trace.events.map(e => e.type), ['start', 'escape-up', 'end']);
    assert.ok(trace.events.every(e => e.search && e.focus === 'INPUT'));
    assert.ok(!('key' in trace.events[1]));
  });

  await t.test('only the original search field supplies lengths, before native Escape clearing', async t => {
    const page = await browser.newPage();
    t.after(() => page.close());
    await page.setContent('<article data-page="reader"><form data-layout="app-nav-search">' +
      '<input type="search" data-field="entry-search"></form><p>Text</p><input type="password"></article>');
    const editor = page.locator('input[type=search]');
    for (const text of ['阅读', 'ab', '']) {
      await editor.fill(text);
      const trace = {};
      await observeSearchTap(page.locator('p'), trace, async () => {
        await page.keyboard.press('Escape');
        await page.locator('input[type=password]').fill('private-fixture');
        await page.keyboard.press('Escape');
      });
      const keys = trace.events.filter(e => e.type === 'escape');
      assert.equal(keys.length, 2);
      assert.equal(keys[0].queryLength, text.length);
      assert.ok(keys[0].trusted && !keys[0].modified && !keys[0].repeat && !keys[0].composing);
      assert.equal(keys[1].queryLength, undefined);
      const edits = trace.events.filter(e => ['input', 'search'].includes(e.type));
      assert.deepEqual(edits.map(e => [e.type, e.queryLength, e.trusted]),
        text ? [['input', 0, true], ['search', 0, true]] : []);
      assert.ok(trace.events.every(e => !('value' in e || 'data' in e || 'key' in e)));
      assert.doesNotMatch(JSON.stringify(trace), /阅读|private-fixture/);
    }
  });

  await t.test('only active search or a real modal protects the paragraph after focus returns', async t => {
    const page = await browser.newPage({hasTouch: true, viewport: {width: 390, height: 844}});
    t.after(() => page.close());
    const observed = {};
    for (const variant of ['removed', 'hidden-marker', 'hidden-plain', 'inline', 'search', 'modal', 'nonmodal']) {
      // Keep the paragraph at the same physical point, independently of editor layout.
      await page.goto('about:blank');
      await page.setContent(`<article data-page="reader" data-position-ready="true">
        <nav data-layout="app-nav-shell" data-state="search">
          <button data-action="toggle-search" aria-expanded="true">Search</button>
          <form data-layout="app-nav-search"><input type="search" data-field="entry-search"></form>
        </nav>
        <p style="position:absolute;inset:260px 0 auto;height:80px;margin:0">Paragraph</p>
        <dialog style="margin:0">Panel</dialog>
      </article>`);
      await page.evaluate(source => {
        const AsyncFunction = (async () => {}).constructor;
        new AsyncFunction('dioxus', source)({recv: () => new Promise(() => {})});
      }, script);
      await page.locator('input').fill('阅读');
      await page.keyboard.press('Escape');
      await page.evaluate(variant => {
        const nav = document.querySelector('nav'), button = document.querySelector('button');
        const form = document.querySelector('form');
        button.focus({preventScroll: true});
        if (variant !== 'search') {
          nav.dataset.state = 'normal';
          button.setAttribute('aria-expanded', 'false');
        }
        if (variant.startsWith('hidden')) {
          form.hidden = form.inert = true;
          if (variant === 'hidden-plain') delete form.dataset.layout;
        } else if (variant !== 'inline' && variant !== 'search') form.remove();
        if (variant === 'nonmodal') document.querySelector('dialog').show();
        document.querySelector('p').onclick = event => {
          if (event.isTrusted) document.body.dataset.hit = 'true';
          // Open after dispatch, before the deferred tap decision.
          if (variant === 'modal') document.querySelector('dialog').showModal();
        };
      }, variant);
      await page.touchscreen.tap(195, 299);
      await page.waitForTimeout(350);
      assert.equal(await page.locator('body').getAttribute('data-hit'), 'true', variant);
      observed[variant] = await page.locator('article').getAttribute('data-reader-controls');
    }
    assert.deepEqual(observed, {
      removed: 'hidden', 'hidden-marker': 'hidden', 'hidden-plain': 'hidden', inline: 'hidden',
      search: 'visible', modal: 'visible', nonmodal: 'hidden',
    });
  });

  await t.test('a nonempty Escape can clear before either ordering of removal and focus', async t => {
    for (const focusFirst of [false, true]) {
      const page = await browser.newPage({hasTouch: true, viewport: {width: 392, height: 818}});
      t.after(() => page.close());
      await page.setContent(`<article data-page="reader" data-position-ready="true" data-position-key="reader:100">
        <nav data-layout="app-nav-shell"><button data-action="toggle-search" aria-expanded="true">Search</button>
          <form data-layout="app-nav-search"><input type="search" data-field="entry-search"></form></nav>
        <section tabindex="-1" data-layout="reader-shortcut-scope"><p>Intended paragraph</p></section>
      </article>`);
      await page.evaluate(source => {
        const AsyncFunction = (async () => {}).constructor;
        new AsyncFunction('dioxus', source)({recv: () => new Promise(() => {})});
      }, script);
      await page.locator('input').fill('阅读');
      const trace = {};
      const paragraph = page.locator('p');
      await observeSearchTap(paragraph, trace, async () => {
        await page.keyboard.press('Escape');
        // Model the two host callbacks independently so the observer can
        // see removal before the focus event as well as the reverse order.
        for (const focus of [focusFirst, !focusFirst]) {
          if (focus) await page.locator('button').focus();
          else await page.locator('form').evaluate(el => {
            document.querySelector('button').setAttribute('aria-expanded', 'false');
            el.remove();
          });
        }
        await paragraph.tap();
        await page.waitForSelector('[data-reader-controls="hidden"]');
      });
      const events = trace.events;
      const edges = events.filter(e => e.type === 'search-removed' ||
        (e.type === 'focusin' && e.focus === 'toggle-search') || e.type === 'pointerdown');
      assert.deepEqual(edges.map(e => e.type), focusFirst ? ['focusin', 'search-removed', 'pointerdown']
        : ['search-removed', 'focusin', 'pointerdown']);
      const focus = edges.find(e => e.type === 'focusin');
      assert.equal(focus.search, focusFirst);
      assert.equal(focus.expanded, String(focusFirst));
      assert.equal(events.find(e => e.type === 'focusout' && e.target === 'INPUT').expanded, focus.expanded);
      assert.equal(edges[2].focus, 'toggle-search');
      assert.ok(!edges[2].search && edges[2].hitParagraph);
      assert.deepEqual(events.filter(e => ['escape', 'input', 'search'].includes(e.type))
        .map(e => [e.type, e.queryLength]), [['escape', 2], ['input', 0], ['search', 0]]);
      assert.deepEqual(events.filter(e => e.type === 'data-reader-controls').map(e => e.bars), ['hidden']);
    }
  });

  await t.test('a single visual point can change paragraphs as the IME recovers without scrolling', async t => {
    for (const [recovery, offsets, hits] of [
      ['after-click', [298, 298, 298], [true, true, true]],
      ['before-click', [298, 298, 0], [true, true, false]], // F8
      ['before-down', [0, 0, 0], [false, false, false]], // F1
      ['late-resize', [0, 0, 0], [false, false, false]], // F5
      ['before-aim', [0, 0, 0], [true, true, true]], // F2
    ]) {
      const page = await browser.newPage({viewport: {width: 392, height: 818}});
      t.after(() => page.close());
      await page.clock.install({time: new Date('2026-01-01T00:00:00Z')});
      await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'));
      // Sample once before or after recovery, as on the phone. Hit-test
      // the DOM for every event instead of forcing click onto the first node.
      await page.setContent(`<article data-page="reader" data-position-ready="true" data-position-key="reader:100">
        <nav data-layout="app-nav-shell"><button data-action="toggle-search">Search</button>
          <div data-layout="app-nav-search"><input></div></nav>
        <section tabindex="-1" data-layout="reader-shortcut-scope">
          <p style="position:absolute;margin:0;top:220px;width:350px;height:56px">Earlier paragraph</p>
          <p style="position:absolute;margin:0;top:518px;width:350px;height:56px">Intended paragraph</p>
        </section></article>`);
      await page.evaluate(source => {
        const viewport = Object.assign(new EventTarget(), {offsetTop: 298, offsetLeft: 0, width: 392, height: 520});
        Object.defineProperty(window, 'visualViewport', {value: viewport, configurable: true});
        const AsyncFunction = (async () => {}).constructor;
        new AsyncFunction('dioxus', source)({recv: () => new Promise(() => {})});
        document.querySelector('input').focus();
      }, script);
      const trace = {};
      await observeSearchTap(page.locator('p').last(), trace, async () => {
        await page.evaluate(() => {
          document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}));
          document.querySelector('button').focus();
          document.querySelector('[data-layout="app-nav-search"]').remove();
        });
        await page.evaluate(phase => {
          const notify = () => visualViewport.dispatchEvent(new Event('resize'));
          const delayed = phase === 'late-resize' || phase === 'before-click';
          const recover = () => {
            Object.assign(visualViewport, {offsetTop: 0, height: 818});
            if (!delayed) notify();
          };
          if (phase === 'before-aim') recover();
          const point = 546 - visualViewport.offsetTop;
          const send = type => {
            const y = point + visualViewport.offsetTop;
            document.elementFromPoint(196, y).dispatchEvent(new PointerEvent(type, {
              bubbles: true, pointerType: 'touch', pointerId: 6, isPrimary: true,
              clientX: 196, clientY: y, detail: type === 'click' ? 1 : 0,
            }));
          };
          if (phase === 'before-down' || phase === 'late-resize') recover();
          send('pointerdown');
          send('pointerup');
          document.querySelector('section').focus({preventScroll: true});
          if (phase === 'before-click') recover();
          send('click');
          if (delayed) notify();
          if (phase === 'after-click') recover();
        }, recovery);
        await page.clock.runFor(600);
      });
      const points = trace.events.filter(e => ['pointerdown', 'pointerup', 'click'].includes(e.type));
      assert.deepEqual(points.map(e => e.offset), offsets, recovery);
      assert.deepEqual(points.map(e => e.hitParagraph && e.paragraph), hits, recovery);
      const resized = trace.events.findIndex(e => e.type === 'viewport-resize');
      assert.ok(resized >= 0);
      assert.equal(resized > trace.events.indexOf(points[2]), ['after-click', 'late-resize', 'before-click'].includes(recovery));
      assert.deepEqual(trace.events.filter(e => e.type === 'data-reader-controls').map(e => e.bars), ['hidden']);
      assert.equal(points[0].focus, 'toggle-search');
      assert.ok(points.every(e => !e.trusted && !e.search && e.scroll === 0));
      assert.equal(trace.events.at(-1).bars, 'hidden');
    }
  });

  for (const [name, elapsed, hidden, interrupt] of [
    ['early tap after Escape', 30.8, true],
    ['same-timestamp touch after search is gone', 0, true],
    ['search is removed after pointerdown but toolbar focus returned earlier', 0, true, 'closing-early'],
    ['search is removed before pointerup and toolbar focus returns later', 0, false, 'closing-removed'],
    ['Escape returns toolbar focus between pointerup and click', 0, false, 'closing-up'],
    ['Escape returns toolbar focus just after click', 0, false, 'closing-click'],
    ['touching the icon without a click leaves the search open during the paragraph tap', 0, false, 'icon-no-click'],
    ['same target with a delayed release', 461.9, false],
    ['WebView 133 delivers a short touch click 301 ms after pointerup', 0.1, true, 'delayed-delivery'],
    ['observed in-range click', 219.4, true],
    ['inclusive limit', 450, true],
    ['late click after a quick pointerup', 450.1, false, 'late-click'],
    ['observed late click', 738.1, false],
    ['touch jitter inside the movement limit', 30, true, 'jitter'],
    ['multi-touch is not a tap', 30, false, 'pinch'],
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
        <nav data-layout="app-nav-shell" data-state="search"><button data-action="toggle-search">Search</button>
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
          const dismiss = () => {
            button.closest('nav').dataset.state = 'normal';
            search.remove();
          };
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
            if (!closing) dismiss();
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
          if (interrupt === 'closing-removed') dismiss();
          if (interrupt === 'edge' || interrupt === 'drag') send('pointermove', 5, interrupt === 'edge' ? 8 : 9);
          if (interrupt === 'jitter' || interrupt === 'pinch') {
            p.parentElement.focus();
            send('pointermove', 5, 2);
            const finger = new Touch({identifier: 1, target: p, clientX: box.x + 14, clientY: box.y + 6});
            p.dispatchEvent(new TouchEvent('touchmove', {
              bubbles: true, touches: interrupt === 'pinch' ? [finger, finger] : [finger],
            }));
          }
          if (interrupt === 'menu') send('contextmenu', 10);
          send(interrupt === 'cancel' ? 'pointercancel' : 'pointerup', interrupt === 'late-click' ? 10 : elapsed);
          if (interrupt === 'closing-up' || interrupt === 'closing-removed') button.focus();
          if (interrupt === 'closing-early') dismiss();
          if (interrupt === 'delayed-delivery') {
            setTimeout(() => {
              p.parentElement.focus();
              send('click', elapsed);
            }, 301);
            return;
          }
          p.parentElement.focus();
          send('click', elapsed);
          if (interrupt === 'focus' || interrupt === 'closing-click') button.focus();
          if (!icon && search.isConnected) dismiss();
          if (interrupt === 'selection') getSelection().selectAllChildren(p);
          if (interrupt === 'navigate') document.querySelector('article').dataset.positionKey = 'reader:99';
        }, {elapsed, interrupt, closing});
        if (interrupt === 'delayed-delivery') await page.clock.runFor(301);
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
      if (interrupt === 'delayed-delivery') {
        const up = trace.events.find(e => e.type === 'pointerup');
        const click = trace.events.find(e => e.type === 'click');
        const change = trace.events.find(e => e.type === 'data-reader-controls');
        assert.equal(click.time, up.time);
        assert.equal(click.now - up.now, 301);
        assert.equal(change.now - click.now, 280);
      }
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
