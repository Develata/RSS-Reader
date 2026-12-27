// Exercise one article through the real server, including the stored field distinctions.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');

const cases = [
  ['html', '<p onclick="bad()">正文 <strong>甲</strong></p><script>bad()</script>', '备选', '摘要',
    'html', '正文 甲', '<p>正文 <strong>甲</strong></p>'],
  ['text', '<script>bad()</script>', '纯文本 <b>字面</b>\n第二行', '摘要', 'text', '纯文本 <b>字面</b>\n第二行'],
  ['summary', null, null, '摘要回退', 'text', '摘要回退'],
  ['summary-html', null, '备选', '<p>摘要 <em>乙</em></p>', 'html', '摘要 乙', '<p>摘要 <em>乙</em></p>'],
  ['empty-string', null, '', '摘要', 'text', ''],
  ['missing', null, null, null, 'text', '暂无正文'],
];

async function message(banner, tone, text, shown) {
  await expect(banner).toHaveText(text);
  await expect(banner).toHaveAttribute('data-state', tone);
  await expect(banner).toHaveAttribute('role', 'status');
  await expect(banner).toHaveAttribute('aria-live', 'polite');
  await expect(banner).toHaveAttribute('aria-atomic', 'true');
  await expect(banner).toHaveClass(shown ? 'status-banner' : 'sr-only');
  if (text) assert.ok((await banner.ariaSnapshot()).includes(text), 'text in the accessible status');
  const box = await banner.boundingBox();
  assert.ok(box && (shown ? box.height > 1 && box.width > 1 : box.height <= 1 && box.width <= 1));
  return {tone, text, shown};
}

async function statuses(page, stored) {
  const reader = page.locator('[data-page="reader"]');
  const banner = reader.locator('[data-layout="status-banner"]');
  const initial = await banner.elementHandle();
  const star = page.locator('[data-action="toggle-starred"]');
  const facts = [await message(banner, 'info', '', false)];
  assert.equal((await stored()).is_starred, false);
  await star.click();
  facts.push(await message(banner, 'info', '已收藏当前文章。', false));
  assert.equal((await stored()).is_starred, true);
  // The server has stored the write. Deliver an unreadable success, without replaying it.
  let writes = 0;
  const pattern = '**/api/v1/entries/72/starred';
  const loseResult = async route => {
    writes++;
    const response = await route.fetch();
    assert.ok(response.ok());
    await route.fulfill({response, body:'{'});
  };
  await page.route(pattern, loseResult);
  try {
    await star.click();
    facts.push(await message(banner, 'unknown',
      '更改收藏状态：与服务器的连接中断，这次操作的结果未知，请刷新查看', true));
    assert.equal((await stored()).is_starred, false);
    assert.equal(writes, 1);
    await expect(reader.locator('[data-layout="reader-body"]')).toBeVisible();
    assert.ok(await initial.evaluate(node => node.isConnected), 'the live region stays mounted');
  } finally {
    await page.unroute(pattern, loseResult);
    await initial.dispose();
  }
  await page.goto(new URL('/entries/999999', page.url()).href);
  await expect(reader).toHaveAttribute('data-state', 'error');
  facts.push(await message(banner, 'error', '文章不存在', true));
  await expect(page.locator('[data-layout="reader-body"],[data-layout="reader-pagination"],[data-layout="reader-bottom-bar"]')).toHaveCount(0);
  return facts;
}

// Hold a committed response while the same mounted Reader goes A -> B -> A.
// The second visit undoes the first write, making a stale patch observable.
async function revisit(page, stored) {
  const reader = page.locator('[data-page="reader"]');
  const star = page.locator('[data-action="toggle-starred"]');
  const banner = reader.locator('[data-layout="status-banner"]');
  const ready = async id => {
    await expect(reader).toHaveAttribute('data-position-key', 'reader:' + id);
    await expect(reader).toHaveAttribute('data-position-ready', 'true');
    return reader.getAttribute('data-reader-generation');
  };
  const first = await ready(72);
  const readPattern = '**/api/v1/entries/72';
  let snapshot;
  const observeRead = async route => {
    // CDP can discard a completed response body before the later notice
    // assertion. Forward this real server response and keep its flags now.
    const response = await route.fetch();
    if (response.ok()) snapshot = (await response.json()).entry;
    await route.fulfill({response});
  };
  const pattern = '**/api/v1/entries/72/starred';
  let held = false;
  const gate = Promise.withResolvers();
  const delivery = Promise.withResolvers();
  const hold = async route => {
    if (held) return route.continue();
    const response = await route.fetch();
    assert.ok(response.ok());
    held = true;
    await gate.promise;
    await route.fulfill({response}).then(() => delivery.resolve(), delivery.resolve);
  };
  await page.route(pattern, hold);
  try {
    await star.click();
    await expect.poll(() => held).toBe(true);
    assert.equal((await stored()).is_starred, true);
    await page.locator('[data-nav="next-unread-entry"]').click();
    const second = await ready(71);
    await page.locator('[data-nav="back"]').click();
    const current = await ready(72);
    assert.equal(new Set([first, second, current]).size, 3);
    const image = reader.locator('[data-action="open-reader-image"]').first();
    await image.waitFor();
    const dialog = page.locator('[data-layout="reader-image-viewer"]');
    // Replay the original generation through the production DOM event bridge.
    // Restore the attribute synchronously. No Reader state or handler is replaced.
    await image.evaluate((img, old) => {
      const root = img.closest('[data-page="reader"]');
      const saved = root.dataset.readerGeneration;
      try {
        root.dataset.readerGeneration = old;
        const input = new MouseEvent('click', {bubbles:true, cancelable:true});
        if (img.dispatchEvent(input)) throw Error('image bridge did not consume the replay');
      }
      finally { root.dataset.readerGeneration = saved; }
    }, first);
    await expect(star).toHaveAttribute('data-state', 'starred');
    await star.click();
    await message(banner, 'info', '已取消收藏当前文章。', false);
    await expect(dialog).toHaveCount(0);
    await image.click();
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveAttribute('data-presentation', 'modal');
    await expect(dialog.locator('[data-layout=reader-image-viewport] [data-slot=reader-image]')).toBeVisible();
    await dialog.locator('[data-action="close-reader-image"]').click();
    await expect(dialog).toHaveCount(0);
    await page.route(readPattern, observeRead);
    const reread = page.waitForResponse(r => r.url().endsWith('/api/v1/entries/72') && r.ok());
    gate.resolve();
    assert.ifError(await delivery.promise);
    const job = page.locator('[data-slot=app-notice][data-notice=job]');
    await expect(job.locator('[role=status]')).toHaveText('已收藏当前文章。');
    await job.locator('[data-action=dismiss-job-notice]').click();
    await expect(job).toHaveCount(0);
    await reread;
    assert.equal(snapshot.is_starred, false);
    await expect(star).toHaveAttribute('data-state', 'unstarred');
    await message(banner, 'info', '已取消收藏当前文章。', false);
    assert.equal((await stored()).is_starred, false);
    return {visits:[first, second, current], oldImageOpened:false, currentImageOpened:true,
      shell:'已收藏当前文章。', reader:'已取消收藏当前文章。', storedStarred:false};
  } finally {
    gate.resolve();
    if (held) await delivery.promise;
    await page.unroute(readPattern, observeRead);
    await page.unroute(pattern, hold);
  }
}

exports.readerPresentation = async ({page, server, cookie}) => {
  const stored = async () => (await server.api('GET', '/api/v1/entries/72', cookie)).entry;
  const runs = [];
  for (const width of [1280, 390]) {
    const viewport = {width, height:844};
    await page.setViewportSize(viewport);
    await page.goto(server.origin + '/entries');
    assert.equal((await stored()).is_starred, false);
    await page.locator('[data-slot="entry-card-title"]').first().click();
    // Visit IDs belong to one mounted reader. Only the effects are comparable across reloads.
    const {visits, ...outcome} = await revisit(page, stored);
    runs.push({viewport, visits, facts:{revisit:outcome, bodies:[]}});
  }
  // Seed each content variant once. Both viewports read the same stored article.
  for (const [name, html, text, summary, kind, expected, markup] of cases) {
    await page.goto('about:blank');
    ({cookie} = await server.useSeed('directory-contract', {edit:({core, entry_content:content}) => {
      core.settings.archive_after_months = 120;
      const entry = core.entries.find(e => e.id === 72);
      entry.summary = summary;
      entry.has_content = html !== null || text !== null;
      const body = content.entries.find(e => e.entry_id === 72);
      body.content_html = html;
      body.content_text = text;
    }}));
    const split = cookie.indexOf('=');
    await page.context().addCookies([{name:cookie.slice(0,split), value:cookie.slice(split+1),
      url:server.origin, httpOnly:true, sameSite:'Strict'}]);
    const entry = await stored();
    assert.deepEqual([entry.content_html, entry.content_text, entry.summary], [html, text, summary], name);
    for (const {viewport, facts} of runs) {
      await page.setViewportSize(viewport);
      await page.goto(server.origin + '/entries/72');
      const reader = page.locator('[data-page="reader"][data-state="loaded"]');
      await expect(reader.locator('[data-slot="reader-title"]')).toHaveText(entry.title);
      const body = reader.locator('[data-layout="reader-body"]');
      await expect(body).toHaveAttribute('data-state', kind);
      const slot = body.locator('[data-slot="reader-body-' + kind + '"]');
      await expect(slot).toHaveCount(1);
      if (expected) await expect(slot, name + ' at ' + viewport.width).toBeVisible();
      const actual = await slot.innerText();
      assert.equal(actual, expected, name);
      if (kind === 'html') assert.equal(await slot.innerHTML(), markup);
      else assert.equal(await slot.evaluate(n => n.tagName === 'PRE' && !n.children.length), true);
      facts.bodies.push({id:72, name, kind, text:actual, markup});
      if (name === 'html') facts.statuses = await statuses(page, stored);
    }
  }
  const [wide, narrow] = runs;
  assert.deepEqual(narrow.facts, wide.facts);
  const viewports = runs.map(({viewport, visits}) => ({...viewport, visits}));
  return {...wide.facts, revisit:{visits:wide.visits, ...wide.facts.revisit}, viewports};
};
