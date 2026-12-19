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
      const sample = {
        type, now: performance.now(), wallMs: Date.now(), time: event?.timeStamp,
        target: label(event?.target), paragraph: event?.target instanceof Node && target.contains(event.target),
        trusted: event?.isTrusted, pointer: event?.pointerType, id: event?.pointerId,
        primary: event?.isPrimary, button: event?.button, composing: event?.isComposing,
        detail: type === 'click' ? event.detail : undefined, x: event?.clientX, y: event?.clientY,
        focus: label(focus), focusVisible: focus?.matches(':focus-visible'),
        search: !!reader.querySelector('[data-layout="app-nav-search"]'),
        selected: !getSelection()?.isCollapsed, scroll: scrollY, offset: visualViewport?.offsetTop, offsetLeft: visualViewport?.offsetLeft,
        viewportHeight: visualViewport?.height, viewportWidth: visualViewport?.width, height: innerHeight,
        ready: reader.dataset.positionReady, article: reader.dataset.positionKey,
        bars: reader.dataset.readerControls,
      };
      // Pointer capture can keep event.target on the paragraph even under an overlay.
      // Hit-test only the three boundaries, never in the pointermove or scroll loop.
      if (type === 'pointerdown' || type === 'pointerup' || type === 'click') {
        const hit = document.elementFromPoint(event.clientX, event.clientY);
        sample.hit = label(hit);
        sample.hitParagraph = target.contains(hit);
        sample.modified = event.ctrlKey || event.altKey || event.metaKey || event.shiftKey;
      }
      if (type !== 'scroll' && type !== 'pointermove') {
        sample.overlays = Array.from(document.querySelectorAll(
          'dialog[open], [aria-modal="true"], [data-layout="app-nav-search"]'), label);
      }
      events.push(sample);
    };
    for (const type of ['focusin', 'focusout', 'selectionchange', 'scroll', 'pointerdown', 'pointermove',
      'pointerup', 'pointercancel', 'contextmenu', 'click', 'keydown', 'keyup', 'compositionstart', 'compositionend']) {
      window.addEventListener(type, event => {
        if (type !== 'keydown' && type !== 'keyup') record(type, event);
        else if (event.key === 'Escape') record(type === 'keydown' ? 'escape' : 'escape-up', event);
      }, {capture: true, passive: true, signal: listeners.signal});
    }
    visualViewport?.addEventListener('resize', () => record('viewport-resize'),
      {passive: true, signal: listeners.signal});
    visualViewport?.addEventListener('scroll', () => record('viewport-scroll'),
      {passive: true, signal: listeners.signal});
    const changes = new MutationObserver(records => {
      for (const change of records) record(change.attributeName);
    });
    changes.observe(reader, {attributeFilter: ['data-reader-controls', 'data-position-key', 'data-position-ready']});
    // Observe only the search form's siblings. This is callback time, not the
    // removal time. The synchronous snapshots above decide each touch boundary.
    const nav = reader.querySelector('[data-layout="app-nav-search"]')?.parentElement;
    const dismissal = new MutationObserver(() => {
      if (reader.querySelector('[data-layout="app-nav-search"]')) return;
      dismissal.disconnect();
      record('search-removed');
    });
    if (nav) dismissal.observe(nav, {childList: true});
    record('start');
    return () => {
      listeners.abort();
      changes.disconnect();
      dismissal.disconnect();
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
