// Same-path baseline/candidate acceptance for Entries request lifecycle extraction.
// Uses the real Web build and same-origin server with an isolated fixture library.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');
const { expect } = require('playwright/test');
const fixture = require('./directory_fixture.cjs');
const workspace = require('./rssr_workspace_acceptance.cjs');

const rows = '[data-layout="entry-card"]';
const action = name => `[data-action="${name}"]`;
const ready = page => page.locator('[data-page="entries"][data-position-ready="true"]').waitFor();

async function statusFilterButtons(page) {
  await workspace.seed(page, fixture.origin);
  const group = page.getByRole('group', { name: '文章状态筛选' });
  const button = name => group.getByRole('button', { name, exact: true });
  for (const [clicked, active] of [
    ['仅已读', ['仅已读']],
    ['仅收藏', ['仅已读', '仅收藏']],
    ['仅未读', ['仅未读', '仅收藏']],
    ['仅未收藏', ['仅未读', '仅未收藏']],
    ['仅未读', ['仅未收藏']],
    ['仅未收藏', []],
  ]) {
    await button(clicked).click();
    await expect(group.locator('button[aria-pressed="true"]')).toHaveCount(active.length);
    for (const label of active) await expect(button(label)).toHaveAttribute('aria-pressed', 'true');
  }
}

async function removedSourceScope(page, width) {
  await page.setViewportSize({ width, height: 844 });
  await workspace.seed(page, fixture.origin, { recentEntries: true });
  const scopes = [];
  const clickAndCheckScope = async (control, expected) => {
    const [request] = await Promise.all([
      page.waitForRequest(req => req.method() === 'GET' && new URL(req.url()).pathname === '/api/v1/entries'),
      control.click(),
    ]);
    const { feed_id, feed_ids } = JSON.parse(new URL(request.url()).searchParams.get('query'));
    assert.deepEqual({ feed_id, feed_ids }, expected);
    scopes.push({ feed_id, feed_ids });
  };
  const summary = page.locator('[data-slot="entry-filter-summary-text"]');
  const count = page.locator('.entries-count');
  const feeds = page.locator('[data-nav="feeds"]').first();
  const empty = page.locator('[data-layout="entries-page-state"][data-state="empty"]');
  const missing = { feed_id: null, feed_ids: [] };

  await page.locator(action('open-source-filter')).click();
  const chooser = page.locator('#source-filter-dialog');
  await chooser.getByRole('checkbox', { name: '全部来源', exact: true }).uncheck();
  await chooser.getByRole('checkbox', { name: 'Alpha', exact: true }).check();
  await clickAndCheckScope(chooser.locator(action('apply-source-filter')), { feed_id: null, feed_ids: [1] });
  await expect(summary).toHaveText('来源：Alpha');
  await expect(count).toHaveText('12 篇');

  await feeds.click();
  const alpha = page.locator('[data-feed-id="1"]');
  await alpha.locator(action('remove-feed')).click();
  await expect(alpha).toHaveAttribute('data-state', 'confirm');
  await alpha.locator(action('remove-feed')).click();
  await expect(alpha).toHaveCount(0);
  await clickAndCheckScope(page.locator(action('activate-home')).first(), missing);
  await expect(empty).toContainText('所选来源都已删除，可清除筛选后查看全部文章。');
  await expect(summary).toHaveText('来源：1 个订阅');
  await expect(page.locator(rows)).toHaveCount(0);

  await feeds.click();
  await clickAndCheckScope(page.locator('[data-feed-id="2"] [data-nav="feed-entries"]'), { feed_id: 2, feed_ids: null });
  await expect(count).toHaveText('12 篇');
  await expect(page.locator(rows + ' [data-slot="entry-card-meta"]').first()).toContainText('Bravo · ');
  await expect(summary).toHaveCount(0);

  await clickAndCheckScope(page.locator('[data-layout="entries-page-backlink"] [data-nav="entries"]'), missing);
  await expect(empty).toContainText('所选来源都已删除，可清除筛选后查看全部文章。');
  await clickAndCheckScope(empty.locator(action('clear-entry-filters')), { feed_id: null, feed_ids: null });
  await expect(count).toHaveText('60 篇');
  await expect(summary).toHaveCount(0);
  await expect(empty).toHaveCount(0);
  return { width, scopes };
}

async function searchRefreshReturn(page, width) {
  await page.setViewportSize({ width, height: 844 });
  await workspace.seed(page, fixture.origin);
  const title = await page.locator(`${rows} [data-slot="entry-card-title"]`).first().innerText();
  const firstCheckbox = page.locator(`${rows} ${action('select-entry')}`).first();
  const selected = page.locator(`${rows}[data-selected="true"]`);
  await page.locator(action('entry-page-next')).click();
  await page.waitForFunction(() => document.querySelector('[data-page="entries"]').dataset.positionPage === '2');
  await firstCheckbox.check();
  await page.locator(action('toggle-search')).click();
  const search = page.locator('[data-field="entry-search"]');
  // Every fixture title contains Directory. Returning to page one must be due to
  // the changed search scope, even when all pages are still available.
  await search.fill('Directory');
  await page.waitForFunction(() => document.querySelector('[data-page="entries"]').dataset.positionPage === '1');
  assert.equal(await page.locator(action('entry-page-next')).isEnabled(), true);
  assert.equal(await selected.count(), 0);
  await firstCheckbox.check();
  await search.fill(title);
  await page.waitForFunction(() => document.querySelectorAll('[data-layout="entry-card"]').length === 1);
  assert.equal(await page.locator(`${rows} [data-slot="entry-card-title"]`).innerText(), title);
  assert.equal(await selected.count(), 0, 'a changed search clears the selection even when the row stays on the same page');
  await search.fill('no matching lifecycle article');
  await page.waitForFunction(() => document.querySelectorAll('[data-layout="entry-card"]').length === 0);
  const empty = page.locator('[data-layout="entries-page-state"][data-state="empty"]');
  await expect(empty).toContainText('当前筛选没有匹配的文章，可清除筛选后查看。');
  await expect(empty.locator(action('clear-entry-filters'))).toBeVisible();
  await expect(page.locator('[data-slot="entry-filter-summary-text"]')).toHaveText('标题：no matching lifecycle article');
  await search.fill(title);
  await page.waitForFunction(() => document.querySelectorAll('[data-layout="entry-card"]').length === 1);
  assert.equal(await page.locator(`${rows} [data-slot="entry-card-title"]`).innerText(), title);
  // Queue several scopes, then require the latest complete list.
  await search.fill('no matching lifecycle article');
  await search.fill(title);
  await search.fill('');
  await page.waitForFunction(() => document.querySelectorAll('[data-layout="entry-card"]').length === 8);
  await search.press('Escape');

  const feedRequested = page.waitForRequest(request => request.method() === 'POST' && new URL(request.url()).pathname === '/api/v1/jobs/refresh-all');
  await page.locator(action('activate-home')).click();
  await feedRequested;
  await page.waitForFunction(() => ['finished', 'error'].includes(document.querySelector('[data-slot="manual-refresh-status"]').dataset.state));
  await ready(page);
  assert.equal(await page.locator(rows).count(), 8, 'refresh retains the query scope');
  await firstCheckbox.check();
  await expect(page.locator(action('select-current-page'))).toHaveAttribute('aria-checked', 'mixed');
  await page.locator(action('entry-page-next')).click();
  await page.waitForFunction(() => document.querySelector('[data-page="entries"]').dataset.positionPage === '2');
  await expect(selected).toHaveCount(0);
  await expect(page.locator(action('select-current-page'))).toHaveAttribute('aria-checked', 'false');
  const expected = await page.locator(rows).evaluateAll(items => items.map(item => item.dataset.positionEntry));
  const anchorId = expected.at(-2);
  const card = page.locator(`#entry-card-${anchorId}`);
  const link = card.locator('[data-slot="entry-card-title"]');
  await link.scrollIntoViewIfNeeded();
  // Measure in the click itself so automatic scrolling by the browser is included.
  await card.evaluate(element => element.addEventListener('click', () => {
    window.listDeparture = { top: element.getBoundingClientRect().top, y: scrollY };
  }, { capture: true, once: true }));
  await link.click();
  await page.locator('[data-page="reader"][data-position-ready="true"]').waitFor();
  const departure = await page.evaluate(() => window.listDeparture);
  await page.locator('[data-nav="back"]').click();
  await ready(page);
  await page.waitForFunction(() => document.querySelector('[data-page="entries"]').dataset.positionPage === '2');
  assert.deepEqual(await page.locator(rows).evaluateAll(items => items.map(item => item.dataset.positionEntry)), expected);
  // At the top the saved position deliberately has no article anchor.
  if (departure.y > 0) {
    await expect(card).toHaveAttribute('data-return-highlight', 'true');
  } else {
    await expect(page.locator('[data-return-highlight="true"]')).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => scrollY)).toBe(0);
  }
  const returnTop = () => card.evaluate(element => element.getBoundingClientRect().top);
  await expect.poll(async () => Math.abs(await returnTop() - departure.top)).toBeLessThan(3);
  return { width, restoredPage: 2, entryIds: expected, anchorId, departure, returnTop: await returnTop() };
}

(async () => {
  const repo = path.resolve(__dirname, '../..');
  const output = path.resolve(process.env.ARTIFACT_DIR || 'target/entries-lifecycle-20261027/acceptance');
  await fs.mkdir(output, { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROME_BIN, channel: process.env.CHROME_BIN ? undefined : 'chrome', headless: true });
  const context = await browser.newContext({ viewport: { width: 1536, height: 864 } });
  await fixture.install(context, repo);
  const page = await context.newPage();
  page.setDefaultTimeout(15000);
  const results = [], pageErrors = [], consoleErrors = [], expectedConsoleErrors = [];
  let currentScenario;
  let status = 'failed';
  page.on('pageerror', error => pageErrors.push(error.message));
  page.on('console', message => {
    if (message.type() !== 'error') return;
    const record = {text:message.text(), url:message.location().url};
    if (currentScenario === 'pendingWrites' && record.url === fixture.origin + '/api/v1/entries/72/read'
        && record.text === 'Failed to load resource: the server responded with a status of 503 (Service Unavailable)') {
      expectedConsoleErrors.push(record);
    } else consoleErrors.push(record);
  });
  const scenario = async (name, run) => {
    currentScenario = name;
    console.log('START ' + name);
    try {
      const evidence = await run();
      results.push({ name, pass: true, evidence });
      console.log('PASS ' + name);
    } catch (error) {
      results.push({ name, pass: false, error: String(error) });
      await page.screenshot({ path: path.join(output, 'failure.png') });
      throw error;
    }
  };
  try {
    await workspace.seed(page, fixture.origin);
    for (const [name, width, height] of [['desktop', 1536, 864], ['mobile', 390, 844]]) {
      await page.setViewportSize({ width, height });
      await page.evaluate(async () => {
        await document.fonts.ready;
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      });
      await page.screenshot({ path: path.join(output, name + '.png'), animations: 'disabled', caret: 'hide' });
    }
    await page.setViewportSize({ width: 1536, height: 864 });
    for (const name of ['selection', 'sources', 'queryStability', 'pendingWrites', 'preferenceOrdering', 'sourceIdentity']) {
      await scenario(name, () => workspace[name](page));
    }
    await scenario('status-filter-buttons', () => statusFilterButtons(page));
    for (const width of [1536, 390]) {
      await scenario('search-refresh-return-' + width, () => searchRefreshReturn(page, width));
      await scenario('removed-source-scope-' + width, () => removedSourceScope(page, width));
    }
    assert.deepEqual(pageErrors, [], 'no uncaught page errors');
    assert.deepEqual(consoleErrors, [], 'no unexpected console errors');
    assert.equal(expectedConsoleErrors.length, 1, 'the one explicitly refused write is recorded');
    status = 'passed';
    console.log(JSON.stringify({ passed: results.length, pageErrors, consoleErrors }));
  } finally {
    await fs.writeFile(path.join(output, 'acceptance.json'), JSON.stringify({ suite: 'entries_lifecycle', serverBuild: fixture.get(page).server.buildId, status, results, pageErrors, consoleErrors, expectedConsoleErrors }, null, 2));
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
