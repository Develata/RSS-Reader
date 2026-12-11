// Exercise the shipped UI against rssr-web and a fresh SQLite library. Measurements
// use CSS pixels. The screenshot samples include the active theme's composited paint.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium, expect } = require('playwright/test');
const fixture = require('./directory_fixture.cjs');

const action = name => '[data-action="' + name + '"]';
const field = name => '[data-field="' + name + '"]';
const row = '[data-layout="entry-card"]';
const dock = '[data-layout="reader-bottom-bar"]';
const artifacts = path.resolve(process.env.ARTIFACT_DIR || 'target/ui-feedback');
const report = { cases: [], measurements: [], pageErrors: [] };

async function seed(page, entry, route, preset, edit) {
  await page.goto('about:blank');
  const { cookie } = await fixture.get(page).server.useSeed(entry, { preset, edit });
  const split = cookie.indexOf('=');
  await page.context().addCookies([{ name: cookie.slice(0, split), value: cookie.slice(split + 1), url: fixture.origin }]);
  await page.goto(fixture.origin + route);
}

async function viewport(page, width, scale) {
  await page.setViewportSize({ width, height: 800 });
  await page.evaluate(async percent => {
    document.documentElement.style.fontSize = percent + '%';
    await document.fonts.ready;
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  }, scale);
}

async function record(name, run) {
  try {
    await run();
    report.cases.push({ name, status: 'passed' });
    console.log('PASS ' + name);
  } catch (error) {
    report.cases.push({ name, status: 'failed', error: error.message });
    throw error;
  }
}

async function pixelContrast(page, locator, kind) {
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  const clip = kind === 'boundary'
    ? { x: Math.floor(box.x) - 2, y: Math.floor(box.y + box.height / 2), width: 8, height: 1 }
    : { x: Math.round(box.x), y: Math.round(box.y), width: Math.floor(box.width), height: Math.floor(box.height) };
  const png = await page.screenshot({ clip, scale: 'css' });
  return page.evaluate(async ({ encoded, kind }) => {
    const img = new Image();
    img.src = 'data:image/png;base64,' + encoded;
    await img.decode();
    const canvas = document.createElement('canvas');
    canvas.width = img.width; canvas.height = img.height;
    const ctx = canvas.getContext('2d');
    ctx.drawImage(img, 0, 0);
    const lum = (x, y) => {
      const rgb = [...ctx.getImageData(x, y, 1, 1).data].slice(0, 3).map(n => {
        const s = n / 255;
        return s <= .04045 ? s / 12.92 : ((s + .055) / 1.055) ** 2.4;
      });
      return .2126 * rgb[0] + .7152 * rgb[1] + .0722 * rgb[2];
    };
    const contrast = (a, b) => (Math.max(a, b) + .05) / (Math.min(a, b) + .05);
    if (kind === 'boundary') {
      // The 1px straight edge snaps to one of these pixels at fractional positions.
      return Math.max(...[2, 3].map(x => Math.min(contrast(lum(x, 0), lum(0, 0)), contrast(lum(x, 0), lum(7, 0)))));
    }
    // Exclude the border. An unpainted check or mixed dash has no contrast
    // against the adjacent fill, even if the CSS declares a contrasting color.
    const fill = lum(2, 5);
    const ratios = [];
    for (let y = 3; y < img.height - 3; y++)
      for (let x = 4; x < img.width - 3; x++) ratios.push(contrast(lum(x, y), fill));
    return Math.max(...ratios);
  }, { encoded: png.toString('base64'), kind });
}

async function listGeometry(page, width) {
  const data = await page.evaluate(() => {
    const rect = el => el.getBoundingClientRect();
    const card = document.querySelector('[data-layout="entry-card"]');
    const buttons = [...card.querySelectorAll('[data-layout="entry-card-actions"] button')].map(rect);
    const count = document.querySelector('.entries-count');
    const [group, commands] = ['.entry-group-toggle', '.entries-toolbar-actions'].map(s => rect(document.querySelector(s)));
    return {
      pageWidth: document.documentElement.scrollWidth, countWidth: count.clientWidth,
      countContent: count.scrollWidth, rowHeight: rect(card).height,
      targetSizes: buttons.map(b => [b.width, b.height]), horizontal: Math.abs(buttons[0].top - buttons[1].top) <= 1,
      overlappingGroups: Math.min(group.right, commands.right) - Math.max(group.left, commands.left) > 1 &&
        Math.min(group.bottom, commands.bottom) - Math.max(group.top, commands.top) > 1,
    };
  });
  assert.ok(data.pageWidth <= width + 1, 'document overflows ' + JSON.stringify(data));
  assert.ok(data.targetSizes.every(([w, h]) => w >= 44 && h >= 44), 'row targets are reachable');
  if (width <= 600) {
    assert.ok(data.horizontal, 'row actions share the metadata line');
  }
  assert.ok(data.countWidth >= data.countContent - 1, 'count is fully visible');
  assert.ok(!data.overlappingGroups, 'group controls and toolbar actions are distinct');
  return data;
}

async function appearance(page, preset, mode) {
  const palette = (preset || 'default') + '-' + mode;
  await page.emulateMedia({ colorScheme: mode, reducedMotion: 'reduce' });
  await seed(page, 'directory-contract', '/entries', preset, ({ core, app_state }) => {
    core.settings.theme = mode;
    app_state.entries_workspace.show_archived = true;
  });
  const check = page.locator(row + ' ' + action('select-entry')).first();
  await expect(check).toBeVisible();
  await check.check();
  const all = page.locator(action('select-current-page'));
  await expect(all).toHaveAttribute('aria-checked', 'mixed');
  for (const width of [320, 480, 720, 1000, 1001, 1440]) for (const scale of [100, 200]) {
    await record('LIST ' + [palette, width, scale + '%'].join(' '), async () => {
      await viewport(page, width, scale);
      report.measurements.push({ palette, width, scale, ...await listGeometry(page, width) });
    });
  }
  await viewport(page, 320, 100);
  const checked = await pixelContrast(page, check, 'mark');
  const mixed = await pixelContrast(page, all.locator('.entry-select-box'), 'mark');
  await page.goto(fixture.origin + '/settings');
  const input = page.locator(field('entries-page-size'));
  await expect(input).toBeVisible();
  await input.evaluate(e => e.blur());
  const boundary = await pixelContrast(page, input, 'boundary');
  report.measurements.push({ palette, checked, mixed, boundary });
  assert.ok(Math.min(checked, mixed, boundary) >= 3, 'painted contrast ' + JSON.stringify({ palette, checked, mixed, boundary }));
}

async function directory(page) {
  await seed(page, 'directory-contract', '/entries', null, ({ app_state }) => { app_state.entries_workspace.show_archived = true; });
  for (const width of [1000, 320]) {
    await viewport(page, width, 100);
    const opener = page.locator(action('open-directory'));
    const modal = page.getByRole('dialog', { name: '文章目录' });
    const close = modal.locator(action('close-directory'));
    for (const exit of ['keyboard', 'button', 'backdrop']) {
      await opener.focus(); await page.keyboard.press('Enter');
      await expect(modal).toHaveAttribute('aria-modal', 'true');
      await expect(close).toBeFocused();
      const lastGroup = modal.locator('[data-directory-kind="group"]').last();
      await expect(lastGroup).toBeVisible();
      await page.keyboard.press('Shift+Tab');
      await expect(lastGroup).toBeFocused();
      await page.keyboard.press('Tab'); await expect(close).toBeFocused();
      await page.locator(action('select-current-page')).evaluate(el => el.focus());
      await expect(close).toBeFocused();
      if (exit === 'keyboard') await page.keyboard.press('Escape');
      if (exit === 'button') await close.click();
      if (exit === 'backdrop') await page.mouse.click(2, 200);
      await expect(modal).toHaveCount(0); await expect(opener).toBeFocused();
    }
    const options = page.locator('.entries-view-options');
    const summary = options.locator('summary');
    await summary.press('Enter'); await options.getByRole('checkbox').focus();
    await page.keyboard.press('Escape');
    await expect(summary).toBeFocused(); await expect(options).not.toHaveAttribute('open', '');
    await summary.click(); await page.locator('.entries-toolbar-title h1').click();
    await expect(options).not.toHaveAttribute('open', '');
    await opener.click(); await expect(modal).toBeVisible();
    await viewport(page, 1001, 100);
    await expect(modal).toHaveCount(0); await expect(page.locator(action('close-directory'))).toBeFocused();
  }
}

async function reader(page) {
  await seed(page, 'reader-demo', '/entries/2', null, ({ entry_content }) => {
    entry_content.entries.find(e => e.entry_id === 2).content_html =
      '<p>阅读 <code>inline</code> 代码示例。</p><pre><code>' + 'rss-reader '.repeat(90) + '</code></pre>' +
      '<table><tr>' + '<td>同一行</td>'.repeat(45) + '</tr></table><figure><figcaption>图注示例</figcaption></figure>' +
      '<p>正文包含足够多的段落，滚动后仍然可以连续阅读。</p>'.repeat(80) +
      '<p><a href="https://example.org/previous">倒数第二个链接</a></p><p><a href="https://example.org/end">文末链接</a></p>';
  });
  const body = page.locator('[data-slot="reader-body-html"]');
  const finalLink = body.getByRole('link', { name: '文末链接' });
  const bar = page.locator(dock);
  await expect(bar.getByRole('button')).toHaveCount(4);
  for (const width of [320, 480, 720, 1000, 1440]) for (const scale of [100, 200]) {
    await viewport(page, width, scale);
    assert.ok(await body.evaluate(el => {
      const pre = el.querySelector('pre'), table = el.querySelector('table');
      return document.documentElement.scrollWidth <= innerWidth + 1 && pre.scrollWidth > pre.clientWidth &&
        getComputedStyle(pre).overflowX === 'auto' && getComputedStyle(table).overflowX === 'auto';
    }), 'wide code and tables scroll inside the article');
    await finalLink.evaluate(el => el.blur());
    await page.evaluate(async () => {
      window.scrollTo({ top: document.documentElement.scrollHeight / 2, behavior: 'instant' });
      await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    });
    const article = await body.boundingBox();
    const tools = await bar.boundingBox();
    assert.ok(tools.x >= -1 && tools.x + tools.width <= width + 1, 'four controls stay on screen at ' + width);
    if (width === 1440) assert.ok(tools.x >= article.x + article.width, 'side rail clears the article');
    else assert.ok(Math.abs(tools.y + tools.height - 800) <= 1, 'mobile dock touches bottom');
    for (const button of await bar.getByRole('button').all()) {
      const r = await button.boundingBox();
      assert.ok(r.width >= 44 && r.height >= 44);
    }
    await body.getByRole('link', { name: '倒数第二个链接' }).focus();
    await page.keyboard.press('Tab');
    await expect(finalLink).toBeFocused();
    await expect.poll(() => finalLink.evaluate(el => {
      const r = el.getBoundingClientRect();
      return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
    }), 'the final focused link is visible at ' + width + 'px / ' + scale + '%').toBe(true);
  }
  const read = bar.locator(action('mark-read'));
  const pressed = await read.getAttribute('aria-pressed') === 'true';
  await read.click();
  await expect(read).toHaveAttribute('aria-pressed', String(!pressed));
  await expect(read).toContainText(pressed ? '未读' : '已读');
  await page.reload();
  await expect(read).toHaveAttribute('aria-pressed', String(!pressed));
  await page.goto(fixture.origin + '/entries/9999999');
  await expect(page.locator('[data-slot="reader-title"]')).toHaveText('无法打开这篇文章');
  await expect(page.locator('[data-layout="reader-meta-block"]')).toHaveCount(0);
  await expect(page.locator('[data-layout="status-banner"]')).toContainText(/不存在|失败|找不到/);
}

async function fieldErrors(page) {
  await seed(page, 'directory-contract', '/settings');
  await viewport(page, 320, 200);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), 'enlarged settings fit the viewport');
  for (const [name, valid] of [['refresh-interval', '75'], ['archive-after-months', '6'], ['entries-page-size', '100'], ['reader-font-scale', '1.25']]) {
    const input = page.locator(field(name));
    await input.focus();
    await input.evaluate(el => {
      const footer = document.querySelector('[data-layout="settings-save-region"]');
      window.scrollBy({ top: el.getBoundingClientRect().bottom - footer.getBoundingClientRect().top + 4, behavior: 'instant' });
    });
    await input.fill('');
    await expect(input).toBeFocused(); await expect(input).toHaveValue('');
    await expect(input).toHaveAttribute('aria-invalid', 'true');
    await expect(input).toHaveAccessibleDescription(/尚未记入草稿/);
    await expect.poll(() => input.evaluate(el => {
      const hint = document.getElementById(el.getAttribute('aria-describedby').split(' ')[0]);
      const rect = hint.getBoundingClientRect();
      return hint.contains(document.elementFromPoint(rect.left + 2, rect.bottom - 2));
    }), 'the end of the field error clears the sticky save region').toBe(true);
    await input.fill(valid);
    await expect(input).toHaveAttribute('aria-invalid', 'false');
  }
  const save = page.locator(action('save-settings'));
  const region = page.locator('[data-layout="settings-save-region"]');
  await expect(region).toHaveAttribute('data-state', 'dirty');
  await expect(region).toContainText('有未保存修改');
  await save.click(); await expect(region).toContainText('设置已保存');
  await page.reload();
  await expect(page.locator(field('refresh-interval'))).toHaveValue('75');
  await expect(page.locator(field('archive-after-months'))).toHaveValue('6');
  await expect(page.locator(field('entries-page-size'))).toHaveValue('100');
  await expect(page.locator(field('reader-font-scale'))).toHaveValue('1.25');
}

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

// Use a separate authenticated read so retaining the old DOM cannot mask a partial import.
async function importRecovery(page) {
  await seed(page, 'directory-contract', '/feeds');
  const banner = page.locator('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
  const read = async resource => {
    const response = await page.request.get(fixture.origin + '/api/v1/' + resource);
    assert.equal(response.status(), 200, resource);
    return response.json();
  };
  const library = () => Promise.all(['feeds', 'settings'].map(read));
  await expect(page.locator('[data-feed-id]').first()).toBeVisible();
  const before = await library();
  for (const [format, bad, reason, success] of [
    ['config', '{', '配置包不是有效的 JSON', '配置包已导入'],
    ['opml', '<opml', 'OPML 无法解析', 'OPML 已导入'],
  ]) {
    const input = page.locator(field(format + '-text'));
    const submit = page.locator(action('import-' + format));
    await page.locator(action('export-' + format)).click();
    await expect(input).not.toHaveValue('');
    const valid = await input.inputValue();
    await input.fill(bad);
    if (format === 'config') {
      await submit.click();
      await expect(submit).toHaveAccessibleName('确认覆盖导入');
      await expect(banner).toContainText('再次点击');
      await input.fill(bad + ' ');
      await expect(submit).toHaveAccessibleName('导入配置');
      await expect(banner).not.toContainText('再次点击');
      assert.deepEqual(await library(), before, 'changing the draft revoked confirmation');
      await submit.click();
    }
    await submit.click();
    await expect(banner).toHaveAttribute('data-state', 'error');
    await expect(banner).toContainText(reason);
    await expect(input).toHaveValue(format === 'config' ? bad + ' ' : bad);
    assert.deepEqual(await library(), before, format + ' failure changed the library');
    await input.fill(valid);
    await submit.click();
    if (format === 'config') {
      await expect(banner).toContainText('再次点击');
      await submit.click();
    }
    await expect(banner).toContainText(success);
    await expect(banner).toHaveAttribute('data-state', 'info');
    await page.reload();
    await expect(page.locator('[data-feed-id]').first()).toBeVisible();
    assert.deepEqual(await library(), before, format + ' retry did not round trip');
  }
}

async function repositoryLink(page) {
  await seed(page, 'reader-demo', '/settings');
  const repo = 'https://github.com/Develata/RSS-Reader';
  await page.context().route(repo, route => route.fulfill({ contentType: 'text/plain', body: 'fixture' }));
  const link = page.locator(action('open-github-repo'));
  const opened = page.waitForEvent('popup');
  await link.click();
  const tab = await opened; await expect(tab).toHaveURL(repo); await tab.close();
  await page.evaluate(() => { window.open = () => null; });
  await link.click();
  await expect(page.locator('[data-layout="settings-save-region"] [role="status"]')).toContainText('浏览器阻止了新窗口');
}

async function login(page) {
  await seed(page, 'reader-demo', '/settings');
  await page.context().clearCookies();
  await page.goto(fixture.origin + '/settings');
  const username = page.getByLabel('用户名');
  const password = page.getByLabel('密码');
  const submit = page.getByRole('button', { name: '登录', exact: true });
  await username.fill('smoke'); await password.fill('wrong-fixture-password');
  await submit.click(); await expect(page.getByRole('alert')).toHaveText('用户名或密码错误。');
  await username.fill('smoke'); await password.fill('smoke-pass-123');
  await submit.click();
  await expect(page.locator('[data-page="settings"]')).toBeVisible();
  await page.goto(fixture.origin + '/logout');
  await expect(page.getByRole('heading', { name: '退出登录' })).toBeVisible();
  await page.getByRole('button', { name: '退出登录' }).click();
  await page.goto(fixture.origin + '/settings');
  await expect(submit).toBeVisible();
}

(async () => {
  await fs.mkdir(artifacts, { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROME_BIN, channel: process.env.CHROME_BIN ? undefined : 'chrome' });
  const context = await browser.newContext();
  try {
    await fixture.install(context, path.resolve(__dirname, '../..'));
    const page = await context.newPage();
    page.on('pageerror', error => report.pageErrors.push(error.message));
    const palettes = async () => {
      for (const preset of [null, 'amethyst-glass']) for (const mode of ['light', 'dark'])
        await record('paint ' + (preset || 'default') + ' ' + mode, () => appearance(page, preset, mode));
    };
    const suites = { appearance: palettes, directory, reader, fieldErrors, discovery, importRecovery, login, repositoryLink };
    for (const name of process.argv.length > 2 ? process.argv.slice(2) : Object.keys(suites)) {
      assert.ok(Object.hasOwn(suites, name), 'unknown UI suite ' + name);
      await record(name, () => suites[name](page));
    }
    report.browser = browser.version();
    report.serverBuild = fixture.get(page).server.buildId;
    assert.deepEqual(report.pageErrors, []);
  } finally {
    await fs.writeFile(path.join(artifacts, 'feedback.json'), JSON.stringify(report, null, 2) + '\n');
    await context.close(); await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
