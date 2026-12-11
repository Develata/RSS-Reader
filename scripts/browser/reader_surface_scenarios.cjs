const assert = require('node:assert/strict');
const { expect } = require('playwright/test');
const { openSeed } = require('./directory_fixture.cjs');
const { expectBars } = require('./reader_controls_scenarios.cjs');

async function surface(page) {
  return page.evaluate(() => {
    const ctx = document.createElement('canvas').getContext('2d', {willReadFrequently: true});
    function paint(color, backing) {
      ctx.clearRect(0, 0, 1, 1);
      if (backing) { ctx.fillStyle = backing; ctx.fillRect(0, 0, 1, 1); }
      ctx.fillStyle = color; ctx.fillRect(0, 0, 1, 1);
      return Array.from(ctx.getImageData(0, 0, 1, 1).data);
    }
    function luminance(rgb) {
      return rgb.slice(0, 3).reduce((total, channel, i) => {
        const v = channel / 255;
        return total + [0.2126, 0.7152, 0.0722][i] * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
      }, 0);
    }
    return ['[data-layout="app-nav-shell"]', '[data-layout="reader-bottom-bar"]'].map((selector, i) => {
      const bar = document.querySelector(selector);
      const css = getComputedStyle(bar);
      const ink = getComputedStyle(bar.querySelector(i ? '[data-action="mark-read"] [data-slot="reader-bottom-bar-label"]' : '[data-action="toggle-search"]')).color;
      const foreground = luminance(paint(ink));
      const contrast = Math.min(...['white', 'black'].map(backing => {
        const background = luminance(paint(css.backgroundColor, backing));
        return (Math.max(foreground, background) + .05) / (Math.min(foreground, background) + .05);
      }));
      return {alpha: paint(css.backgroundColor)[3], blur: css.backdropFilter, contrast};
    });
  });
}

exports.readerSurfaces = async (page, record) => {
  const media = await page.context().newCDPSession(page);
  try {
    for (const preset of [null, 'amethyst-glass']) for (const mode of ['light', 'dark']) {
      const name = (preset || 'default') + '-' + mode;
      await record('READER surface ' + name, async () => {
        await page.setViewportSize({width: 1280, height: 1000});
        await page.emulateMedia({colorScheme: mode, reducedMotion: 'reduce'});
        await openSeed(page, 'reader-demo', '/entries/2', preset, ({core, entry_content}) => {
          core.settings.theme = mode;
          entry_content.entries.find(entry => entry.entry_id === 2).content_html = '<p>这是一篇一屏就能读完的短文。</p>';
        });
        await expect(page.locator('[data-page="reader"]')).toHaveAttribute('data-position-ready', 'true');
        await expectBars(page, true);
        const glass = await surface(page);
        for (const [i, bar] of glass.entries()) {
          assert.ok(bar.alpha > 180 && bar.alpha < 250 && bar.blur !== 'none', JSON.stringify({name, i, bar}));
          assert.ok(bar.contrast >= (i ? 4.5 : 3), 'contrast over black and white: ' + JSON.stringify({name, i, bar}));
        }
        for (const feature of ['prefers-reduced-transparency', 'forced-colors']) {
          await media.send('Emulation.setEmulatedMedia', {features: [
            {name: 'prefers-color-scheme', value: mode}, {name: feature, value: feature === 'forced-colors' ? 'active' : 'reduce'},
          ]});
          const bars = await surface(page);
          assert.ok(bars.every(bar => bar.alpha === 255 && bar.blur === 'none'), feature + ': ' + JSON.stringify(bars));
        }
        await media.send('Emulation.setEmulatedMedia', {features: []});
        const p = page.locator('[data-layout="reader-body"] p');
        assert.ok(await page.evaluate(() => document.scrollingElement.scrollHeight <= innerHeight + 1), 'short article fits');
        await p.click(); await expectBars(page, false);
        await page.mouse.wheel(0, 120);
        await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        await expectBars(page, false);
        await p.click(); await expectBars(page, true);
      });
    }
  } finally {
    await media.detach();
  }
};
