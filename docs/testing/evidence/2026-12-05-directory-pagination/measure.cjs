const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { pathToFileURL } = require('node:url');
const { chromium } = require('playwright');

const root = process.cwd();
const [output, samplesArg] = process.argv.slice(2);
const batches = Number(samplesArg || 4);
const pageSize = 50;
const sequence = [2, 3, 4, 5, 6, 5, 4, 3, 2, 1];
const cells = [
    [800, 'time'],
    [2000, 'source'],
    [2000, 'time'],
    [800, 'source']
];
const digest = (data) => crypto.createHash('sha256').update(data).digest('hex');
const rootSelector = '[data-page="entries"]';
const cardSelector = '[data-layout="entry-card"][data-position-entry]';

function makeSeed(count, mode) {
    return ({ core, app_state: app, entry_content: bodies, entry_flags: flags }) => {
        const feed = core.feeds[0],
            entry = core.entries[0];
        core.feeds = Array.from({ length: 40 }, (_, i) => ({
            ...feed,
            id: i + 1,
            title: '来源 ' + i,
            url: 'https://example.invalid/feeds/' + (i + 1) + '.xml'
        }));
        core.entries = Array.from({ length: count }, (_, i) => {
            const id = count - i;
            const stamp = new Date(Date.UTC(2026, 8, 1, 8) - i * 7 * 3600000)
                .toISOString()
                .replace('T', ' ')
                .replace('.000Z', '.0 +00:00:00');
            return {
                ...entry,
                id,
                feed_id: (i % 40) + 1,
                external_id: 'entry-' + id,
                dedup_key: 'entry-' + id,
                url: 'https://example.invalid/entry/' + id,
                title: '分页测量文章 ' + id,
                published_at: stamp,
                first_seen_at: stamp,
                created_at: stamp,
                updated_at: stamp,
                has_content: false
            };
        });
        core.next_feed_id = 41;
        core.next_entry_id = count + 1;
        core.settings.entries_page_size = pageSize;
        core.settings.archive_after_months = 0;
        core.settings.theme = 'light';
        app.entries_workspace.grouping_mode = mode;
        app.entries_workspace.show_archived = true;
        flags.entries = [];
        bodies.entries = [];
    };
}

async function collect(page, current, next, count, mode, timed) {
    await page.evaluate(async () => {
        await window.__rssrEntryDirectoryTracker?.whenSettled?.();
    });
    const action = '[data-action="entry-page-' + (next > current ? 'next' : 'previous') + '"]';
    const button = page.locator(action);
    await button.scrollIntoViewIfNeeded();
    await page.evaluate(async () => {
        await window.__rssrEntryDirectoryTracker?.whenSettled?.();
    });
    await page.evaluate(
        ({ action, current, next, count, mode, pageSize, rootSelector, cardSelector }) => {
            const root = document.querySelector(rootSelector);
            if (Number(root.dataset.positionPage) !== current || document.visibilityState !== 'visible')
                throw Error('unexpected starting page or hidden tab');
            performance.clearMarks();
            const high = count - (next - 1) * pageSize;
            const low = high - pageSize + 1;
            window.__turnSample = new Promise((resolve, reject) => {
                let start = null,
                    listenerDelay,
                    dom,
                    ids;
                const cleanup = () => {
                    clearTimeout(timeout);
                    observer.disconnect();
                    window.removeEventListener('click', onClick, true);
                };
                const timeout = setTimeout(() => {
                    cleanup();
                    reject(
                        Error(
                            'page turn did not settle: ' +
                                JSON.stringify({
                                    current: root.dataset.positionPage,
                                    next,
                                    ready: root.dataset.positionReady,
                                    observedIds: [...root.querySelectorAll(cardSelector)].map((n) =>
                                        Number(n.dataset.positionEntry)
                                    ),
                                    pager: document.querySelector(
                                        '[data-slot="entry-pagination-status"]'
                                    )?.textContent,
                                    group: root.querySelector('[data-layout="entry-groups"]')?.dataset
                                        .groupingMode,
                                    low,
                                    high
                                })
                        )
                    );
                }, 8000);
                function complete() {
                    if (
                        start === null ||
                        dom !== undefined ||
                        Number(root.dataset.positionPage) !== next ||
                        root.dataset.positionReady !== 'true'
                    )
                        return;
                    const at = performance.now();
                    const nodes = [...root.querySelectorAll(cardSelector)];
                    const result = nodes.map((n) => Number(n.dataset.positionEntry));
                    if (
                        result.length !== pageSize ||
                        Math.min(...result) !== low ||
                        Math.max(...result) !== high ||
                        new Set(result).size !== pageSize
                    )
                        return;
                    const grouping = root.querySelector('[data-layout="entry-groups"]');
                    if (
                        grouping?.dataset.groupingMode !== mode ||
                        document
                            .querySelector('[data-slot="entry-pagination-status"]')
                            .textContent.trim() !==
                            next + ' / ' + Math.ceil(count / pageSize)
                    )
                        return;
                    ids = result;
                    dom = at - start;
                    requestAnimationFrame(() =>
                        requestAnimationFrame(() => {
                            const twoRaf = performance.now() - start;
                            cleanup();
                            if (
                                document.visibilityState !== 'visible' ||
                                Number(root.dataset.positionPage) !== next ||
                                [...root.querySelectorAll(cardSelector)].some(
                                    (n, i) => Number(n.dataset.positionEntry) !== ids[i]
                                )
                            )
                                return reject(Error('page changed before frame proxy'));
                            const marks = performance
                                .getEntriesByType('mark')
                                .filter((x) => x.name.startsWith('directory:'))
                                .map((x) => [x.name.slice(10), x.startTime]);
                            resolve({ dom, twoRaf, listenerDelay, ids, marks });
                        })
                    );
                }
                function onClick(event) {
                    if (
                        start === null &&
                        event.target instanceof Element &&
                        event.target.closest(action)
                    ) {
                        if (!event.isTrusted) {
                            cleanup();
                            return reject(Error('untrusted click'));
                        }
                        start = event.timeStamp;
                        listenerDelay = performance.now() - start;
                        queueMicrotask(complete);
                    }
                }
                const observer = new MutationObserver(complete);
                observer.observe(root, {
                    childList: true,
                    attributes: true,
                    subtree: true,
                    characterData: true
                });
                window.addEventListener('click', onClick, true);
            });
            window.__turnSample.catch(() => {});
        },
        { action, current, next, count, mode, pageSize, rootSelector, cardSelector }
    );
    await button.click({ timeout: 10000 });
    const { marks, ids, ...result } = await page.evaluate(() => window.__turnSample);
    if (timed) {
        const spans = [
            ['keys', 'keys'],
            ['full', 'full'],
            ['model', 'model'],
            ['presenter', 'presenter']
        ];
        for (const [key, prefix] of spans) {
            const starts = marks.filter((m) => m[0] === prefix + '-start'),
                ends = marks.filter((m) => m[0] === prefix + '-end');
            assert.equal(starts.length, ends.length, JSON.stringify(marks));
            const expectReuse =
                process.env.DIRECTORY_EXPECT_CACHED === '1' && (key === 'full' || key === 'model');
            assert.equal(starts.length, expectReuse ? 0 : 1, JSON.stringify(marks));
            result[key] = starts.reduce((sum, m, i) => sum + ends[i][1] - m[1], 0);
        }
        result.directory = result.full + result.model;
    } else assert.deepEqual(marks, []);
    return { ...result, orderHash: digest(JSON.stringify(ids)) };
}

async function main() {
    assert(
        output &&
            process.env.PUBLIC_DIR &&
            process.env.RSSR_WEB_BIN &&
            process.env.RSSR_FIXTURE_BIN &&
            process.env.RSSR_BUILD_ID
    );
    const timed = process.env.DIRECTORY_TIMED === '1';
    const dir = path.resolve(output);
    fs.mkdirSync(dir, { recursive: true });
    const { startHarness } = await import(
        pathToFileURL(path.join(root, 'scripts/browser/server_harness.mjs'))
    );
    const h = await startHarness({
        serverBin: process.env.RSSR_WEB_BIN,
        fixtureBin: process.env.RSSR_FIXTURE_BIN,
        staticDir: process.env.PUBLIC_DIR,
        seedsDir: path.join(root, 'tests/fixtures/browser_state'),
        themesDir: path.join(root, 'assets/themes'),
        workDir: path.join(dir, 'server-work'),
        artifactDir: dir,
        port: 18631,
        username: 'smoke',
        password: 'smoke-pass-123'
    });
    const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROME_BIN });
    const raw = {
        build: process.env.RSSR_BUILD_ID,
        timed,
        batches,
        viewport: [1440, 900],
        timezone: 'Asia/Singapore',
        host: [os.arch(), os.release(), os.cpus()[0]?.model],
        browser: browser.version(),
        samples: []
    };
    try {
        const offset = Number(process.env.DIRECTORY_BATCH_OFFSET || 0);
        for (let b = offset; b < offset + batches; b++) {
            for (let position = 0; position < cells.length; position++) {
                const [count, mode] = cells[(position + b) % cells.length];
                const ctx = await browser.newContext({
                    viewport: { width: 1440, height: 900 },
                    timezoneId: raw.timezone,
                    locale: 'zh-CN',
                    deviceScaleFactor: 1
                });
                try {
                    const { cookie } = await h.server.useSeed('directory-contract', {
                        edit: makeSeed(count, mode)
                    });
                    assert.equal(h.server.buildId, raw.build);
                    const eq = cookie.indexOf('=');
                    await ctx.addCookies([
                        {
                            name: cookie.slice(0, eq),
                            value: cookie.slice(eq + 1),
                            url: h.server.base,
                            httpOnly: true,
                            sameSite: 'Strict'
                        }
                    ]);
                    const page = await ctx.newPage();
                    const errors = [];
                    page.on('pageerror', (e) => errors.push(e.message));
                    await page.goto(h.server.base + '/entries');
                    await page.waitForFunction(
                        ({ pageSize, cardSelector, mode }) =>
                            document.querySelector('[data-page="entries"]')?.dataset.positionReady ===
                                'true' &&
                            document.querySelector('[data-layout="entry-groups"]')?.dataset
                                .groupingMode === mode &&
                            document.querySelectorAll(cardSelector).length === pageSize,
                        { pageSize, cardSelector, mode }
                    );
                    if (timed) {
                        const cold = await page.evaluate(() =>
                            ['full', 'model'].map(
                                (name) =>
                                    performance.getEntriesByName('directory:' + name + '-end').length
                            )
                        );
                        assert(
                            cold.every((count) => count >= 1),
                            'missing initial directory build marks'
                        );
                    }
                    let previous = 1;
                    for (const [index, next] of [2, 1, ...sequence].entries()) {
                        const sample = await collect(page, previous, next, count, mode, timed);
                        if (index >= 2)
                            raw.samples.push({ batch: b + 1, count, mode, previous, next, ...sample });
                        previous = next;
                    }
                    assert.deepEqual(errors, []);
                    fs.writeFileSync(
                        path.join(dir, 'samples.json'),
                        JSON.stringify(raw, null, 2) + '\n'
                    );
                    console.log('completed', b + 1, count, mode);
                } finally {
                    await ctx.close();
                }
            }
        }
        assert.equal(raw.samples.length, batches * cells.length * sequence.length);
    } finally {
        await browser.close();
        await h.close();
    }
}

module.exports = { makeSeed, collect };
if (require.main === module) {
    main().catch((e) => {
        console.error(e);
        process.exitCode = 1;
    });
}
