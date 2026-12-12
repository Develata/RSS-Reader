// Exercise the Android task boundary, including a fresh launcher entry after a confirmed exit.
const assert = require('node:assert/strict');
const { chromium, expect } = require('playwright/test');

const {taskState, expectTaskRemoved} = require('./android_task_state.cjs');

async function withLauncherPage(adb, pkg, run) {
  adb('shell', 'am', 'start', '-W', '-a', 'android.intent.action.MAIN', '-c', 'android.intent.category.LAUNCHER',
    '-n', pkg + '/dev.dioxus.main.MainActivity');
  const pid = adb('shell', 'pidof', '-s', pkg).trim();
  assert.match(pid, /^\d+$/);
  const port = adb('forward', 'tcp:0', 'localabstract:webview_devtools_remote_' + pid).trim();
  assert.match(port, /^\d+$/);
  const endpoint = 'http://127.0.0.1:' + port;
  let browser;
  try {
    await expect.poll(async () => {
      try {
        const targets = await (await fetch(endpoint + '/json/list', {signal: AbortSignal.timeout(1500)})).json();
        return targets.some(t => t.type === 'page' && /dioxus/.test(t.url));
      } catch { return false; }
    }, {timeout: 30000, message: 'launcher opened the candidate WebView'}).toBe(true);
    browser = await chromium.connectOverCDP(endpoint, {noDefaults: true});
    const page = browser.contexts().flatMap(ctx => ctx.pages()).find(p => /dioxus/.test(p.url()));
    await expect(page.locator('[data-page="entries"]')).toHaveAttribute('data-position-ready', 'true', {timeout: 30000});
    await run(page);
  } finally {
    try { await browser?.close(); } finally { adb('forward', '--remove', 'tcp:' + port); }
  }
}

async function androidHomeExit({page, adb, pkg, check, report, systemBack, screenshot}) {
  const shell = (...args) => adb('shell', ...args);
  const component = pkg + '/dev.dioxus.main.MainActivity';
  const hint = page.getByRole('status').filter({hasText: '再按一次返回键退出'});
  const state = () => taskState(shell, pkg);
  const original = state();
  assert.equal(original.foreground, component);
  assert.ok(original.activities.includes(original.foregroundTask) && original.recents.includes(original.foregroundTask),
    'active task must be observable in both Android services: ' + JSON.stringify(original));
  report.initialTask = original;
  report.resumes = [];
  const background = async () => {
    shell('input', 'keyevent', '3'); // System Home preserves the existing task.
    await expect.poll(() => state().foreground).not.toBe(component);
  };
  const resume = async () => {
    shell('am', 'start', '-W', '-n', component);
    await expect.poll(() => shell('dumpsys', 'window').split('\n')
      .some(line => line.includes('mCurrentFocus=Window') && line.includes(component))).toBe(true);
    // Android routes Back to the focused Activity even when a touch-only page has no focused DOM element.
    await expect.poll(() => page.evaluate(() => document.visibilityState)).toBe('visible');
    const task = state();
    assert.deepEqual(task, original);
    await expect(hint).toHaveCount(0);
    const hintCount = await hint.count();
    report.resumes.push({task, hintCount});
    assert.equal(hintCount, 0);
  };

  await check('home-hint-expires-and-rearms', async () => {
    await page.evaluate(() => {
      let shownAt;
      const observer = new MutationObserver(() => {
        if (document.querySelector('[data-layout="exit-hint"]')) shownAt ??= performance.now();
        else if (shownAt !== undefined) {
          window.__homeHintDurationMs = performance.now() - shownAt;
          observer.disconnect();
        }
      });
      observer.observe(document.documentElement, {childList: true, subtree: true});
    });
    systemBack(); await expect(hint).toHaveText('再按一次返回键退出'); await expect(hint).toBeVisible();
    assert.deepEqual(state(), original);
    report.hintText = await hint.innerText();
    await screenshot('home-exit-hint');
    await expect(hint).toHaveCount(0, {timeout: 6500});
    const lifetime = await page.evaluate(() => window.__homeHintDurationMs);
    assert.ok(lifetime >= 4500 && lifetime < 6500, 'five-second visible prompt: ' + lifetime);
    systemBack(); await expect(hint).toBeVisible();
    assert.deepEqual(state(), original);
    report.hintLifetimeMs = lifetime;
  });
  await check('home-resume-cancels-exit-and-old-timeout', async () => {
    await background(); await page.waitForTimeout(1800); await resume();
    systemBack(); await expect(hint).toBeVisible();
    await page.waitForTimeout(3400); await expect(hint).toBeVisible();
    await background(); await resume();
  });

  const card = page.locator('[data-layout="entry-card"]').first();
  const articleId = await card.getAttribute('data-position-entry');
  assert.match(articleId, /^\d+$/);
  const starSelector = '[data-position-entry="' + articleId + '"] [data-action="toggle-starred"]';
  const star = page.locator(starSelector);
  const previous = await star.getAttribute('aria-pressed');
  assert.ok(['true', 'false'].includes(previous));
  const saved = previous === 'true' ? 'false' : 'true';
  await star.click(); await expect(star).toHaveAttribute('aria-pressed', saved); await expect(star).toBeEnabled();
  await check('home-confirmed-back-removes-activity-and-recents', async () => {
    const before = state();
    assert.deepEqual(before, original);
    report.starBeforeExit = {articleId, previous, saved: await star.getAttribute('aria-pressed')};
    systemBack(); await expect(hint).toBeVisible();
    systemBack();
    report.confirmedExit = {before, after: await expectTaskRemoved(shell, pkg)};
  });
  await withLauncherPage(adb, pkg, async relaunched => {
    await check('launcher-opens-new-task-with-saved-article', async () => {
      const fresh = state();
      assert.equal(fresh.foreground, component);
      assert.notEqual(fresh.foregroundTask, original.foregroundTask);
      assert.deepEqual(fresh.activities, [fresh.foregroundTask]);
      assert.deepEqual(fresh.recents, [fresh.foregroundTask]);
      await expect(relaunched.locator('[data-layout="exit-hint"]')).toHaveCount(0);
      const restoredStar = relaunched.locator(starSelector);
      await expect(restoredStar).toHaveAttribute('aria-pressed', saved);
      const restored = await restoredStar.evaluate(el => ({
        articleId: el.closest('[data-position-entry]').dataset.positionEntry,
        saved: el.getAttribute('aria-pressed'),
      }));
      report.relaunch = {task: fresh, ...restored};
    });
    await check('home-two-immediate-system-backs-remove-new-task', async () => {
      report.rapidStart = state();
      assert.deepEqual(report.rapidStart, report.relaunch.task);
      shell('input', 'keyevent', '4', '4'); // Two distinct presses, no wait for a frame or a hint.
      report.rapidExit = await expectTaskRemoved(shell, pkg);
    });
  });
  const {hintText, hintLifetimeMs, resumes, confirmedExit, relaunch, rapidStart, rapidExit} = report;
  console.log('B09-B11 test APK', JSON.stringify({
    hintText, hintLifetimeMs, resumes, confirmedExit, relaunch, rapidStart, rapidExit,
  }));
}
module.exports = { androidHomeExit };
