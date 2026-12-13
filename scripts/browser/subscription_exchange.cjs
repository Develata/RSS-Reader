// Keep the real server behind the gate. Verify both the visible receipt and persisted data.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { origin } = require('./directory_fixture.cjs');

async function heldRequest(page, button, path, method, whileWaiting) {
  const endpoint = origin + '/api/v1/' + path;
  let release, requests = 0;
  const gate = new Promise(resolve => { release = resolve; });
  const hold = async route => {
    if (route.request().method() === method) { requests++; await gate; }
    await route.continue();
  };
  await page.route(endpoint, hold);
  try {
    await button.click();
    await expect.poll(() => requests).toBe(1);
    await expect(button).toBeDisabled();
    await expect(button).toHaveAttribute('aria-busy', 'true');
    await whileWaiting();
    await expect(button).toBeDisabled();
    await button.evaluate(element => element.click());
    release();
    await expect(button).toBeEnabled();
    assert.equal(requests, 1, method + ' ' + path);
  } finally {
    release();
    await page.unroute(endpoint, hold);
  }
}

module.exports = async function subscriptionExchange(page, seed) {
  const action = name => page.locator('[data-action="' + name + '"]');
  const banner = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  const read = async resource => {
    const response = await page.request.get(origin + '/api/v1/' + resource);
    assert.equal(response.status(), 200);
    return response.json();
  };
  await seed(page, origin);
  await page.locator('[data-nav="feeds"]').first().click();
  const first = page.locator('[data-feed-id="1"]');
  const remove = first.locator('[data-action="remove-feed"]');
  await expect(remove).toBeVisible();
  const before = await read('feeds');
  const config = page.locator('#config-text');
  const opml = page.locator('#opml-text');
  await remove.click();
  await expect(remove).toHaveAttribute('data-state', 'confirm');
  await action('import-config').click();
  await expect(remove).toHaveAttribute('data-state', 'idle');
  await expect(banner).toContainText('再次点击');
  await opml.fill('revoke');
  await expect(action('import-config')).toHaveText('导入配置');
  await expect(banner).not.toContainText('再次点击');
  assert.deepEqual(await read('feeds'), before);

  for (const format of ['config', 'opml']) {
    const input = format === 'config' ? config : opml;
    const route = 'config/' + (format === 'config' ? 'json' : 'opml');
    const draft = 'next ' + format;
    await heldRequest(page, action('export-' + format), route, 'GET', () => input.fill(draft));
    await expect(input).toHaveValue(draft);
    await expect(banner).not.toContainText('已导出');
    await action('export-' + format).click();
    await expect(input).not.toHaveValue(draft);
    await expect(banner).toContainText('已导出');
    // Remove the previous success so the next stale export is checked against a fresh prompt.
    await remove.click();
    await first.locator('[data-action="cancel-remove-feed"]').click();
    await expect(banner).toContainText('已取消');
  }

  const data = JSON.parse(await config.inputValue());
  data.settings.refresh_interval_minutes++;
  await config.fill(JSON.stringify(data));
  await action('import-config').click();
  await expect(action('import-config')).toHaveText('确认覆盖导入');
  await heldRequest(page, action('import-config'), 'config/json', 'PUT', async () => {
    await expect(banner).toContainText('正在导入配置包');
    await config.fill('next JSON draft');
  });
  await expect(banner).toContainText('配置包已导入');
  await expect(config).toHaveValue('next JSON draft');
  await expect(action('import-config')).toHaveText('导入配置');
  assert.deepEqual(await read('settings'), data.settings);
  const xml = await opml.inputValue();
  const url = 'https://exchange.example/new.xml';
  await opml.fill(xml.replace('</body>', '<outline type="rss" text="New" xmlUrl="' + url + '"/></body>'));
  await heldRequest(page, action('import-opml'), 'config/opml', 'POST', () => opml.fill('next OPML draft'));
  await expect(banner).toContainText('OPML 已导入');
  await expect(opml).toHaveValue('next OPML draft');
  const after = await read('feeds');
  assert.equal(after.feed_count, before.feed_count + 1);
  assert.equal(after.entry_count, before.entry_count);
  assert.equal(after.feeds.filter(feed => feed.url === url).length, 1);
  assert.deepEqual(await read('settings'), data.settings);
};
