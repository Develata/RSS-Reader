// Exercise the real Windows file dialog, then verify the rendered feedback and isolated SQLite.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs/promises');
const path = require('node:path');
const { DatabaseSync } = require('node:sqlite');
const { chromium, expect } = require('playwright/test');

async function main() {
    const [processArg, processFile, outputArg, output] = process.argv.slice(2);
    assert.deepEqual([processArg, outputArg], ['--process-file', '--artifact-dir']);
    const identity = JSON.parse(await fs.readFile(processFile));
    const work = path.dirname(processFile);
    assert.equal(identity.platform, 'windows');
    assert.equal(path.dirname(identity.exe), work);
    const browser = await chromium.connectOverCDP(identity.cdp, { noDefaults: true });
    const page = browser
        .contexts()[0]
        .pages()
        .find((p) => p.url().includes('dioxus'));
    const db = new DatabaseSync(path.join(work, 'RSS-Reader/library.sqlite3'), { readOnly: true });
    const stored = () =>
        JSON.parse(db.prepare("SELECT value FROM app_settings WHERE key='user_settings'").get().value);
    const original = stored();
    const css = ':root { --rssr-picker-proof: 17; }';
    const file = path.join(work, 'RSS Reader 中文 + (sample).css');
    await fs.writeFile(file, css);
    const report = {
        suite: 'native_files',
        identity,
        status: 'failed',
        checks: [],
        dialogs: [],
        filePath: file,
        pageErrors: [],
    };
    await fs.mkdir(output, { recursive: true });
    try {
        report.viewportWidths = [await page.evaluate(() => innerWidth)];
        page.on('pageerror', (err) => report.pageErrors.push(String(err)));
        await page.locator('[data-nav="settings"]').click();
        const advanced = page.locator('[data-slot="theme-advanced-toggle"]');
        await advanced.click();
        const field = page.locator('#settings-custom-css');
        const draft = '/* keep this draft */';
        await field.fill(draft);
        const notice = page.locator('[data-layout="settings-save-region"] [role="status"]');
        const pick = async (filePath) => {
            await page.locator('[data-action="import-custom-css-file"]').click();
            const cmd = [
                '-NoProfile',
                '-File',
                path.resolve(__dirname, '../native_ui/windows_file_dialog.ps1'),
                '-AppPid',
                String(identity.pid),
            ];
            if (filePath) cmd.push('-FilePath', filePath);
            report.dialogs.push(
                JSON.parse(execFileSync('powershell.exe', cmd, { encoding: 'utf8', timeout: 35000 }))
            );
        };
        await pick();
        await expect(notice).toContainText('已取消载入 CSS 文件');
        assert.equal(await field.inputValue(), draft);
        assert.deepEqual(stored(), original);
        report.checks.push({ name: 'cancel-keeps-draft-and-library', pass: true });
        await pick(file);
        const selection = report.dialogs.at(-1);
        assert.equal(selection.path, file);
        assert.ok(selection.focusSamples >= 2);
        assert.ok(selection.readyFocus.edit && selection.dialogHandle);
        assert.equal(selection.finalFocus.edit, selection.readyFocus.edit);
        for (const sample of [selection.readyFocus, selection.finalFocus]) {
            assert.equal(sample.owner, identity.pid);
            assert.equal(sample.processId, identity.pid);
            assert.equal(sample.foreground, selection.dialogHandle);
            assert.equal(sample.focused, true);
            assert.equal(sample.child, true);
            assert.equal(sample.className, 'Edit');
            assert.equal(sample.controlId, 1148);
        }
        await expect(notice).toContainText('已从文件载入并预览');
        assert.equal(await field.inputValue(), css);
        await expect
            .poll(() =>
                page.evaluate(() =>
                    getComputedStyle(document.documentElement).getPropertyValue('--rssr-picker-proof').trim()
                )
            )
            .toBe('17');
        assert.deepEqual(stored(), original);
        await page.locator('[data-action="save-settings"]').click();
        await expect(notice).toContainText('设置已保存');
        assert.deepEqual(stored(), { ...original, custom_css: css });
        await page.locator('[data-action="activate-home"]').click();
        await page.locator('[data-nav="settings"]').click();
        await advanced.click();
        await expect(field).toHaveValue(css);
        report.checks.push({ name: 'select-preview-save-reopen', pass: true });
        await field.fill('/* unsaved Windows draft */');
        await expect(page.locator('#settings-save-hint')).toContainText('离开此页会放弃未保存修改');
        await page.locator('[data-action="activate-home"]').click();
        await expect(page.locator('[data-page="entries"]')).toBeVisible();
        await page.locator('[data-nav="settings"]').click();
        await advanced.click();
        await expect(field).toHaveValue(css);
        assert.deepEqual(stored(), { ...original, custom_css: css });
        report.checks.push({ name: 'departure-discards-only-unsaved-draft', pass: true });
        assert.deepEqual(report.pageErrors, []);
        report.status = 'passed';
    } catch (error) {
        report.error = String(error.stack);
        throw error;
    } finally {
        await fs.writeFile(path.join(output, 'acceptance.json'), JSON.stringify(report, null, 2));
        db.close();
        await browser.close();
    }
}
main().catch((error) => {
    console.error(error);
    process.exitCode = 1;
});
