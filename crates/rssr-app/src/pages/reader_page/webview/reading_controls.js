// Both bars keep their layout boxes. Only this visit's input can change their visibility.
const reader = document.querySelector('[data-page="reader"]');
// No DOM work. Keep the native query open for the owning scope’s stop message.
if (!reader) return dioxus.recv();
const controller = new AbortController();
const listen = (node, type, fn) => node.addEventListener(type, fn, {signal: controller.signal, passive: true});
const chrome = '[data-layout="app-nav-shell"], [data-layout="reader-bottom-bar"], [data-directory-consumer]';
const modal = CSS.supports('selector(dialog:modal)') ? 'dialog:modal' : 'dialog[open]';
const interactive = 'a, button, input, textarea, select, label, summary, img, video, audio, iframe, [role="button"], [contenteditable]:not([contenteditable="false"])';
const scrollKeys = new Set(['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' ']);
let tap, tapTimer, lastTextClick, scroll, scrollTimer;
let lastY = window.scrollY, lastEdge = edge(lastY);
const visible = show => {
    const state = show ? 'visible' : 'hidden';
    if (reader.dataset.readerControls !== state) reader.dataset.readerControls = state;
};
const selected = () => !window.getSelection()?.isCollapsed;
const protectedFocus = () => {
    const active = document.activeElement;
    // An idle inline editor and a live search session have different input ownership.
    return document.querySelector(modal) || reader.querySelector('[data-layout="app-nav-shell"][data-state="search"]') ||
        (active?.closest(chrome) && active.matches('input, textarea, select, :focus-visible'));
};
const cancelTap = () => { tap = null; clearTimeout(tapTimer); };
const endScroll = () => { scroll = null; clearTimeout(scrollTimer); };
// Values and effects come from the Rust reading policy for this visit.
function apply(effect) {
    if (effect.cancelTap) cancelTap();
    if (effect.endScroll) endScroll();
    switch (effect.bars) {
        case 'show': visible(true); break;
        case 'hide': visible(false); break;
        case 'toggle': visible(reader.dataset.readerControls === 'hidden'); break;
        case 'restore': if (lastTextClick) visible(lastTextClick.shown); break;
    }
    if (effect.forgetClick) lastTextClick = null;
}
function reset() {
    lastY = window.scrollY;
    lastEdge = edge(lastY);
    apply(controls.reset);
}
const ready = () => reader.dataset.positionReady === 'true';
const plain = node => (reader.contains(node) || node === reader.parentElement || node === document.body) &&
    !node.closest(chrome + ', ' + interactive);
const observer = new MutationObserver(reset);
observer.observe(reader, {attributes: true, attributeFilter: ['data-position-key']});
reset();

listen(window, 'pointerdown', event => {
    apply(controls.pointerDown);
    if (event.target === document.documentElement) armScroll(); // Dragging the page scrollbar.
    if (ready() && event.isPrimary && event.button === 0 && plain(event.target) &&
        !selected() && !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey) {
        tap = {id: event.pointerId, x: event.clientX, y: event.clientY, time: event.timeStamp};
    }
});
listen(window, 'pointermove', event => {
    if (tap && event.pointerId === tap.id && Math.hypot(event.clientX - tap.x, event.clientY - tap.y) > controls.tapSlopPx) apply(controls.interrupt);
});
listen(window, 'pointercancel', () => apply(controls.interrupt));
listen(window, 'contextmenu', () => apply(controls.interrupt));
listen(window, 'click', event => {
    const start = tap;
    apply(controls.interrupt);
    // The browser owns the double-click interval, including extended OS settings.
    if (event.detail === 2 && lastTextClick?.target === event.target && selected()) {
        apply(controls.wordSelection);
        return;
    }
    lastTextClick = null;
    if (!start || event.detail !== 1 || !plain(event.target) || event.timeStamp - start.time > controls.maxTapMs || selected()) return;
    lastTextClick = {target: event.target, shown: reader.dataset.readerControls === 'visible'};
    // Allow native double-click word selection to supersede the first click.
    tapTimer = setTimeout(() => {
        if (ready() && !selected() && !protectedFocus()) apply(controls.tap);
    }, controls.wordSelectionMs);
});
listen(document, 'selectionchange', () => { if (selected()) apply(controls.interrupt); });

function edge(y) {
    const max = document.scrollingElement.scrollHeight - document.documentElement.clientHeight;
    if (max <= controls.edgeSlopPx) return 'short';
    if (y <= controls.edgeSlopPx) return 'start';
    return y >= max - controls.edgeSlopPx ? 'end' : 'middle';
}
function renewScroll(delay) {
    clearTimeout(scrollTimer);
    scrollTimer = setTimeout(endScroll, delay);
}
function armScroll() {
    if (!ready() || selected() || protectedFocus()) return;
    apply(controls.scrollStart);
    if (!scroll) {
        const body = reader.querySelector('[data-layout="reader-body"]');
        // Passive wheel/touch listeners can run after the compositor moved the viewport.
        const style = getComputedStyle(body);
        // A custom theme may use 'normal', whose computed value has no pixel length.
        scroll = {from: lastY, line: parseFloat(style.lineHeight) || parseFloat(style.fontSize)};
    }
    renewScroll(controls.scrollStartMs);
}
listen(window, 'wheel', event => {
    if (event.deltaY && !event.ctrlKey && !event.target.closest?.('[data-directory-consumer]')) armScroll();
});
listen(window, 'touchmove', event => {
    if (event.target.closest?.('[data-directory-consumer]')) return;
    if (event.touches.length !== 1) {
        apply(controls.multiTouch);
        return;
    }
    // Pointer movement owns the tap threshold. A touchmove can arrive even for
    // a stationary click. Keep tracking real scrolls that start within the slop.
    if (!tap) armScroll();
});
listen(window, 'keydown', event => {
    if (event.key === 'Tab') { reset(); return; }
    if (!event.defaultPrevented && !event.isComposing && !event.altKey && !event.metaKey &&
        scrollKeys.has(event.key) && !event.target.closest?.(interactive)) armScroll();
});
listen(window, 'focusin', event => {
    apply(event.target.closest(chrome) ? controls.focusControls : controls.focusContent);
});
listen(window, 'scroll', () => {
    if (tap && window.scrollY !== lastY) armScroll();
    lastY = window.scrollY;
    const next = edge(lastY);
    const arrived = next !== lastEdge && (next === 'start' || next === 'end');
    lastEdge = next;
    if (selected() || protectedFocus()) return;
    // Long native flings and Home/End may reach an edge long after the input event.
    if (arrived) {
        apply(controls.reachedEdge);
        if (scroll) scroll.from = lastY;
    } else if (scroll && next === 'middle' && Math.abs(lastY - scroll.from) >= scroll.line) {
        apply(controls.scrollLine);
    }
    if (scroll) renewScroll(controls.scrollIdleMs);
});

await dioxus.recv();
controller.abort();
observer.disconnect();
cancelTap();
endScroll();
