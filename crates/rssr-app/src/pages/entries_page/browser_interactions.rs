use dioxus::prelude::*;

/// The same media query that hides the rail determines whether it needs modality.
pub(super) fn use_narrow_directory(mut mobile_open: Signal<bool>) -> Signal<bool> {
    let mut narrow = use_signal(|| false);
    let media = use_hook(|| {
        document::eval(
            r#"
        const media = matchMedia('(max-width: 1000px)');
        const publish = () => dioxus.send(media.matches);
        media.addEventListener('change', publish);
        publish();
        try { await dioxus.recv(); } finally { media.removeEventListener('change', publish); }
    "#,
        )
    });
    use_drop(move || {
        let _ = media.send(());
    });
    use_future(move || async move {
        let mut media = media;
        while let Ok(matches) = media.recv::<bool>().await {
            narrow.set(matches);
            if !matches && *mobile_open.peek() {
                mobile_open.set(false);
                focus_directory_control("close-directory");
            }
        }
    });
    narrow
}

pub(super) fn focus_directory_control(action: &'static str) {
    let _ = document::eval(&format!(
        "requestAnimationFrame(() => document.querySelector('[data-action={action}]')?.focus({{preventScroll:true}}))"
    ));
}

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
