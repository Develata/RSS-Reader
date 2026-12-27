'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');
const { seed, action } = require('./list.cjs');

const rail = '[data-layout=entry-directory-rail]';
const nav = '[data-layout=app-nav-shell]';

async function sample(page, reader, tall) {
  const index = reader ? 10 : 3;
  const selector = reader ? '[data-layout=reader-body] p' : '[data-position-entry]';
  const target = page.locator(selector).nth(index);
  await target.waitFor({ state: 'attached' });
  // Real user input cancels restoration. Set only the target coordinate, not the anchor.
  await page.mouse.move(540, 450);
  await page.mouse.wheel(0, 50);
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(0);
  await target.evaluate(el => scrollBy({ top: el.getBoundingClientRect().bottom - 145, behavior: 'instant' }));
  const expected = reader ? 'block:' + (tall ? 11 : 10) + ':' : 'entry:' + (tall ? 68 : 69);
  if (!reader) await expect(page.locator(rail)).toHaveAttribute('data-directory-current-leaf',
    'entry-card-' + (tall ? 68 : 69));
  const measure = () => target.evaluate((el, nav) => {
    const bar = document.querySelector(nav);
    const box = el.getBoundingClientRect();
    const x = Math.round(box.x + box.width / 2);
    const hits = Array.from({ length: Math.floor(box.height) }, (_, i) =>
      bar.contains(document.elementFromPoint(x, Math.floor(box.top) + i + 1)));
    const event = new CustomEvent('rssr-capture-position', { detail: {} });
    document.dispatchEvent(event);
    return { covered: hits.filter(Boolean).length, height: hits.length, bottom: box.bottom,
      anchor: event.detail.fact?.point?.anchor?.slice(0, 20) };
  }, nav);
  let hidden;
  if (reader) {
    await expect(page.locator(nav)).toHaveCSS('opacity', '0');
    hidden = await measure();
    assert(hidden.anchor.startsWith('block:10:') && !hidden.covered, JSON.stringify(hidden));
    await page.locator(selector).nth(16).tap();
    await expect(page.locator(nav)).toHaveCSS('opacity', '1');
  }
  const result = await measure();
  assert(result.height > 1 && Math.abs(result.bottom - 145) <= 1, JSON.stringify(result));
  assert.equal(result.covered, tall ? result.height : 0);
  assert(result.anchor?.startsWith(expected), JSON.stringify({ expected, result }));
  return reader ? { hidden, shown: result } : result;
}

async function monthGap(page) {
  await page.setViewportSize({width: 1280, height: 800});
  await fixture.openSeed(page, 'directory-contract', '/entries');
  await expect(page.locator('[data-page=entries]')).toHaveAttribute('data-position-ready', 'true');
  await page.locator(action('group-by-source')).click();
  const next = 'entry-source-2-month-2026-09';
  const target = page.locator('#' + next);
  await target.waitFor({ state: 'attached' });
  await page.mouse.move(540, 450);
  await page.mouse.wheel(0, 50);
  await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(0);
  const results = [];
  for (const [y, item] of [[97, 'entry-source-1-month-2026-05'], [95, next]]) {
    await target.evaluate((el, y) => scrollBy({ top: el.getBoundingClientRect().top - y, behavior: 'instant' }), y);
    await expect(page.locator(rail)).toHaveAttribute('data-directory-current-item', item);
    await expect(page.locator(rail)).toHaveAttribute('data-directory-current-leaf', '');
    const facts = await target.evaluate((el, nav) => ({
      y: el.getBoundingClientRect().top,
      previousBottom: document.getElementById('entry-card-24').getBoundingClientRect().bottom,
      barBottom: document.querySelector(nav).getBoundingClientRect().bottom,
    }), nav);
    assert(facts.previousBottom <= facts.barBottom && Math.abs(facts.y - y) <= 1, JSON.stringify(facts));
    results.push({ item, ...facts });
  }
  return results;
}

module.exports = async function readableAnchors(page) {
  const results = { monthGap: await monthGap(page) };
  await page.setViewportSize({width: 1200, height: 936});
  for (const [name, size] of Object.entries({
    standard: '', tall: 'width:100%!important;height:184px!important', side: 'width:164px!important;height:100dvh!important',
  })) {
    const css = size && nav + '{position:fixed!important;inset:0 auto auto 0!important;' +
      'margin:0!important;max-height:none!important;z-index:200!important;' +
      size + '}';
    await seed(page, ({core, entry_content}) => {
      core.settings.entries_page_size = 40;
      core.settings.custom_css = css;
      for (const entry of entry_content.entries) entry.content_html = '<p>正文 · 点击相同段落。</p>'.repeat(38);
    });
    const entries = await sample(page, false, name === 'tall');
    await page.goto(fixture.origin + '/entries/72');
    await page.locator('[data-page=reader][data-position-ready=true]').waitFor();
    results[name] = {entries, reader: await sample(page, true, name === 'tall')};
  }
  return results;
};
