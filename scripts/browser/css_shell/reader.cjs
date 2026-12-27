'use strict';
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');
const { seed, action } = require('./list.cjs');

const reader = '[data-page=reader]';
const rail = '[data-directory-host=reader]';
const nav = '[data-layout=app-nav-shell]';
const card = id => `[data-position-entry="${id}"] [data-slot=entry-card-title]`;
const leaf = id => rail + ` [data-directory-level=article][data-directory-anchor=entry-card-${id}]`;
const article = (page, id) => page.locator(`${reader}[data-position-key="reader:${id}"][data-position-ready=true]`);
const setDirectory = (page, mode) => page.addStyleTag({
  content: `[data-page=reader]{ --rssr-directory:${mode}; }`,
});
const settled = page => page.evaluate(() => window.__rssrEntryDirectoryTracker.whenSettled());

function observeQueries(page) {
  const queries = [];
  const record = request => {
    const url = new URL(request.url());
    if (url.pathname === '/api/v1/entries') queries.push(JSON.parse(url.searchParams.get('query')));
  };
  page.on('request', record);
  return { queries, stop: () => page.off('request', record) };
}

async function ready(page, id) {
  const current = article(page, id);
  await expect(current).toBeVisible();
  await expect(current.locator('[data-slot=reader-title]')).toContainText('Directory ' + id);
}

async function active(page, id) {
  await ready(page, id);
  await expect(page.locator(leaf(id))).toHaveAttribute('data-active', 'true');
  await expect(page.locator(rail + ' [data-directory-level=article][data-active=true]')).toHaveCount(1);
  await expect(page.locator(leaf(id))).toHaveAccessibleName(new RegExp('阅读文章：Directory ' + id));
  await expect(page.locator(leaf(id))).toHaveAttribute('data-nav', 'reader');
  await settled(page);
}

async function readerOptIn(page) {
  await page.setViewportSize({ width: 1200, height: 936 });
  await seed(page, ({ entry_content }) => {
    entry_content.entries[0].content_html = '<p>Reading body</p>'.repeat(100);
  });
  const { queries, stop } = observeQueries(page);
  const section = page.locator(reader);
  try {
    await page.locator(card(72)).click();
    await ready(page, 72);
    const noDirectory = async () => {
      await expect(page.locator('[data-directory-controller], [data-directory-consumer]')).toHaveCount(0);
      await page.waitForFunction(() => !window.__rssrEntryDirectoryTracker);
    };
    await expect(section).toHaveAttribute('data-directory-placement', 'off');
    await expect(page.locator(action('open-directory'))).toHaveCount(0);
    await noDirectory();
    const style = await setDirectory(page, 'drawer');
    await expect(section).toHaveAttribute('data-directory-placement', 'drawer');
    await noDirectory();
    const defaultLoads = queries.length;
    assert.equal(defaultLoads, 0, 'ordinary readers and unopened drawers must not list entries');
    await page.locator(action('open-directory')).click();
    await expect(page.locator('#directory-dialog:modal')).toBeVisible();
    await active(page, 72);
    await expect(page.locator('[data-slot=directory-scope]')).toContainText('进入阅读时');
    const drawerLoads = queries.length - defaultLoads;
    assert.equal(drawerLoads, 1);
    await page.keyboard.press('Escape');
    await noDirectory();
    await expect(page.locator(action('open-directory'))).toBeFocused();
    await style.evaluate(el => { el.textContent = '[data-page=reader]{--rssr-directory:rail}'; });
    await active(page, 72);
    const railLoads = queries.length - defaultLoads - drawerLoads;
    assert.equal(railLoads, 1);
    const currentBranch = page.locator(rail + ' [data-directory-kind=item][data-active=true]');
    await currentBranch.focus();
    const writes = [];
    const record = request => {
      const path = new URL(request.url()).pathname;
      if (path.startsWith('/api/v1/entries/') && request.method() !== 'GET') writes.push(path);
    };
    page.on('request', record);
    try {
      for (const key of ['m', 'f', 'j', 'ArrowRight']) await page.keyboard.press(key);
      await settled(page);
      await ready(page, 72);
      await expect(currentBranch).toBeFocused();
      await expect(page.locator(action('mark-read'))).toHaveAttribute('aria-pressed', 'false');
      await expect(page.locator(action('toggle-starred'))).toHaveAttribute('aria-pressed', 'false');
      assert.deepEqual(writes, []);
    } finally {
      page.off('request', record);
    }
    await currentBranch.click();
    await expect(currentBranch).toHaveAttribute('aria-expanded', 'false');
    await expect(page.locator(rail)).toHaveAttribute('data-directory-mode', 'manual');
    await page.mouse.move(425, 410);
    await page.mouse.wheel(0, 460);
    await page.waitForFunction(() => scrollY > 200);
    await settled(page);
    await expect(currentBranch).toHaveAttribute('aria-expanded', 'false');
    await expect(page.locator(rail)).toHaveAttribute('data-directory-mode', 'manual');
    await currentBranch.click();
    await page.locator(leaf(71)).click();
    await active(page, 71);
    await expect(page.locator(rail)).toHaveAttribute('data-directory-mode', 'follow');
    assert.equal(queries.length, 2, 'switching within the same scope reuses the directory');
    await page.keyboard.press('Tab');
    await style.evaluate(el => el.remove());
    await noDirectory();
    await expect(section).toHaveAttribute('data-directory-placement', 'off');
    await expect(page.locator(nav)).toHaveCount(1);
    return { queries, defaultLoads, drawerLoads, railLoads, articles: [72, 71] };
  } finally {
    stop();
  }
}

async function choose(page, names) {
  await page.locator(action('open-source-filter')).click();
  await page.locator('#source-filter-all').uncheck();
  for (const name of names) await page.getByRole('checkbox', { name, exact: true }).check();
  await page.locator(action('apply-source-filter')).click();
}

async function readerScope(page) {
  const { queries, stop } = observeQueries(page);
  try {
    await seed(page);
    await setDirectory(page, 'rail');
    await page.locator(action('group-by-source')).click();
    await choose(page, ['Alpha', 'Charlie']);
    await expect(page.locator(card(72))).toHaveAttribute('href', '/entries/72/from/1.3');
    await page.locator(action('filter-unread')).click();
    await expect(page.locator(action('filter-unread'))).toHaveAttribute('aria-pressed', 'true');
    await page.locator(action('toggle-search')).click();
    await page.locator('[data-field=entry-search]').fill('09/02');
    await page.keyboard.press('Escape');
    await expect(page.locator('[data-slot=entry-visible-count] [data-part=value]')).toHaveText('2');
    const accepted = queries.at(-1);
    assert.deepEqual(accepted.feed_ids, [1, 3]);
    assert.equal(accepted.search_title, '09/02');
    assert.equal(accepted.read_filter, 'unread_only');
    // Start replacing the title filter, leave the old cards interactive,
    // then click before even the real list response can be delivered.
    let pending;
    await page.route('**/api/v1/entries?*', route => { pending = route; }, { times: 1 });
    await page.locator(action('toggle-search')).click();
    await page.locator('[data-field=entry-search]').fill('Bravo');
    await expect.poll(() => Boolean(pending)).toBe(true);
    try {
      await page.keyboard.press('Escape');
      await page.locator(card(72)).click();
      await active(page, 72);
      await expect(page.locator(rail + ' [data-directory-level=source]')).toHaveCount(2);
      assert.deepEqual(queries.at(-1), accepted, 'including the exact archive cutoff and title');
    } finally {
      await pending.continue();
    }
    const count = queries.length;
    const other = page.locator(rail + ' [data-directory-level=source]').filter({ hasText: 'Charlie' });
    await other.click();
    await page.locator(rail + ' [data-directory-kind=item]').last().click();
    await page.locator(leaf(70)).click();
    await active(page, 70);
    await expect(page).toHaveURL(fixture.origin + '/entries/70/from/1.3');
    await page.locator('[data-nav=next-unread-entry]').click();
    await ready(page, 66);
    await expect(page.locator(rail + ' [data-active=true]')).toHaveCount(0);
    assert.equal(queries.length, count, 'in-scope navigation is independent of the title filter');
    await page.locator(action('toggle-search')).click();
    await page.locator('[data-field=entry-search]').fill('');
    await page.keyboard.press('Escape');
    return { accepted, switchTo: 70, outsideDirectory: 66, reused: true };
  } finally {
    stop();
  }
}

async function coldRoutes(page) {
  await seed(page);
  const { queries, stop } = observeQueries(page);
  const paths = [];
  try {
    for (const [path, sources] of [
      ['/entries/72', null], ['/entries/72/from/1', [1]], ['/entries/72/from/1.3', [1, 3]],
      ['/entries/72/from/2', [2]], ['/entries/72/from/none', []], ['/entries/72/from/99999', [99999]],
    ]) {
      const count = queries.length;
      await page.goto(fixture.origin + path);
      await ready(page, 72);
      await setDirectory(page, 'rail');
      await expect(page.locator('[data-slot=directory-scope]')).toContainText('按阅读链接重建');
      if (!sources || sources.includes(1)) {
        await active(page, 72);
        await expect(page.locator(rail + ' [data-directory-level=article]')).toHaveCount(sources?.length ?? 6);
      } else {
        if (sources.includes(2)) {
          await expect(page.locator(rail + ' [data-directory-kind=group]').first()).toBeVisible();
        } else {
          await expect(page.locator('[data-slot=directory-status]')).toHaveAttribute('data-state', 'empty');
        }
        await expect(page.locator(rail + ' [data-active=true]')).toHaveCount(0);
      }
      assert.equal(queries.length - count, sources?.length === 0 ? 0 : 1, path);
      if (queries.length !== count) {
        const query = queries.at(-1);
        assert.deepEqual(query.feed_ids, sources);
        assert.equal(query.search_title, null);
        assert.equal(query.read_filter, 'all');
        assert.equal(query.starred_filter, 'all');
        assert.equal(query.archive_filter.type, 'exclude_archived');
      }
      paths.push({ path, loads: queries.length - count });
    }
    return paths;
  } finally {
    stop();
  }
}

// The new rows and the preference save travel independently. A PATCH
// completing after navigation legitimately triggers a library reread.
async function selectReaderFilter(page, starred = false) {
  const patch = starred ? { starred_filter: 'starred_only' } : { read_filter: 'unread_only' };
  const [save, rows] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/workspace' && r.request().method() === 'PATCH'),
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/entries'),
    page.locator(action(starred ? 'filter-starred' : 'filter-unread')).click(),
  ]);
  assert.deepEqual(save.request().postDataJSON(), patch);
  for (const response of [save, rows]) {
    assert(response.ok());
    assert.equal(await response.finished(), null);
  }
  const query = JSON.parse(new URL(rows.url()).searchParams.get('query'));
  for (const [key, value] of Object.entries(patch)) assert.equal(query[key], value);
}

async function readerWrites(page) {
  const results = [];
  for (const starred of [false, true]) {
    await seed(page, ({ entry_flags }) => {
      if (!starred) return;
      const row = entry_flags.entries.find(row => row.id === 72);
      row.is_starred = true;
      row.starred_at = '2026-09-03 10:00:00.0 +00:00:00';
    });
    await setDirectory(page, 'rail');
    await selectReaderFilter(page, starred);
    if (starred) await expect(page.locator('[data-slot=entry-visible-count] [data-part=value]')).toHaveText('1');
    await page.locator(card(72)).click();
    await active(page, 72);
    const { queries, stop } = observeQueries(page);
    const mark = page.locator(action('mark-read'));
    const star = page.locator(action('toggle-starred'));
    const [related, unrelated] = starred ? [star, mark] : [mark, star];
    try {
      await unrelated.click();
      await expect(unrelated).toHaveAttribute('aria-pressed', 'true');
      await settled(page);
      assert.equal(queries.length, 0, 'the changed flag is not a filter');
      await related.click();
      await expect(related).toHaveAttribute('aria-pressed', String(!starred));
      if (starred) {
        await expect(page.locator('[data-slot=directory-status]')).toHaveAttribute('data-state', 'empty');
      } else {
        await expect(page.locator(rail + ' [data-directory-kind=group]').first()).toBeVisible();
      }
      await expect(page.locator(rail + ' [data-active=true]')).toHaveCount(0);
      await expect(page.locator(rail)).toHaveAttribute('data-directory-current-leaf', '');
      await ready(page, 72);
      await related.click();
      await expect(related).toHaveAttribute('aria-pressed', String(starred));
      await active(page, 72);
      assert.equal(queries.length, 2);
      assert.deepEqual(queries[0], queries[1]);
      results.push({ filter: starred ? 'starred' : 'unread', active: [72, null, 72], queries: queries.length });
    } finally {
      stop();
    }
  }
  return results;
}

async function latePreference(page) {
  await seed(page);
  await setDirectory(page, 'rail');
  // Keep the actual write on the server, but release its receipt only
  // after the reader owns its directory. No timer chooses the order.
  let save;
  await page.route('**/api/v1/workspace', async route => {
    save = { route, response: await route.fetch() };
  }, { times: 1 });
  await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/entries'),
    page.locator(action('filter-unread')).click(),
  ]);
  await expect.poll(() => !!save).toBe(true);
  const { queries, stop } = observeQueries(page);
  try {
    assert(save.response.ok());
    assert.deepEqual(save.route.request().postDataJSON(), { read_filter: 'unread_only' });
    await page.locator(card(72)).click();
    await active(page, 72);
    assert.equal(queries.length, 1);
    const receipt = save;
    save = null;
    const [reload] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/entries'),
      receipt.route.fulfill({ response: receipt.response }),
    ]);
    assert(reload.ok());
    assert.equal(await reload.finished(), null);
    await active(page, 72);
    assert.equal(queries.length, 2);
    assert.equal(queries[0].read_filter, 'unread_only');
    assert.deepEqual(queries[1], queries[0]);
    return { entry: 72, filter: queries[0].read_filter, loads: queries.length };
  } finally {
    stop();
    if (save) await save.route.fulfill({ response: save.response });
  }
}

async function lateDirectory(page) {
  await seed(page);
  await setDirectory(page, 'rail');
  await selectReaderFilter(page);
  const open = async id => { await page.locator(card(id)).click(); await ready(page, id); };
  const back = async () => {
    await page.locator('[data-nav=back]').click();
    await expect(page.locator(card(72))).toBeVisible();
  };
  // Hold the real first A response before the browser sees it. While away,
  // change the library and revisit the very same reader ID and query.
  let old;
  await page.route('**/api/v1/entries?*', async route => {
    const response = await route.fetch();
    old = { route, response };
  }, { times: 1 });
  await open(72);
  await expect.poll(() => !!old).toBe(true);
  try {
    assert.equal(old.response.status(), 200);
    const result = await old.response.json();
    assert(result.entries.some(item => item.id === 71));
    await expect(page.locator('[data-slot=directory-status]')).toHaveAttribute('data-state', 'pending');
    await back();
    await page.locator('[data-position-entry="71"] ' + action('mark-read')).click();
    await expect(page.locator(card(71))).toHaveCount(0);
    await open(70);
    await active(page, 70);
    await back();
    await open(72);
    await active(page, 72);
    await expect(page.locator(leaf(71))).toHaveCount(0);
  } finally {
    await old.route.fulfill({ response: old.response });
  }
  await settled(page);
  await active(page, 72);
  await expect(page.locator(leaf(71))).toHaveCount(0);
  await expect(page.locator(rail + ' [data-directory-level=article]')).toHaveCount(5);
  return { opened: [72, 70, 72], staleResponseContained: 71, finalGroupSize: 5 };
}

async function directoryFailure(page) {
  await seed(page);
  const style = await setDirectory(page, 'rail');
  await selectReaderFilter(page);
  await page.locator(card(72)).click();
  await active(page, 72);
  const { queries, stop } = observeQueries(page);
  try {
    // Corrupt only the new directory response. Keep the server headers, the
    // successful write and the real article available to the browser.
    await page.route('**/api/v1/entries?*', async route => {
      const response = await route.fetch();
      await route.fulfill({ response, json: {} });
    }, { times: 1 });
    await page.locator(action('mark-read')).click();
    await expect(page.locator(action('mark-read'))).toHaveAttribute('aria-pressed', 'true');
    const error = page.locator(rail + ' [role=alert][data-slot=directory-status]');
    await expect(error).toHaveAttribute('data-state', 'error');
    await expect(error).not.toBeEmpty();
    await expect(page.locator(rail + ' [data-directory-level]')).toHaveCount(0);
    for (const part of ['group', 'item', 'leaf']) {
      await expect(page.locator(rail)).toHaveAttribute('data-directory-current-' + part, '');
    }
    await ready(page, 72);
    await style.evaluate(el => el.remove());
    await expect(page.locator(rail)).toHaveCount(0);
    await setDirectory(page, 'rail');
    await expect(page.locator(rail + ' [data-directory-kind=group]').first()).toBeVisible();
    await expect(error).toHaveCount(0);
    await expect(page.locator(rail + ' [data-active=true]')).toHaveCount(0);
    await ready(page, 72);
    assert.equal(queries.length, 2);
    return { failedDirectory: true, retainedReader: 72, reopened: true };
  } finally {
    stop();
  }
}

async function virtualReader(page) {
  const url = new URL('/__codex/setup-local-auth', fixture.origin);
  url.search = new URLSearchParams({ seed: 'directory-window', workspace: 'true', group: 'time', next: '/entries/1' });
  await page.goto(url.href);
  await expect(article(page, 1)).toBeVisible();
  await setDirectory(page, 'rail');
  const end = page.locator(leaf(1));
  await expect(end).toHaveAttribute('data-active', 'true');
  await expect(end).toHaveAttribute('data-directory-page', '12');
  await expect(end).toHaveAttribute('data-virtual-index', '599');
  await settled(page);
  const geometry = await end.evaluate(el => {
    const rail = el.closest('[data-directory-consumer]');
    const heading = rail.querySelector('[data-layout=entry-directory-header]').getBoundingClientRect();
    const row = el.getBoundingClientRect();
    return { above: row.top - heading.bottom, below: rail.getBoundingClientRect().bottom - row.bottom,
      mounted: rail.querySelectorAll('[data-directory-level=article]').length };
  });
  assert(geometry.mounted > 0 && geometry.mounted < 80, JSON.stringify(geometry));
  assert(geometry.above >= -1 && geometry.below >= -1, JSON.stringify(geometry));
  const previous = page.locator(leaf(2));
  await previous.press('Enter');
  await expect(article(page, 2)).toBeVisible();
  await expect(previous).toHaveAttribute('data-active', 'true');
  await expect(page.locator(rail)).toHaveAttribute('data-directory-mode', 'follow');
  await settled(page);
  const scroller = page.locator(rail);
  const start = await scroller.evaluate(el => el.scrollTop);
  const box = await scroller.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -1600);
  await expect(scroller).toHaveAttribute('data-directory-mode', 'manual');
  await expect.poll(() => scroller.evaluate(el => el.scrollTop)).toBeLessThan(start - 600);
  await settled(page);
  const endScroll = await scroller.evaluate(el => el.scrollTop);
  assert(endScroll < start - 600, 'a later measurement must respect manual scrolling');
  await expect(article(page, 2)).toBeVisible();
  return { ...geometry, start, endScroll };
}

module.exports = { readerOptIn, readerScope, coldRoutes, readerWrites, latePreference, lateDirectory, directoryFailure, virtualReader };
