// Optional B08 field probe. Run entirely in the WebView, before arming Escape.
// This observes only the body. Focus, selection, geometry, overlays and the
// original hit must still pass independently before the driver sends any input.
function watchSearchBody(target) {
  const body = target.closest('[data-layout="reader-body"]');
  if (!body?.isConnected || !target.isConnected) throw Error('missing reader target');
  const prepared = new Set(['tabindex', 'role', 'data-action', 'aria-label']);
  let delivered = 0, repeated = 0, finished = false;
  const inspect = records => {
    for (const record of records) {
      const {target: image, attributeName: name, oldValue} = record;
      // Compare every old value, not just the last one. A change followed by
      // restoration produces at least one record that cannot equal the final value.
      if (record.type === 'attributes' && record.attributeNamespace === null &&
          prepared.has(name) && image instanceof HTMLImageElement && image.isConnected &&
          body.contains(image) && !target.contains(image) && oldValue &&
          image.getAttribute(name) === oldValue) repeated++;
    }
  };
  const observer = new MutationObserver(records => {
    delivered += records.length;
    inspect(records);
  });
  observer.observe(body, {subtree: true, childList: true, characterData: true, attributes: true, attributeOldValue: true});
  return {
    finish() {
      if (finished) throw Error('search body observation already consumed');
      finished = true;
      const pending = observer.takeRecords();
      observer.disconnect();
      inspect(pending);
      return {
        delivered, pending: pending.length, repeated,
        stable: body.isConnected && body.contains(target) && repeated === delivered + pending.length,
      };
    },
    cancel() {
      finished = true;
      observer.disconnect();
    },
  };
}

module.exports = {watchSearchBody};
