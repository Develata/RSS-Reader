// Real system input in the ephemeral emulator. CDP observes the same foreground WebView.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { chromium, expect } = require('playwright/test');
const { readImeShown } = require('./android_ime_state.cjs');
const { inputTree } = require('./android_accessibility_tree.cjs');

async function main() {
    const [, processFile, , output] = process.argv.slice(2);
    const identity = JSON.parse(await fs.readFile(processFile));
    assert.equal(identity.platform, 'android');
    assert.equal(identity.package, 'io.github.develata.rssreader.backpolicytest');
    const adb = (...args) =>
        execFileSync('adb', ['-s', identity.serial, ...args], { encoding: 'utf8', timeout: 25000, stdio: 'pipe' }).trim();
    const shell = (...args) => adb('shell', ...args);
    const setting = (group, key, value) =>
        value === 'null'
            ? shell('settings', 'delete', group, key)
            : shell('settings', 'put', group, key, value);
    const owner = () => {
        assert.equal(shell('pidof', '-s', identity.package), String(identity.pid));
        assert.ok(
            shell('dumpsys', 'activity', 'activities')
                .split('\n')
                .some(
                    (line) =>
                        /(?:mResumedActivity|topResumedActivity)/.test(line) &&
                        line.includes(identity.package + '/')
                )
        );
    };
    const input = (...keys) => {
        owner();
        shell('input', ...keys.map(String));
    };
    const bounds = (node) => {
        const match = /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(node || '');
        assert.ok(match, 'expected an accessible system node with screen bounds');
        return match.slice(1).map(Number);
    };
    assert.equal(shell('pidof', '-s', identity.package), String(identity.pid));
    const browser = await chromium.connectOverCDP(identity.cdp, { noDefaults: true });
    const page = browser
        .contexts()[0]
        .pages()
        .find((p) => p.url().includes('dioxus'));
    const report = {
        suite: 'native_input',
        identity,
        viewportWidths: [await page.evaluate(() => innerWidth)],
        checks: [],
        status: 'failed',
        pageErrors: [],
        offlineReads: [],
    };
    const imeShown = () => readImeShown(shell, async () => {
        owner();
        assert.ok(await page.evaluate(() => document.hasFocus() && !document.hidden), 'lost WebView focus');
    }, report.offlineReads, () => adb('get-state'));
    const oldIme = shell('settings', 'get', 'secure', 'show_ime_with_hard_keyboard');
    const oldScale = shell('settings', 'get', 'system', 'font_scale');
    const search = page.locator('[data-field="entry-search"]');
    const title = page.locator('[data-slot="entry-card-title"]').first();
    await fs.mkdir(output, { recursive: true });
    const record = async (name, action) => {
        try {
            await action();
            report.checks.push({ name, pass: true });
        } catch (error) {
            report.checks.push({ name, pass: false, error: String(error.stack) });
            throw error;
        }
    };
    try {
        page.on('pageerror', (err) => report.pageErrors.push(String(err)));
        await record('system-keyboard-back-keeps-search', async () => {
            setting('secure', 'show_ime_with_hard_keyboard', '1');
            await expect(page.locator('[data-page="entries"][data-position-ready="true"]')).toBeVisible({
                timeout: 20000,
            });
            await expect(title).toContainText('Reading baseline');
            await page.locator('[data-action="toggle-search"]').click();
            await expect(search).toBeVisible();
            await search.click();
            await expect.poll(imeShown, { timeout: 10000 }).toBe(true);
            for (const sample of ['baseline', 'ReadingBaseline', 'baseline']) {
                await search.fill('');
                input('text', sample);
                await expect(search).toHaveValue(sample);
            }
            report.keyboard = { before: await imeShown(), typed: await search.inputValue() };
            input('keyevent', '4');
            await expect.poll(imeShown).toBe(false);
            await expect(search).toHaveValue('baseline');
            await expect(page.locator('[data-page="entries"]')).toBeVisible();
            await expect(page.locator('[data-layout="exit-hint"]')).toHaveCount(0);
            Object.assign(report.keyboard, {
                after: await imeShown(),
                retained: await search.inputValue(),
                entries: await page.locator('[data-page="entries"]').isVisible(),
                hints: await page.locator('[data-layout="exit-hint"]').count(),
            });
            await search.press('Enter');
            const options = page.locator('.entries-view-options');
            await options.locator('summary').click();
            await options.locator('[data-action="clear-entry-filters"]').click();
            await expect(search).toHaveValue('');
            // Clearing remounts the search field. Its focus closes the menu. A second
            // click can reopen it between reading "open" and dispatching the click.
            await expect(search).toBeFocused();
            await expect(options).toHaveJSProperty('open', false);
            if (await imeShown()) input('keyevent', '4');
        });
        await record('long-press-copy-and-paste', async () => {
            await title.click();
            const body = page.locator('[data-slot="reader-body-html"]');
            await expect(body).toBeVisible();
            await expect(page.locator('[data-page="reader"][data-position-ready="true"]')).toBeVisible();
            const trees = report.treeSamples = { reader: [], selection: [] };
            const xml = await inputTree(adb, owner, identity.pid, false, trees.reader);
            const nodes = xml.match(/<node\b[^>]+>/g) || [];
            const view = bounds(nodes.find((n) => n.includes('class="android.webkit.WebView"')));
            const word = await body.evaluate(async (el) => {
                const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
                while (walker.nextNode()) {
                    const n = walker.currentNode,
                        offset = n.textContent.indexOf('Reading baseline preserves');
                    if (offset < 0) continue;
                    n.parentElement.scrollIntoView({ block: 'center' });
                    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
                    const range = document.createRange();
                    range.setStart(n, offset + 2);
                    range.setEnd(n, offset + 3);
                    const r = range.getBoundingClientRect();
                    return { x: r.x + r.width / 2, y: r.y + r.height / 2, width: innerWidth };
                }
                throw Error('fixture word missing');
            });
            const scale = (view[2] - view[0]) / word.width;
            const x = Math.round(view[0] + word.x * scale),
                y = Math.round(view[1] + word.y * scale);
            // Edge-to-edge WebViews may report clipped accessibility bounds. Calibrate one OS touch.
            await page.evaluate(() =>
                document.addEventListener(
                    'pointerdown',
                    (e) => {
                        window.__rssrInputPoint = { x: e.clientX, y: e.clientY };
                    },
                    { capture: true, once: true }
                )
            );
            input('tap', x, y);
            await page.waitForFunction(() => window.__rssrInputPoint);
            const observed = await page.evaluate(() => window.__rssrInputPoint);
            const tx = x + Math.round((word.x - observed.x) * scale),
                ty = y + Math.round((word.y - observed.y) * scale);
            report.touch = { word, view, observed, tx, ty };
            await page.evaluate(() =>
                document.addEventListener(
                    'pointerdown',
                    (e) => {
                        window.__rssrTouchedText = document.caretRangeFromPoint(e.clientX, e.clientY);
                    },
                    { capture: true, once: true }
                )
            );
            input('swipe', tx, ty, tx, ty, 950);
            // The OS chooses a word boundary for the device language. Check the actual glyph under the finger.
            const selectionAtTouch = () =>
                page.evaluate(() => {
                    const caret = window.__rssrTouchedText,
                        selection = getSelection();
                    if (!caret || !selection.rangeCount || !selection.toString().trim()) return '';
                    const range = selection.getRangeAt(0);
                    if (!range.startContainer.parentElement.closest('[data-slot="reader-body-html"] p'))
                        return '';
                    return range.isPointInRange(caret.startContainer, caret.startOffset)
                        ? selection.toString()
                        : '';
                });
            await expect.poll(selectionAtTouch).not.toBe('');
            const selected = await selectionAtTouch();
            report.selected = selected;
            const menu = await inputTree(adb, owner, identity.pid, true, trees.selection);
            await fs.writeFile(path.join(output, 'selection.xml'), menu);
            const copy = bounds(
                (menu.match(/<node\b[^>]+>/g) || []).find((n) =>
                    /(?:text|content-desc)="(?:Copy|COPY|复制)"/.test(n)
                )
            );
            input('tap', Math.floor((copy[0] + copy[2]) / 2), Math.floor((copy[1] + copy[3]) / 2));
            await page.locator('[data-nav="back"]').click();
            if (!(await search.isVisible())) await page.locator('[data-action="toggle-search"]').click();
            await search.click();
            input('keyevent', '279'); // KEYCODE_PASTE, delivered by Android to its focused editor.
            await expect(search).toHaveValue(selected);
            report.pasted = await search.inputValue();
            await search.fill('');
            await search.press('Enter');
            if (await imeShown()) input('keyevent', '4');
        });
        await record('system-font-scale-and-action-hit-test', async () => {
            const glyph = () =>
                page
                    .locator('[data-slot="entry-card-title"]')
                    .first()
                    .evaluate((el) => {
                        const r = document.createRange();
                        r.selectNodeContents(el);
                        return r.getClientRects()[0].height;
                    });
            const before = await glyph();
            setting('system', 'font_scale', '2.0');
            await expect.poll(() => Number(shell('settings', 'get', 'system', 'font_scale'))).toBe(2);
            // Font changes must leave the current Activity, WebView and route available.
            const pid = Number(shell('pidof', '-s', identity.package));
            assert.equal(pid, identity.pid);
            await expect.poll(glyph, { timeout: 15000 }).toBeGreaterThan(before * 1.25);
            report.fontHeights = {
                before, after: await glyph(), pid, scale: Number(shell('settings', 'get', 'system', 'font_scale')),
            };
            await page.locator('[data-slot="entry-card-title"]').first().click();
            const reader = page.locator('[data-page="reader"][data-position-ready="true"]');
            await expect(reader).toBeVisible();
            const article = await reader.getAttribute('data-position-key');
            assert.match(article, /^reader:[1-9]\d*$/);
            const bar = page.locator('[data-layout="reader-bottom-bar"]');
            const controls = bar.getByRole('button');
            await expect(controls).toHaveCount(4);
            report.readerActions = await controls.evaluateAll((buttons) =>
                buttons.map((el) => {
                    const r = el.getBoundingClientRect();
                    return {
                        action: el.dataset.action || el.dataset.nav,
                        label: el.innerText.trim(),
                        width: r.width,
                        height: r.height,
                        onScreen:
                            r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight,
                        hit: el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)),
                    };
                })
            );
            for (const action of report.readerActions) {
                assert.ok(
                    action.label &&
                        action.onScreen &&
                        action.hit &&
                        action.width >= 44 &&
                        action.height >= 44,
                    'visible 44px reading action: ' + JSON.stringify(action)
                );
            }
            const button = bar.locator('[data-action="toggle-starred"]');
            const previous = await button.getAttribute('aria-pressed');
            assert.ok(['true', 'false'].includes(previous));
            const state = (value) => value === 'true' ? 'starred' : 'unstarred';
            await expect(button).toHaveAttribute('data-state', state(previous));
            const expected = previous === 'true' ? 'false' : 'true';
            await button.click();
            await expect(button).toHaveAttribute('aria-pressed', expected);
            await expect(button).toHaveAttribute('data-state', state(expected));
            await expect(button).toBeEnabled();
            report.star = {
                article, previous, pressed: await button.getAttribute('aria-pressed'),
                state: await button.getAttribute('data-state'),
            };
            await page.locator('[data-nav="back"]').click();
            const card = page.locator(`[data-position-entry="${article.slice('reader:'.length)}"]`);
            const restored = card.locator('[data-action="toggle-starred"]');
            await expect(restored).toHaveAttribute('aria-pressed', expected);
            await expect(restored).toHaveAttribute('aria-label', expected === 'true' ? '取消收藏' : '收藏文章');
            report.star.entry = await card.getAttribute('data-position-entry');
            report.star.restored = await restored.getAttribute('aria-pressed');
            report.star.label = await restored.getAttribute('aria-label');
            console.log('B06 system font, reading targets and list readback', JSON.stringify({
                font: report.fontHeights, buttons: report.readerActions, star: report.star,
            }));
        });
        await require('./android_asset_paths.cjs').checkAssetPaths({ shell, page, identity, report, record });
        assert.deepEqual(report.pageErrors, []);
        report.status = 'passed';
    } finally {
        const passed = report.status === 'passed';
        for (const args of [['system', 'font_scale', oldScale], ['secure', 'show_ime_with_hard_keyboard', oldIme]]) {
            try {
                setting(...args);
            } catch (error) {
                (report.restoreErrors ??= []).push(String(error));
                report.status = 'failed';
            }
        }
        await fs.writeFile(path.join(output, 'acceptance.json'), JSON.stringify(report, null, 2));
        await browser.close();
        if (passed && report.restoreErrors) throw Error(report.restoreErrors.join('\n'));
    }
}
main().catch((e) => {
    console.error(e);
    process.exitCode = 1;
});
