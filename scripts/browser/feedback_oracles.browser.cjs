// Run the same OPML workflow twice with exactly one incorrect observable result each time.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { chromium } = require('playwright');
const fixture = require('./directory_fixture.cjs');
const { opmlRecovery } = require('./feed_feedback_scenarios.cjs');

async function main() {
  const output = path.resolve(process.env.ARTIFACT_DIR || 'target/feedback-oracles');
  await fs.mkdir(output, { recursive: true });
  const browser = await chromium.launch({ executablePath: process.env.CHROME_BIN, headless: true });
  const report = { suite: 'feedback_oracles', status: 'failed', results: [] };
  try {
    const context = await browser.newContext();
    await fixture.install(context, path.resolve(__dirname, '../..'));
    for (const defect of ['wrong-message', 'missing-write']) {
      const page = await context.newPage();
      let changed = 0;
      if (defect === 'wrong-message') {
        await page.exposeFunction('recordChangedFeedback', () => { changed++; });
        await page.addInitScript(() => {
          new MutationObserver(() => {
            const status = document.querySelector('[data-page="feeds"] [data-layout="status-banner"][role="status"]');
            if (status?.textContent.startsWith('OPML 已导入')) {
              status.textContent = '配置包已导入。';
              window.recordChangedFeedback();
            }
          }).observe(document, { childList: true, characterData: true, subtree: true });
        });
      } else {
        await page.route('**/api/v1/config/opml', async route => {
          if (route.request().method() !== 'POST') return route.continue();
          const body = route.request().postDataJSON();
          const withoutNewFeed = body.raw.replace(/<outline\b[^>]*xmlUrl="https:\/\/matrix\.example\/new\.xml"[^>]*\/>/, '');
          if (withoutNewFeed === body.raw) return route.continue();
          changed++;
          await route.continue({ postData: JSON.stringify({ ...body, raw: withoutNewFeed }) });
        });
      }
      await assert.rejects(() => opmlRecovery(page), error => defect === 'wrong-message'
        ? error.matcherResult?.name === 'toContainText' && error.matcherResult.expected === 'OPML 已导入'
        : error.code === 'ERR_ASSERTION' && error.message.startsWith('persisted subscription count after retry'));
      assert.equal(changed, 1, 'the intended defect occurred exactly once');
      const response = await page.request.get(fixture.origin + '/api/v1/feeds');
      assert.equal(response.status(), 200);
      const persisted = (await response.json()).feeds.some(feed => feed.url === 'https://matrix.example/new.xml');
      assert.equal(persisted, defect === 'wrong-message');
      report.serverBuild = fixture.get(page).server.buildId;
      report.results.push({ name: defect, pass: true, rejected: true, newFeedPersisted: persisted });
      await page.close();
    }
    report.status = 'passed';
  } finally {
    await fs.writeFile(path.join(output, 'controls.json'), JSON.stringify(report, null, 2));
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
