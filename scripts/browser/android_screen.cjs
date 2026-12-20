// Android owns the composite frame. Keep CDP on the original WebView for
// interaction and state checks only, including a round trip after screencap.
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');

function sample() {
  const reader = document.querySelector('[data-page="reader"]');
  return {
    navigation: performance.timeOrigin,
    visible: document.visibilityState === 'visible',
    width: innerWidth,
    article: reader?.dataset.positionKey,
    bars: reader?.dataset.readerControls,
  };
}

async function captureAndroidScreen({page, owner, screen}, expectedBars) {
  owner();
  const before = await page.evaluate(sample);
  assert.equal(before.visible, true, 'WebView not visible at capture');
  if (expectedBars) {
    assert.match(before.article, /^reader:\d+$/);
    assert.equal(before.bars, expectedBars);
  }
  const png = screen();
  owner();
  assert.deepEqual(await page.evaluate(sample), before, 'WebView changed during capture');
  assert.ok(png.subarray(0, 8).equals(Buffer.from('89504e470d0a1a0a', 'hex')) &&
    png.subarray(-12).equals(Buffer.from('0000000049454e44ae426082', 'hex')), 'incomplete Android screenshot');
  return {png, frame: {...before, sha256: createHash('sha256').update(png).digest('hex')}};
}

module.exports = {captureAndroidScreen};
