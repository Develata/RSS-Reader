const defaultCommandTimeoutMs = Number.parseInt(
  process.env.CDP_COMMAND_TIMEOUT_MS ?? '15000',
  10,
);
const defaultSlowMs = Number.parseInt(process.env.SLOW_MS ?? '200', 10);

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function newPage(
  url = 'about:blank',
  cdpBase = process.env.CDP_BASE ?? 'http://127.0.0.1:9225',
) {
  // Bounded, reading the body included (the signal covers it).
  const response = await fetch(`${cdpBase}/json/new?${encodeURIComponent(url)}`, {
    method: 'PUT',
    signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) {
    throw new Error(`newPage failed ${response.status}: ${await response.text()}`);
  }
  return await response.json();
}

// Page.close may destroy the tab's own socket before it can acknowledge the
// request. Use the browser that created the tab and verify its disappearance.
export async function closeTestPage(cdpBase, id) {
  if (!id) throw new Error('Missing test page id');
  const signal = AbortSignal.timeout(5000);
  const response = await fetch(`${cdpBase}/json/close/${encodeURIComponent(id)}`, {signal});
  if (!response.ok) throw new Error(`Closing test page failed: ${response.status}`);
  await response.text();
  for (;;) {
    signal.throwIfAborted();
    const list = await fetch(`${cdpBase}/json/list`, {signal});
    if (!list.ok) throw new Error(`Listing test pages failed: ${list.status}`);
    const targets = await list.json();
    if (!targets.some(target => target.id === id)) return;
    await sleep(50);
  }
}

export function connect(wsUrl, commandTimeoutMs = defaultCommandTimeoutMs) {
  const ws = new WebSocket(wsUrl);
  let id = 0;
  const pending = new Map();
  const eventWaiters = new Map();
  const eventListeners = new Map();

  ws.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method) {
      const listeners = eventListeners.get(message.method);
      if (listeners) {
        for (const listener of listeners) {
          listener(message.params ?? {});
        }
      }

      if (eventWaiters.has(message.method)) {
        const waiters = eventWaiters.get(message.method);
        eventWaiters.delete(message.method);
        for (const resolve of waiters) {
          resolve(message.params ?? {});
        }
      }
    }

    if (!message.id || !pending.has(message.id)) {
      return;
    }

    const { resolve, reject, timeout } = pending.get(message.id);
    pending.delete(message.id);
    clearTimeout(timeout);
    if (message.error) {
      reject(new Error(JSON.stringify(message.error)));
    } else {
      resolve(message.result);
    }
  });

  const ready = new Promise((resolve, reject) => {
    let settled = false;
    const finish = (callback, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      ws.removeEventListener('open', opened);
      ws.removeEventListener('error', failed);
      ws.removeEventListener('close', closed);
      callback(value);
    };
    const opened = () => finish(resolve);
    const failed = () => finish(reject, new Error('CDP WebSocket connection failed'));
    const closed = () => finish(reject, new Error('CDP socket closed before handshake completed'));
    const timeout = setTimeout(() => {
      finish(reject, new Error(`Timed out waiting for CDP WebSocket handshake after ${commandTimeoutMs}ms`));
      ws.close();
    }, commandTimeoutMs);
    ws.addEventListener('open', opened, { once: true });
    ws.addEventListener('error', failed, { once: true });
    ws.addEventListener('close', closed, { once: true });
  });
  // Connection failure may arrive before the caller sends its first command.
  // Keep ready rejected for send(), while preventing an unhandled rejection.
  ready.catch(() => {});

  ws.addEventListener('close', () => {
    for (const [messageId, { reject, timeout, method }] of pending) {
      clearTimeout(timeout);
      reject(new Error(`CDP socket closed while waiting for ${method}#${messageId}`));
    }
    pending.clear();
  });

  async function send(method, params = {}) {
    await ready;
    const messageId = ++id;
    ws.send(JSON.stringify({ id: messageId, method, params }));
    return await new Promise((resolve, reject) => {
      const timeout = setTimeout(() => {
        pending.delete(messageId);
        reject(new Error(`Timed out waiting for CDP response ${method}#${messageId}`));
      }, commandTimeoutMs);
      pending.set(messageId, { method, resolve, reject, timeout });
    });
  }

  return {
    send,
    on(method, listener) {
      const listeners = eventListeners.get(method) ?? new Set();
      listeners.add(listener);
      eventListeners.set(method, listeners);
      return () => listeners.delete(listener);
    },
    waitForEvent(method, timeoutMs = 20000) {
      return new Promise((resolve, reject) => {
        let timeout = null;
        const resolveOnce = (params) => {
          if (timeout !== null) {
            clearTimeout(timeout);
          }
          resolve(params);
        };
        const waiters = eventWaiters.get(method) ?? [];
        waiters.push(resolveOnce);
        eventWaiters.set(method, waiters);
        timeout = setTimeout(() => {
          const activeWaiters = eventWaiters.get(method);
          if (!activeWaiters) {
            return;
          }
          const index = activeWaiters.indexOf(resolveOnce);
          if (index >= 0) {
            activeWaiters.splice(index, 1);
          }
          if (activeWaiters.length === 0) {
            eventWaiters.delete(method);
          }
          reject(new Error(`Timed out waiting for CDP event ${method}`));
        }, timeoutMs);
      });
    },
    close: () => ws.close(),
  };
}

export async function evaluate(client, expression) {
  const result = await client.send('Runtime.evaluate', {
    expression,
    returnByValue: true,
    awaitPromise: true,
  });
  if (result.exceptionDetails) {
    throw new Error(
      result.exceptionDetails.exception?.description ??
        result.exceptionDetails.text ??
        `Runtime.evaluate failed for ${expression}`,
    );
  }
  return result.result?.value;
}

export async function waitFor(client, expression, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const value = await evaluate(client, expression);
    if (value) {
      return value;
    }
    await sleep(500);
  }
  throw new Error(`Timed out waiting for ${expression}`);
}

export async function selectorExists(client, selector, timeoutMs = 20000) {
  return await waitFor(
    client,
    `document.querySelector(${JSON.stringify(selector)}) !== null`,
    timeoutMs,
  );
}

// The page's "now" in the server regression: seeds keep fixed dates, so the archive window and
// date groups must not depend on the day the suite runs. Move it only together with the seeds.
export const PINNED_PAGE_TIME = '2026-10-15T12:00:00Z';

// Every later document of this page starts its clock at `at` and lets it run from there (timers
// and elapsed-time checks keep working). Only the page's `Date`; the browser's own cookie expiry
// and the server keep real time.
export async function pinPageClock(client, at = PINNED_PAGE_TIME) {
  await client.send('Page.addScriptToEvaluateOnNewDocument', { source: `(() => {
    const Real = Date, offset = ${Date.parse(at)} - Real.now();
    function Pinned(...args) {
      if (!new.target) return new Real(Real.now() + offset).toString();
      return args.length ? new Real(...args) : new Real(Real.now() + offset);
    }
    Pinned.prototype = Real.prototype;
    Pinned.now = () => Real.now() + offset;
    Pinned.parse = Real.parse;
    Pinned.UTC = Real.UTC;
    globalThis.Date = Pinned;
  })();` });
}

export async function navigate(client, url, slowMs = defaultSlowMs) {
  const loaded = client.waitForEvent('Page.loadEventFired', 5000).catch(() => null);
  await client.send('Page.navigate', { url });
  await loaded;
  await sleep(slowMs);
}

// Signs in through rssr-web's real login form on the current page. The form posts from the
// server's own origin, so the browser sends the Origin header the server checks; the server then
// redirects to the form's `next`.
export async function submitLoginForm(client, username, password, timeoutMs = 30000) {
  await selectorExists(client, 'form[action="/login"] [name="password"]', timeoutMs);
  const loaded = client.waitForEvent('Page.loadEventFired', timeoutMs).catch(() => null);
  const submitted = await evaluate(
    client,
    `(() => {
      const form = document.querySelector('form[action="/login"]');
      if (!form) return false;
      form.elements.username.value = ${JSON.stringify(username)};
      form.elements.password.value = ${JSON.stringify(password)};
      form.submit();
      return true;
    })()`,
  );
  if (!submitted) {
    throw new Error('rssr-web login form not found');
  }
  await loaded;
}

export async function clickSelector(client, selector, slowMs = defaultSlowMs) {
  const clicked = await evaluate(
    client,
    `(() => {
      const target = document.querySelector(${JSON.stringify(selector)});
      if (!target) return false;
      target.click();
      return true;
    })()`,
  );
  if (!clicked) {
    throw new Error(`Could not click ${selector}`);
  }
  await sleep(slowMs);
}
