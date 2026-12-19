// Observe one non-debuggable launch. A foreground WebView can still be empty.
const assert = require('node:assert/strict');
const {setTimeout: sleep} = require('node:timers/promises');
const {expect} = require('playwright/test');
const {readAndroidTree} = require('./android_accessibility_tree.cjs');
const {launchReader} = require('./android_launcher.cjs');
const {taskState, exitInfoForPid, captureFault} = require('./android_task_state.cjs');

function homeSample(xml, pkg) {
  if (xml === null) return {unavailable: 'null-root', home: false};
  const nodes = (xml.match(/<node\b[^>]*>/g) ?? []).filter(node => node.includes(' package="' + pkg + '"'));
  const label = (node, text) => node.includes(' text="' + text + '"') || node.includes(' content-desc="' + text + '"');
  const main = nodes.find(node => node.includes(' resource-id="main"'));
  const mainBounds = main?.match(/ bounds="([^"]+)"/)?.[1];
  const visible = value => {
    const bounds = /^\[(\d+),(\d+)\]\[(\d+),(\d+)\]$/.exec(value);
    return bounds && Number(bounds[1]) < Number(bounds[3]) && Number(bounds[2]) < Number(bounds[4]);
  };
  const collapsed = mainBounds !== undefined && !visible(mainBounds);
  const home = !collapsed && nodes.some(node => {
    if (!label(node, '文章')) return false;
    return visible(node.match(/ bounds="([^"]+)"/)?.[1]);
  });
  return {
    nodes: nodes.length, webview: nodes.some(node => node.includes(' class="android.webkit.WebView"')),
    mainBounds, collapsed, home, hint: nodes.some(node => label(node, '再按一次返回键退出')),
  };
}

async function launchHome({adb, pkg, label, record, write, screen, timeoutMs = 45000, intervalMs = 400}) {
  const shell = (...args) => adb('shell', ...args);
  const component = pkg + '/dev.dioxus.main.MainActivity';
  const focused = () => shell('dumpsys', 'window', 'displays').split('\n')
    .some(line => line.includes('mCurrentFocus=Window') && line.includes(component));
  const owner = () => {
    assert.equal(shell('pidof', '-s', pkg).trim(), record.launch.pid, 'reader PID changed during launch');
    assert.ok(focused(), 'reader lost focus during launch');
  };
  const start = performance.now();
  const capture = async file => {
    owner();
    const png = screen();
    owner();
    await write(file, png);
    return file;
  };
  record.samples = [];
  try {
    record.launch = await launchReader(adb, pkg);
    await expect.poll(focused).toBe(true);
    const deadline = performance.now() + timeoutMs;
    let firstTree = true;
    do {
      owner();
      const index = record.samples.length;
      const remote = '/data/local/tmp/rssr-' + label + '-' + process.pid + '-' + index + '.xml';
      const xml = readAndroidTree(adb, remote, false, {allowEmpty: true});
      const sample = {...homeSample(xml, pkg), elapsedMs: Math.round(performance.now() - start)};
      record.samples.push(sample);
      if (xml !== null) {
        if (firstTree && (!sample.home || sample.hint)) await write(label + '-first.xml', xml);
        firstTree = false;
        await write(label + '.xml', xml);
      }
      owner();
      if (sample.home && !sample.hint) {
        const task = taskState(shell, pkg);
        assert.equal(task.foreground, component);
        assert.deepEqual(task.activities, [task.foregroundTask]);
        assert.deepEqual(task.recents, [task.foregroundTask]);
        return task;
      }
      // A first empty tree may recover. Keep one separate frame, without
      // treating the later screenshot as proof of what the XML contained.
      // A two-node shell can be followed by a zero-height main for the
      // rest of the launch. Keep the first such sample even if it recovers.
      if ((!index || (sample.collapsed && !record.collapsedFrame)) && performance.now() < deadline) {
        const name = label + (index ? '-collapsed' : '-first');
        const frame = {sample: index};
        if (!index) record.firstFrame = frame;
        if (sample.collapsed) record.collapsedFrame = frame;
        try {
          if (index) await write(name + '.xml', xml);
          frame.file = await capture(name + '.png');
        } catch (error) { frame.error = String(error); }
        frame.elapsedMs = Math.round(performance.now() - start);
        owner();
      }
      const remaining = deadline - performance.now();
      if (remaining <= 0) break;
      await sleep(Math.min(intervalMs, remaining));
    } while (performance.now() < deadline);
    throw Error(label + ': home not ready after ' + record.samples.length + ' samples');
  } catch (error) {
    // Capture before uninstall. Each source may fail independently on a dying device.
    const failure = record.failure = {errors: {}};
    const keep = async (name, read) => {
      try { failure[name] = await read(); }
      catch (e) { failure.errors[name] = String(e); }
    };
    const pid = record.launch?.pid;
    if (pid) {
      await keep('screen', () => capture(label + '-failure.png'));
      for (const buffer of ['crash', 'main']) {
        await keep(buffer, () => shell('logcat', '-b', buffer, '-d', '--pid=' + pid, '-v', 'threadtime'));
      }
      await keep('exitInfo', () => exitInfoForPid(shell, pkg, pid));
      captureFault(shell, pkg, pid, failure);
    }
    await keep('task', () => taskState(shell, pkg));
    await keep('processes', () => shell('ps', '-A', '-o', 'PID,NAME').split(/\r?\n/)
      .filter(line => line.includes(pkg) || /webview|sandboxed_process/i.test(line)));
    throw error;
  }
}

module.exports = {launchHome};
