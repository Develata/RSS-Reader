'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { seed } = require('./list.cjs');

function close(actual, expected) {
  assert(Math.abs(actual - expected) < 0.01, `${actual} != ${expected} CSS px`);
}

module.exports = async function tokens(page) {
  const widths = [1200, 760, 721, 720, 601, 600, 481, 480, 390];
  const resize = width => page.setViewportSize({ width, height: 936 });
  await resize(1200);
  const load = custom_css => seed(page, ({ core }) => {
    Object.assign(core.settings, { reader_font_scale: 1.25, custom_css });
  });
  await load('');
  const row = page.locator('[data-layout=entry-card]').first();
  const list = async () => row.evaluate(el => {
    const slot = name => getComputedStyle(document.querySelector('[data-slot=' + name + ']'));
    const style = getComputedStyle(el);
    return {
      rem: parseFloat(getComputedStyle(document.documentElement).fontSize),
      heading: parseFloat(slot('page-title').fontSize),
      title: parseFloat(slot('entry-card-title').fontSize),
      meta: parseFloat(slot('entry-card-meta').fontSize),
      minHeight: parseFloat(style.minHeight), radius: parseFloat(style.borderRadius),
      indent: parseFloat(style.getPropertyValue('--entry-text-indent')),
      margin: parseFloat(getComputedStyle(el.closest('[data-layout=entry-list]')).paddingInlineStart),
      hit: el.querySelector('[data-slot=entry-select-hit]').getBoundingClientRect().width,
    };
  });
  const before = await list();
  for (const width of widths) {
    await resize(width);
    const sizes = await list();
    close(sizes.heading, sizes.rem * (width > 600 ? 1.8 : 1.5));
    close(sizes.title, sizes.rem * (width > 600 ? 1 : 0.94));
    close(sizes.meta, sizes.rem * 0.8125);
    assert.equal(sizes.minHeight, 72);
    assert.equal(sizes.indent, width > 600 ? 56 : 48);
    assert(sizes.hit >= 44);
  }
  await resize(1200);
  // Use the real custom stylesheet. A style in <head> precedes the bundled rules.
  await load(`
    :root { --font-size-page: 25px; --font-size-entry: 19px; --font-size-meta: 14px;
      --margin-column: 36px; --entry-row-min-height: 81px;
      --reader-title-size: 38px; --reader-body-size: 20px; }
    .app-shell { --radius-row: 3px; --entry-text-indent: 43px; }
  `);
  const edited = await list();
  assert.deepEqual(edited, { ...before, heading: 25, title: 19, meta: 14,
    margin: 36, minHeight: 81, radius: 3, indent: 43 });
  await row.locator('[data-slot=entry-card-title]').click();
  const title = page.locator('[data-page=reader] [data-slot=reader-title]');
  const body = page.locator('[data-layout=reader-body]');
  await expect(title).toHaveCSS('font-size', '38px');
  await expect(body).toHaveCSS('font-size', '25px');
  await load('');
  await row.locator('[data-slot=entry-card-title]').click();
  await expect(body).toBeVisible();
  const reader = [];
  for (const width of widths) {
    await resize(width);
    const [heading, size] = await Promise.all([title, body].map(loc =>
      loc.evaluate(el => parseFloat(getComputedStyle(el).fontSize))));
    const { rem } = before;
    const wide = Math.min(Math.max(2 * rem, width * 0.03), 2.7 * rem);
    close(heading, width > 720 ? wide : rem * (width > 480 ? 1.8 : 1.6));
    close(size, rem * (width > 720 ? 1.08 : 1) * 1.25);
    reader.push({ width, heading, body: size });
  }
  await resize(1200);
  return { before, edited, reader, scale: 1.25 };
};
