'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');

const list = '[data-page=entries]';
const card = '[data-layout=entry-card]';
const nav = '[data-layout=app-nav-shell]';
const action = name => `[data-action="${name}"]`;
const ready = page => page.locator(list + '[data-position-ready=true] ' + card).first().waitFor();
async function seed(page, edit) {
  await fixture.openSeed(page, 'directory-contract', '/entries', undefined, seed => {
    seed.core.settings.theme = 'light';
    seed.core.settings.entries_page_size = 8;
    seed.core.settings.archive_after_months = 120;
    seed.app_state.entries_workspace.show_archived = false;
    edit?.(seed);
  });
  await ready(page);
}

// Count by object, not by page totals. An extra button in the last row may
// otherwise hide a missing action in the first. Mutate only a detached copy.
async function checkRows(page, defect) {
  return page.locator(list).evaluate((root, defect) => {
    const tree = root.cloneNode(true);
    const row = tree.querySelector('[data-position-entry="72"]');
    if (defect === 'missing') row.querySelector('[data-slot=entry-card-title]').removeAttribute('data-slot');
    if (defect === 'duplicate') {
      const star = row.querySelector('[data-action=toggle-starred]');
      star.after(star.cloneNode(true));
    }
    const problems = [], ids = [];
    for (const article of tree.querySelectorAll('[data-layout=entry-card]')) {
      const id = Number(article.dataset.positionEntry);
      ids.push(id);
      for (const selector of [
        '[data-layout=entry-card-copy]', '[data-slot=entry-card-title][data-nav=reader]',
        '[data-slot=entry-card-meta]', '[data-slot=entry-card-source]', '[data-slot=entry-card-date]',
        '[data-slot=entry-card-separator]', '[data-slot=entry-select-hit] [data-action=select-entry]',
        '[data-action=mark-read]', '[data-action=toggle-starred]',
      ]) {
        const n = article.querySelectorAll(selector).length;
        if (n !== 1) problems.push({ id, selector, n });
      }
      for (const button of article.querySelectorAll('button')) {
        for (const part of ['icon', 'text']) {
          if (button.querySelectorAll(`[data-part="${part}"]`).length !== 1)
            problems.push({ id, button: button.dataset.action, part });
        }
        if (!button.getAttribute('aria-label')) problems.push({ id, name: button.dataset.action });
      }
    }
    return { ids, problems };
  }, defect);
}

async function parts(page) {
  await seed(page);
  const section = page.locator(list);
  await expect(section).toHaveAttribute('data-directory-placement', 'rail');
  const { ids, problems } = await checkRows(page);
  assert.deepEqual(ids.toSorted((a, b) => b - a), [72, 71, 70, 69, 68, 67, 66, 65]);
  assert.deepEqual(problems, []);
  const missing = (await checkRows(page, 'missing')).problems;
  const duplicate = (await checkRows(page, 'duplicate')).problems;
  assert.deepEqual(missing, [{ id: 72, selector: '[data-slot=entry-card-title][data-nav=reader]', n: 0 }]);
  assert.deepEqual(duplicate, [{ id: 72, selector: '[data-action=toggle-starred]', n: 2 }]);
  const mode = page.locator(action('toggle-entry-selection'));
  await expect(mode).toHaveCount(1);
  await expect(mode).toBeHidden();
  await expect(page.locator(action('select-entry')).first()).toBeVisible();
  const style = await page.addStyleTag({ content: `
    [data-page=entries] [data-action=toggle-entry-selection] { display:inline-flex }
    [data-selection-mode=false] [data-slot=entry-select-hit] { display:none }
  ` });
  await expect(page.locator(action('select-entry')).first()).toBeHidden();
  await mode.tap();
  await expect(section).toHaveAttribute('data-selection-mode', 'true');
  await expect(section).toHaveAttribute('data-has-selection', 'false');
  await page.locator('[data-position-entry="72"] [data-slot=entry-select-hit]').tap();
  await expect(page.locator('[data-slot=entry-selected-count] [data-part=value]')).toHaveText('1');
  await expect(section).toHaveAttribute('data-has-selection', 'true');
  await mode.tap();
  await expect(section).toHaveAttribute('data-selection-mode', 'false');
  await expect(section).toHaveAttribute('data-has-selection', 'false');
  await style.evaluate(el => el.remove());
  await expect(page.locator(action('select-entry')).first()).not.toBeChecked();
  await page.locator(action('toggle-entry-options')).click();
  await expect(section).toHaveAttribute('data-options-open', 'true');
  await page.keyboard.press('Escape');
  await expect(section).toHaveAttribute('data-options-open', 'false');
  await expect(page.locator(action('toggle-entry-options'))).toBeFocused();
  return { ids, missing, duplicate, touch: ['zero', 'one', 'exit'], options: 'Escape' };
}

async function panels(page) {
  await seed(page);
  const section = page.locator(list);
  const open = page.locator(action('open-directory'));
  const close = page.locator(action('close-directory'));
  const drawer = page.locator('#directory-dialog:modal');
  const resize = async (width, placement) => {
    await page.setViewportSize({ width, height: 936 });
    await expect(section).toHaveAttribute('data-directory-placement', placement);
    await expect(page.locator(nav)).toHaveCount(1);
  };
  await resize(1001, 'rail');
  await close.click();
  await expect(open).toBeFocused();
  await resize(1000, 'drawer');
  await open.click();
  await expect(drawer).toBeVisible();
  await resize(1001, 'rail');
  await expect(drawer).toHaveCount(0);
  await expect(section).toHaveAttribute('data-directory-open', 'false');
  await expect(open).toBeFocused();
  await open.click();
  await expect(close).toBeFocused();

  const style = await page.addStyleTag({ content: `
    [data-page=entries] { --rssr-directory: drawer; --rssr-navigation:joined; --rssr-search:inline }
  ` });
  await resize(1200, 'drawer');
  await expect(page.locator(nav)).toHaveAttribute('data-search-open', 'false');
  await open.click();
  await expect(drawer.locator(nav)).toHaveCount(1);
  await expect(page.locator(nav)).toHaveCount(1);
  const input = page.locator('[data-field=entry-search]');
  await expect(input).not.toBeFocused();
  await input.fill('Directory 7');
  await expect(page.locator(nav)).toHaveAttribute('data-search-open', 'true');
  await page.keyboard.press('Escape');
  await expect(page.locator(nav)).toHaveAttribute('data-search-open', 'false');
  await expect(input).toHaveValue('Directory 7');
  await expect(drawer).toBeVisible();
  await expect(page.locator(action('toggle-search'))).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(drawer).toHaveCount(0);
  await expect(open).toBeFocused();
  await expect(input).toHaveValue('Directory 7');
  await style.evaluate(el => el.remove());
  await expect(section).toHaveAttribute('data-directory-placement', 'rail');
  await expect(section).toHaveAttribute('data-directory-open', 'true');
  await expect(input).toHaveCount(0);
  await page.locator(action('toggle-search')).click();
  await expect(input).toHaveValue('Directory 7');
  await input.fill('');
  await page.keyboard.press('Escape');

  // A theme may deliberately keep its rail below the default breakpoint.
  const forced = await page.addStyleTag({ content: '[data-page=entries] { --rssr-directory: rail }' });
  await resize(960, 'rail');
  await expect(close).toBeVisible();
  await expect(open).toBeHidden();
  await forced.evaluate(el => el.remove());
  await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
  await expect(open).toBeVisible();
  await resize(1200, 'rail');
  return { widths: [1001, 1000, 1001, 1200, 960, 1200], railRestored: true, search: 'Directory 7' };
}
module.exports = { seed, ready, action, parts, panels };
