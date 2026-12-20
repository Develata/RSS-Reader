// Real subscription, deletion and configuration exchange through the Feeds page.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const fixture = require('./directory_fixture.cjs');
const { openSeed: seed } = fixture;
const action = name => '[data-action="' + name + '"]';
const field = name => '[data-field="' + name + '"]';

async function discovery(page) {
  await seed(page, 'directory-contract', '/feeds');
  const url = fixture.get(page).feeds.base + '/discover/two-feeds.html';
  const cards = page.locator('[data-layout="feed-card"]');
  await expect(cards.first()).toBeVisible();
  const initial = await cards.count();
  const input = page.locator('#feed-url-input');
  const candidate = page.locator(action('select-feed-candidate'));
  await input.fill(url);
  await page.locator(action('add-feed')).click();
  await expect(candidate).toHaveCount(2);
  await expect(page.getByText('发现多个订阅，请选择一个地址。')).toBeVisible();
  await page.locator(action('cancel-feed-discovery')).click();
  await expect(candidate).toHaveCount(0); await expect(cards).toHaveCount(initial); await expect(input).toHaveValue(url);
  await page.locator(action('add-feed')).click();
  const reviews = candidate.filter({ hasText: '/new/reviews.xml' });
  await reviews.click();
  await expect(candidate).toHaveCount(0); await expect(cards).toHaveCount(initial + 1);
  await expect(page.locator('[data-page="feeds"] [role="status"]').filter({ hasText: '订阅已保存并完成首次刷新。' })).toBeVisible();
  await page.reload();
  await expect(cards.filter({ hasText: '/new/reviews.xml' })).toHaveCount(1);
  await expect(cards.filter({ hasText: '/new/news.xml' })).toHaveCount(0);
}

async function feedRejection(page) {
  await seed(page, 'reader-demo', '/feeds');
  const input = page.locator(field('feed-url-input'));
  const submit = page.locator(action('add-feed'));
  const banner = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  const cards = page.locator('[data-layout="feed-card"]');
  await expect(cards.first()).toBeVisible();
  const initial = await cards.count();
  const fresh = fixture.get(page).feeds.base + '/new/feedback-retry.xml';
  await input.fill('http://');
  await submit.click();
  await expect(banner).toHaveAttribute('data-state', 'error');
  await expect(banner).toContainText('添加订阅失败');
  await expect(input).toHaveValue('http://');
  await expect(cards).toHaveCount(initial);
  await input.fill(fresh); await submit.click();
  await expect(banner).toHaveText('订阅已保存并完成首次刷新。');
  await expect(input).toHaveValue('');
  await input.fill(fresh); await submit.click();
  await expect(banner).toHaveAttribute('data-state', 'error');
  await expect(banner).toContainText('该地址已订阅');
  await expect(input).toHaveValue(fresh);
  await expect(submit).toBeEnabled();
  await page.reload();
  await expect(cards).toHaveCount(initial + 1);
  await expect(page.locator('[data-feed-url="' + fresh + '"]')).toHaveCount(1);
}

async function removeFeed(page) {
  await seed(page, 'directory-contract', '/feeds');
  const snapshot = async () => {
    const response = await page.request.get(fixture.origin + '/api/v1/feeds');
    assert.equal(response.status(), 200);
    return response.json();
  };
  const first = page.locator('[data-layout="feed-card"]').first();
  await expect(first).toBeVisible();
  const before = await snapshot();
  const id = Number(await first.getAttribute('data-feed-id'));
  const feed = before.feeds.find(item => item.id === id);
  assert.ok(feed.entry_count > 0);
  const card = page.locator('[data-feed-id="' + id + '"]');
  const remove = card.locator(action('remove-feed'));
  const banner = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  await remove.click();
  await expect(remove).toHaveAccessibleDescription('将删除「' + feed.title + '」及其本地文章。');
  await card.locator(action('cancel-remove-feed')).click();
  await expect(banner).toHaveText('已取消删除订阅。');
  await expect(remove).toBeFocused();
  assert.deepEqual(await snapshot(), before);
  let release, writes = 0;
  const gate = new Promise(resolve => { release = resolve; });
  const url = fixture.origin + '/api/v1/feeds/' + id;
  const hold = async route => {
    if (route.request().method() === 'DELETE') { writes++; await gate; }
    await route.continue();
  };
  await page.route(url, hold);
  try {
    await remove.click(); await remove.click();
    await expect(remove).toBeDisabled();
    await expect(remove).toHaveAttribute('aria-busy', 'true');
    await expect.poll(() => writes).toBe(1);
    await remove.evaluate(button => button.click());
    release();
    await expect(banner).toHaveText('已删除订阅：' + feed.title);
    await expect(card).toHaveCount(0);
    await page.reload();
    await expect(page.locator('[data-layout="feed-card"]')).toHaveCount(before.feed_count - 1);
    const after = await snapshot();
    assert.equal(writes, 1);
    assert.deepEqual(after.feeds, before.feeds.filter(item => item.id !== id));
    assert.equal(after.entry_count, before.entry_count - feed.entry_count);
  } finally { release(); await page.unrouteAll({ behavior: 'wait' }); }
}

// Use a separate authenticated read so retaining the old DOM cannot mask a partial import.
async function importRecovery(page, format) {
  await seed(page, 'directory-contract', '/feeds', null, ({ core }) => { core.settings.archive_after_months = 120; });
  const banner = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  const read = async resource => {
    const response = await page.request.get(fixture.origin + '/api/v1/' + resource);
    assert.equal(response.status(), 200, resource);
    return response.json();
  };
  const library = () => Promise.all(['feeds', 'settings'].map(read));
  await expect(page.locator('[data-feed-id]').first()).toBeVisible();
  const before = await library();
  const details = () => Promise.all(before[0].feeds.map(feed => read('feeds/' + feed.id)));
  const original = await details();
  const config = format === 'config';
  const input = page.locator(field(format + '-text'));
  const submit = page.locator(action('import-' + format));
  await page.locator(action('export-' + format)).click();
  await expect(input).not.toHaveValue('');
  const exported = await input.inputValue();
  let invalid = config ? '{' : '<opml';
  await input.fill(invalid);
  if (config) {
    await submit.click();
    await expect(submit).toHaveAccessibleName('确认覆盖导入');
    await expect(banner).toContainText('再次点击');
    invalid += ' ';
    await input.fill(invalid);
    await expect(submit).toHaveAccessibleName('导入配置');
    await expect(banner).not.toContainText('再次点击');
    assert.deepEqual(await library(), before, 'editing revoked the confirmation without writing');
    await submit.click();
  }
  await submit.click();
  await expect(banner).toHaveAttribute('data-state', 'error');
  await expect(banner).toContainText(config ? '配置包不是有效的 JSON' : 'OPML 无法解析');
  await expect(input).toHaveValue(invalid);
  assert.deepEqual(await library(), before, format + ' failure changed the library');

  const newUrl = 'https://matrix.example/new.xml';
  const expectedSettings = { ...before[1] };
  if (config) {
    const value = JSON.parse(exported);
    expectedSettings.refresh_interval_minutes += 1;
    value.settings.refresh_interval_minutes = expectedSettings.refresh_interval_minutes;
    await input.fill(JSON.stringify(value));
    await submit.click();
    await expect(banner).toContainText('再次点击');
    assert.deepEqual(await library(), before, 'confirmation alone changed the library');
  } else {
    await input.fill(exported.replace('</body>', '<outline type="rss" text="New feed" xmlUrl="' + newUrl + '"/></body>'));
  }
  await submit.click();
  await expect(banner).toContainText(config ? '配置包已导入' : 'OPML 已导入');
  await expect(banner).toHaveAttribute('data-state', 'info');
  await page.reload();
  await expect(page.locator('[data-feed-id]').first()).toBeVisible();
  const [after, settings] = await library();
  assert.deepEqual(settings, expectedSettings);
  // This seed starts with source titles only. Both exports write the displayed
  // names, and importing them makes those names explicit subscription choices.
  const imported = await details();
  const expectedFeeds = before[0].feeds.map((feed, i) => {
    assert.equal(original[i].custom_title, null);
    assert.equal(original[i].revision, feed.revision);
    const { revision } = imported[i];
    assert.match(revision, /^[0-9a-f]{64}$/);
    assert.notEqual(revision, feed.revision);
    assert.deepEqual(imported[i], { ...original[i], custom_title: feed.title, revision });
    return { ...feed, revision };
  });
  assert.deepEqual(after.feeds.filter(feed => feed.url !== newUrl), expectedFeeds);
  assert.equal(after.feed_count, before[0].feed_count + (config ? 0 : 1), 'persisted subscription count after retry');
  assert.equal(after.entry_count, before[0].entry_count);
  if (!config) await expect(page.locator('[data-feed-url="' + newUrl + '"]')).toHaveCount(1);
}

async function pendingConfigImport(page) {
  await seed(page, 'reader-demo', '/feeds');
  const input = page.locator(field('config-text'));
  const submit = page.locator(action('import-config'));
  const feedback = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  await page.locator(action('export-config')).click();
  await expect(input).not.toHaveValue('');
  const packageToImport = JSON.parse(await input.inputValue());
  packageToImport.settings.refresh_interval_minutes++;
  await input.fill(JSON.stringify(packageToImport));
  await submit.click();
  await expect(submit).toHaveAccessibleName('确认覆盖导入');
  let release, writes = 0;
  const gate = new Promise(resolve => { release = resolve; });
  const endpoint = fixture.origin + '/api/v1/config/json';
  const hold = async route => {
    if (route.request().method() === 'PUT') { writes++; await gate; }
    await route.continue();
  };
  await page.route(endpoint, hold);
  try {
    await submit.click();
    await expect.poll(() => writes).toBe(1);
    await expect(submit).toBeDisabled();
    await expect(submit).toHaveAttribute('aria-busy', 'true');
    await expect(feedback).toContainText('正在导入配置包');
    await input.fill('next draft');
    await expect(submit).toBeDisabled();
    await submit.evaluate(button => button.click());
    release();
    await expect(feedback).toContainText('配置包已导入');
    await expect(submit).toBeEnabled();
    await expect(input).toHaveValue('next draft');
    const saved = await page.request.get(fixture.origin + '/api/v1/settings');
    assert.equal(saved.status(), 200);
    assert.deepEqual(await saved.json(), packageToImport.settings);
    assert.equal(writes, 1);
  } finally { release(); await page.unrouteAll({ behavior: 'wait' }); }
}

module.exports = { discovery, feedRejection, removeFeed, pendingConfigImport,
  configRecovery: page => importRecovery(page, 'config'),
  opmlRecovery: page => importRecovery(page, 'opml'),
};
