// Replay the collector with system_server and app output on different channels.
// The Python matrix tests separately check the verdict for each captured exit.
const assert = require('node:assert/strict');
const test = require('node:test');
const {expectTaskRemoved} = require('./android_task_state.cjs');

const pkg = 'io.github.develata.rssreader';
const pid = 3187;
const start = `am_proc_start: [0,${pid},10148,${pkg},next-top-activity]`;
const finish = `wm_finish_activity: [0,102410162,12,${pkg}/dev.dioxus.main.MainActivity,finish-activity]`;
const crash = `am_crash: [553,0,${pkg},818462276,Native crash,Segmentation fault,unknown,0,0]`;
const death = `am_proc_died: [0,${pid},${pkg},905,19]`;
const fatal = '12-18 00:59:11.861  3187  3204 F libc    : Fatal signal 11 (SIGSEGV) in tid 3204 (Thread-6)';
const previousExit = `timestamp=2026-12-18 00:58:59.811 pid=2968 realUid=10148\n  process=${pkg} reason=1 (EXIT_SELF) status=0`;

const clean = `timestamp=2026-12-18 00:59:11.954 pid=${pid} realUid=10148\n  process=${pkg} reason=1 (EXIT_SELF) status=0`;

async function collect(events, info, native) {
  let samples = 0;
  const shell = (...args) => {
    if (args[0] === 'dumpsys') {
      if (args[2] === 'activities') {
        return 'ACTIVITY MANAGER ACTIVITIES\ntopResumedActivity=ActivityRecord{abc u0 com.android.launcher3/.Home t7}';
      }
      if (args[2] === 'recents') return 'ACTIVITY MANAGER RECENT TASKS';
      assert.deepEqual(args, ['dumpsys', 'activity', 'exit-info', pkg]);
      // The task has gone, but the new ApplicationExitInfo arrives later.
      const previous = 'ApplicationExitInfo #1:\n  ' + previousExit;
      return ++samples === 1 ? previous : 'ApplicationExitInfo #0:\n  ' + info + '\n' + previous;
    }
    assert.equal(args[0], 'logcat');
    assert.equal(samples, 2, 'wait for this exit before capturing the logs');
    if (args.includes('events')) {
      assert.ok(!args.some(arg => arg.startsWith('--pid')));
      return [crash, start, finish, crash.replace(pkg, pkg + '.other'), ...events, death]
        .map(line => '12-18 00:59:11.954   553  3412 I ' + line).join('\r\n');
    }
    assert.ok(args.includes('crash') && args.includes('--pid=' + pid));
    return '--------- beginning of crash\r\n' + native;
  };
  const result = await expectTaskRemoved(shell, pkg, pid);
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
