// Only retry the read. A timeout or an offline response to input is ambiguous.
const { setTimeout: sleep } = require('node:timers/promises');

function offline(error) {
    return /^(?:adb: (?:error: )?|error: )?device offline\s*$/mi.test(String(error.stderr));
}

async function readImeShown(shell, verifyOwner, incidents, getState, pause = sleep) {
    for (let attempt = 0; ; attempt++) {
        try {
            if (attempt) await verifyOwner();
            const state = shell('dumpsys', 'input_method');
            const shown = /(?:mInputShown|inputShown|isInputViewShown)\s*=\s*(true|false)\b/.exec(state);
            if (!shown) throw Error('missing Android IME visibility');
            return shown[1] === 'true';
        } catch (error) {
            // Some adb versions fail the shell command without any stderr.
            // In that case require positive transport evidence before retrying.
            if (!offline(error)) {
                if (error.status !== 1 || error.stderr || error.signal || !getState) throw error;
                let disconnected;
                try { disconnected = getState() === 'offline'; }
                catch (probe) { disconnected = offline(probe); }
                if (!disconnected) throw error;
            }
            incidents.push({ read: 'input_method', attempt: attempt + 1, error: 'device offline' });
            if (attempt >= 3) throw error;
            await pause(250 * 2 ** attempt);
        }
    }
}

module.exports = { readImeShown };
