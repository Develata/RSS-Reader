// Keep feed neighbours distinct from unread neighbours in both directions.
// In this fixture every sixth article belongs to the same subscription.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');

exports.readerNavigation = async ({page, server}) => {
  await page.goto('about:blank');
  const {cookie} = await server.useSeed('directory-contract', {edit:({core, entry_flags:flags}) => {
    core.settings.archive_after_months = 120;
    for (const flag of flags.entries) {
      if (flag.id < 7) {
        flag.is_read = true;
        flag.read_at = '2026-09-02 12:00:00.0 +00:00:00';
      }
    }
  }});
  const split = cookie.indexOf('=');
  await page.context().addCookies([{name:cookie.slice(0,split), value:cookie.slice(split+1),
    url:server.origin, httpOnly:true, sameSite:'Strict'}]);

  const reader = page.locator('[data-page="reader"]');
  const ready = async id => {
    await expect(reader).toHaveAttribute('data-position-key', 'reader:' + id);
    await expect(reader).toHaveAttribute('data-position-ready', 'true');
    await expect(reader.locator('[data-slot="reader-title"]')).toContainText('Directory ' + String(id).padStart(2,'0'));
  };
  const open = async id => {
    await page.goto(server.origin + '/entries/' + id);
    await ready(id);
  };
  const nav = name => page.locator('[data-nav="' + name + '-entry"]');
  const reports = [];
  for (const width of [1280,390]) {
    await page.setViewportSize({width,height:844});
    await open(64);
    const reached = {};
    for (const [input,id] of [
      ['previous-feed',70],['next-feed',58],['previous-unread',65],['next-unread',63],
      ['k',65],['j',63],['ArrowLeft',65],['ArrowRight',63],
    ]) {
      if (input.includes('-')) await nav(input).click();
      else await page.keyboard.press(input);
      await ready(id);
      reached[input] = id;
      await page.locator('[data-nav="back"]').click();
      await ready(64);
    }
    // Next in feed is still present. A missing unread target must not fall back
    // to it. A subsequent acknowledged shortcut fences both no-op inputs.
    await open(7);
    await expect(nav('next-feed')).toBeEnabled();
    await expect(nav('next-unread')).toBeDisabled();
    await expect(nav('next-unread')).toHaveAttribute('data-state', 'unavailable');
    const generation = await reader.getAttribute('data-reader-generation');
    await page.keyboard.press('j');
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('m');
    await expect(reader.locator('[data-layout="status-banner"]')).toHaveText('已通过快捷键标记为已读。');
    await ready(7);
    await expect(reader).toHaveAttribute('data-reader-generation',generation);
    const stored = async () => (await server.api('GET','/api/v1/entries/7',cookie)).entry.is_read;
    assert.equal(await stored(),true);
    await page.locator('[data-action="mark-read"]').click();
    await expect(reader.locator('[data-layout="status-banner"]')).toHaveText('已将当前文章标记为未读。');
    assert.equal(await stored(),false);
    await nav('next-feed').click();
    await ready(1);
    await expect(nav('next-feed')).toHaveCount(0);
    reports.push({width,from:64,reached,withoutNextUnread:{stayed:7,readBack:[true,false],nextFeed:1}});
  }
  // The same article has different neighbours when entered through a different list.
  // Use the actual feed link, the multi-select dialog, history and a fresh page load.
  const card = id => page.locator('[data-position-entry="' + id + '"] [data-slot="entry-card-title"]');
  await page.goto(server.origin + '/feeds');
  await page.locator('[data-nav="feed-entries"][href="/feeds/1/entries"]').click();
  await card(72).click();
  await ready(72);
  await nav('next-unread').click();
  await ready(66);
  await page.keyboard.press('k');
  await ready(72);
  await expect(nav('previous-unread')).toBeDisabled();

  await page.goto(server.origin + '/entries');
  await page.locator('[data-action="open-source-filter"]').click();
  await page.locator('#source-filter-all').uncheck();
  for (const name of ['Alpha', 'Charlie']) {
    await page.getByRole('checkbox', {name, exact:true}).check();
  }
  await page.locator('[data-action="apply-source-filter"]').click();
  await expect(card(71)).toHaveCount(0);
  await card(72).click();
  await ready(72);
  await nav('next-unread').click();
  await ready(70);
  await page.reload();
  await ready(70);
  await page.keyboard.press('j');
  await ready(66);
  await page.goBack();
  await ready(70);
  await nav('previous-unread').click();
  await ready(72);
  await nav('next-feed').click();
  await ready(66);
  await page.keyboard.press('ArrowLeft');
  await ready(70);
  await open(72);
  await nav('next-unread').click();
  await ready(71);
  reports.at(-1).sources = {single:[72,66,72], multiple:[72,70,66,70,72,66,70], direct:[72,71]};
  return reports;
};
