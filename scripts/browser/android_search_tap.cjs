// Observe one Escape → touch without changing focus, injecting delays or retrying the tap.
// Keep the trace even if the visual assertion fails. Never record text or input values.
async function observeSearchTap(paragraph, result, run) {
  const observer = await paragraph.evaluateHandle(target => {
    const reader = target.closest('[data-page="reader"]');
    const events = [];
    const listeners = new AbortController();
    const label = el => el?.dataset?.action || el?.dataset?.layout || el?.tagName;
    const record = (type, event) => {
      const focus = document.activeElement;
      events.push({
        type, now: performance.now(), time: event?.timeStamp,
        target: label(event?.target), paragraph: event?.target instanceof Node && target.contains(event.target),
        trusted: event?.isTrusted, pointer: event?.pointerType, id: event?.pointerId,
        detail: type === 'click' ? event.detail : undefined, x: event?.clientX, y: event?.clientY,
        focus: label(focus), focusVisible: focus?.matches(':focus-visible'),
        search: !!reader.querySelector('[data-layout="app-nav-search"]'),
        selected: !getSelection()?.isCollapsed, scroll: scrollY, offset: visualViewport?.offsetTop,
        ready: reader.dataset.positionReady, article: reader.dataset.positionKey,
        bars: reader.dataset.readerControls,
      });
    };
    for (const type of ['focusin', 'focusout', 'selectionchange', 'scroll', 'pointerdown', 'pointermove',
      'pointerup', 'pointercancel', 'contextmenu', 'click', 'keydown']) {
      window.addEventListener(type, event => {
        if (type !== 'keydown') record(type, event);
        else if (event.key === 'Escape') record('escape', event);
      }, {capture: true, passive: true, signal: listeners.signal});
    }
    const changes = new MutationObserver(records => {
      for (const change of records) record(change.attributeName);
    });
    changes.observe(reader, {attributeFilter: ['data-reader-controls', 'data-position-key', 'data-position-ready']});
    record('start');
    return () => {
      listeners.abort();
      changes.disconnect();
      record('end');
      return events;
    };
  });
  try {
    await run();
  } finally {
    try {
      result.events = await observer.evaluate(stop => stop());
      // Keep the order visible in the device job even if the later visual assertion timed out.
      const start = result.events[0].now;
      const trace = result.events
        .filter(e => !['pointermove', 'scroll', 'selectionchange'].includes(e.type))
        .map(e => [Math.round((e.now - start) * 10) / 10, e.type, e.focus, e.bars, e.paragraph, e.selected]);
      console.log('B08 [ms,event,focus,bars,onParagraph,selected]', JSON.stringify(trace));
    } catch (error) {
      result.captureError = String(error);
    }
    await observer.dispose();
  }
}

module.exports = { observeSearchTap };
