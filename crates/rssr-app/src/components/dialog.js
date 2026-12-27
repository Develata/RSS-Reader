// Owned by a single mounted dialog. Keep the real controls (including the
// composition target and the draft) in place across changes of presentation.
function bindDialog(id, anchorId, openerId) {
    const dialog = document.getElementById(id);
    if (!dialog || dialog.open) return;
    const page = dialog.closest('[data-page]');
    const previous = document.getElementById(openerId) || document.activeElement;
    const anchor = document.getElementById(anchorId);
    let modal;

    const available = el => el?.isConnected && !el.disabled && !el.closest('[hidden],[inert]') &&
        el.getClientRects().length && getComputedStyle(el).visibility === 'visible';
    const position = () => {
        if (!anchor || dialog.dataset.anchored !== 'true') return;
        const rect = anchor.getBoundingClientRect();
        dialog.style.setProperty('--anchor-left', rect.left + 'px');
        dialog.style.setProperty('--anchor-bottom', rect.bottom + 'px');
        dialog.style.setProperty('--available-x', (innerWidth - dialog.offsetWidth) + 'px');
        dialog.style.setProperty('--available-y', (innerHeight - dialog.offsetHeight) + 'px');
    };
    const present = () => {
        const next = dialog.dataset.presentation !== 'inline';
        if (modal !== next) {
            const focused = document.activeElement;
            // HTML dialogs can only change modality while closed. The focus
            // target is the same node unless the new mode removes a control.
            if (dialog.open) dialog.close();
            modal = next;
            if (modal) dialog.showModal();
            else dialog.show();
            if (dialog.contains(focused) && available(focused)) focused.focus({preventScroll:true});
        }
        position();
    };
    // Some hosts move Tab from the last control to browser chrome.
    const tabbable = () => [...dialog.querySelectorAll('button,input,select,textarea,a[href],summary,[tabindex]')]
        .filter(el => el.tabIndex >= 0 && available(el));
    const tab = event => {
        if (!modal || event.key !== 'Tab' || event.ctrlKey || event.altKey || event.metaKey) return;
        const items = tabbable();
        const edge = event.shiftKey ? items[0] : items.at(-1);
        if (edge && document.activeElement === edge) {
            event.preventDefault();
            (event.shiftKey ? items.at(-1) : items[0]).focus();
        }
    };
    const observer = new MutationObserver(records => {
        if (dialog.isConnected) {
            if (records.some(record => record.target === dialog && record.type === 'attributes')) present();
            // A breakpoint can move the focused quick filter outside a
            // still-open modal. Do not leave focus in the inert background.
            if (modal && document.activeElement === document.body &&
                records.some(record => record.removedNodes.length && dialog.contains(record.target))) {
                tabbable()[0]?.focus({preventScroll:true});
            }
            return;
        }
        observer.disconnect();
        window.removeEventListener('resize', position);
        dialog.removeEventListener('keydown', tab);
        if (!page?.isConnected || document.activeElement !== document.body) return;
        const target = [previous, document.getElementById(openerId),
            page.querySelector('[data-action=close-directory]'), page.querySelector('[data-action=toggle-search]'),
            page.querySelector('[data-action=toggle-nav]')].find(el => page.contains(el) && available(el));
        target?.focus({preventScroll:true});
    });
    observer.observe(document.body, {childList:true, subtree:true});
    observer.observe(dialog, {attributes:true, attributeFilter:['data-presentation','data-anchored']});
    dialog.addEventListener('keydown', tab);
    window.addEventListener('resize', position);
    present();
}
