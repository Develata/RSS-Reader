// System overlays change the asset sequence, independently of the font scale.
const assert = require('node:assert/strict');
const { expect } = require('playwright/test');

async function checkAssetPaths({ shell, page, identity, report, record }) {
    assert.match(identity.serial, /^emulator-\d+$/);
    assert.equal(shell('getprop', 'ro.kernel.qemu'), '1');
    const overlay = 'com.android.theme.font.notoserifsource';
    const overlays = (...args) => shell('cmd', 'overlay', ...args);
    const listed = () => overlays('list', '--user', '0', 'android').split('\n');
    if (!listed().includes('[ ] ' + overlay)) {
        report.assetPaths = { status: 'unavailable', overlay };
        console.log('Asset paths not exercised: expected a disabled', overlay);
        return;
    }

    await record('system-asset-paths-keep-settings-draft', async () => {
        const { pid } = identity;
        let originalActivity;
        const sequence = () => {
            const top = shell('dumpsys', 'activity', 'top').split(/\n\s*ACTIVITY /)
                .find(block => block.startsWith(identity.package + '/') && block.includes('pid=' + pid + ' '));
            assert.ok(top, 'original Activity must remain in the foreground');
            const activity = top.split(/\s+/)[1];
            originalActivity ??= activity;
            assert.equal(activity, originalActivity);
            const current = top.match(/mCurrentConfig=.*?\bas\.(\d+)/);
            assert.ok(current, 'expected foreground Activity asset sequence');
            return Number(current[1]);
        };
        // The clipboard check clears its text but leaves global search open.
        // The settings link is only mounted in the normal navigation mode.
        const nav = page.locator('[data-layout="app-nav-shell"]');
        const initialNav = await nav.getAttribute('data-state');
        if (initialNav === 'search') await nav.locator('[data-action="toggle-search"]').click();
        await expect(nav).toHaveAttribute('data-state', 'normal');
        await nav.locator('[data-nav="settings"]').click();
        const input = page.locator('#settings-refresh-interval');
        const field = await input.elementHandle();
        const dirty = page.locator('[data-layout="settings-save-region"]');
        const sequences = [sequence()];
        let value = (await input.inputValue()) === '73' ? '74' : '73';
        await input.fill(value);
        await expect(input).toHaveValue(value);
        await expect(dirty).toHaveAttribute('data-state', 'dirty');
        const edits = [];
        report.assetPaths = {
            overlay, pid, activity: originalActivity, sequences, initialNav,
            initialValue: await field.inputValue(), edits,
        };

        async function switchOverlay(enabled) {
            overlays(enabled ? 'enable' : 'disable', '--user', '0', overlay);
            await expect.poll(listed).toContain((enabled ? '[x] ' : '[ ] ') + overlay);
            await expect.poll(sequence).not.toBe(sequences.at(-1));
            sequences.push(sequence());
            // Reusing the original handle also catches a replaced WebView or remounted form.
            const retained = await field.inputValue();
            assert.equal(retained, value);
            await expect(dirty).toHaveAttribute('data-state', 'dirty');
            value = String(Number(value) + 1);
            await field.fill(value);
            await expect(input).toHaveValue(value);
            await expect(dirty).toHaveAttribute('data-state', 'dirty');
            edits.push({ enabled, retained, updated: await field.inputValue() });
        }
        try {
            await switchOverlay(true);
            await switchOverlay(false);
        } finally {
            if (listed().includes('[x] ' + overlay)) overlays('disable', '--user', '0', overlay);
            assert.ok(listed().includes('[ ] ' + overlay));
        }
        report.assetPaths.status = 'passed';
    });
}

module.exports = { checkAssetPaths };
