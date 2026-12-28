'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const { expect } = require('playwright/test');
const { seed, action } = require('./list.cjs');

// Penpot 03/01, 03/03 and 03/05. A date can contain several one-article
// source lists, so measuring just the first two siblings misses missing rules.
function measure() {
  const rect = sel => document.querySelector(sel).getBoundingClientRect();
  const cards = [...document.querySelectorAll('[data-layout=entry-card]')];
  const toolbar = rect('.entries-toolbar');
  const filters = rect('[data-layout=entry-filters]');
  const group = rect('.entry-group-toggle');
  const actions = rect('.entries-toolbar-actions');
  const title = document.querySelector('[data-slot=entry-card-title]');
  const read = rect('[data-action=mark-read]');
  const star = rect('[data-action=toggle-starred]');
  return {
    rows: cards.length,
    rules: cards.filter(el => {
      const css = getComputedStyle(el);
      return css.borderBottomWidth === '1px' && css.borderBottomStyle === 'solid' &&
        css.borderBottomColor !== 'rgba(0, 0, 0, 0)';
    }).length,
    weight: getComputedStyle(title).fontWeight,
    rowHeight: cards[0].getBoundingClientRect().height,
    toolbarHeight: toolbar.height, actionTop: actions.top - toolbar.top,
    filtersTop: filters.top - toolbar.top, groupTop: group.top - toolbar.top,
    groupRight: toolbar.right - group.right, groupWidth: group.width,
    sourceWidth: rect('#source-filter-trigger').width,
    stacked: star.top === read.bottom && star.left === read.left,
  };
}

module.exports = async function listLayout(page) {
  await page.setViewportSize({ width: 1200, height: 936 });
  await seed(page, ({ core }) => { core.settings.entries_page_size = 50; });
  const samples = [];
  for (const mode of ['time', 'source']) {
    if (mode === 'source') {
      const [saved] = await Promise.all([
        page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/workspace' && r.request().method() === 'PATCH'),
        page.locator(action('group-by-source')).click(),
      ]);
      assert.ok(saved.ok(), 'source grouping was saved');
    }
    await expect(page.locator('[data-layout=entry-date-group]').first()).toHaveAttribute('data-grouping-mode', mode);
    for (const width of [1200, 390]) {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 936 });
      // Resizing the viewport precedes the host moving the rail to a drawer.
      await expect(page.locator('[data-page=entries]')).toHaveAttribute(
        'data-directory-placement', width === 390 ? 'drawer' : 'rail');
      const data = await page.evaluate(measure);
      samples.push({ mode, width, ...data });
      if (process.env.ARTIFACT_DIR) {
        await page.screenshot({ path: path.join(process.env.ARTIFACT_DIR, `list-${mode}-${width}.png`), animations: 'disabled' });
      }
    }
    await page.locator(action('open-directory')).click();
    const drawer = page.locator('[data-dialog=directory]');
    await expect(drawer).toBeVisible();
    const box = await drawer.boundingBox();
    assert.deepEqual([box.y, box.width, 390 - box.x - box.width], [72, 220, 16]);
    await page.keyboard.press('Escape');
    await expect(drawer).toBeHidden();
    await page.setViewportSize({ width: 1200, height: 936 });
  }
  for (const s of samples) {
    const label = JSON.stringify(s);
    assert.equal(s.rows, 50, label);
    assert.equal(s.rules, s.rows, label);
    assert.equal(s.weight, '500', label);
    assert.equal(s.groupWidth, 108, label);
    assert.equal(s.sourceWidth, 112, label);
    assert.equal(s.actionTop, 0, label);
    assert.equal(s.stacked, s.width === 390, label);
    if (s.width === 390) {
      assert.deepEqual([s.toolbarHeight, s.filtersTop, s.groupTop, s.groupRight], [148, 52, 104, 0], label);
      assert.equal(s.rowHeight, 109, label);
    } else {
      assert.equal(s.toolbarHeight, 44, label);
      assert.equal(s.rowHeight, 72, label);
    }
  }
  return { samples };
};
