// Run against the same article in the served app, WebView2 and Android WebView.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { observeSearchTap } = require('./android_search_tap.cjs');

const top = '[data-layout="app-nav-shell"]';
const bottom = '[data-layout="reader-bottom-bar"]';

async function expectBars(page, shown) {
  await expect(page.locator('[data-page="reader"]')).toHaveAttribute('data-reader-controls', shown ? 'visible' : 'hidden');
  for (const selector of [top, bottom]) {
    const bar = page.locator(selector);
    await expect(bar).toHaveCSS('opacity', shown ? '1' : '0');
    await expect(bar).toHaveCSS('pointer-events', shown ? 'auto' : 'none');
    const hit = await bar.evaluate(node => {
      const b = node.getBoundingClientRect();
      return node.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
    });
    assert.equal(hit, shown, 'bar hit-testing matches its paint: ' + selector);
  }
}

async function pointOn(node, touch = false, trace) {
  // Sample once. IME animation can change the viewport between two CDP calls.
  const {layout, viewport, hit} = await node.evaluate((el, touch) => {
    const b = el.getBoundingClientRect();
    const x = b.left + b.width / 2, y = b.top + b.height / 2;
    const v = touch && window.visualViewport;
    return {
      layout: {x, y}, hit: el.contains(document.elementFromPoint(x, y)),
      viewport: v && {left: v.offsetLeft, top: v.offsetTop, width: v.width, height: v.height, scale: v.scale},
    };
  }, touch);
  if (!hit) throw Error('reading target is covered');
  if (!touch) return layout;
  // DOM hit tests use layout CSS pixels. Android CDP touch starts at the
  // visual viewport's origin. Never shift the target to fit or retry a tap.
  const cdp = {x: layout.x - viewport.left, y: layout.y - viewport.top};
  if (trace) trace.aim = {layout, viewport, cdp};
  if (!(cdp.x >= 0 && cdp.x < viewport.width && cdp.y >= 0 && cdp.y < viewport.height)) {
    throw Error('reading target is outside the visual viewport');
  }
  return cdp;
}

async function tapVisible(page, node, touchSession, trace) {
  const pt = await pointOn(node, !!touchSession, trace);
  if (!touchSession) return page.mouse.click(pt.x, pt.y);
  const dispatch = {};
  if (trace) trace.dispatch = dispatch;
  const send = async (type, touchPoints) => {
    dispatch[type] = {sent: performance.now()};
    await touchSession.send('Input.dispatchTouchEvent', {type, touchPoints});
    dispatch[type].ack = performance.now();
  };
  // Queue in order on one CDP session, as Playwright does for a touchscreen tap.
  // Waiting for touchStart first can turn a slow WebView reply into a long press.
  await Promise.all([send('touchStart', [pt]), send('touchEnd', [])]);
}

// Home may arrive after the final PageUp or PageDown frame but before the
// browser finishes the scroll. Bar visibility alone is not a scroll barrier.
function observePageScrollEnd(key, doc = document) {
  const from = doc.defaultView.scrollY;
  const direction = key === 'PageUp' ? -1 : 1;
  let finished = null;
  const ended = event => {
    const to = doc.defaultView.scrollY;
    // Ignore a late arrival at the starting edge and scrolls of nested elements.
    if (event.target === doc && event.isTrusted && direction * (to - from) > 2) finished = {from, to};
  };
  doc.addEventListener('scrollend', ended);
  return {read: () => finished, stop: () => doc.removeEventListener('scrollend', ended)};
}

async function readerControls({page, openReader, ready, entries, check, capture, touchSession, searchTap}) {
  await openReader();
  await ready();
  const scope = page.locator('[data-layout="reader-shortcut-scope"]');
  const paragraph = scope.locator('[data-layout="reader-body"] p').filter({hasText: /\S/}).nth(8);
  const paragraphTop = () => paragraph.evaluate(el => el.getBoundingClientRect().top);
  const key = () => page.locator('[data-page="reader"]').getAttribute('data-position-key');
  const touch = !!touchSession;
  const finger = (type, points) => touchSession.send('Input.dispatchTouchEvent', {type, touchPoints: points});
  const tap = (node, trace) => tapVisible(page, node, touchSession, trace);
  await check('controls-tap', async () => {
    await expectBars(page, true);
    // Opening search with real input also retires any route-position restoration.
    await page.locator('[data-action="toggle-search"]').click();
    await page.locator('[data-field="entry-search"]').press('Escape');
    await paragraph.evaluate(el => el.scrollIntoView({block: 'center', behavior: 'instant'}));
    if (await page.evaluate(() => matchMedia('(max-width: 600px)').matches)) {
      for (const [selector, edge] of [[top, 'top'], [bottom, 'bottom']]) {
        const gaps = await page.locator(selector).evaluate((node, edge) => {
          const rect = node.getBoundingClientRect();
          return [rect.left, document.documentElement.clientWidth - rect.right,
            edge === 'top' ? rect.top : innerHeight - rect.bottom, parseFloat(getComputedStyle(node).borderRadius)];
        }, edge);
        assert.ok(gaps.every(gap => Math.abs(gap) <= 1), edge + ' bar gaps: ' + gaps);
      }
    }
    await capture('bars-visible');
    const before = await paragraphTop();
    const y = await page.evaluate(() => scrollY);
    await tap(paragraph);
    await expectBars(page, false);
    await capture('bars-hidden');
    const hidden = await paragraphTop();
    await tap(paragraph);
    await expectBars(page, true);
    assert.ok(Math.abs(before - hidden) <= 1 && Math.abs(before - await paragraphTop()) <= 1);
    assert.ok(Math.abs(y - await page.evaluate(() => scrollY)) <= 1, 'taps preserve the viewport');
    return {input: touch ? 'touch' : 'mouse', before, hidden, y};
  });
  await check('controls-scroll', async () => {
    const pt = await pointOn(paragraph, touch);
    const start = await page.evaluate(() => scrollY);
    if (touch) {
      await finger('touchStart', [pt]);
      for (const offset of [12, 32, 56, 88, 120]) {
        await finger('touchMove', [{x: pt.x, y: pt.y - offset}]);
        await page.evaluate(() => new Promise(requestAnimationFrame));
      }
      await finger('touchEnd', []);
    } else {
      await page.mouse.move(pt.x, pt.y);
      await page.mouse.wheel(0, 2);
      await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(start);
      await expectBars(page, true);
      await page.mouse.wheel(0, 140);
    }
    await expectBars(page, false);
    await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(start + 20);
    await scope.evaluate(el => el.focus({preventScroll: true}));
    const at = edge => page.evaluate(which => which === 'top' ? Math.abs(scrollY) :
      Math.abs(document.scrollingElement.scrollHeight - document.documentElement.clientHeight - scrollY), edge);
    await page.keyboard.press('End');
    await expect.poll(() => at('bottom')).toBeLessThanOrEqual(2);
    await expectBars(page, true);
    const turnPage = async key => {
      const end = await page.evaluateHandle(observePageScrollEnd, key);
      try {
        await page.keyboard.press(key);
        await expectBars(page, false);
        let movement;
        await expect.poll(async () => {
          movement = await end.evaluate(state => state.read());
          return movement;
        }, {message: key + ' must finish scrolling away from the edge before Home'}).not.toBeNull();
        return movement;
      } finally {
        await end.evaluate(state => state.stop());
        await end.dispose();
      }
    };
    const pageUp = await turnPage('PageUp');
    await page.keyboard.press('Home');
    await expect.poll(() => at('top')).toBeLessThanOrEqual(2);
    await expectBars(page, true);
    let pageDown;
    if (!touch) {
      // A user theme can ask the engine to choose a normal line height.
      const body = page.locator('[data-layout="reader-body"]');
      await body.evaluate(el => { el.style.lineHeight = 'normal'; });
      try {
        // Finish the previous scroll intent before testing a new one.
        await scope.evaluate(el => { el.blur(); el.focus({preventScroll: true}); });
        pageDown = await turnPage('PageDown');
        await page.keyboard.press('Home');
        await expect.poll(() => at('top')).toBeLessThanOrEqual(2);
        await expectBars(page, true);
      } finally {
        await body.evaluate(el => el.style.removeProperty('line-height'));
      }
    }
    return {start, bottomReached: true, topReached: true, pageUp, pageDown};
  });
  const search = page.locator('[data-field="entry-search"]');
  const closeSearch = async () => {
    await search.press('Escape');
    await expect(search).toHaveCount(0);
  };
  const center = () => paragraph.evaluate(el => el.scrollIntoView({block: 'center', behavior: 'instant'}));
  await check('controls-focus', async () => {
    await tap(page.locator('[data-slot="reader-title"]'));
    await expectBars(page, false);
    const article = await key();
    await page.keyboard.press('Tab');
    await expectBars(page, true);
    assert.ok(await page.evaluate(() => document.activeElement.matches(':focus-visible')));
    await page.locator('[data-action="toggle-search"]').click();
    await search.fill('j 阅读');
    await page.mouse.wheel(0, 160);
    await expect(search).toBeFocused();
    await expect(search).toHaveValue('j 阅读');
    await expectBars(page, true);
    assert.equal(await key(), article);
    if (!touch) {
      await search.fill('');
      await closeSearch();
    }
    return {article, query: 'j 阅读'};
  });
  if (touch) await check('controls-search-tap', async () => {
    // Center before Escape so restoring focus cannot move the text unnoticed.
    const dismissAndTap = async trace => {
      await center();
      await observeSearchTap(paragraph, trace, async () => {
        await closeSearch();
        await tap(paragraph, trace);
        await expectBars(page, false);
      });
      assert.ok(trace.events, trace.captureError);
    };
    // One attempt per condition. Preserve failures even when the OS has
    // finished hiding its keyboard before the touch reaches the WebView.
    searchTap.nonempty = {width: searchTap.width};
    await dismissAndTap(searchTap.nonempty);
    await tap(paragraph);
    await expectBars(page, true);
    // Check the article before any helper can scroll it back into view.
    const reopen = searchTap.reopen = {before: await paragraphTop()};
    await tap(page.locator('[data-action="toggle-search"]'));
    await expect(search).toBeFocused();
    reopen.focused = await paragraphTop();
    assert.ok(Math.abs(reopen.focused - reopen.before) <= 1,
      'focusing reader search moved the article: ' + JSON.stringify(reopen));
    // Insert at the live caret without the locator scrolling or re-focusing the field.
    await touchSession.send('Input.insertText', {text: '验收'});
    await expect(search).toHaveValue(/验收/);
    reopen.typed = await paragraphTop();
    assert.ok(Math.abs(reopen.typed - reopen.before) <= 1,
      'typing in reader search moved the article: ' + JSON.stringify(reopen));
    await search.fill('');
    await expect(search).toBeFocused();
    reopen.cleared = await paragraphTop();
    assert.ok(Math.abs(reopen.cleared - reopen.before) <= 1,
      'clearing reader search moved the article: ' + JSON.stringify(reopen));
    await dismissAndTap(searchTap);
    // Hidden controls must still expose their names and toggle state for sequential navigation.
    const actions = page.getByRole('navigation', {name: '阅读快捷操作'});
    for (const name of [/^已读$/, /^收藏/]) {
      await expect(actions.getByRole('button', {name})).toHaveAttribute('aria-pressed', /^(true|false)$/);
    }
    return {input: 'touch', article: await key()};
  });
  await check('controls-content', async () => {
    if (!touch) {
      await center();
      const word = await paragraph.evaluate(el => {
        const text = el.firstChild;
        // Aim inside a known word. A CJK/space boundary can select whitespace in WebView2.
        const match = /[a-z]{3,}/i.exec(text.data);
        if (!match) throw Error('selection fixture needs a word');
        const middle = match.index + Math.floor(match[0].length / 2);
        const range = document.createRange();
        range.setStart(text, middle); range.setEnd(text, middle + 1);
        const r = range.getBoundingClientRect();
        return {x: r.x + r.width / 2, y: r.y + r.height / 2, text: match[0]};
      });
      // A native double-click may finish after the single-tap feedback delay.
      await page.mouse.click(word.x, word.y);
      await expectBars(page, false);
      await page.mouse.down({clickCount: 2});
      await page.mouse.up({clickCount: 2});
      await expect.poll(() => page.evaluate(() => getSelection().toString().trim())).toBe(word.text);
      // A queued single click must not fire after native word selection.
      await page.waitForTimeout(400);
      await expectBars(page, true);
      await page.evaluate(() => getSelection().removeAllRanges());
      await tap(paragraph);
      await expectBars(page, false);
    }
    const image = page.locator('[data-action="open-reader-image"]').first();
    await image.evaluate(el => el.scrollIntoView({block: 'center', behavior: 'instant'}));
    await tap(image);
    const dialog = page.locator('[data-layout="reader-image-viewer"]');
    await expect(dialog).toBeVisible();
    await dialog.locator('[data-action="close-reader-image"]').click();
    await expect(dialog).toHaveCount(0);
    await expect(image).toBeFocused();
    await expectBars(page, false);
    const previous = await key();
    await scope.evaluate(el => el.focus({preventScroll: true}));
    await page.keyboard.press('j');
    await expect(page.locator('[data-page="reader"]')).not.toHaveAttribute('data-position-key', previous);
    await ready(); await expectBars(page, true);
    await page.locator('[data-nav="back"]').click();
    await ready(); await expectBars(page, true);
    assert.equal(await key(), previous);
    return {previous, imageFocusRestored: true, freshControlsOnNavigation: true};
  });
  await page.locator('[data-nav="back"]').click();
  await entries();
}

module.exports = { readerControls, expectBars, tapVisible, observePageScrollEnd };
