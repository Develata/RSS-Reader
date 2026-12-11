const assert = require('node:assert/strict');

function readAndroidTree(adb, remote, windows = false) {
  try {
    try {
      adb('shell', 'uiautomator', 'dump', ...(windows ? ['--windows'] : []), '--compressed', remote);
    } catch (error) {
      // Android can reclaim the instrumentation after it has finished writing the tree.
      if (error.status !== 137) throw error;
    }
    const xml = adb('exec-out', 'cat', remote).trimEnd();
    assert.ok(xml.includes('<node ') && /<\/(?:windows|displays|hierarchy)>$/.test(xml), 'complete fresh Android UI tree');
    return xml;
  } finally { adb('shell', 'rm', '-f', remote); }
}
module.exports = { readAndroidTree };
