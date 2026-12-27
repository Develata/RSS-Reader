'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { seed, action } = require('./list.cjs');
const nav = '[data-layout=app-nav-shell]';
const responsive = `
  [data-page] {
    --rssr-navigation:joined; --rssr-search:inline;
    --rssr-directory:drawer; --rssr-filters:popover
  }
  @media(min-width:900px) {
    [data-page] { --rssr-directory:rail; --rssr-filters:split }
  }`;
const size = (page, width) => page.setViewportSize({ width, height: 936 });
const frames = page => page.evaluate(async () => {
  for (let i = 0; i < 4; ++i) await new Promise(requestAnimationFrame);
});

async function exercise(page, route) {
  await size(page, 760);
  await seed(page, ({core}) => { core.settings.custom_css = responsive; });
  if (route === 'reader') await page.locator('[data-slot=entry-card-title]').first().click();
  const section = page.locator('[data-page=' + route + ']');
  const drawer = section.locator('[data-dialog=directory]:modal');
  const open = page.locator(action('open-directory'));
  const toggle = page.locator(action('toggle-search'));
  const input = page.locator('[data-field=entry-search]');
  const expand = async text => {
    await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
    await open.click();
    await expect(drawer.locator('[data-layout=workspace-navigation] ' + nav)).toBeVisible();
    await input.fill(text);
    await expect(drawer.locator(nav)).toHaveAttribute('data-search-open', 'true');
  };
  await expand('Directory');
  const initial = page.url();
  await input.evaluate(el => el.setSelectionRange(1, 4, 'backward'));
  await size(page, 1200);
  await expect(section).toHaveAttribute('data-directory-placement', 'rail');
  await expect(drawer).toHaveCount(0);
  await frames(page);
  await expect(input).toBeFocused();
  await expect(input).toHaveValue('Directory');
  const selection = await input.evaluate(el => [el.selectionStart, el.selectionEnd, el.selectionDirection]);
  assert.deepEqual(selection, [1, 4, 'backward']);
  await page.keyboard.press('Escape');
  await expect(toggle).toBeFocused();

  await size(page, 760);
  await expand('Directory 7');
  await page.keyboard.press('Shift+Escape');
  await expect(drawer.locator(nav)).toHaveAttribute('data-search-open', 'true');
  await expect(input).toHaveValue('Directory 7');
  const back = drawer.locator('[data-nav=back]');
  if (route === 'reader') await back.click();
  else await page.mouse.click(4, 4); // outside the drawer
  await expect(drawer.locator(nav)).toHaveAttribute('data-search-open', 'false');
  await expect(toggle).toBeFocused();
  await expect(input).toHaveValue('Directory 7');
  if (route === 'reader') await back.click();
  else await page.keyboard.press('Escape');
  await expect(drawer).toHaveCount(0);
  await expect(open).toBeFocused();
  await expect(page).toHaveURL(initial);
  await expect(input).toHaveCount(1);
  if (route === 'entries') {
    await page.locator(action('toggle-entry-filters')).click();
    await page.locator(action('filter-unread')).focus();
    await size(page, 1200);
    await expect(section).toHaveAttribute('data-filter-placement', 'split');
    await expect(page.locator('dialog:modal ' + action('close-source-filter'))).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(page.locator(action('open-source-filter'))).toBeFocused();
  }
  await input.fill('');
  await page.keyboard.press('Escape');
  return {route, selection, drawerBack: true};
}

// Chromium's input method protocol produces real browser composition events.
// This checks the WebView policy, not physical keyboard or Android IME acceptance.
async function composingResize(page) {
  await size(page, 760);
  await seed(page, ({core}) => { core.settings.custom_css = responsive; });
  const section = page.locator('[data-page=entries]');
  await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
  await page.locator(action('open-directory')).click();
  const input = page.locator('[data-field=entry-search]');
  await input.fill('Directory ');
  const original = await input.elementHandle();
  const cdp = await page.context().newCDPSession(page);
  try {
    await cdp.send('Input.imeSetComposition', { text:'zhong', selectionStart:5, selectionEnd:5 });
    await expect(input).toHaveValue('Directory zhong');
    // A no-match response used to destroy the input before any resize.
    await expect(page.locator('[data-slot=entry-visible-count] [data-part=value]')).toHaveText('0');
    await expect(section).toHaveAttribute('data-mobile-directory-open', 'true');
    assert(await original.evaluate(el => el.isConnected && document.activeElement === el));
    await size(page, 1200);
    await page.waitForFunction(() => matchMedia('(min-width:900px)').matches);
    await frames(page);
    await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
    assert(await original.evaluate(el => el.isConnected && document.activeElement === el));
    await cdp.send('Input.insertText', { text: '中' });
    await expect(section).toHaveAttribute('data-directory-placement', 'rail');
    await frames(page);
    await expect(input).toBeFocused();
    await expect(input).toHaveValue('Directory 中');
    await page.keyboard.type('/rss');
    await expect(input).toHaveValue('Directory 中/rss');
    await page.keyboard.press('Escape');
    await page.reload();
    await expect(input).toHaveValue('Directory 中/rss');
    await expect(page.locator(action('open-directory'))).toBeDisabled();
    await input.fill('');
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-slot=entry-visible-count] [data-part=value]')).toHaveText('72');
    return { composition: 'zhong', committed: 'Directory 中/rss' };
  } finally {
    await original.dispose();
    await cdp.detach();
  }
}

async function layoutFocus(page) {
  const entries = await exercise(page, 'entries');
  const reader = await exercise(page, 'reader');
  const ime = await composingResize(page);
  return {entries, reader, ime};
}
module.exports = {layoutFocus, composingResize};
