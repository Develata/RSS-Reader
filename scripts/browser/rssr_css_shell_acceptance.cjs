// A real same-origin build, a fresh server library and one Chromium context.
// Probes intentionally operate on the public DOM, not Dioxus component state.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright/test');
const fixture = require('./directory_fixture.cjs');
const anchors = require('./css_shell/anchors.cjs');
const list = require('./css_shell/list.cjs');
const { layoutFocus } = require('./css_shell/focus.cjs');
const listLayout = require('./css_shell/list_layout.cjs');
const filterLayout = require('./css_shell/filter_layout.cjs');
const filters = require('./css_shell/filters.cjs');
const reader = require('./css_shell/reader.cjs');
const oneAxis = require('./css_shell/one_axis.cjs');
const surfaces = require('./css_shell/surfaces.cjs');
const tokens = require('./css_shell/tokens.cjs');

(async () => {
  const repo = path.resolve(__dirname, '../..');
  const output = path.resolve(process.env.ARTIFACT_DIR || 'target/css-shell-regression');
  await fs.mkdir(output, { recursive: true });
  assert((await fs.realpath(output)).startsWith(await fs.realpath(path.join(repo, 'target')) + path.sep));
  assert.equal(await fs.stat(path.join(output, 'server-work')).then(() => true, () => false),
    false, 'use an empty evidence directory');
  const report = { suite: 'css_shell', status: 'failed', results: [], errors: [] };
  const browser = await chromium.launch({ executablePath: process.env.CHROME_BIN || undefined });
  let page;
  try {
    const context = await browser.newContext({ viewport: { width: 1200, height: 936 }, hasTouch: true });
    await fixture.install(context, repo);
    page = await context.newPage();
    page.setDefaultTimeout(10000);
    page.on('pageerror', error => report.errors.push(String(error)));
    page.on('console', message => {
      if (message.type() === 'error') report.errors.push(message.text());
    });
    for (const run of [
      list.parts, list.panels, anchors, listLayout, filterLayout, filters, filters.quick, layoutFocus, reader.readerOptIn, reader.readerScope, reader.coldRoutes,
      reader.latePreference, reader.lateDirectory, reader.virtualReader, reader.readerWrites, reader.directoryFailure,
      tokens, surfaces, oneAxis,
    ]) {
      const result = { name: run.name, pass: false };
      report.results.push(result);
      try {
        result.evidence = await run(page);
        assert.deepEqual(report.errors, []);
        result.pass = true;
        console.log('PASS', run.name);
      } catch (error) {
        result.error = String(error);
        await page.screenshot({ path: path.join(output, 'failure.png'), timeout: 2000 }).catch(() => {});
        throw error;
      }
    }
    report.status = 'passed';
  } finally {
    if (page) report.serverBuild = fixture.get(page).server.buildId;
    await fs.writeFile(path.join(output, 'acceptance.json'), JSON.stringify(report, null, 2));
    await browser.close();
    if (page) await fixture.get(page).close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
