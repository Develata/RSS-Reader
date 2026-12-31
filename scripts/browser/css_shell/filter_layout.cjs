'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');
const { action } = require('./list.cjs');

const names = ['仅已读', '仅未读', '仅未收藏', '仅收藏'];
const trigger = '#source-filter-trigger';

// A line break inside the 44px button need not change its outer rectangle.
// Measure the text fragments and the arrow, not just the button height.
function geometry(button) {
  const caption = button.querySelector('[data-slot=source-caption]');
  const range = document.createRange();
  range.selectNodeContents(caption);
  const text = range.getBoundingClientRect();
  // Different fallback fonts may have slightly different tops on the same line.
  const fragments = [...range.getClientRects()].filter(r => r.width);
  const toolbar = button.closest('.entries-toolbar');
  const count = toolbar.querySelector('.entries-count');
  const arrow = button.querySelector('svg').getBoundingClientRect();
  const box = button.getBoundingClientRect();
  const group = button.closest('[data-layout=entry-filters]');
  const filters = [...group.querySelectorAll('[data-layout=entry-status-filters] button')];
  const buttons = [button, ...filters].map(el => el.getBoundingClientRect());
  // Firefox can report a shared edge 1/65536 CSS px apart at fractional origins.
  const edgeNoise = 0.0001;
  const overlap = buttons.some((a, i) => buttons.slice(i + 1).some(b =>
    Math.min(a.right, b.right) - Math.max(a.left, b.left) > edgeNoise &&
    Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > edgeNoise));
  return {
    singleLine: fragments.length > 0 && fragments.every(r => r.top < text.top + text.height / 2 &&
      r.bottom > text.top + text.height / 2),
    countFits: count.clientWidth >= count.scrollWidth,
    toolbarFits: toolbar.scrollWidth <= toolbar.clientWidth &&
      document.documentElement.scrollWidth <= innerWidth,
    fits: text.left >= box.left && text.right <= arrow.left && arrow.width > 0 &&
      arrow.right <= box.right && !overlap &&
      buttons.every(b => b.left >= 0 && b.right <= innerWidth),
    icons: filters.map(el => {
      const rect = el.getBoundingClientRect();
      const icon = el.querySelector('svg').getBoundingClientRect();
      return rect.width === 44 && rect.height === 44 && icon.width > 0 &&
        Math.abs(icon.left + icon.width / 2 - rect.left - 22) < 1 &&
        Math.abs(icon.top + icon.height / 2 - rect.top - 22) < 1 && !el.innerText.trim();
    }),
    buttonWidth: box.width, groupWidth: group.getBoundingClientRect().width,
  };
}

// Measure inside resize, before a renderer round trip can hide the old rail.
// Waiting for the drawer alone misses a temporary 200px column and its gap.
async function narrowFromRail(page, width) {
  const section = page.locator('[data-page=entries]');
  await expect(section).toHaveAttribute('data-directory-placement', 'rail');
  const probe = await section.evaluateHandle(root => {
    const layout = root.querySelector('[data-layout=entries-layout]');
    const main = layout.querySelector('[data-layout=entries-main]');
    const rail = layout.querySelector('[data-layout=entry-directory-rail]');
    const toolbar = main.querySelector('.entries-toolbar');
    const read = () => ({
      width: innerWidth, placement: root.dataset.directoryPlacement,
      reserved: layout.clientWidth - main.offsetWidth,
      railVisible: rail.getClientRects().length > 0,
      overflow: toolbar.scrollWidth - toolbar.clientWidth,
    });
    let first;
    window.addEventListener('resize', () => { first = read(); }, { once: true, capture: true });
    return () => ({ first, settled: read() });
  });
  try {
    await page.setViewportSize({ width, height: 936 });
    await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
    const result = await probe.evaluate(snapshot => snapshot());
    for (const sample of [result.first, result.settled]) {
      assert.ok(sample && sample.width === width && !sample.railVisible &&
        sample.reserved === 0 && sample.overflow === 0,
        'narrowed list must immediately use the full column: ' + JSON.stringify(result));
    }
    return result;
  } finally {
    await probe.dispose();
  }
}

module.exports = async function filterLayout(page) {
  const samples = [];
  const button = page.locator(trigger);
  const apply = page.locator(action('apply-source-filter'));
  const total = page.locator('[data-slot=entry-visible-count] [data-part=value]');
  const cards = page.locator('[data-layout=entry-card]');
  const size = width => page.setViewportSize({ width, height: 936 });
  async function measure(theme, selected, width) {
    await size(width);
    const caption = selected ? `已选 ${selected} 个` : '全部来源';
    await expect(button).toHaveText(caption);
    await expect(button).toHaveAccessibleName('筛选来源：' + caption);
    const sample = await button.evaluate(geometry);
    samples.push({ theme, selected, width, ...sample });
    if (selected === 3 && process.env.ARTIFACT_DIR) {
      await page.locator('.entries-toolbar').screenshot({
        path: path.join(process.env.ARTIFACT_DIR, `filters-${theme}-${width}.png`), animations: 'disabled',
      });
    }
  }

  for (const [mode, preset] of [
    ['light'], ['dark'], ['light', 'amethyst-glass'], ['dark', 'amethyst-glass'],
  ]) {
    const theme = [preset || 'default', mode].join('-');
    await size(1200);
    await fixture.openSeed(page, 'directory-contract', '/entries', preset, ({ core }) => {
      core.settings.theme = mode;
      core.settings.archive_after_months = 120;
    });
    const status = page.getByRole('group', { name: '文章状态筛选' });
    for (const name of names) {
      const filter = status.getByRole('button', { name, exact: true });
      await expect(filter).toHaveAttribute('title', name);
      await expect(filter).toHaveAttribute('aria-pressed', 'false');
    }
    await measure(theme, 0, 1200);
    // Apply a real source draft. Selecting articles leaves the caption unchanged.
    for (const [i, title] of ['Alpha', 'Bravo', 'Charlie', 'Delta', 'Echo'].entries()) {
      await button.click();
      await page.getByRole('checkbox', { name: title, exact: true }).uncheck();
      await apply.click();
      const selected = 5 - i;
      await expect(total).toHaveText(String(12 * selected));
      for (const width of selected === 3 ? [1320, 1200, 1050, 760, 390, 320] : [1320]) {
        await measure(theme, selected, width);
      }
    }
  }
  await size(1200);
  await fixture.openSeed(page, 'directory-contract', '/entries', undefined, ({ core }) => {
    core.settings.custom_css = 'html { font-size: 20px; }';
    core.settings.archive_after_months = 120;
    core.settings.entries_page_size = 50;
    for (let id = 7; id <= 124; id++) {
      core.feeds.push({ ...core.feeds[0], id, url: `https://example.invalid/extra/${id}`, title: `Extra ${id}` });
    }
    core.next_feed_id = 125;
  });
  // The fixture rewrites URLs after editing the seed. Use the served sources.
  // Remove a populated feed first so the original unfiltered 72 cannot pass.
  await expect(total).toHaveText('72');
  await button.click();
  const alpha = page.getByRole('checkbox', { name: 'Alpha', exact: true });
  await alpha.uncheck();
  await page.getByRole('checkbox', { name: 'Extra 124', exact: true }).uncheck();
  await apply.click();
  await expect(button).toHaveText('已选 122 个');
  await expect(total).toHaveText('60');
  await button.click();
  await alpha.check();
  await apply.click();
  await expect(button).toHaveText('已选 123 个');
  await expect(total).toHaveText('72');
  await expect(cards).toHaveCount(50);
  await expect(cards.first()).toBeVisible();
  const largeSelection = { total: Number(await total.innerText()), cards: await cards.count() };
  await expect(page.locator('html')).toHaveCSS('font-size', '20px');
  await measure('large', 123, 1200);
  const narrow = await narrowFromRail(page, 390);
  for (const width of [390, 320]) await measure('large', 123, width);
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  await expect(page.locator('html')).toHaveCSS('font-size', '32px');
  await measure('zoom', 123, 1440);
  const zoom = await narrowFromRail(page, 320);
  for (const width of [320, 375, 390, 601, 1024]) await measure('zoom', 123, width);
  await size(1200);
  const failures = samples.filter(s => !s.singleLine || !s.countFits || !s.toolbarFits || !s.fits || s.icons.length !== 4 ||
    !s.icons.every(Boolean) || (!s.selected && (s.buttonWidth !== 112 || s.groupWidth !== 296)));
  assert.deepEqual(failures, [], 'source caption, arrow and four icon targets must fit');
  return { samples, largeSelection, narrow, zoom };
};
