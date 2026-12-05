// Repeat the noisiest cell by alternating the build after each individual click.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');
const { makeSeed, collect } = require('./measure.cjs');

async function main() {
    const output = path.resolve(process.argv[2]);
    const { startHarness } = await import(path.resolve('scripts/browser/server_harness.mjs'));
    await fs.mkdir(output, { recursive: true });
    const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROME_BIN });
    const harnesses = [];
    const rows = ['pair,comparison,slot,ordinal,previous,next,dom,twoRaf,orderHash'];
    try {
        // In AA a second instance of the baseline serves the other page.
        for (const [index, arm] of ['A', 'A', 'B'].entries()) {
            const dir = path.join(output, String(index));
            await fs.mkdir(dir, { recursive: true });
            harnesses.push(await startHarness({
                serverBin: process.env[arm + '_RSSR_WEB_BIN'], fixtureBin: process.env[arm + '_RSSR_FIXTURE_BIN'],
                staticDir: process.env[arm + '_PUBLIC_DIR'], seedsDir: path.resolve('tests/fixtures/browser_state'),
                themesDir: path.resolve('assets/themes'), workDir: path.join(dir,'server-work'), artifactDir: dir,
                port: 18633 + index, username: 'smoke', password: 'smoke-pass-123'
            }));
        }
        for (let pair = 1; pair <= 12; pair++) {
            const aa = [1, 4, 9, 12].includes(pair);
            const pages = [], contexts = [];
            try {
                for (const [slot, h] of [harnesses[0], harnesses[aa ? 1 : 2]].entries()) {
                    const context = await browser.newContext({ viewport: { width: 1440, height: 900 },
                        timezoneId: 'Asia/Singapore', locale: 'zh-CN', deviceScaleFactor: 1 });
                    contexts.push(context);
                    const { cookie } = await h.server.useSeed('directory-contract', { edit: makeSeed(2000, 'time') });
                    assert.equal(h.server.buildId, process.env[(slot === 0 || aa ? 'A' : 'B') + '_RSSR_BUILD_ID']);
                    const split = cookie.indexOf('=');
                    await context.addCookies([{name:cookie.slice(0,split), value:cookie.slice(split+1), url:h.server.base, httpOnly:true, sameSite:'Strict'}]);
                    const page = await context.newPage();
                    pages.push(page);
                    await page.goto(h.server.base + '/entries');
                    await page.waitForFunction(() => document.querySelector('[data-page="entries"]')?.dataset.positionReady === 'true' &&
                        document.querySelectorAll('[data-layout="entry-card"][data-position-entry]').length === 50);
                    await collect(page, 1, 2, 2000, 'time', false);
                    await collect(page, 2, 1, 2000, 'time', false);
                }
                let previous = 1;
                for (const [i, next] of [2,3,4,5,6,5,4,3,2,1].entries()) {
                    let orderHash;
                    const order = (i + pair) % 2 ? [0, 1] : [1, 0];
                    for (const [ordinal, slot] of order.entries()) {
                        await pages[slot].bringToFront();
                        const sample = await collect(pages[slot], previous, next, 2000, 'time', false);
                        if (orderHash) assert.equal(orderHash, sample.orderHash);
                        orderHash = sample.orderHash;
                        rows.push([pair, aa ? 'AA' : 'AB', slot, ordinal, previous, next,
                            sample.dom.toFixed(3), sample.twoRaf.toFixed(3), orderHash].join(','));
                    }
                    previous = next;
                }
            } finally {
                for (const context of contexts) await context.close();
            }
            await fs.writeFile(path.join(output,'click-pairs.csv'),rows.join('\n')+'\n');
        }
    } finally {
        await browser.close();
        for (const h of harnesses) await h.close();
    }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
