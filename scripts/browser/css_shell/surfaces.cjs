'use strict';
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');
const h = require('./hooks.cjs');
const { action, seed } = require('./list.cjs');

module.exports = async function surfaces(page) {
  const coverage = {};
  const each = { each: true, unique: true };
  const unique = { unique: true };
  const check = async (root, parts, options) => {
    const names = await h.check(page, root, parts, options);
    (coverage[root] ||= []).push(...names);
  };
  const goto = url => page.goto(fixture.origin + url);
  const nav = () => check('[data-layout=app-nav-shell]', h.navigation, unique);
  const press = name => page.locator(action(name)).first().click();
  const escape = () => page.keyboard.press('Escape');
  const list = '[data-page=entries]';
  const rail = '[data-layout=entry-directory-rail]';
  await page.setViewportSize({ width: 1200, height: 936 });
  await seed(page);
  await nav();
  await check('[data-layout=app-workspace]', { page: 'entries', layout: 'entry-pagination' }, unique);
  await check(list, h.list);
  await check('[data-layout=entry-pagination]', {
    layout: 'entry-pagination-summary entry-pagination-actions',
    slot: 'entry-page-number entry-page-count entry-pagination-status',
    action: 'entry-page-previous entry-page-next',
  }, unique);
  await check(rail, { ...h.directory, layout: h.directory.layout + ' entry-directory-date-branch',
    nav: 'entry-directory-date entry-directory-month locate-entry' });
  await check('[data-layout=entry-card]', {
    layout: 'entry-card-actions entry-card-copy',
    slot: 'entry-select-hit entry-card-title entry-card-meta entry-card-source entry-card-date entry-card-separator',
    nav: 'reader', action: 'select-entry mark-read toggle-starred',
  }, each);
  await expect(page.locator('[data-layout=entry-card-actions] button[data-slot=entry-card-action]')).toHaveCount(16);
  await check('[data-layout=entry-card-actions] button', {
    part: 'icon text',
  }, each);
  await press('open-source-filter');
  const sources = '[data-layout=workspace-dialog][data-dialog=source-filter]:modal';
  await check(sources, h.dialog, unique);
  await check(sources, h.sources);
  await check('[data-layout=entry-filters-source-chip]', {
    slot: 'entry-filters-source-unread-count source-title', action: 'toggle-source', field: 'entry-source-filter',
  }, each);
  await escape();
  await press('group-by-source');
  await check(rail, {
    action: 'collapse-directory-source expand-directory-source',
    layout: 'entry-directory-grandchildren entry-directory-month-branch',
  });
  await page.locator(action('select-entry')).first().check();
  await check(list, { slot: 'entry-selected-count' }, unique);
  await press('toggle-search');
  await check('[data-layout=app-nav-search]', { slot: 'app-nav-search-input search-label', field: 'entry-search' }, unique);
  await page.locator('[data-field=entry-search]').fill('Directory');
  await escape();
  await goto('/feeds/1/entries');
  await check(list, { layout: 'entries-page-backlink entry-filter-summary',
    nav: 'entries', slot: 'entry-filter-summary-text' }, unique);

  await goto('/feeds');
  await check('[data-page=feeds]', h.feeds);
  await nav();
  await check('[data-layout=stat-card]', { slot: 'stat-card-label stat-card-value' }, each);
  await check('[data-layout=feed-card]', {
    layout: 'feed-card-actions feed-card-meta-group', nav: 'feed-entries', meta: 'counts refresh',
    slot: 'feed-card-title feed-card-url feed-total feed-unread',
    action: 'edit-feed refresh-feed remove-feed',
  }, each);
  await check('[data-layout=feed-card-meta-group]', { slot: 'feed-card-meta' }, { each: true });
  const first = page.locator('[data-layout=feed-card]').first();
  fixture.get(page).feeds.failNext(new URL(await first.locator('[data-slot=feed-card-url]').innerText()).pathname);
  await first.locator(action('refresh-feed')).click();
  await check('[data-slot=feed-card-meta][data-meta=error]', { part: 'label error' }, unique);
  await press('edit-feed');
  const edit = '[data-layout=workspace-dialog][data-dialog=feed-edit][data-presentation=modal]:modal';
  await check(edit, h.dialog, unique);
  await check(edit, h.edit, unique);
  // The occupied-address error is asserted in the workspace editing journey.
  await escape();
  await press('remove-feed');
  await check('[data-layout=feed-card]:has([data-slot=confirm-hint])',
    { slot: 'confirm-hint', action: 'cancel-remove-feed' }, unique);
  await press('cancel-remove-feed');
  await page.locator('[data-field=feed-url-input]').fill(fixture.get(page).feeds.base + '/discover/mixed-titles.html');
  await press('add-feed');
  await check('[data-layout=feed-discovery-candidates]', { action: 'cancel-feed-discovery select-feed-candidate' });
  await check(action('select-feed-candidate'), { slot: 'feed-candidate-url' }, each);
  await expect(page.locator(action('select-feed-candidate'))).toHaveCount(2);
  await expect(page.locator(action('select-feed-candidate') + ' [data-slot=feed-candidate-title]')).toHaveText('News');
  await press('cancel-feed-discovery');

  await goto('/settings');
  await nav();
  await check('[data-page=settings]', h.settings);
  await check('[data-layout=theme-card]', { slot: 'theme-card-swatch theme-card-swatches theme-card-title',
    part: 'help' }, { each: true });
  await check('[data-layout=theme-card][data-theme-preset=none]', { action: 'clear-custom-css' }, unique);
  await check('[data-layout=theme-card][data-theme-preset=amethyst-glass]', { action: 'apply-theme-preset' }, unique);
  for (const name of h.settings.field.split(/\s+/)) {
    const host = name === 'custom-css' ? '[data-layout=theme-lab]' : '[data-slot=settings-form-grid-item]';
    await check(host + '[data-for="' + name + '"]', {
      field: name, part: 'label',
    });
  }
  for (const [field, unit] of [['refresh-interval', '（分钟）'], ['archive-after-months', '（月）']]) {
    const root = '[data-for="' + field + '"]';
    await check(root, { part: 'unit' }, unique);
    await expect(page.locator(root + ' [data-part=unit]')).toHaveText(unit);
  }
  await page.locator('[data-field=entries-page-size]').fill('');
  await check('[data-for=entries-page-size]', { part: 'error' }, unique);
  await page.locator('[data-field=entries-page-size]').fill('8');

  await goto('/entries/66');
  await nav();
  await check('[data-page=reader][data-layout=reader-page]', h.reader);
  await check('[data-slot=reader-meta]', { part: 'label value' }, each);
  await check('[data-layout=reader-bottom-bar]', h.bar, unique);
  await check('[data-layout=reader-bottom-bar] button', {
    slot: 'reader-bottom-bar-icon reader-bottom-bar-label reader-bottom-bar-shortcut',
    part: 'icon text shortcut',
  }, each);
  await check('[data-layout=status-banner]', { slot: 'notice-message' }, each);
  await seed(page, ({ core, entry_content }) => {
    for (const entry of core.entries) {
      entry.summary = 'Only a summary';
      entry.has_content = false;
    }
    entry_content.entries = [];
  });
  await page.locator('[data-slot=entry-card-title]').first().click();
  await check('[data-layout=reader-body]', { slot: 'reader-body-text' }, unique);
  await expect(page.locator('[data-slot=reader-body-text]')).toHaveText('Only a summary');
  await fixture.openSeed(page, 'directory-contract', '/entries', undefined, ({ core, entry_flags, entry_content }) => {
    core.feeds = []; core.entries = []; entry_flags.entries = []; entry_content.entries = [];
  });
  await check(list, { layout: 'entries-page-state', feedback: 'visible' });
  await goto('/feeds');
  await check('[data-page=feeds]', { layout: 'feed-list-state' });
  const selectors = new Set(Object.values(coverage).flat());
  return { distinct: selectors.size, coverage, appearance: await retryAppearance(page) };
};

// The initial read succeeded. Fail only its replacement so that the
// previous theme is retained and the separate retry belongs to this visit.
async function retryAppearance(page) {
  await seed(page);
  const url = fixture.origin + '/api/v1/settings';
  const corrupt = async route => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { unexpected: true } });
  };
  await page.route(url, corrupt, { times: 1 });
  try {
    await page.evaluate(() => window.dispatchEvent(new Event('online')));
    const notice = page.locator('[data-slot=app-notice][data-notice=settings-reread][role=alert]');
    await expect(notice.locator('[data-feedback=visible] [data-slot=notice-message]')).toBeVisible();
    const retry = notice.locator(action('retry-settings-reread'));
    await expect(retry).toBeEnabled();
    const response = page.waitForResponse(r => r.url() === url && r.ok());
    await retry.click();
    await response;
    await expect(notice).toHaveCount(0);
    return { retry: true };
  } finally {
    await page.unroute(url, corrupt);
  }
}
