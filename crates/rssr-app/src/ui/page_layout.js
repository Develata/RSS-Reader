// Read the cascade on the persistent page, never on a conditionally mounted panel.
// The host receives only the supported presentation choices. No CSS parsing or polling.
await new Promise(requestAnimationFrame);
const page = document.querySelector('[data-page]');
if (!page) return dioxus.recv();
const shell = page.closest('[data-layout="app-workspace"]');
let last, frame = 0;
const publish = () => {
    frame = 0;
    if (!page.isConnected) return;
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
    resize.disconnect();
    cancelAnimationFrame(frame);
    window.removeEventListener('resize', schedule);
    for (const query of media) query.removeEventListener('change', schedule);
}
