// Serialized by Playwright. Keep this function self-contained.
function installCaptureProbe(android) {
  const pending = [];
  const probe = window.__backProbe = {
    count: 0, mode: 'normal', intercepted: 0,
    get held() { return pending.length; },
    releaseHeld() {
      probe.mode = 'normal';
      delete probe.onHeld;
      for (const release of pending.splice(0)) release();
    },
  };
  const dispatch = document.dispatchEvent;
  const ipc = window.ipc;
  const post = ipc.postMessage.bind(ipc);
  const observer = new MutationObserver(() => {
    if (probe.started && !probe.leftReaderAt && !document.querySelector('[data-page="reader"]')) probe.leftReaderAt = performance.now();
  });
  observer.observe(document.documentElement, { subtree: true, childList: true });
  document.dispatchEvent = function (event) {
    const value = dispatch.call(this, event);
    if (event.type === 'rssr-capture-position') {
      probe.count++;
      probe.started = performance.now();
      probe.leftReaderAt = null;
      if (android && probe.mode === 'hold') {
        // The AsyncFunction returns this fact. Keep its promise pending *before*
        // Dioxus closes the channel. Dropping the IPC reply after close lets
        // GC finalize the channel and wake the native waiter before timeout.
        const fact = event.detail.fact;
        event.detail.fact = new Promise(resolve => pending.push(() => resolve(fact)));
        probe.intercepted++;
        queueMicrotask(() => probe.onHeld?.());
      } else if (android && probe.mode === 'fail') {
        event.detail.fact = { __backProbe: true };
      }
    }
    return value;
  };
  const wrappedPost = function (message) {
    const parsed = typeof message === 'string' ? JSON.parse(message) : message;
    if (parsed.method === 'query' && parsed.params?.data?.data?.__backProbe) {
      probe.intercepted++;
      parsed.params.data = { method: 'return_error', data: 'intentional capture failure for acceptance' };
      return post(typeof message === 'string' ? JSON.stringify(parsed) : parsed);
    }
    return post(message);
  };
  // Android's Java interface method can be non-writable. Replace the window
  // binding, then verify the injection, instead of silently assigning a method.
  // Only Android needs failure/timeout injection. Windows checks synchronous
  // toolbar behavior through dispatch observation and keeps its IPC binding.
  window.__restoreBackProbe = () => {
    probe.releaseHeld();
    observer.disconnect();
    document.dispatchEvent = dispatch;
    if (android) window.ipc = ipc;
  };
  if (android) {
    window.ipc = { postMessage: wrappedPost };
    if (window.ipc.postMessage !== wrappedPost) throw new Error('IPC probe was not installed');
  }
}

module.exports = { installCaptureProbe };
