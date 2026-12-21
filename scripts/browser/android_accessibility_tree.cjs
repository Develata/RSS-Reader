const assert = require('node:assert/strict');
const {randomUUID} = require('node:crypto');
const {setTimeout: sleep} = require('node:timers/promises');

function readAndroidTree(adb, remote, windows = false, {allowEmpty = false, allowNull = allowEmpty} = {}) {
  try {
    try {
      // UIAutomator can return success but report a missing root on stderr without writing XML.
      const result = adb('shell', 'uiautomator', 'dump', ...(windows ? ['--windows'] : []),
        '--compressed', remote, ...(allowNull ? ['2>&1'] : []));
      if (allowNull && result.trim() === 'ERROR: null root node returned by UiTestAutomationBridge.') return null;
    } catch (error) {
      // Android can reclaim the instrumentation after it has finished writing the tree.
      if (error.status !== 137) throw error;
    }
    const xml = adb('exec-out', 'cat', remote).trimEnd();
    // During launch only, a complete empty hierarchy is a sample, never a successful match.
    if (allowEmpty && /^(?:<\?xml[^>]*>\s*)?<hierarchy\b[^>]*(?:\/>|>\s*<\/hierarchy>)$/.test(xml)) return xml;
    assert.ok(xml.includes('<node ') && /<\/(?:windows|displays|hierarchy)>$/.test(xml), 'complete fresh Android UI tree');
    return xml;
  } finally { adb('shell', 'rm', '-f', remote); }
}

// During a window change the bridge may have no root. Only resample this explicit
// signal. Never consume an old dump, replay a gesture, or retry malformed output.
async function inputTree(adb, owner, pid, windows, samples) {
  const step = windows ? 'selection' : 'reader';
  for (let n = 1; n <= 3; n++) {
    owner();
    const remote = `/data/local/tmp/rssr-input-${pid}-${step}-${randomUUID()}.xml`;
    const xml = readAndroidTree(adb, remote, windows, {allowNull: true});
    owner();
    samples.push(xml === null ? 'null-root' : 'ready');
    if (xml !== null) return xml;
    if (n < 3) await sleep(150);
  }
  throw Error(`${step}: UiTestAutomationBridge returned a null root three times`);
}

module.exports = { readAndroidTree, inputTree };
