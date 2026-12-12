// Keep the same stored articles for the desktop and narrow viewport checks.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');

exports.readerMetadata = async ({page, server, imageURL}) => {
  await page.goto('about:blank');
  const https = 'https://example.invalid/story?q=reader#part';
  const local = imageURL + '?from=reader#original';
  const title = ' 图文 <b>甲</b> ';
  const {cookie} = await server.useSeed('directory-contract', {edit:({core,entry_content:content}) => {
    core.settings.archive_after_months = 120;
    const entry = id => core.entries.find(e => e.id === id);
    const feed = id => core.feeds.find(f => f.id === entry(id).feed_id);
    Object.assign(entry(72), {title, author:'  作者甲  ', url:https});
    content.entries.find(e => e.entry_id === 72).content_html =
      '<p>正文</p><img src="' + imageURL + '" alt="示意图 &amp; 说明">';
    Object.assign(entry(71), {author:'  \t', url:'mailto:reader@example.invalid', published_at:null});
    feed(71).title = '  ';
    Object.assign(entry(70), {author:null, url:null, published_at:null});
    feed(70).is_deleted = true;
    entry(69).url = local;
  }});
  const split = cookie.indexOf('=');
  await page.context().addCookies([{name:cookie.slice(0,split), value:cookie.slice(split+1),
    url:server.origin, httpOnly:true, sameSite:'Strict'}]);

  const reader = page.locator('[data-page="reader"][data-state="loaded"]');
  const original = reader.locator('[data-action="open-original"]');
  const results = [];
  for (const width of [1280,390]) {
    await page.setViewportSize({width,height:844});
    for (const id of [72,71,70,69]) {
      const {entry,feed_title:source} = await server.api('GET','/api/v1/entries/' + id,cookie);
      await page.goto(server.origin + '/entries/' + id);
      await expect(reader).toHaveAttribute('data-position-key', 'reader:' + id);
      const heading = await reader.locator('[data-slot="reader-title"]').textContent();
      assert.equal(heading, id === 72 ? title : entry.title);
      const lines = await reader.locator('[data-slot="reader-meta"]').allTextContents();
      const timestamp = lines.pop();
      if (id === 71 || id === 70) assert.equal(timestamp,'发布时间：未知发布时间');
      else assert.match(timestamp, /^发布时间：\d{4}-\d\d-\d\d \d\d:\d\d UTC([+-]\d\d:\d\d)?$/);
      if (id === 71) assert.equal(entry.url, 'mailto:reader@example.invalid');
      if (id === 71) assert.match(source, /^http:.*\/directory-contract\/2\.xml$/);
      if (id === 70) {
        assert.equal(entry.url,null);
        assert.equal(source,null);
      }
      const expected = ['来源：' + (source ?? '未知来源')];
      if (id === 72) expected.push('作者：  作者甲  ');
      if (id === 69) expected.push('作者：RSSR');
      assert.deepEqual(lines,expected);
      if (id === 72 || id === 69) {
        await expect(original).toHaveAttribute('href', id === 72 ? https : local);
        await expect(original).toHaveAttribute('target','_blank');
        await expect(original).toHaveAttribute('rel','noopener noreferrer');
      } else {
        await expect(original).toHaveCount(0);
      }
      let viewer, popup;
      if (id === 72) {
        const image = reader.locator('[data-action="open-reader-image"]');
        await expect(image).toHaveAccessibleName('放大图片：示意图 & 说明');
        const rendered = await image.evaluate(img => img.currentSrc || img.src);
        await image.click();
        const dialog = page.getByRole('dialog', {name:'图片查看器'});
        await expect(dialog.locator('img')).toHaveAttribute('src',rendered);
        await expect(dialog.locator('img')).toHaveAttribute('alt','示意图 & 说明');
        await dialog.locator('[data-action="close-reader-image"]').click();
        await expect(image).toBeFocused();
        viewer = {sameSource:true,alt:await image.getAttribute('alt'),focusRestored:true};
      }
      if (id === 69) {
        const opened = page.waitForEvent('popup');
        await original.click();
        const tab = await opened;
        try {
          await tab.waitForURL(local);
          popup = await tab.evaluate(() => ({noOpener:window.opener === null,referrer:document.referrer}));
          assert.deepEqual(popup,{noOpener:true,referrer:''});
        } finally {
          await tab.close();
        }
        await expect(reader).toHaveAttribute('data-position-key','reader:69');
      }
      results.push({width,id,heading,source:id === 71 ? 'feed URL' : source,author:lines[1] ?? null,
        timestamp,viewer,popup,original:id === 72 ? https : id === 69 ? 'local popup' : null});
    }
  }
  return results;
};
