// Read the cascade on the persistent page, never on a conditionally mounted panel.
// The host receives only the supported presentation choices. No CSS parsing or polling.
await new Promise(requestAnimationFrame);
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
const controller = new AbortController();
const capture = {capture:true, signal:controller.signal};
page.addEventListener('compositionstart', begin, capture);
page.addEventListener('compositionend', finish, capture);
page.addEventListener('focusout', finish, capture);

// A joined drawer and the page header cannot share a mounted control:
// content outside a native modal is inert. Carry only focus and range,
// never a second copy of the search value. Wait for the actual DOM commit.
const recover = new MutationObserver(() => {
    if (!transfer || page.dataset.mobileDirectoryOpen === 'true') return;
    const {selector, range} = transfer;
    transfer = null;
    if (!page.isConnected || page.querySelector('dialog[open][aria-modal=true]')) return;
    const el = page.querySelector('[data-layout="app-nav-shell"] ' + selector);
    if (!el?.getClientRects().length) return;
    el.focus({preventScroll:true});
    if (range && document.activeElement === el) el.setSelectionRange(...range);
});
recover.observe(page, {attributes:true, attributeFilter:['data-mobile-directory-open']});
function rememberNavigation(placement) {
    transfer = null;
    if (placement === 'drawer' || page.dataset.navigation !== 'joined' ||
        page.dataset.mobileDirectoryOpen !== 'true') return;
    const el = document.activeElement;
    if (!el?.closest('[data-layout="workspace-navigation"]')) return;
    for (const attr of ['data-field', 'data-action', 'data-nav']) {
        if (!el.hasAttribute(attr)) continue;
        transfer = {selector:'[' + attr + '="' + CSS.escape(el.getAttribute(attr)) + '"]',
            range:el.matches('[data-field="entry-search"]')
                ? [el.selectionStart, el.selectionEnd, el.selectionDirection] : null};
        break;
    }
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
        rememberNavigation(placement);
        last = next;
        dioxus.send([placement, {mode, quick}, joined, inline]);
    }
};
const schedule = () => { if (!frame) frame = requestAnimationFrame(publish); };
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
publish();
try { await dioxus.recv(); }
finally {
    changes.disconnect();
    appearance.disconnect();
    recover.disconnect();
    controller.abort();
    resize.disconnect();
    cancelAnimationFrame(frame);
    window.removeEventListener('resize', schedule);
    for (const query of media) query.removeEventListener('change', schedule);
}
