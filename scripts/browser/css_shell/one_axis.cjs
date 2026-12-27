'use strict';
// This proof uses the real editor, preview, rollback, save, fresh load and
// independent server read. Never inject the stylesheet into a test-only DOM.
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const path = require('node:path');
const { expect } = require('playwright/test');
const fixture = require('../directory_fixture.cjs');
const { action, seed } = require('./list.cjs');

const search = '[data-field=entry-search]';
const nav = '[data-layout=app-nav-shell]';
const bar = '[data-layout=reader-bottom-bar]';
const rail = '[data-layout=entry-directory-rail]';
const reader = '[data-page=reader]';
const drawer = '[data-layout=workspace-dialog][data-dialog=directory]:modal';
const row = '[data-layout=entry-card]';
const article = '[data-slot=entry-card-title]';
const widths = [[1200, 936], [760, 1024], [390, 844]];
const box = async loc => {
  await expect(loc).toBeVisible();
  return loc.evaluate(el => {
    const { x, y, width, height } = el.getBoundingClientRect();
    return { x, y, width, height };
  });
};
const near = (actual, expected, label) => assert(Math.abs(actual - expected) < 1,
  label + ' measured ' + actual + ' CSS px, expected ' + expected);
const settle = page => page.evaluate(async () => {
  await document.fonts.ready;
  await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
});
async function capture(page, name) {
  await settle(page);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  assert(overflow <= 0, name + ' overflows the viewport by ' + overflow + ' CSS px');
  await page.screenshot({ path: path.join(process.env.ARTIFACT_DIR, name + '.png'),
    animations: 'disabled', caret: 'hide' });
}
async function stored(page) {
  const result = await page.context().request.get(fixture.origin + '/api/v1/settings');
  assert.equal(result.status(), 200);
  return result.json();
}
async function save(page, settings) {
  await page.locator(action('save-settings')).click();
  await expect(page.locator('[data-layout=settings-save-region]')).toContainText('设置已保存');
  await expect.poll(() => stored(page)).toEqual(settings);
  await page.reload();
  await expect(page.locator('[data-page=settings]')).toHaveAttribute('data-preview', 'false');
  await expect(page.locator(search)).toBeVisible();
}
// Keep this fixture independent of private classes, internal IDs, DOM depth
// and positional selectors. Inspect the parsed rules including inactive media.
async function publicSelectors(page, css) {
  const reference = await readFile(path.join(__dirname, '../../../docs/design/theme-author-selector-reference.md'), 'utf8');
  const selectors = await page.evaluate(css => {
    const sheet = [...document.styleSheets].find(x => x.ownerNode?.textContent.trim() === css.trim());
    if (!sheet) throw Error('saved user stylesheet missing');
    function visit(rules) {
      return [...rules].flatMap(rule => {
        if (rule instanceof CSSMediaRule) return visit(rule.cssRules);
        if (!(rule instanceof CSSStyleRule)) throw Error('unexpected rule ' + rule.cssText);
        return [rule.selectorText];
      });
    }
    return visit(sheet.cssRules);
  }, css);
  assert(selectors.length > 0);
  const hooks = new Set();
  const publicName = name => {
    assert(new RegExp('(?<![\\w-])' + name + '(?![\\w-])').test(reference),
      'missing theme documentation for ' + name);
  };
  function check(selector) {
    const rest = selector.replace(/\[((?:data-[a-z-]+|aria-pressed))(?:="?([\w-]+)"?)?\]/g, (s, key, value) => {
      publicName(key);
      if (value && !['true', 'false'].includes(value)) publicName(value);
      hooks.add(s);
      return '';
    }).replace(/\.theme-dark\b|:is\(|:has\(|::before\b|[\s,)]/g, '');
    assert.equal(rest, '', 'private selector in ' + selector);
  }
  for (const selector of selectors) check(selector);
  for (const name of new Set(css.match(/--[a-z-]+/g))) {
    if (!name.startsWith('--axis-')) publicName(name);
  }
  assert.throws(() => check('.entries-toolbar'), /private selector/);
  assert.throws(() => check('#directory-dialog'), /private selector/);
  assert.throws(() => check(':nth-child(2)'), /private selector/);
  return { rules: selectors.length, hooks: [...hooks].sort() };
}

async function install(page, css) {
  await seed(page, ({ entry_content }) => {
    for (const entry of entry_content.entries) {
      entry.content_html = '<p>测试阅读页 · A line of body text to tap.</p>'.repeat(52);
    }
  });
  await page.locator('[data-nav=settings]').click();
  const settings = page.locator('[data-page=settings]');
  const initial = await stored(page);
  assert.equal(initial.custom_css, '');
  await page.locator(action('toggle-theme-advanced')).click();
  const editor = page.locator('[data-field=custom-css]');
  const preview = async () => {
    await editor.fill(css);
    await page.locator(action('apply-custom-css')).click();
    await expect(settings).toHaveAttribute('data-preview', 'true');
    await expect(page.locator(nav)).toHaveAttribute('data-search-placement', 'inline');
    await expect(page.locator(search)).toBeVisible();
    await expect(page.locator('[data-nav=feeds]')).toBeVisible();
    assert.deepEqual(await stored(page), initial);
  };
  await preview();
  await page.locator(action('clear-custom-css')).click();
  await expect(settings).toHaveAttribute('data-preview', 'false');
  await expect(page.locator(search)).toHaveCount(0);
  await expect(editor).toHaveValue('');
  assert.deepEqual(await stored(page), initial);
  await preview();
  const saved = { ...initial, custom_css: css };
  await save(page, saved);
  await expect(editor).toHaveValue(css);
  return saved;
}

async function desktop(page, name) {
  const first = page.locator(row).first();
  const title = first.locator(article);
  const body = await box(title);
  const side = await box(page.locator(rail));
  const navigation = await box(page.locator(nav));
  const source = first.locator('[data-slot=entry-card-source]');
  const date = first.locator('[data-slot=entry-card-date]');
  near(body.x, 432, 'title');
  near(navigation.x, side.x, 'navigation and directory');
  assert(navigation.y + navigation.height <= side.y && side.x + side.width < body.x);
  await expect(page.locator(search)).toBeVisible();
  await expect(page.locator('[data-nav=settings]')).toBeVisible();
  await expect(source).toBeVisible();
  await expect(date).toBeHidden();
  const info = await box(source);
  assert(info.x >= body.x + body.width);
  const key = await box(page.locator('[data-group-level=date] [data-slot=entry-group-title]').first());
  assert(key.x >= side.x + side.width && key.x + key.width < body.x);
  await expect(title).toHaveCSS('font-weight', '700');
  await expect(title).toHaveCSS('font-size', '17px');
  assert.equal(await title.evaluate(el => getComputedStyle(el, '::before').width), '6px');
  const footer = page.locator('[data-layout=entry-pagination]');
  await expect(footer).toHaveCSS('position', 'static');
  const last = await box(page.locator(row).last());
  assert((await box(footer)).y >= last.y + last.height);
  await capture(page, name + '-time');
  await page.locator(action('group-by-source')).click();
  await expect(date).toBeVisible();
  await expect(source).toBeHidden();
  near((await box(title)).x, body.x, 'grouping');
  const group = await box(page.locator('[data-group-level=primary] [data-slot=entry-group-title]').first());
  assert(group.x >= side.x + side.width && group.x + group.width < body.x);
  await capture(page, name + '-source');
  await page.locator(action('group-by-time')).click();
  await expect(source).toBeVisible();
  return { title: body, navigation, side, key, group, info };
}
async function drawerSize(page, name) {
  const open = page.locator(action('open-directory'));
  await open.tap();
  const modal = page.locator(drawer);
  await expect(modal).toBeVisible();
  await expect(page.locator(nav)).toHaveCount(1);
  await expect(modal.locator(search)).toBeVisible();
  await expect(modal.locator('[data-nav=feeds]')).toBeVisible();
  const panel = await box(modal);
  near(panel.x, 0, 'drawer left');
  near(panel.y, 0, 'drawer top');
  near(panel.height, page.viewportSize().height, 'drawer height');
  const items = await box(modal.locator(rail));
  assert(items.y + items.height <= panel.height + 1);
  await capture(page, name + '-drawer');
  await page.keyboard.press('Escape');
  await expect(modal).toHaveCount(0);
  await expect(open).toBeFocused();
  return { panel, items };
}

async function selection(page, name) {
  const mode = page.locator(action('toggle-entry-selection'));
  const hit = page.locator('[data-slot=entry-select-hit]');
  await expect(hit.first()).toBeHidden();
  await mode.tap();
  for (let i = 0; i < 2; i++) {
    const bounds = await box(hit.nth(i));
    assert(bounds.width >= 44 && bounds.height >= 44);
    await hit.nth(i).tap();
  }
  await expect(page.locator(row + '[data-selected=true]')).toHaveCount(2);
  await expect(page.locator(action('mark-selected-read'))).toBeEnabled();
  await capture(page, name + '-selected');
  await mode.tap();
  await expect(page.locator(action('select-entry') + ':checked')).toHaveCount(0);
  await expect(hit.first()).toBeHidden();
  const trigger = page.locator(action('toggle-entry-filters'));
  await trigger.tap();
  const dialog = page.locator('[data-dialog=source-filter]:modal');
  await expect(dialog).toHaveAttribute('data-presentation', page.viewportSize().width === 1200 ? 'popover' : 'drawer');
  for (const item of ['filter-read', 'filter-unstarred', 'toggle-archived', 'apply-source-filter']) {
    await expect(dialog.locator(action(item))).toBeVisible();
  }
  for (const item of ['filter-unread', 'filter-starred']) {
    await expect(page.locator(action(item))).toHaveCount(1);
    await expect(dialog.locator(action(item))).toHaveCount(0);
  }
  await capture(page, name + '-filters');
  await page.keyboard.press('Escape');
  await expect(trigger).toBeFocused();
}

async function reading(page, name, wide) {
  await page.locator(article).first().tap();
  const section = page.locator(reader);
  await expect(section).toHaveAttribute('data-position-ready', 'true');
  await expect(section).toHaveAttribute('data-directory-placement', wide ? 'rail' : 'drawer');
  await expect(page.locator(search)).toBeVisible();
  const title = await box(page.locator('[data-slot=reader-title]'));
  const body = await box(page.locator('[data-layout=reader-body]'));
  const dock = await box(page.locator(bar));
  if (wide) {
    const dir = await box(page.locator(rail));
    near(title.x, 432, 'reader heading');
    near(body.x, title.x, 'reader text');
    assert(dock.x >= dir.x + dir.width && dock.x + dock.width < title.x);
    await expect(page.locator('[data-directory-level=article][data-active=true]')).toHaveCount(1);
  } else {
    assert(dock.y + dock.height <= page.viewportSize().height + 1);
    await expect(page.locator(rail)).toHaveCount(0);
    await drawerSize(page, name + '-reader');
  }
  await capture(page, name + '-reader');
  const paragraph = section.locator('[data-slot=reader-body-html] p').first();
  // A fast second tap at the exact same coordinates can be a browser
  // double-click. Exercise two independent singles and verify their detail.
  await section.evaluate(el => {
    el.clicks = [];
    el.addEventListener('click', e => el.clicks.push({
      trusted: e.isTrusted, detail: e.detail, tag: e.target.tagName,
    }), {capture: true});
  });
  const y = (await box(paragraph)).y;
  await paragraph.tap();
  await expect(section).toHaveAttribute('data-reader-controls', 'hidden');
  await expect(page.locator(bar)).toHaveCSS('opacity', '0');
  await expect(page.locator(nav)).toHaveCSS('opacity', '0');
  await section.locator('[data-slot=reader-body-html] p').nth(2).tap();
  const clicks = await section.evaluate(el => el.clicks);
  assert.deepEqual(clicks, Array(2).fill({trusted: true, detail: 1, tag: 'P'}));
  await expect(section).toHaveAttribute('data-reader-controls', 'visible');
  await expect(page.locator(nav)).toHaveCSS('opacity', '1');
  await expect(page.locator(bar)).toHaveCSS('opacity', '1');
  near((await box(paragraph)).y, y, 'paragraph');
  if (!wide) await page.locator(action('open-directory')).tap();
  const destination = page.locator(rail + ' [data-directory-level=article][data-nav=reader]:not([data-active=true])').first();
  const target = (await destination.innerText()).trim();
  await destination.tap();
  await expect(page.locator(drawer)).toHaveCount(0);
  await expect(section.locator('[data-slot=reader-title]')).toHaveText(target);
  return { title, body, dock, target, clicks };
}

module.exports = async function oneAxis(page) {
  const css = await readFile(path.join(__dirname, '../../../tests/fixtures/themes/one-axis.css'), 'utf8');
  const bytes = Buffer.byteLength(css);
  assert(bytes <= 64 * 1024);
  await page.setViewportSize({width:1200, height:936});
  const saved = await install(page, css);
  const selectors = await publicSelectors(page, css);
  const cases = [];
  for (const mode of ['light', 'dark']) {
    if (mode === 'dark') {
      await page.setViewportSize({width:1200, height:936});
      await page.goto(fixture.origin + '/settings');
      await page.locator('[data-field=theme-mode]').selectOption('dark');
      await save(page, { ...saved, theme: mode });
    }
    for (const [width, height] of widths) {
      const name = 'axis-' + mode + '-' + width;
      const wide = width === 1200;
      await page.setViewportSize({ width, height });
      for (const route of ['settings', 'feeds', 'entries']) {
        await page.goto(fixture.origin + '/' + route);
        await expect(page.locator('[data-page=' + route + ']')).toBeVisible();
        await expect(page.locator('[data-layout=app-workspace]')).toHaveClass(new RegExp('theme-' + mode));
        await expect(page.locator(search)).toBeVisible();
        if (route !== 'entries') {
          if (wide) near((await box(page.locator('[data-slot=page-title]'))).x, 432, route);
          await capture(page, name + '-' + route);
        }
      }
      await expect(page.locator('[data-page=entries]')).toHaveAttribute('data-position-ready', 'true');
      await expect(page.locator(row)).toHaveCount(8);
      await expect(page.locator('[data-layout=entry-quick-filters]')).toBeVisible();
      const list = wide ? await desktop(page, name) : await drawerSize(page, name);
      await selection(page, name);
      cases.push({ mode, width, height, list, reader: await reading(page, name, wide) });
    }
    assert.deepEqual(await stored(page), { ...saved, theme: mode });
  }
  return { bytes, selectors, cases };
};
