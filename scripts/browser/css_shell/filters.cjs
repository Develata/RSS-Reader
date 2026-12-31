'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { seed, action } = require('./list.cjs');

module.exports = async function filters(page) {
  // The fixture starts entirely unread. Mark exactly two for a visible
  // difference between an immediate read filter and source-draft changes.
  await seed(page, ({ entry_flags }) => {
    for (const row of entry_flags.entries) if (row.id === 71 || row.id === 70) {
      row.is_read = true;
      row.read_at = '2026-09-03 10:00:00.0 +00:00:00';
    }
  });
  const section = page.locator('[data-page=entries]');
  const trigger = page.locator('#source-filter-trigger');
  const dialog = page.locator('#source-filter-dialog');
  const search = page.locator('[data-field=source-search]');
  const apply = page.locator(action('apply-source-filter'));
  const all = page.locator(action('toggle-all-sources'));
  const count = page.locator('[data-slot=entry-visible-count] [data-part=value]');
  const calls = [];
  const record = req => {
    const url = new URL(req.url());
    if (url.pathname === '/api/v1/entries') calls.push(url.search);
  };
  const style = await page.addStyleTag({ content: '/* preview */' });
  const set = async mode => {
    await style.evaluate((el, mode) => {
      el.textContent = mode === 'split' ? '' : `[data-page=entries] { --rssr-filters:${mode} }`;
    }, mode);
    await expect(section).toHaveAttribute('data-filter-placement', mode);
    await expect(dialog).toHaveAttribute('data-presentation', mode === 'split' ? 'popover' : mode);
    await expect(dialog).toHaveAttribute('aria-modal', String(mode !== 'inline'));
    await expect(page.locator('#source-filter-dialog:modal')).toHaveCount(Number(mode !== 'inline'));
    await expect(dialog).toHaveAttribute('open', '');
    await expect(section).toHaveAttribute('data-filter-open', 'true');
    await expect(section).toHaveAttribute('data-source-open', 'true');
    for (const name of ['filter-read','filter-unread','filter-starred','filter-unstarred','toggle-archived']) {
      await expect(page.locator(action(name))).toHaveCount(1);
      await expect(dialog.locator(action(name))).toHaveCount(Number(mode !== 'split'));
    }
  };
  await expect(count).toHaveText('72');
  page.on('request', record);
  try {
    await trigger.click();
    await expect(dialog).toBeVisible();
    await expect(page.locator('[data-slot=entry-filters-source-unread-count]')).toHaveCount(6);
    await all.uncheck();
    await expect(apply).toBeDisabled();
    // A filtered row's visible position differs from its index in the feed snapshot.
    // Toggling it must still select exactly that source after clearing the search.
    await search.fill('bRaVo');
    const visible = dialog.locator(action('toggle-source'));
    await expect(visible).toHaveCount(1);
    await visible.check();
    await search.clear();
    await expect(visible).toHaveCount(6);
    await expect(dialog.getByRole('checkbox', { name: 'Bravo', exact: true })).toBeChecked();
    await expect(dialog.getByRole('checkbox', { name: 'Alpha', exact: true })).not.toBeChecked();
    await dialog.getByRole('checkbox', { name: 'Bravo', exact: true }).uncheck();
    await expect(apply).toBeDisabled();
    await dialog.getByRole('checkbox', { name: 'Alpha' }).check();
    await expect(all).toHaveAttribute('aria-checked', 'mixed');
    await search.fill('Alpha');
    await search.evaluate(el => el.setSelectionRange(1, 3));
    const input = await search.elementHandle();
    const modes = ['inline', 'popover', 'drawer', 'split', 'inline'];
    for (const mode of modes) {
      await set(mode);
      assert(await input.evaluate(el => el === document.activeElement), 'same search must retain focus in ' + mode);
      assert.deepEqual(await search.evaluate(el => [el.value, el.selectionStart, el.selectionEnd]), ['Alpha', 1, 3]);
      await expect(dialog.getByRole('checkbox', { name: 'Alpha' })).toBeChecked();
      assert(await all.evaluate(el => el.indeterminate));
    }
    assert.deepEqual(calls, [], 'preview and rollback never apply the source draft');
    await apply.focus();
    await page.keyboard.press('Tab');
    assert(!await dialog.evaluate(el => el.contains(document.activeElement)), 'inline navigation may leave');
    await dialog.locator(action('filter-unread')).click();
    await expect(count).toHaveText('70');
    await dialog.locator(action('toggle-archived')).check();
    await expect(dialog.locator(action('toggle-archived'))).toBeChecked();
    await dialog.locator(action('cancel-source-filter')).click();
    await expect(trigger).toBeFocused();
    await expect(count).toHaveText('70');
    await trigger.click();
    await expect(search).toHaveValue('');
    await expect(all).toBeChecked();
    await expect(dialog.locator(action('filter-unread'))).toHaveAttribute('aria-pressed','true');
    await expect(dialog.locator(action('toggle-archived'))).toBeChecked();
    await dialog.locator(action('filter-unread')).click();
    await expect(count).toHaveText('72');
    await set('drawer');
    await apply.focus();
    await page.keyboard.press('Tab');
    await expect(dialog.locator(action('close-source-filter'))).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(apply).toBeFocused();
    await all.uncheck();
    await dialog.getByRole('checkbox', { name: 'Alpha' }).check();
    await apply.click();
    await expect(trigger).toBeFocused();
    await expect(count).toHaveText('12');
    assert.deepEqual([...new Set((await page.locator('[data-slot=entry-card-source]').allTextContents())
      .map(x => x.trim()))], ['Alpha']);
    await trigger.click();
    await page.mouse.click(10, 20);
    await expect(dialog).toHaveCount(0);
    await expect(trigger).toBeFocused();
    await expect(count).toHaveText('12');
    await style.evaluate(el => el.remove());
    await expect(page.locator(action('open-source-filter'))).toBeVisible();
    await expect(page.locator(action('toggle-entry-options'))).toBeVisible();
    assert.equal(calls.length, 4, 'two read toggles, archive and one source apply');
    return { modes, queries: calls.length, apply: 'Alpha', rows: 12 };
  } finally {
    page.off('request', record);
  }
};

module.exports.quick = async function quickFilters(page) {
  await seed(page, ({ core, entry_flags }) => {
    core.settings.custom_css = '[data-page=entries]{--rssr-filters:popover;--rssr-quick-filters:unread-starred}';
    for (const row of entry_flags.entries) {
      if (row.id === 72 || row.id === 71) {
        row.is_starred = true;
        row.starred_at = '2026-09-03 10:00:00.0 +00:00:00';
      }
      if (row.id === 71) {
        row.is_read = true;
        row.read_at = '2026-09-03 10:00:00.0 +00:00:00';
      }
    }
  });
  const quick = page.locator('[data-layout=entry-quick-filters]');
  const trigger = page.locator(action('toggle-entry-filters'));
  const count = page.locator('[data-slot=entry-visible-count] [data-part=value]');
  const panel = page.locator('[data-dialog=source-filter]');
  const statuses = ['unread', 'starred', 'read', 'unstarred'];
  const button = name => page.locator(action('filter-' + name));
  await expect(trigger).toBeVisible();
  await expect(quick.locator('button')).toHaveCount(2);
  await button('unread').tap();
  await expect(count).toHaveText('71');
  await button('starred').tap();
  await expect(count).toHaveText('1');
  await trigger.tap();
  await expect(panel.locator('[data-layout=entry-filter-panel]')).toBeVisible();
  for (const [i, name] of statuses.entries()) {
    await expect(button(name)).toHaveCount(1);
    await expect(panel.locator(action('filter-' + name))).toHaveCount(Number(i >= 2));
  }
  await panel.locator(action('toggle-all-sources')).uncheck();
  await button('read').click();
  await expect(count).toHaveText('1');
  await expect(page.locator('[data-layout=entry-card]')).toHaveAttribute('data-position-entry', '71');
  await button('unstarred').click();
  await expect(count).toHaveText('0');
  await page.keyboard.press('Escape');
  await expect(trigger).toBeFocused();
  for (const name of statuses.slice(0, 2)) await expect(button(name)).toHaveAttribute('aria-pressed', 'false');
  await trigger.click();
  await expect(panel.locator(action('toggle-all-sources'))).toBeChecked();
  for (const name of statuses.slice(2)) await expect(button(name)).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
  return { quick: statuses.slice(0, 2), panel: statuses.slice(2), counts: [71, 1, 1, 0] };
};
