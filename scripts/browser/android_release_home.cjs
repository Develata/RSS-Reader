// Observe one non-debuggable launch. A foreground WebView can still be empty.
const assert = require('node:assert/strict');
const {setTimeout: sleep} = require('node:timers/promises');
const {expect} = require('playwright/test');
const {readAndroidTree} = require('./android_accessibility_tree.cjs');
const {launchReader} = require('./android_launcher.cjs');
const {taskState, exitInfoForPid, captureFault} = require('./android_task_state.cjs');

function emptyInstall(shell, pkg) {
  assert.equal(shell('am', 'get-current-user'), '0', 'expected emulator owner user');
  // -u includes packages uninstalled with retained data. The test APK has
  // the same prefix and may legitimately coexist in the emulator.
  const records = shell('pm', 'list', 'packages', '-u', pkg).split(/\r?\n/).filter(Boolean);
  assert.ok(records.every(line => /^package:[\w.]+$/.test(line)), 'invalid package list');
  const previous = records.filter(line => line === 'package:' + pkg);
  assert.deepEqual(previous, [], 'existing or retained release package');
  return {user: 0, previous};
}

function packageFlags(shell, pkg) {
  const rows = shell('dumpsys', 'package', pkg).split(/\r?\n/)
    .filter(line => /^\s*User 0: .*?\binstalled=/.test(line));
  assert.equal(rows.length, 1, 'expected one owner package record');
  const flag = name => {
    const matches = rows[0].split(/\s+/).filter(field => field.startsWith(name + '='));
    assert.equal(matches.length, 1, 'missing or ambiguous ' + name);
    assert.match(matches[0], /=(true|false)$/);
    return matches[0].endsWith('=true');
  };
  assert.ok(flag('installed'), 'owner package is not installed');
  return {stopped: flag('stopped'), notLaunched: flag('notLaunched')};
}

// WebView may omit DOM resource IDs. Keep this observation separate from
// mainBounds: an anonymous accessibility node cannot identify the DOM root.
function emptyTextBounds(nodes) {
  const texts = nodes.filter(node => node.includes(' class="android.widget.TextView"'));
  if (texts.length !== 1 || !['resource-id', 'text', 'content-desc'].every(
    name => texts[0].includes(' ' + name + '=""'))) return;
  const bounds = texts[0].match(/ bounds="(\[(\d+),(\d+)\]\[(\d+),(\d+)\])"/);
  if (bounds && Number(bounds[2]) < Number(bounds[4]) && bounds[3] === bounds[5]) return bounds[1];
}

function homeSample(xml, pkg, freshInstall) {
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
  const shown = text => nodes.some(node => label(node, text) && visible(node.match(/ bounds="([^"]+)"/)?.[1]));
  // The boot placeholder also has the heading. Only the initial empty
  // install has a known library state. Do not infer it on other launches.
  const home = !collapsed && shown('文章') && (!freshInstall ||
    (shown('还没有订阅，前往订阅页添加订阅并刷新。') && !shown('正在准备你的阅读入口…')));
  const webview = nodes.some(node => node.includes(' class="android.webkit.WebView"'));
  return {
    nodes: nodes.length, webview,
    emptyTextBounds: !home && !main && webview ? emptyTextBounds(nodes) : undefined,
    mainBounds, collapsed, home, hint: nodes.some(node => label(node, '再按一次返回键退出')),
  };
}

async function launchHome({adb, pkg, label, record, write, screen, freshInstall = false,
  timeoutMs = 45000, intervalMs = 400}) {
  const shell = (...args) => adb('shell', ...args);
  const component = pkg + '/dev.dioxus.main.MainActivity';
  const focused = () => shell('dumpsys', 'window', 'displays').split('\n')
    .some(line => line.includes('mCurrentFocus=Window') && line.includes(component));
  const owner = () => {
    assert.equal(shell('pidof', '-s', pkg).trim(), record.launch.pid, 'reader PID changed during launch');
    assert.ok(focused(), 'reader lost focus during launch');
  };
  const start = performance.now();
  const elapsed = () => Math.round(performance.now() - start);
  const capture = async (file, frame) => {
    owner();
    let png;
    const beginMs = elapsed();
    try { png = screen(); }
    catch (error) {
      if (!frame) throw error;
      frame.error = String(error);
    }
    if (frame) Object.assign(frame, {beginMs, elapsedMs: elapsed()});
    owner();
    if (png) await write(file, png);
    if (frame && png) frame.file = file;
    return file;
  };
  record.samples = [];
  try {
    record.launch = await launchReader(adb, pkg);
    await expect.poll(focused).toBe(true);
    const deadline = performance.now() + timeoutMs;
    if (freshInstall) {
      // UIAutomator can take seconds to return a tree. An early screen is
      // independent of that read, even when the first tree is already ready.
      record.earlyFrame = {};
      await capture(label + '-early.png', record.earlyFrame);
    }
    let firstTree = true;
    do {
      owner();
      const index = record.samples.length;
      const remote = '/data/local/tmp/rssr-' + label + '-' + process.pid + '-' + index + '.xml';
      const beginMs = elapsed();
      const xml = readAndroidTree(adb, remote, false, {allowEmpty: true});
      const elapsedMs = elapsed();
      const sample = {...homeSample(xml, pkg, freshInstall), beginMs, elapsedMs};
      record.samples.push(sample);
      if (xml !== null) {
        if (firstTree && (!sample.home || sample.hint)) await write(label + '-first.xml', xml);
        firstTree = false;
        await write(label + '.xml', xml);
      }
      owner();
      if (sample.emptyTextBounds && record.emptyTextSample === undefined) {
        await write(label + '-empty-text.xml', xml);
        record.emptyTextSample = index;
      }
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
        if (index) await write(name + '.xml', xml);
        await capture(name + '.png', frame);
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

module.exports = {launchHome, emptyInstall, packageFlags};
