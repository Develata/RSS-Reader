// DOM/input adapter. Rust owns mode, active/open state and reset rules.
const trackerKey = '__rssrEntryDirectoryTracker';
window[trackerKey]?.cleanup();
const root = document.querySelector('[data-page="entries"],[data-page="reader"]');
// No DOM work. Keep the native query open for the owning scope’s stop message.
if (!root) return dioxus.recv();
const reading = root.dataset.page === 'reader';
const directorySelector = '[data-directory-consumer]';
let disposed = false, epoch = 0, sequence = 0, inFlight = null;
let raf = 0, dirty = true, anchors = [], lastPath = '';
let input = {source: null, serial: 0, at: 0}, reportedInput = 0;
let requestFollow = false, reflow = false, ack = null, navigation = null;
let measuredRail = null, reportedVisible = null, lastRailTop = 0;
let reveal = null;
// One in flight. Latest explicit intent per control + observation/input keys;
// pending size is bounded by this context's rendered controls, not scroll rate.
const pending = new Map();
const abort = new AbortController();
const listen = (target, type, handler, options = {}) =>
    target.addEventListener(type, handler, {...options, signal: abort.signal});
const visible = e => !!e?.getClientRects().length && !!(e.offsetWidth || e.offsetHeight);
const consumer = target => target instanceof Element ? target.closest(directorySelector) : null;
const presentedGroup = target => consumer(target)?.dataset.directoryCurrentGroup || null;
const presentedItem = target => consumer(target)?.dataset.directoryCurrentItem || null;

function sendNext() {
    if (disposed || inFlight || !pending.size || !epoch) return;
    const [key, fact] = pending.entries().next().value;
    pending.delete(key);
    inFlight = fact;
    dioxus.send(fact);
}
function queue(key, kind, fields = {}) {
    if (disposed || !epoch) return;
    pending.delete(key);
    pending.set(key, {epoch, sequence: ++sequence, kind, ...fields});
    sendNext();
    return sequence;
}
const followLine = 96;
function selectAnchor() {
    if (dirty) {
        anchors = [...root.querySelectorAll('[data-entry-scroll-anchor], [data-position-entry]')];
        dirty = false;
    }
    const viewport = readableViewport(nav, document.querySelector('[data-layout="entry-pagination"]'));
    let candidate = null;
    for (const anchor of anchors) {
        const rect = anchor.getBoundingClientRect();
        if (rect.bottom <= 0 || !rect.width) continue;
        const view = viewport(rect);
        if (rect.top >= view.bottom) break;
        const crossed = rect.top <= Math.max(followLine, view.top);
        // In a gap between months the next source heading can be visible
        // before its month reaches the line. Retain the preceding section
        // until then, without highlighting a fully obscured article.
        if (crossed && anchor.hasAttribute('data-entry-scroll-anchor')) {
            candidate = anchor;
            continue;
        }
        if (!view.visible) continue;
        if (crossed) { candidate = anchor; continue; }
        candidate ||= anchor;
        break;
    }
    const section = candidate?.closest('[data-entry-scroll-anchor]');
    return {group: section?.dataset.entryScrollGroupAnchor || null, item: section?.dataset.entryScrollAnchor || null,
        leaf: candidate?.hasAttribute('data-position-entry') ? candidate.id : null};
}
function update() {
    raf = 0;
    if (disposed || !root.isConnected) { cleanup(); return; }
    refreshContext();
    const nextNav = root.querySelector(':scope > [data-layout="app-nav-shell"]');
    if (nav !== nextNav) {
        if (nav) resizeObserver.unobserve(nav);
        nav = nextNav;
        if (nav) resizeObserver.observe(nav);
    }
    const rail = root.querySelector('[data-directory-consumer="rail"]');
    if (rail !== measuredRail) {
        if (measuredRail) resizeObserver.unobserve(measuredRail);
        measuredRail = rail;
        if (rail) resizeObserver.observe(rail);
    }
    const displayed = visible(rail);
    if (displayed !== reportedVisible || (reading && reflow)) {
        reportedVisible = displayed;
        queue('visibility', 'visibility', {visible: displayed, reflow: reading});
    }
    // The reader's path is the current article, established by Rust. There
    // are no list anchors to measure, and body scroll never resumes following.
    if (reading) {
        reflow = false;
        finishCommand();
        return;
    }
    const path = selectAnchor(), signature = JSON.stringify(path);
    if (requestFollow || signature !== lastPath) {
        queue(requestFollow ? 'follow' : 'observe', requestFollow ? 'follow' : 'observe', {...path, reflow});
        lastPath = signature;
    }
    requestFollow = false; reflow = false;
    finishCommand();
}
function scheduleUpdate(force = false) {
    if (disposed) return;
    if (force) { dirty = true; lastPath = ''; reflow = true; }
    if (!raf) raf = requestAnimationFrame(update);
}
function refreshContext() {
    const next = Number(root.querySelector('[data-directory-controller]')?.dataset.directoryEpoch || 0);
    if (!next || next === epoch) return;
    epoch = next;
    if (navigation?.sequence === pending.get('navigate')?.sequence) navigation = null;
    pending.clear();
    if (ack) inFlight = null;
    ack = null; lastPath = ''; dirty = true;
    reportedVisible = null; lastRailTop = 0; reveal = null;
    // An in-flight prior epoch still receives its ack; its result is discarded.
    input = {source: null, serial: input.serial + 1, at: 0};
    requestFollow = false;
    scheduleUpdate(true);
}
function keepInRail(rail, target) {
    const r = rail.getBoundingClientRect(), t = target.getBoundingClientRect();
    const edge = r.top + rail.clientTop, bottom = edge + rail.clientHeight;
    const heading = rail.querySelector('[data-layout="entry-directory-header"]');
    const top = Math.min(bottom, Math.max(edge, heading?.getBoundingClientRect().bottom || edge));
    if (t.top < top || t.height > bottom - top) rail.scrollTop += t.top - top;
    else if (t.bottom > bottom) rail.scrollTop += t.bottom - bottom;
}
function align(command) {
    const rail = root.querySelector('[data-directory-consumer="rail"]');
    if (visible(rail)) {
        const links = [...rail.querySelectorAll('[data-directory-anchor]')];
        const leaf = links.find(e => e.dataset.directoryAnchor === command.leaf && visible(e));
        const block = command.item && document.getElementById('directory-articles-' + command.item);
        if (command.leaf && !leaf && block?.dataset.virtualArticles === 'true') {
            if (!block.__rssrVirtualWindow) return false;
            if (!reveal || reveal.sequence !== command.sequence || reveal.epoch !== command.epoch) {
                const request = reveal = {sequence: command.sequence, epoch: command.epoch, done: false};
                block.__rssrVirtualWindow.reveal(command.leaf).then(() => {
                    request.done = true;
                    if (!disposed && reveal === request) finishCommand();
                });
                return false;
            }
            if (!reveal.done) return false;
        }
        const target = leaf ||
            links.find(e => e.dataset.directoryAnchor === command.item && e.dataset.canToggle !== 'true' && visible(e)) ||
            links.find(e => e.dataset.directoryAnchor === command.group && visible(e));
        if (target) keepInRail(rail, target);
    } else {
        const top = root.querySelector('[data-directory-consumer="top"]');
        const target = top && [...top.querySelectorAll('[data-directory-anchor]')].find(e => e.dataset.directoryAnchor === command.group);
        if (visible(top) && target) {
            const r = top.getBoundingClientRect(), t = target.getBoundingClientRect();
            const left = r.left + top.clientLeft, right = left + top.clientWidth;
            if (t.left < left) top.scrollLeft += t.left - left;
            else if (t.right > right) top.scrollLeft += t.right - right;
        }
    }
    return true;
}
function finishCommand() {
    if (disposed) return;
    refreshContext();
    const page = Number(root.dataset.positionPage);
    if (navigation) {
        // Watch the requested page transition even before its reply arrives.
        // Once another page/context supersedes it, the old ack cannot revive it.
        let displayedPage = 'elsewhere';
        if (navigation.contextKey === root.dataset.positionKey) {
            if (page === navigation.page) displayedPage = 'target';
            else if (page === navigation.originPage) displayedPage = 'origin';
        }
        navigation.progress = jumpTransitions[navigation.progress][displayedPage];
        if (navigation.progress === 'cancelled') navigation = null;
    }
    if (navigation?.approved && navigation.progress === 'arrived' && root.dataset.positionReady === 'true') {
        const element = document.getElementById(navigation.anchor);
        if (element && root.contains(element)) {
            input = {source: null, serial: input.serial + 1, at: 0};
            // A directory jump is a position inside this workspace, not a route.
            // Extra WebView history entries consume Android Back as fragment navigation.
            const hash = '#' + encodeURIComponent(navigation.anchor);
            if (location.hash !== hash) history.replaceState(history.state, '', hash);
            const rect = element.getBoundingClientRect();
            const {top} = readableViewport(nav)(rect);
            const margin = parseFloat(getComputedStyle(element).scrollMarginTop) || 0;
            // Only a bar covering the reference line needs extra clearance.
            // Otherwise preserve native alignment, including zero-margin groups.
            if (top > Math.max(followLine, margin)) window.scrollBy({top: rect.top - top, behavior: 'smooth'});
            else element.scrollIntoView({behavior: 'smooth', block: 'start', inline: 'nearest'});
        }
        // The ready page no longer containing a target also retires the request.
        navigation = null;
    }
    if (!ack) return;
    if (ack.epoch !== epoch) { ack = null; inFlight = null; sendNext(); return; }
    // MutationObserver runs after DOM mutations. Each mounted consumer must
    // acknowledge the version; a frame callback alone is NOT a commit fence.
    const consumers = [...root.querySelectorAll(directorySelector)];
    if (!consumers.every(e => Number(e.dataset.directoryEpoch) === ack.epoch && Number(e.dataset.directoryRevision) >= ack.revision)) return;
    if (ack.restore_scroll) {
        const rail = root.querySelector('[data-directory-consumer="rail"]');
        if (visible(rail)) rail.scrollTop = lastRailTop;
    }
    if (ack.align && !pending.size && !align(ack)) return;
    ack = null; inFlight = null;
    sendNext();
}
function noteInput(event) {
    if (!event.isTrusted) return;
    const target = event.target;
    const inside = consumer(target);
    if (reading && !inside) return;
    if (event.type === 'keydown') {
        // Tab may traverse and scroll a virtual branch. Treat that as manual
        // directory browsing, but never arm main-list following for outside Tab.
        const directoryTab = event.key === 'Tab' && inside;
        if ((!directoryTab && !['ArrowUp','ArrowDown','PageUp','PageDown','Home','End',' '].includes(event.key)) || event.ctrlKey || event.altKey || event.metaKey) return;
        if (target instanceof Element && (target.closest('input,textarea,select,[contenteditable="true"]') ||
            (event.key === ' ' && target.closest('button,a')))) return;
    }
    if (!inside && target instanceof Element && !root.contains(target) && target !== document.documentElement && target !== document.body) return;
    if (!inside && event.type === 'pointerdown') {
        // A click in content isn't a scroll gesture. Only arm pointer input
        // over the viewport scrollbar or a scroll container around the list.
        const groups = root.querySelector('[data-layout="entry-groups"]');
        const viewportBar = event.clientX >= document.documentElement.clientWidth;
        let containerBar = false;
        if (target instanceof Element && groups && target.contains(groups) && target.scrollHeight > target.clientHeight) {
            const rect = target.getBoundingClientRect();
            containerBar = event.clientX >= rect.left + target.clientLeft + target.clientWidth;
        }
        if (!viewportBar && !containerBar) return;
    }
    input = {source: inside ? 'directory' : 'main', serial: input.serial + 1, at: performance.now()};
    if (inside) {
        requestFollow = false;
        queue('manual', 'manual', {rendered_group: presentedGroup(target), rendered_item: presentedItem(target), epoch: Number(inside.dataset.directoryEpoch)});
    }
}
function onScroll(event) {
    const target = event.target;
    if (consumer(target)) {
        if (target === measuredRail && visible(target) && target.dataset.directoryRendered === 'true') {
            lastRailTop = target.scrollTop;
        }
        return; // Includes our own rail/top alignment.
    }
    const groups = root.querySelector('[data-layout="entry-groups"]');
    const isMain = target === document || target === window ||
        (target instanceof Element && groups && target.contains(groups));
    if (!isMain) {
        // A nested control consumed this gesture. Its late scroll/layout events
        // must not be attributed to a main-list gesture afterward.
        if (input.source === 'main') input.source = 'nested';
        return;
    }
    if (input.source === 'main' && performance.now() - input.at < 1500) {
        input.at = performance.now(); // Retain attribution through inertia.
        const manualIntent = fact => fact && ['manual','set_open','navigate'].includes(fact.kind);
        const needsResume = root.querySelector('[data-directory-mode="manual"]') ||
            manualIntent(inFlight) || [...pending.values()].some(manualIntent);
        if (reportedInput !== input.serial && needsResume) requestFollow = true;
        reportedInput = input.serial;
    }
    scheduleUpdate();
}
function onClick(event) {
    const button = event.target instanceof Element ? event.target.closest('[data-directory-anchor]') : null;
    if (!button || !consumer(button) || !root.contains(button)) return;
    // Explicit desired state from the presented button, never a Rust toggle
    // against a possibly newer observation. Click covers mouse/Enter/Space.
    const anchor = button.dataset.directoryAnchor;
    const rendered_group = presentedGroup(button);
    const rendered_item = presentedItem(button);
    const renderedEpoch = Number(consumer(button).dataset.directoryEpoch);
    input = {source: 'directory', serial: input.serial + 1, at: performance.now()};
    requestFollow = false;
    if (button.dataset.canToggle === 'true') {
        queue('toggle:' + anchor, 'set_open', {anchor, open: button.dataset.open !== 'true', rendered_group, rendered_item, epoch: renderedEpoch});
    } else if (!reading) {
        const page = Number(button.dataset.directoryPage), originPage = Number(root.dataset.positionPage);
        const contextKey = root.dataset.positionKey;
        const request = queue('navigate', 'navigate', {anchor, page, rendered_group, rendered_item,
            epoch: renderedEpoch, context_key: contextKey});
        navigation = request ? {sequence: request, anchor, page, originPage, contextKey, progress: page === originPage ? 'arrived' : 'waiting', approved: false} : null;
    }
}
function cleanup() {
    if (disposed) return;
    disposed = true;
    abort.abort(); observer.disconnect(); resizeObserver.disconnect(); pending.clear(); navigation = null; ack = null;
    if (raf) cancelAnimationFrame(raf);
    if (window[trackerKey]?.cleanup === cleanup) delete window[trackerKey];
}
// A non-mutating bridge/DOM fence for host diagnostics and acceptance tools.
// It drains work already observed here; it does not promise future I/O or smooth
// scrolling has finished. Those callers must wait for their own completion facts.
function whenSettled() {
    return new Promise((resolve, reject) => {
        let stable = 0, frame = 0;
        const timer = setTimeout(() => { cancelAnimationFrame(frame); reject(new Error('Directory bridge did not settle')); }, 6000);
        const inspect = () => {
            if (disposed || !root.isConnected) { clearTimeout(timer); reject(new Error('Directory disposed')); return; }
            refreshContext();
            const consumers = [...root.querySelectorAll(directorySelector)];
            const windows = [...root.querySelectorAll('[data-virtual-articles="true"]')];
            const idle = epoch && !raf && !inFlight && !ack && !pending.size && !navigation &&
                windows.every(e => e.__rssrVirtualWindow?.idle) &&
                consumers.every(e => Number(e.dataset.directoryEpoch) === epoch);
            stable = idle ? stable + 1 : 0;
            if (stable >= 2) { clearTimeout(timer); resolve({epoch, sequence}); }
            else frame = requestAnimationFrame(inspect);
        };
        scheduleUpdate();
        frame = requestAnimationFrame(inspect);
    });
}
const observer = new MutationObserver(records => {
    if (!root.isConnected) { cleanup(); return; }
    refreshContext();
    if (records.some(m => m.type === 'childList' && !(m.target instanceof Element && consumer(m.target)))) {
        dirty = true; scheduleUpdate();
    }
    if (records.some(m => m.target === root && m.type === 'attributes')) scheduleUpdate();
    finishCommand();
});
observer.observe(root, {subtree: true, childList: true, attributes: true,
    attributeFilter: ['data-directory-epoch','data-directory-revision','data-position-page','data-position-key','data-position-ready',
        'data-directory-collapsed','data-mobile-directory-open','data-directory-placement']});
let nav = null;
const resizeObserver = new ResizeObserver(entries => {
    if (nav && entries.some(entry => entry.target === nav))
        root.style.setProperty('--entries-nav-height', nav.offsetHeight + 'px');
    scheduleUpdate();
});
if (!reading) listen(window, 'scroll', onScroll, {capture: true, passive: true});
listen(window, 'resize', () => scheduleUpdate(true), {passive: true});
for (const name of ['wheel','touchstart','touchmove','pointerdown','keydown']) listen(document, name, noteInput, {capture: true, passive: true});
listen(root, 'click', onClick, {capture: true});
listen(root, 'rssr:directory-window-commit', event => {
    finishCommand();
    // A virtual seek can materialize the final article before its neighbours
    // have been measured. Further spacer corrections may then clip it. Only
    // keep the reader's current leaf in view until actual directory input.
    if (!reading || disposed || inFlight || pending.size || input.source === 'directory') return;
    const rail = consumer(event.target);
    if (!visible(rail) || rail.dataset.directoryMode !== 'follow' ||
        Number(rail.dataset.directoryEpoch) !== epoch) return;
    const leaf = event.target.querySelector('[data-directory-level="article"][data-active="true"]');
    if (visible(leaf)) keepInRail(rail, leaf);
});
window[trackerKey] = {cleanup, scheduleUpdate, whenSettled};
scheduleUpdate(true);
try {
    while (true) {
        const command = await dioxus.recv();
        if (!command) { cleanup(); break; }
        // The DOM may retire before a pending reply. Only Rust closes the channel.
        if (disposed) continue;
        if (command.rejected === true) {
            // This private channel is sequential with one request in flight.
            // A malformed request may have no usable sequence. Drop it once,
            // keep pending user input, and remeasure on the next normal update;
            // never retry an invalid payload in a loop or reset Rust UI state.
            if (navigation?.sequence === inFlight?.sequence) navigation = null;
            ack = null; inFlight = null;
            lastPath = ''; reportedVisible = null;
            sendNext();
            continue;
        }
        if (command.sequence !== inFlight?.sequence) continue;
        if (navigation?.sequence === command.sequence) {
            if (command.navigate === navigation.anchor && command.page === navigation.page) navigation.approved = true;
            else navigation = null;
        }
        ack = command;
        finishCommand();
    }
} finally { cleanup(); }
