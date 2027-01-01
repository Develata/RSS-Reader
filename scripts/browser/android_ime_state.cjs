// Only retry the read. A timeout or an offline response to input is ambiguous.
const { setTimeout: sleep } = require('node:timers/promises');

function offline(error) {
    return !error.signal && !error.code &&
        /^(?:adb: (?:error: )?|error: )?device offline$/i.test(String(error.stderr).trim());
}

function transportState(error, getState) {
    if (offline(error)) return 'offline';
    // A shell can return a partial dump with an empty stderr. Neither the
    // bytes nor the exit code alone establish whether the device went away.
    if (![1, 255].includes(error.status) || error.stderr || error.signal || error.code || !getState) {
        return 'not probed';
    }
    try {
        return getState();
    } catch (probe) {
        return offline(probe) ? 'offline' : 'probe failed';
    }
}

async function readImeShown(shell, verifyOwner, incidents, getState, pause = sleep) {
    for (let attempt = 0; ; attempt++) {
        let read = 'owner';
        try {
            if (attempt) await verifyOwner();
            read = 'input_method';
            const state = shell('dumpsys', 'input_method');
            const shown = /(?:mInputShown|inputShown|isInputViewShown)\s*=\s*(true|false)\b/.exec(state);
            if (!shown) throw Error('missing Android IME visibility');
            return shown[1] === 'true';
        } catch (error) {
            const transport = transportState(error, getState);
            incidents.push({
                read, attempt: attempt + 1, timeMs: Date.now(), transport,
                status: error.status ?? null, signal: error.signal ?? null,
                stdoutBytes: Buffer.byteLength(error.stdout ?? ''),
            });
            if (transport !== 'offline' || attempt >= 3) throw error;
            await pause(250 * 2 ** attempt);
        }
    }
}

module.exports = { readImeShown };
