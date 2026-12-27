// Read the cascade on the persistent page, never on a conditionally mounted panel.
// The host receives only the supported presentation choices. No CSS parsing or polling.
const page = document.querySelector('[data-page]');
if (!page) return dioxus.recv();
const shell = page.closest('[data-layout="app-workspace"]');
// Never remove a live composition target. On completion read the current
// cascade, even when several breakpoints were crossed during composition.
let last, frame = 0, composing, transfer;
const begin = event => { composing = event.target; };
const finish = event => {
    if (event.target !== composing) return;
    composing = null;
    schedule();
};
let controller;
function watchEditors(needed) {
    if (needed === !!controller) return;
    if (!needed) {
        controller.abort();
        controller = composing = null;
        return;
    }
    controller = new AbortController();
    const capture = {capture:true, signal:controller.signal};
    page.addEventListener('compositionstart', begin, capture);
    page.addEventListener('compositionend', finish, capture);
    page.addEventListener('focusout', finish, capture);
}

// A joined drawer and the page header cannot share a mounted control:
// content outside a native modal is inert. Carry only focus and range,
// never a second copy of the search value. Wait for the actual DOM commit.
function rememberNavigation(placement) {
    transfer?.disconnect();
    transfer = null;
    if (placement === 'drawer' || page.dataset.navigation !== 'joined' ||
        page.dataset.mobileDirectoryOpen !== 'true') return;
    const el = document.activeElement;
    if (!el?.closest('[data-layout="workspace-navigation"]')) return;
    const attr = ['data-field', 'data-action', 'data-nav'].find(name => el.hasAttribute(name));
    if (!attr) return;
    const selector = '[' + attr + '="' + CSS.escape(el.getAttribute(attr)) + '"]';
    const range = el.matches('[data-field="entry-search"]')
        ? [el.selectionStart, el.selectionEnd, el.selectionDirection] : null;
    transfer = new MutationObserver(() => {
        transfer.disconnect();
        transfer = null;
        if (!page.isConnected || page.dataset.mobileDirectoryOpen === 'true' ||
            page.querySelector('dialog[open][aria-modal=true]')) return;
        const target = page.querySelector('[data-layout="app-nav-shell"] ' + selector);
        if (!target?.getClientRects().length) return;
        target.focus({preventScroll:true});
        if (range && document.activeElement === target) target.setSelectionRange(...range);
    });
    transfer.observe(page, {attributes:true, attributeFilter:['data-mobile-directory-open']});
}
const publish = () => {
    frame = 0;
    if (!page.isConnected || composing?.isConnected) return;
    const style = getComputedStyle(page);
    const value = name => style.getPropertyValue('--rssr-' + name).trim();
    const directory = value('directory'), filters = value('filters');
    const list = page.dataset.page === 'entries';
    const placement = list || page.dataset.page === 'reader'
        ? (directory === 'rail' || directory === 'drawer' ? directory
            : list ? (value('default-directory') === 'drawer' ? 'drawer' : 'rail') : 'off') : 'off';
    const mode = list && ['inline', 'drawer', 'popover'].includes(filters) ? filters : 'split';
    const quick = mode !== 'split' && value('quick-filters') === 'unread-starred';
    const joined = value('navigation') === 'joined', inline = value('search') === 'inline';
    const next = [placement, mode, quick, joined, inline];
    if (!last || next.some((field, index) => field !== last[index])) {
        // Only the list filter panel and a joined drawer can move live editors.
        watchEditors(list || (joined && placement === 'drawer'));
        rememberNavigation(placement);
        last = next;
        dioxus.send([placement, {mode, quick}, joined, inline]);
    }
};
const schedule = () => {
    // Background WKWebViews can receive resize and style changes without a paint.
    if (document.hidden) {
        cancelAnimationFrame(frame);
        publish();
    } else if (!frame) frame = requestAnimationFrame(publish);
};
const resize = new ResizeObserver(schedule);
resize.observe(page);
if (shell) resize.observe(shell);
// Stylesheet replacement and in-place edits occur outside the page on live preview.
const changes = new MutationObserver(() => {
    watchTheme();
    schedule();
});
function watchTheme() {
    changes.disconnect();
    // Do not observe body content, virtual rows or per-keystroke DOM changes.
    changes.observe(document.head, {subtree: true, childList: true, characterData: true});
    if (shell) changes.observe(shell.parentElement, {childList: true});
    const theme = document.getElementById('user-custom-css');
    if (theme) changes.observe(theme, {subtree: true, childList: true, characterData: true});
}
const appearance = new MutationObserver(schedule);
if (shell) {
    appearance.observe(shell, {attributes: true, attributeFilter: ['class','style']});
}
watchTheme();
const media = ['(prefers-color-scheme: dark)', '(prefers-reduced-motion: reduce)',
    '(forced-colors: active)', '(pointer: coarse)'].map(query => matchMedia(query));
for (const query of media) query.addEventListener('change', schedule);
window.addEventListener('resize', schedule, {passive:true});
document.addEventListener('visibilitychange', schedule);
publish();
try { await dioxus.recv(); }
finally {
    changes.disconnect();
    appearance.disconnect();
    transfer?.disconnect();
    controller?.abort();
    resize.disconnect();
    cancelAnimationFrame(frame);
    window.removeEventListener('resize', schedule);
    document.removeEventListener('visibilitychange', schedule);
    for (const query of media) query.removeEventListener('change', schedule);
}
