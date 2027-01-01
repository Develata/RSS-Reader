// Replay the collector with system_server and app output on different channels.
// The Python matrix tests separately check the verdict for each captured exit.
const assert = require('node:assert/strict');
const test = require('node:test');
const {launchHome, emptyInstall, packageFlags} = require('./android_release_home.cjs');
const {checkOverlap} = require('./android_startup_overlap.cjs');
const {expectTaskRemoved, exitInfoForPid, captureFault} = require('./android_task_state.cjs');

const pkg = 'io.github.develata.rssreader';
const pid = 3187;
const start = `am_proc_start: [0,${pid},10148,${pkg},next-top-activity]`;
const finish = `wm_finish_activity: [0,102410162,12,${pkg}/dev.dioxus.main.MainActivity,finish-activity]`;
const crash = `am_crash: [553,0,${pkg},818462276,Native crash,Segmentation fault,unknown,0,0]`;
const death = `am_proc_died: [0,${pid},${pkg},905,19]`;
const fatal = '12-18 00:59:11.861  3187  3204 F libc    : Fatal signal 11 (SIGSEGV) in tid 3204 (Thread-6)';
const previousExit = `timestamp=2026-12-18 00:58:59.811 pid=2968 realUid=10148\n  process=${pkg} reason=1 (EXIT_SELF) status=0`;

const clean = `timestamp=2026-12-18 00:59:11.954 pid=${pid} realUid=10148\n  process=${pkg} reason=1 (EXIT_SELF) status=0`;

const sandbox = `timestamp=2026-12-18 03:21:40.855 pid=${pid} realUid=99262 packageUid=10148\r\n  process=com.google.android.webview:sandboxed_process0:org.chromium.content.app.SandboxedProcessService0:0 reason=13 (OTHER KILLS BY SYSTEM) status=0`;

test('exit history requires the exact main process and preserves ambiguous main exits', () => {
  const read = (...records) => exitInfoForPid(
    () => records.map((record, i) => `ApplicationExitInfo #${i}:\r\n  ${record}`).join('\r\n'), pkg, pid);
  assert.equal(read(sandbox, previousExit, clean.replace(pkg, pkg + ':worker'), clean.replace(pkg, pkg + '.other')), '');
  assert.equal(read(sandbox, clean, previousExit), clean);
  assert.equal(read(clean, clean).split('timestamp=').length - 1, 2);
});

async function collect(events, info, native, debuggerd, timing) {
  let samples = 0;
  const shell = (...args) => {
    if (args[0] === 'dumpsys') {
      if (args[2] === 'activities') {
        return 'ACTIVITY MANAGER ACTIVITIES\ntopResumedActivity=ActivityRecord{abc u0 com.android.launcher3/.Home t7}';
      }
      if (args[2] === 'recents') return 'ACTIVITY MANAGER RECENT TASKS';
      assert.deepEqual(args, ['dumpsys', 'activity', 'exit-info', pkg]);
      // The task has gone, but the new ApplicationExitInfo arrives later.
      const previous = 'ApplicationExitInfo #1:\n  ' + previousExit + '\nApplicationExitInfo #2:\n  ' + sandbox;
      return ++samples === 1 ? previous : 'ApplicationExitInfo #0:\n  ' + info + '\n' + previous;
    }
    assert.equal(args[0], 'logcat');
    assert.equal(samples, 2, 'wait for this exit before capturing the logs');
    if (args.includes('events')) {
      assert.ok(!args.some(arg => arg.startsWith('--pid')));
      if (args.includes('wm_on_destroy_called:I')) return timing.read();
      return [crash, start, finish, crash.replace(pkg, pkg + '.other'), ...events, death]
        .map(line => '12-18 00:59:11.954   553  3412 I ' + line).join('\r\n');
    }
    if (args.includes('DEBUG:F')) {
      assert.ok(args.includes('crash') && !args.includes('--pid=' + pid));
      if (debuggerd instanceof Error) throw debuggerd;
      return debuggerd;
    }
    assert.ok(args.includes('crash') && args.includes('--pid=' + pid));
    return '--------- beginning of crash\r\n' + native;
  };
  const result = await expectTaskRemoved(shell, pkg, pid, {taskId: timing?.taskId});
  return result.processExit;
}

test('a late native crash retains both system and app evidence after task removal', async () => {
  const info = `timestamp=2026-12-18 00:59:11.954 pid=${pid} realUid=10148\n  process=${pkg} reason=5 (APP CRASH(NATIVE)) status=11`;
  assert.deepEqual(await collect([crash], info, fatal), {
    pid, events: [start, finish, crash, death], exitInfo: info, crash: fatal,
  });
});

test('a zero exit code does not suppress a destroyed mutex report', async () => {
  const fortify = '12-18 00:59:10.946  3187  3252 F libc    : FORTIFY: pthread_mutex_lock called on a destroyed mutex';
  assert.deepEqual(await collect([], clean, fortify), {
    pid, events: [start, finish, death], exitInfo: clean, crash: fortify,
  });
});

test('old and unrelated crashes do not attach to a clean exit', async () => {
  assert.deepEqual(await collect([], clean, ''), {
    pid, events: [start, finish, death], exitInfo: clean, crash: '',
  });
});

test('the reporter PID differs from the faulting app for both native exit signatures', async () => {
  for (const [thread, addr, frame] of [
    ['RenderThread', '40', '/system/lib64/libhwui.so (android::uirenderer::WebViewFunctorManager::destroyFunctor(int)+76)'],
    ['Thread-6', '0', '/product/app/webview/webview.apk!libwebviewchromium.so (offset 0xd18000)'],
  ]) {
    const signal = fatal.replace(' in tid', ', code 1 (SEGV_MAPERR), fault addr 0x' + addr + ' in tid')
      .replace('Thread-6', thread) + ', pid 3187 (elata.rssreader)';
    const log = '12-18 00:59:11.949  3407  3407 F DEBUG   : ';
    const head = log + 'pid: 3187, tid: 3204, name: ' + thread + '  >>> ' + pkg + ' <<<';
    const error = log + 'signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x' + addr.padStart(16, '0');
    const top = log + '      #00 pc 00000000004e57f8  ' + frame;
    const dump = [head, error, top].join('\n');
    const run = lines => {
      const record = {crash: signal};
      captureFault(() => lines, pkg, pid, record);
      return record.nativeFault;
    };
    const result = await collect([crash], clean, signal,
      [dump, signal, head, error, top.replaceAll('3407', '3550').replace(frame, 'foreign'), top].join('\r\n'));
    assert.equal(result.nativeFault.tid, 3204);
    assert.equal(result.nativeFault.thread, thread);
    assert.equal(result.nativeFault.frame, '#00 pc 00000000004e57f8  ' + frame);
    assert.equal(result.crash, signal);
    for (const other of [dump.replace('tid: 3204', 'tid: 3205'), dump.replace(pkg, pkg + '.other'),
      dump.replace('pid: 3187', 'pid: 3188'), dump.replace(error, error + '1'),
      dump.replace(error, ''), dump.replace(top, head.replace(pkg, 'other') + '\n' + top)]) {
      assert.equal(run(signal + '\n' + other), undefined);
    }
    assert.equal(run(dump + '\n' + signal), undefined);
    const missing = await collect([crash], clean, signal, Error('log unavailable'));
    assert.equal(missing.crash, signal);
    assert.match(missing.nativeFaultError, /unavailable/);
  }
});

test('an old SIGSEGV cannot diagnose a later SIGABRT under a reused PID', () => {
  const signal = fatal.replace(' in tid', ', fault addr 0x0 in tid') + ', pid 3187 (elata.rssreader)';
  const prefix = '12-18 00:59:11.949  3407  3407 F DEBUG   : ';
  const dump = [signal, prefix + 'pid: 3187, tid: 3204, name: Thread-6  >>> ' + pkg + ' <<<',
    prefix + 'signal 11 (SIGSEGV), fault addr 0x0',
    prefix + '    #00 pc 0000000004e9b5ac  /lib/libwebviewchromium.so'].join('\n');
  const fortify = '12-18 00:59:10.946  3187  3252 F libc    : FORTIFY: pthread_mutex_lock called on a destroyed mutex';
  const abort = '12-18 01:00:28.207  4450  4512 F libc    : Fatal signal 6 (SIGABRT), ' +
    'code -1 (SI_QUEUE) in tid 4512 (hwuiTask0), pid 4450 (elata.rssreader)';
  const reused = abort.replaceAll('4450', '3187');
  const replay = (app, buffer, target = pid) => {
    const record = {crash: app};
    captureFault((...args) => args.includes('crash') ? buffer : '', pkg, target, record);
    assert.equal(record.crash, app);
    return record.nativeFault;
  };
  // The two original processes had separate PIDs. Only the counterexample reuses 3187.
  assert.equal(replay([fortify, signal].join('\n'), [fortify, dump, abort].join('\n')).thread, 'Thread-6');
  assert.equal(replay(abort, [dump, abort].join('\n'), 4450), undefined);
  assert.equal(replay([signal, reused].join('\n'), dump), undefined);
  assert.equal(replay(signal, [dump, reused].join('\n')), undefined);
  assert.equal(replay(signal, [reused, dump].join('\n')), undefined);
});

test('a destroy callback belongs to one foreground task, activity token and process lifetime', async () => {
  const signal = fatal.replace(' in tid', ', fault addr 0x0 in tid') + ', pid 3187 (elata.rssreader)';
  const prefix = '12-18 00:59:11.949  3407  3407 F DEBUG   : ';
  const dump = [signal, prefix + 'pid: 3187, tid: 3204, name: Thread-6  >>> ' + pkg + ' <<<',
    prefix + 'signal 11 (SIGSEGV), fault addr 0x0',
    prefix + '    #00 pc 0000000004e9b5ac  /lib/libwebviewchromium.so (BuildId: bb55)'].join('\n');
  const began = '12-18 00:59:02.363   553   589 I ' + start;
  const finishing = '12-18 00:59:10.814   553   889 I ' + finish;
  const destroyed = '12-18 00:59:10.946  3187  3187 I wm_on_destroy_called: ' +
    '[102410162,dev.dioxus.main.MainActivity,performDestroy,0]';
  const died = '12-18 00:59:11.964   553  2019 I ' + death;
  const expected = {task: 12, finishToDestroyMs: 132, destroyToSignalMs: 915};
  const lines = [began, finishing, destroyed, died].join('\r\n');
  const value = await collect([crash], clean, signal, dump, {taskId: 12, read: () => lines});
  assert.deepEqual(value.nativeFault.exitTiming, expected);
  const replay = (raw, task = 12) => {
    const record = {crash: signal};
    captureFault((...args) => {
      if (args.includes('crash')) return dump;
      if (args.includes('main')) return '';
      if (raw === null) throw Error('private event log unavailable');
      return raw;
    }, pkg, pid, record, task);
    assert.match(record.nativeFault.frame, /bb55/);
    assert.equal(record.crash, signal);
    assert.ok(!JSON.stringify(record).includes('private'));
    return record.nativeFault.exitTiming;
  };
  assert.deepEqual(replay([began, finishing, destroyed.replaceAll('3187', '4242'), destroyed, died,
    '12-18 00:59:13.001  4242  4242 I private: text'].join('\n')), expected);
  assert.equal(replay(lines, 13), null);
  for (const raw of [signal.replace('3187  3204 F', '3187  3205 F'),
    signal.replace('3187  3204 F', '3188  3204 F'), signal + '\n' + signal]) {
    const record = {crash: raw};
    captureFault((...args) => args.includes('crash') ? dump.replace(signal, raw) : lines, pkg, pid, record, 12);
    assert.equal(record.nativeFault, undefined, 'do not attribute ambiguous or foreign fatal signals');
    assert.equal(record.crash, raw);
  }
  for (const wrong of [null, '', lines.replace(began, ''), lines.replace(destroyed, ''),
    lines.replace(finishing, finishing + '\n' + died.replace('11.964', '10.899')),
    lines.replace(finishing, finishing.replace('finish-activity', 'proc died without state saved')),
    lines.replace(finishing, finishing.replace(pkg, pkg + '.other')),
    lines.replace(destroyed, destroyed.replace('102410162', '123')),
    lines.replace(destroyed, destroyed.replace('3187  3187', '3187  3191')),
    lines.replace(destroyed, destroyed.replace('12-18', '12-17')),
    lines.replace('10.946', '11.862'), lines.replace('10.946', '10.813'),
    lines.replace(destroyed, destroyed + '\n' + destroyed),
    lines.replace(finishing, finishing + '\n' + began.replace('02.363', '10.900'))]) {
    assert.equal(replay(wrong), null);
  }
});

test('RenderThread failure keeps peer EGL errors separate and only inside the verified exit', () => {
  // Reduced from PID 20213. Chromium reported the errors on TID 20231, not 20227.
  const signal = '12-17 20:49:36.529 20213 20227 F libc    : Fatal signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x40 in tid 20227 (RenderThread), pid 20213 (elata.rssreader)';
  const debug = '12-17 20:49:36.653 20482 20482 F DEBUG   : ';
  const dump = [signal, debug + 'pid: 20213, tid: 20227, name: RenderThread  >>> ' + pkg + ' <<<',
    debug + 'signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x0000000000000040',
    debug + '#00 pc 00000000004e57f8  /system/lib64/libhwui.so (android::uirenderer::WebViewFunctorManager::destroyFunctor(int)+76)'].join('\n');
  const events = [
    '12-17 20:49:26.780 553 593 I am_proc_start: [0,20213,10168,' + pkg + ',next-top-activity]',
    '12-17 20:49:36.177 553 1028 I wm_finish_activity: [0,165196535,46,' + pkg + '/dev.dioxus.main.MainActivity,finish-activity]',
    '12-17 20:49:36.380 20213 20213 I wm_on_destroy_called: [165196535,dev.dioxus.main.MainActivity,performDestroy,0]',
  ].join('\n');
  const peer = '12-17 20:49:36.382 20213 20231 E chromium: ';
  const error = peer + 'eglMakeCurrent failed with error EGL_BAD_ACCESS';
  const lines = [peer + 'eglMakeCurrent: Context can only be current on one thread', error,
    error.replace('E chromium', 'I RustStdoutStderr'), error.replace('20213', '20212'),
    error.replace('.382', '.380'), error.replace('.382', '.379'), error.replace('.382', '.529'),
    error.replace('12-17', '12-16'), peer.replace('.382', '.394') + 'SkiaRenderer detected lost context.'];
  const replay = task => {
    const record = {crash: signal};
    captureFault((...args) => args.includes('crash') ? dump : args.includes('events') ? events : lines.join('\n'),
      pkg, 20213, record, task);
    return record.nativeFault;
  };
  const result = replay(46);
  assert.deepEqual(result.exitTiming, {task: 46, finishToDestroyMs: 203, destroyToSignalMs: 149});
  assert.deepEqual(result.graphics, []);
  assert.deepEqual(result.otherThreadGraphics, [
    {tid: 20231, kind: 'context-busy', beforeSignalMs: 147},
    {tid: 20231, kind: 'egl-bad-access', beforeSignalMs: 147},
    {tid: 20231, kind: 'skia-context-lost', beforeSignalMs: 135},
  ]);
  assert.equal(replay(47).otherThreadGraphics, undefined);
  assert.equal(replay(undefined).otherThreadGraphics, undefined);
});

test('native graphics evidence belongs to the faulting thread before the exact signal', () => {
  for (const [tid, thread, addr, lib] of [
    [3204, 'Thread-6', '0', 'libwebviewchromium.so'],
    [3227, 'RenderThread', '40', 'libhwui.so'],
  ]) {
    const signal = `12-18 00:59:11.861  ${pid}  ${tid} F libc    : Fatal signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x${addr} in tid ${tid} (${thread}), pid ${pid} (elata.rssreader)`;
    const prefix = '12-18 00:59:11.949  3407  3407 F DEBUG   : ';
    const dump = [signal, prefix + `pid: ${pid}, tid: ${tid}, name: ${thread}  >>> ${pkg} <<<`,
      prefix + 'signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x' + addr,
      prefix + '    #00 pc 00000000004e57f8  /lib/' + lib + ' (BuildId: abcd1234)'].join('\n');
    const log = `12-18 00:59:10.950  ${pid}  ${tid} E chromium: [ERROR:test] `;
    const error = log + 'eglMakeCurrent failed with error EGL_BAD_ACCESS';
    const messages = [
      error.replace('12-18', '12-17'), error.replace('10.950', '09.860'),
      error.replace('10.950', '11.861'), error.replace('10.950', '11.862'), error.replace('3187', '3188'),
      error.replace(String(tid), '1122'), error.replace('E chromium', 'I RustStdoutStderr'),
      log + 'private data',
    ];
    if (thread === 'Thread-6') messages.push(
      log.replace('10.950', '10.949') + 'eglMakeCurrent: Context can only be current on one thread',
      error, log + 'SkiaRenderer detected lost context.');
    const record = {crash: signal};
    captureFault((...args) => {
      if (args.includes('crash')) return dump;
      assert.ok(args.includes('main') && args.includes('--pid=' + pid));
      return messages.join('\r\n');
    }, pkg, pid, record);
    assert.deepEqual(record.nativeFault.graphics, thread === 'Thread-6' ? [
      {kind: 'context-busy', beforeSignalMs: 912},
      {kind: 'egl-bad-access', beforeSignalMs: 911},
      {kind: 'skia-context-lost', beforeSignalMs: 911},
    ] : []);
    assert.ok(!JSON.stringify(record).includes('private data'));
    const unavailable = {crash: signal};
    captureFault((...args) => {
      if (args.includes('crash')) return dump;
      throw Error('private data');
    }, pkg, pid, unavailable);
    assert.equal(unavailable.nativeFault.frame, record.nativeFault.frame);
    assert.equal(unavailable.nativeFault.graphics, null);
    assert.ok(!JSON.stringify(unavailable).includes('private data'));
  }
});

const component = pkg + '/dev.dioxus.main.MainActivity';
const root = '<node package="' + pkg + '" class="android.webkit.WebView" />';
const title = '<node package="' + pkg + '" content-desc="文章" bounds="[178,378][310,474]" />';
const empty = '<node package="' + pkg + '" text="还没有订阅，前往订阅页添加订阅并刷新。" bounds="[46,787][1034,925]" />';
const oldHint = '<node package="' + pkg + '" text="再按一次返回键退出" />';
const foreign = '<node package="other" text="文章" />';

test('fresh install checks retained packages and the exact user before touching the emulator', () => {
  const lookup = (user, list) => (...args) => {
    if (args.join(' ') === 'am get-current-user') return user;
    assert.deepEqual(args, ['pm', 'list', 'packages', '-u', pkg]);
    return list;
  };
  const debug = 'package:' + pkg + '.backpolicytest';
  assert.deepEqual(emptyInstall(lookup('0', debug), pkg), {user: 0, previous: []});
  assert.throws(() => emptyInstall(lookup('0', debug + '\r\npackage:' + pkg), pkg), /retained/);
  assert.throws(() => emptyInstall(lookup('10', ''), pkg), /user/);
  assert.throws(() => emptyInstall(lookup('0', 'Error: service unavailable'), pkg), /package list/);
});

test('fresh launch flags belong to one installed owner and must change on first launch', () => {
  const owner = '    User 0: ceDataInode=413 installed=true hidden=false stopped=true notLaunched=true';
  const other = owner.replace('User 0:', 'User 10:');
  const running = owner.replace('stopped=true notLaunched=true', 'stopped=false notLaunched=false');
  const read = data => packageFlags((...args) => {
    assert.deepEqual(args, ['dumpsys', 'package', pkg]);
    return data;
  }, pkg);
  assert.deepEqual(read(other + '\n' + owner), {stopped: true, notLaunched: true});
  assert.deepEqual(read(running + '\n' + other), {stopped: false, notLaunched: false});
  for (const data of [other, owner + '\n' + running, owner.replace('installed=true', 'installed=false'),
    owner.replace('notLaunched=true', ''), owner.replace('stopped=true', 'stopped=unknown')]) {
    assert.throws(() => read(data));
  }
});

function startup(trees, options = {}) {
  const calls = [], files = {}, record = {};
  let reads = 0, screens = 0;
  const adb = (target, cmd, ...args) => {
    calls.push([target, cmd, ...args].join(' '));
    if (cmd === 'am') return 'Status: ok\nLaunchState: COLD';
    if (cmd === 'pidof') return String(reads && options.replace ? 5000 : pid);
    if (cmd === 'dumpsys') {
      if (args[0] === 'window') return 'mCurrentFocus=Window{ab u0 ' +
        ((reads && options.lost) || (screens && options.lostDuringScreen) ? 'other/.Home' : component) + '}';
      if (args[1] === 'activities') return 'ACTIVITY MANAGER ACTIVITIES\ntopResumedActivity=ActivityRecord{abc u0 '
        + component + ' t12}\n* Hist #0: ActivityRecord{abc u0 ' + component + ' t12}';
      if (args[1] === 'recents') return 'ACTIVITY MANAGER RECENT TASKS\n* Recent #0: Task{a #12 A=10148:' + pkg + '}';
      if (args[1] === 'exit-info') return 'ApplicationExitInfo #0:\n  ' + previousExit;
    }
    if (cmd === 'ps') return '1234 com.android.webview:sandboxed_process0\n533 unrelated';
    if (cmd === 'logcat') {
      assert.ok(args.includes('--pid=' + pid));
      return args.includes('crash') ? fatal : 'Loading com.android.webview';
    }
    if (cmd === 'uiautomator' && trees[reads] === null) {
      reads++;
      return 'ERROR: null root node returned by UiTestAutomationBridge.\r\n';
    }
    if (cmd === 'uiautomator' || cmd === 'rm') return '';
    if (cmd === 'cat') {
      const xml = trees[reads++];
      if (xml instanceof Error) throw xml;
      assert.notEqual(xml, undefined, 'unexpected extra read');
      return '<hierarchy>' + xml + '</hierarchy>';
    }
    assert.fail('unexpected command ' + calls.at(-1));
  };
  const run = () => launchHome({adb, pkg, label: 'test', record, intervalMs: 0, timeoutMs: options.timeoutMs ?? 1000,
    freshInstall: options.early,
    write: (file, bytes) => { files[file] = bytes; },
    screen: () => { screens++; calls.push('screen'); if (options.screenError) throw Error('frame unavailable'); return 'png'; }});
  return {run, calls, files, record};
}

test('pre-tree frame and first unready XML are distinct observations of one cold start', async () => {
  const {run, calls, files, record} = startup([root, title + empty], {early: true});
  await run();
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
  assert.ok(calls.indexOf('screen') < calls.findIndex(x => x.startsWith('shell uiautomator')));
  assert.equal(files['test-early.png'], 'png');
  assert.equal(record.earlyFrame.file, 'test-early.png');
  assert.equal(record.firstFrame.file, 'test-first.png');
  let end = 0;
  for (const sample of [record.earlyFrame, ...record.samples]) {
    assert.ok(sample.beginMs >= end && sample.elapsedMs >= sample.beginMs);
    end = sample.elapsedMs;
  }
});

test('failed early capture keeps the same launch, lost foreground saves no image', async () => {
  const missing = startup([title + empty], {early: true, screenError: true});
  await missing.run();
  assert.match(missing.record.earlyFrame.error, /frame unavailable/);
  assert.equal(missing.calls.filter(x => x.startsWith('shell am start')).length, 1);
  const lost = startup([title], {early: true, lostDuringScreen: true});
  await assert.rejects(lost.run, /lost focus/);
  assert.deepEqual(lost.files, {});
  assert.equal(lost.record.samples.length, 0);
});

test('a fresh library can already have a title while still preparing the reading view', async () => {
  const loading = '<node package="' + pkg + '" text="正在准备你的阅读入口…" bounds="[46,787][1034,925]" />';
  const {run, calls, record} = startup([
    title + loading, title + empty.replace(pkg, 'other'), title + empty.replace('925', '787'),
    title + empty + loading, root.replace('/>', '>' + root + title + empty + '</node>'),
  ], {early: true});
  await run();
  assert.deepEqual(record.samples.map(s => s.home), [false, false, false, false, true]);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
});

test('one launch waits through a WebView shell, foreign text and a stale hint without sending Back', async () => {
  const {run, calls, files, record} = startup([root, '', foreign, title + oldHint, title]);
  assert.equal((await run()).foregroundTask, 12);
  assert.equal(record.launch.pid, String(pid));
  assert.deepEqual(record.samples.map(s => [s.nodes, s.webview, s.home, s.hint]), [
    [1, true, false, false], [0, false, false, false], [0, false, false, false], [2, false, true, true], [1, false, true, false],
  ]);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
  assert.equal(new Set(calls.filter(x => x.startsWith('exec-out cat'))).size, 5);
  assert.equal(files['test-first.xml'], '<hierarchy>' + root + '</hierarchy>');
  assert.equal(files['test.xml'], '<hierarchy>' + title + '</hierarchy>');
  assert.ok(!record.failure);
});

test('unready first launch preserves the screen, task and original PID logs before teardown', async () => {
  const {run, files, record} = startup([root + foreign], {timeoutMs: 0});
  await assert.rejects(run(), /home not ready/);
  assert.equal(record.samples.length, 1);
  assert.equal(record.failure.task.foregroundTask, 12);
  assert.equal(record.failure.crash, fatal);
  assert.equal(record.failure.exitInfo, '');
  assert.match(record.failure.main, /webview/);
  assert.deepEqual(record.failure.processes, ['1234 com.android.webview:sandboxed_process0']);
  assert.equal(files['test-failure.png'], 'png');
});

test('replacement or loss of focus after the dump cannot certify the first launch or capture another screen', async () => {
  for (const options of [{replace: true}, {lost: true}]) {
    const {run, files, record} = startup([title], options);
    await assert.rejects(run(), /PID changed|lost focus/);
    assert.equal(record.failure.crash, fatal);
    assert.ok(!files['test-failure.png']);
  }
});

test('failed diagnostics cannot hide a transport error or cause a second launch', async () => {
  const error = Error('offline');
  const {run, calls, record} = startup([error], {screenError: true});
  await assert.rejects(run(), e => e === error);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
  assert.match(record.failure.errors.screen, /frame unavailable/);
  assert.equal(record.failure.crash, fatal);
});

test('a missing Android root is recorded without reading a stale file or resending the intent', async () => {
  const {run, calls, record} = startup([null, root, title]);
  await run();
  assert.equal(record.samples[0].unavailable, 'null-root');
  assert.equal(record.samples[1].home, false);
  assert.equal(record.samples[2].home, true);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
  assert.equal(calls.filter(x => x.startsWith('exec-out cat')).length, 2);
  assert.equal(calls.filter(x => x.startsWith('shell rm')).length, 3);
});

test('a collapsed main or title is not a ready home, even if a later frame is painted', async () => {
  const main = '<node package="' + pkg + '" resource-id="main" bounds="[22,158][1061,158]" />';
  const flat = title.replace('[310,474]', '[310,378]');
  const {run, calls, files, record} = startup([root + main, flat, title]);
  await run();
  assert.deepEqual(record.samples.map(s => s.home), [false, false, true]);
  assert.equal(record.samples[0].mainBounds, '[22,158][1061,158]');
  assert.equal(files['test-first.png'], 'png');
  assert.equal(record.firstFrame.file, 'test-first.png');
  assert.ok(record.firstFrame.elapsedMs >= record.samples[0].elapsedMs);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
});

test('a missing first frame cannot cause a relaunch or save another foreground window', async () => {
  const cold = startup([root, title], {screenError: true});
  await cold.run();
  assert.match(cold.record.firstFrame.error, /frame unavailable/);
  assert.ok(!cold.files['test-first.png']);
  const lost = startup([root, title], {lostDuringScreen: true});
  await assert.rejects(lost.run, /lost focus/);
  assert.ok(!Object.keys(lost.files).some(file => file.endsWith('.png')));
  assert.equal(lost.calls.filter(x => x.startsWith('shell am start')).length, 1);
  const ready = startup([title]);
  await ready.run();
  assert.equal(ready.record.firstFrame, undefined);
});

test('relaunch retains the first zero-height anonymous TextView without guessing its role', async () => {
  const text = '<node package="' + pkg + '" class="android.widget.TextView" resource-id="" text="" ' +
    'content-desc="" bounds="[22,158][1061,158]" />';
  const shell = root + '<node package="' + pkg + '" class="android.webkit.WebView" text="RSS-Reader" />';
  const {run, files, record, calls} = startup([root, shell + text, shell + text.replaceAll('158', '160'), title]);
  await run();
  const sample = record.samples[1];
  assert.equal(sample.home, false);
  assert.equal(sample.collapsed, false);
  assert.equal(sample.mainBounds, undefined);
  assert.equal(sample.emptyTextBounds, '[22,158][1061,158]');
  assert.equal(record.samples[2].emptyTextBounds, '[22,160][1061,160]');
  assert.equal(record.emptyTextSample, 1);
  assert.equal(files['test-empty-text.xml'], '<hierarchy>' + shell + text + '</hierarchy>');
  assert.equal(files['test.xml'], '<hierarchy>' + title + '</hierarchy>');
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
});

test('other packages, visible labels and unrelated TextViews do not diagnose an empty WebView', async () => {
  const text = '<node package="' + pkg + '" class="android.widget.TextView" resource-id="" text="" ' +
    'content-desc="" bounds="[22,158][1061,158]" />';
  const {run, files, record} = startup([text, root + text.replace(pkg, 'other'),
    root + text.replace('text=""', 'text="文章"'), root + text + text, root + text.replace('1061,158', '1061,160'),
    root + text + title]);
  await run();
  assert.equal(record.samples.length, 6);
  assert.equal(record.emptyTextSample, undefined);
  assert.equal(files['test-empty-text.xml'], undefined);
});

test('a later collapsed main keeps its own tree and frame before recovery', async () => {
  const main = '<node package="' + pkg + '" resource-id="main" bounds="[22,158][1061,158]" />';
  const {run, files, record, calls} = startup([root, root + main, root + main + title, title]);
  await run();
  assert.equal(files['test-first.xml'], '<hierarchy>' + root + '</hierarchy>');
  assert.equal(files['test-collapsed.xml'], '<hierarchy>' + root + main + '</hierarchy>');
  assert.equal(files['test.xml'], '<hierarchy>' + title + '</hierarchy>');
  assert.equal(record.collapsedFrame.sample, 1);
  assert.equal(record.collapsedFrame.file, 'test-collapsed.png');
  assert.equal(files[record.collapsedFrame.file], 'png');
  assert.equal(record.samples.length, 4);
  assert.equal(calls.filter(x => x.startsWith('shell am start')).length, 1);
});

test('a stranded task still preserves both native crash signatures and the task failure', async () => {
  for (const thread of ['Thread-6', 'RenderThread']) {
    const report = {};
    const shell = (...args) => {
      if (args[1] === 'activity' && args[2] === 'activities') return 'ACTIVITY MANAGER ACTIVITIES\n' +
        'topResumedActivity=ActivityRecord{ab u0 ' + component + ' t12}';
      if (args[1] === 'activity' && args[2] === 'recents') return 'ACTIVITY MANAGER RECENT TASKS';
      if (args.includes('exit-info')) return 'ApplicationExitInfo #0: ' + clean;
      if (args.includes('events')) return [start, finish, crash].join('\n');
      assert.ok(args.includes('--pid=' + pid));
      return fatal.replace('Thread-6', thread);
    };
    await assert.rejects(expectTaskRemoved(shell, pkg, pid, {report, timeoutMs: 10}), /reader|activity/i);
    assert.equal(report.exitFailure.foreground, component);
    assert.equal(report.exitFailure.processExit.pid, pid);
    assert.ok(report.exitFailure.processExit.crash.endsWith('(' + thread + ')'));
    assert.deepEqual(report.exitFailure.processExit.events, [start, finish, crash]);
  }
});

const {readImeShown} = require('./android_ime_state.cjs');
test('offline IME reads require the original foreground WebView and never replay input', async () => {
  const offline = Object.assign(Error('transport'), {stderr: 'adb: device offline\n'});
  const calls = [], incidents = [];
  let failures = 2;
  const shell = (...args) => {
    assert.deepEqual(args, ['dumpsys', 'input_method']);
    calls.push('read');
    if (failures-- > 0) throw offline;
    return 'mInputShown=false';
  };
  assert.equal(await readImeShown(shell, () => calls.push('owner'), incidents, null, ms => calls.push(ms)), false);
  assert.deepEqual(calls, ['read', 250, 'owner', 'read', 500, 'owner', 'read']);
  assert.equal(incidents.length, 2);
  failures = 5;
  await assert.rejects(readImeShown(shell, () => { throw Error('different pid'); }, [], null, () => {}), /different pid/);
  assert.equal(failures, 4);
  await assert.rejects(readImeShown(shell, () => {}, [], null, () => {}), /transport/);
  assert.equal(failures, 0);
  const never = () => assert.fail('unexpected retry');
  const silent = Object.assign(Error('shell failed'), {status: 1, stderr: ''});
  let first = true;
  const read = () => {
    if (first) { first = false; throw silent; }
    return 'mInputShown=true';
  };
  assert.equal(await readImeShown(read, () => {}, [], () => 'offline', () => {}), true);
  await assert.rejects(readImeShown(() => { throw silent; }, never, [], () => 'device', never), /shell failed/);
  await assert.rejects(readImeShown(() => { throw Error('timeout'); }, never, [], never), /timeout/);
  await assert.rejects(readImeShown(() => '', never, [], never), /missing Android IME/);
});

test('a ready home cannot stand in for overlapping focus and initialization', () => {
  const log = (...phases) => phases.map(value => 'I RSSR: rssr-probe-' + value).join('\n');
  for (const pair of [['focus', 'initialize'], ['initialize', 'focus']]) {
    const phases = ['hold', ...pair, 'release'];
    assert.deepEqual(checkOverlap(log(...phases)), phases);
    assert.throws(() => checkOverlap(log('hold', pair[0], 'release', pair[1])), /overlap/);
    assert.throws(() => checkOverlap(log(pair[0], 'hold', pair[1], 'release')), /overlap/);
    assert.throws(() => checkOverlap(log('hold', pair[0], 'release')));
    assert.throws(() => checkOverlap(log(...phases, 'initialize')), /one initialize/);
    assert.throws(() => checkOverlap(log('hold', ...pair, 'timeout')), /timed out/);
  }
});
