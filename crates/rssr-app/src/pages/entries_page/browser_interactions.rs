use dioxus::prelude::*;

pub(super) fn scroll_to_page_start() {
    dioxus::prelude::document::eval(
        "requestAnimationFrame(() => window.scrollTo({top: 0, behavior: 'instant'}))",
    );
}

pub(super) fn bind_view_options() {
    let _ = document::eval(
        r#"
        const menu = document.querySelector('.entries-view-options');
        const trigger = menu.querySelector('summary');
        const page = menu.closest('[data-page="entries"]');
        page.dataset.optionsOpen = String(menu.open);
        const outside = e => { if (!menu.contains(e.target)) menu.open = false; };
        const escape = e => {
            if (e.key === 'Escape' && !e.isComposing && menu.open) {
                e.preventDefault();
                menu.open = false;
                trigger.focus({preventScroll:true});
            }
        };
        menu.addEventListener('toggle', () => {
            page.dataset.optionsOpen = String(menu.open);
            if (menu.open) {
                document.addEventListener('pointerdown', outside, true);
                document.addEventListener('focusin', outside, true);
            } else {
                document.removeEventListener('pointerdown', outside, true);
                document.removeEventListener('focusin', outside, true);
            }
        });
        menu.addEventListener('keydown', escape);
        const observer = new MutationObserver(() => {
            if (menu.isConnected) return;
            if (page.isConnected && !page.querySelector('.entries-view-options')) {
                page.dataset.optionsOpen = 'false';
            }
            document.removeEventListener('pointerdown', outside, true);
            document.removeEventListener('focusin', outside, true);
            observer.disconnect();
        });
        observer.observe(document.body, {childList:true, subtree:true});
    "#,
    );
}

pub(super) fn focus_filter_control() {
    // The empty state's clear button disappears after the filters are reset.
    dioxus::prelude::document::eval(
        r#"
        requestAnimationFrame(() => {
            const page = document.querySelector('[data-page="entries"]');
            for (const selector of ['[data-field=entry-search]', '.entries-view-options > summary',
                    '[data-action=toggle-entry-filters]', '[data-action=toggle-search]']) {
                const control = page?.querySelector(selector);
                if (!control?.getClientRects().length || control.closest('[inert],[hidden]') ||
                    control.disabled || getComputedStyle(control).visibility !== 'visible') continue;
                control.focus({preventScroll:true});
                if (document.activeElement === control) break;
            }
        });
        "#,
    );
}
