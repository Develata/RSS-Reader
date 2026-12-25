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

  await page.locator('[data-action="activate-home"]').click();
  await expect(card(71)).toHaveAttribute('href', '/entries/71');
  await page.locator('[data-action="open-source-filter"]').click();
  await page.locator('#source-filter-all').uncheck();
  for (const name of ['Alpha', 'Charlie']) {
    await page.getByRole('checkbox', {name, exact:true}).check();
  }
  // The old list stays interactive while the new filter's real HTTP read is pending.
  const list = '**/api/v1/entries?*';
  let request;
  await page.route(list, route => { request = route; }, {times:1});
  await page.locator('[data-action="apply-source-filter"]').click();
  await expect.poll(() => Boolean(request)).toBe(true);
  try {
    await expect(card(71)).toHaveAttribute('href', '/entries/71');
    await expect(card(72)).toHaveAttribute('href', '/entries/72');
  } finally {
    await request.continue();
  }
  await expect(card(71)).toHaveCount(0);
  await expect(card(72)).toHaveAttribute('href', '/entries/72/from/1.3');
  await card(72).click();
  await ready(72);
  // Skip the list in both directions, keeping the same mounted router and article.
  // Wait for the actual read, not just the address or the already visible title.
  const jump = async (delta, suffix, feeds, target) => {
    const loaded = page.waitForResponse(response => {
      const url = new URL(response.url());
      return url.pathname === '/api/v1/entries/72' &&
        url.searchParams.get('feeds') === JSON.stringify(feeds);
    });
    await page.evaluate(n => history.go(n), delta);
    await expect(page).toHaveURL(server.origin + '/entries/72/from/' + suffix);
    const response = await loaded;
    assert.equal(response.status(), 200);
    const snapshot = await response.json();
    assert.deepEqual(snapshot.feeds, feeds);
    assert.equal(snapshot.navigation.next_unread_entry_id, target);
    await ready(72);
    await expect(nav('next-unread')).toBeEnabled();
  };
  await jump(-2, '1', [1], 66);
  await jump(2, '1.3', [1,3], 70);
  await nav('next-unread').click();
  await ready(70);
  await expect(page).toHaveURL(server.origin + '/entries/70/from/1.3');
  await jump(-3, '1', [1], 66);
  await page.keyboard.press('j');
  await ready(66);
  await expect(page).toHaveURL(server.origin + '/entries/66/from/1');
  await page.goto(server.origin + '/entries/70/from/1.3');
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

  // Exercise a lost query with an actual unscoped 200 response. An older
  // server that ignores feeds responds in exactly this shape.
  await page.route('**/api/v1/entries/72?feeds=*', route => {
    const url = new URL(route.request().url());
    url.search = '';
    return route.continue({url:url.href});
  }, {times:1});
  await page.goto(server.origin + '/entries/72/from/1');
  const error = reader.locator('[data-layout="status-banner"][data-state="error"]');
  await expect(error).toBeVisible();
  await expect(error).toContainText('未确认所选订阅来源');
  await expect(nav('next-unread')).toHaveCount(0);
  // An intermediary may append an unrelated parameter to an ordinary read.
  // Change only the outgoing URL and use the real server response.
  let appended = false;
  await page.route('**/api/v1/entries/72', route => {
    appended = true;
    return route.continue({url:route.request().url() + '?_=1'});
  }, {times:1});
  await open(72);
  assert.ok(appended);
  await nav('next-unread').click();
  await ready(71);
  reports.at(-1).sources = {single:[72,66,72], multiple:[72,70,66,70,72,66,70], direct:[72,71]};
  return reports;
};
