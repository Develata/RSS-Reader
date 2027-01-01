// The input suites run on a dedicated, single-user emulator. A resumed record
// from a different user or a second display cannot authorize a global key.
const {setTimeout: sleep} = require('node:timers/promises');

function foreground({shell, identity, report}, attempt) {
  const sample = {attempt, timeMs: Date.now()};
  try {
    sample.pid = shell('pidof', identity.package).trim();
    if (sample.pid !== String(identity.pid)) throw Error('foreground process changed');
    const stack = shell('dumpsys', 'activity', 'activities');
    sample.resumed = stack.split(/\r?\n/).map(line => line.trim())
      .filter(line => /^(?:topResumedActivity|mResumedActivity)[:=]/.test(line));
    if (!stack.startsWith('ACTIVITY MANAGER ACTIVITIES')) throw Error('invalid foreground snapshot');
    if (sample.resumed.every(line => /[:=]\s*null$/.test(line))) {
      sample.missing = true;
      return false;
    }
    const components = sample.resumed.map(line =>
      /[:=]\s*ActivityRecord\{\S+ u0 (\S+) t\d+[^}]*\}$/.exec(line)?.[1]);
    const [component] = components;
    if (!component?.startsWith(identity.package + '/') || components.some(value => value !== component)) {
      throw Error('test package must own the foreground');
    }
    if (attempt > 1) {
      sample.focus = shell('dumpsys', 'window').split(/\r?\n/).map(line => line.trim())
        .filter(line => line.startsWith('mCurrentFocus='));
      if (sample.focus.length !== 1 || /^mCurrentFocus=Window\{\S+ u0 (\S+)\}$/.exec(sample.focus[0])?.[1] !== component) {
        throw Error('foreground window changed during recovery');
      }
    }
    sample.owned = true;
    return true;
  } catch (error) {
    sample.status = error.status ?? null;
    sample.signal = error.signal ?? null;
    throw error;
  } finally {
    if (!sample.owned || attempt > 1) (report.foregroundReads ??= []).push(sample);
  }
}

function requireInputOwner(context) {
  if (!foreground(context, 1)) throw Error('missing foreground activity');
}

async function sendSystemBack(context, burst = false, pause = sleep) {
  // Only a well-formed stack with no resumed owner is eligible for resampling.
  // Keep the actual input outside the loop, including the three-key B02 burst.
  for (let attempt = 1; !foreground(context, attempt); attempt++) {
    if (attempt === 3) throw Error('missing foreground activity after three samples');
    await pause(100 * attempt);
  }
  context.shell('input', 'keyevent', ...(burst ? ['4', '4', '4'] : ['4']));
}

module.exports = {requireInputOwner, sendSystemBack};
