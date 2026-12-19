const assert = require('node:assert/strict');

function readAndroidTree(adb, remote, windows = false, {allowEmpty = false} = {}) {
  try {
    try {
      // UIAutomator can return success but report a missing root on stderr without writing XML.
      const result = adb('shell', 'uiautomator', 'dump', ...(windows ? ['--windows'] : []),
        '--compressed', remote, ...(allowEmpty ? ['2>&1'] : []));
      if (allowEmpty && result.trim() === 'ERROR: null root node returned by UiTestAutomationBridge.') return null;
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
module.exports = { readAndroidTree };
