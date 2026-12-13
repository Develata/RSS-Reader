// Keep the real server behind the gate. Verify both the visible receipt and persisted data.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { origin, openSeed } = require('./directory_fixture.cjs');

const status = page => page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
const button = (page, name) => page.locator('[data-action="' + name + '"]');

async function openExchange(page) {
  // The unmodified directory seed disables archiving with zero, outside the import range.
  await openSeed(page, 'directory-contract', '/feeds', null, ({ core }) => {
    core.settings.archive_after_months = 120;
  });
  await expect(page.locator('[data-feed-id]').first()).toBeVisible();
  const read = async resource => {
    const response = await page.request.get(origin + '/api/v1/' + resource);
    assert.equal(response.status(), 200);
    return response.json();
  };
  return { read, config: page.locator('#config-text'), opml: page.locator('#opml-text') };
}

async function heldRequest(page, button, path, method, whileWaiting) {
  const endpoint = origin + '/api/v1/' + path;
  let release;
  const pending = [];
  const gate = new Promise(resolve => { release = resolve; });
  const hold = async route => {
    if (route.request().method() !== method) return route.continue();
    const send = gate.then(() => route.continue());
    pending.push(send);
    await send;
  };
  await page.route(endpoint, hold);
  try {
    await button.click();
    await expect.poll(() => pending.length).toBe(1);
    await expect(button).toBeDisabled();
    await expect(button).toHaveAttribute('aria-busy', 'true');
    await whileWaiting();
    await expect(button).toBeDisabled();
    await button.evaluate(element => element.click());
    release();
    await expect(button).toBeEnabled();
    assert.equal(pending.length, 1, method + ' ' + path);
  } finally {
    release();
    try { await Promise.all(pending); }
    finally { await page.unroute(endpoint, hold); }
  }
}

async function subscriptionExchange(page) {
  const { read, config, opml } = await openExchange(page);
  const action = name => button(page, name);
  const banner = status(page);
  const first = page.locator('[data-feed-id="1"]');
  const remove = first.locator('[data-action="remove-feed"]');
  await expect(remove).toBeVisible();
  const before = await read('feeds');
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
}

// Let the server commit the write first. Only delivery of its real response is delayed.
async function holdReceipt(page, path, method, submit, whileWaiting) {
  const endpoint = origin + '/api/v1/config/' + path;
  let release, code;
  const pending = [];
  const gate = new Promise(resolve => { release = resolve; });
  const hold = async route => {
    if (route.request().method() !== method) return route.continue();
    const response = await route.fetch();
    code = response.status();
    const delivery = gate.then(() => route.fulfill({ response }));
    pending.push(delivery);
    await delivery;
  };
  await page.route(endpoint, hold);
  try {
    await submit.click();
    await expect.poll(() => code).toBe(200);
    await expect(submit).toBeDisabled();
    await expect(submit).toHaveAttribute('aria-busy', 'true');
    await whileWaiting();
  } finally {
    release();
    // Removing the handler before fulfill completes can resume the same route twice.
    try { await Promise.all(pending); }
    finally { await page.unroute(endpoint, hold); }
  }
  assert.equal(pending.length, 1);
}

async function configImportAfterReturn(page) {
  const { read, config } = await openExchange(page);
  const submit = button(page, 'import-config');
  await button(page, 'export-config').click();
  await expect(config).not.toHaveValue('');
  const pack = JSON.parse(await config.inputValue());
  pack.settings.refresh_interval_minutes++;
  await config.fill(JSON.stringify(pack));
  await submit.click();
  await holdReceipt(page, 'json', 'PUT', submit, async () => {
    assert.deepEqual(await read('settings'), pack.settings);
    await button(page, 'activate-home').first().click();
    await expect(page.locator('[data-page="entries"]')).toBeVisible();
    await page.locator('[data-nav="feeds"]').first().click();
    await expect(page.locator('[data-feed-id]').first()).toBeVisible();
    await config.fill('next visit');
    await submit.click();
    await expect(submit).toHaveText('确认覆盖导入');
  });
  await expect(page.locator('[data-slot="app-notice"][data-notice="job"]')).toContainText('配置包已导入');
  await expect(status(page)).toContainText('再次点击');
  await expect(config).toHaveValue('next visit');
  await expect(submit).toHaveText('确认覆盖导入');
}

async function deleteAfterSnapshotChange(page) {
  const { read, opml } = await openExchange(page);
  const before = await read('feeds');
  const remove = page.locator('[data-feed-id="1"] [data-action="remove-feed"]');
  await button(page, 'export-opml').click();
  await expect(opml).not.toHaveValue('');
  const extra = '<outline type="rss" text="Changed" xmlUrl="https://changed.example/new.xml"/>';
  await opml.fill((await opml.inputValue()).replace('</body>', extra + '</body>'));
  let deletes = 0;
  const observe = request => { if (request.method() === 'DELETE') deletes++; };
  page.on('request', observe);
  try {
    await holdReceipt(page, 'opml', 'POST', button(page, 'import-opml'), async () => {
      await remove.click();
      await expect(remove).toHaveAttribute('data-state', 'confirm');
    });
    await expect(page.locator('[data-feed-id]')).toHaveCount(before.feed_count + 1);
    await expect(remove).toHaveAttribute('data-state', 'idle');
    await expect(status(page)).toContainText('请重新确认');
    await remove.click();
    await expect(remove).toHaveAttribute('data-state', 'confirm');
    const after = await read('feeds');
    assert.equal(after.feed_count, before.feed_count + 1);
    assert.equal(after.entry_count, before.entry_count);
    assert.equal(deletes, 0);
  } finally {
    page.off('request', observe);
  }
}

async function configConflict(page) {
  const { read, config } = await openExchange(page);
  const submit = button(page, 'import-config');
  await button(page, 'export-config').click();
  await expect(config).not.toHaveValue('');
  const original = JSON.parse(await config.inputValue());
  const settings = original.settings;
  const edit = offset => ({
    ...original, settings: { ...settings, refresh_interval_minutes: settings.refresh_interval_minutes + offset },
  });
  const first = edit(1), second = edit(2);
  const draft = JSON.stringify(first);
  await config.fill(draft);
  await submit.click();
  await expect(submit).toHaveText('确认覆盖导入');

  const other = await page.context().newPage();
  try {
    await other.goto(origin + '/feeds');
    await expect(other.locator('[data-feed-id]').first()).toBeVisible();
    await other.locator('#config-text').fill(JSON.stringify(second));
    const save = button(other, 'import-config');
    await save.click();
    await save.click();
    await expect(status(other)).toContainText('配置包已导入');
    assert.deepEqual(await read('settings'), second.settings);
  } finally {
    await other.close();
  }

  const winner = await read('feeds'); // Includes the fingerprint after the other tab's write.
  const isWrite = request => request.url() === origin + '/api/v1/config/json' && request.method() === 'PUT';
  let writes = 0;
  const count = request => { if (isWrite(request)) writes++; };
  page.on('request', count);
  try {
    const [conflict] = await Promise.all([
      page.waitForResponse(response => isWrite(response.request())),
      submit.click(),
    ]);
    assert.equal(conflict.status(), 409);
    await expect(status(page)).toContainText('配置包未导入');
    await expect(status(page)).toHaveAttribute('data-state', 'error');
    await expect(config).toHaveValue(draft);
    await expect(submit).toHaveText('导入配置');
    await submit.click();
    await expect(submit).toHaveText('确认覆盖导入');
    assert.deepEqual(await read('settings'), second.settings);
    assert.deepEqual(await read('feeds'), winner);
    assert.equal(writes, 1);
    await submit.click();
    await expect(status(page)).toContainText('配置包已导入');
    assert.deepEqual(await read('settings'), first.settings);
    assert.equal(writes, 2);
  } finally {
    page.off('request', count);
  }
}

module.exports = { subscriptionExchange, configConflict, deleteAfterSnapshotChange, configImportAfterReturn };
