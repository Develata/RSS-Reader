use dioxus::prelude::*;

/// Native dialog owns focus trapping and modality; Rust owns the draft and actions.
#[component]
pub(crate) fn Dialog(
    id: &'static str,
    label: &'static str,
    #[props(default = "modal")] presentation: &'static str,
    #[props(default)] anchor: Option<&'static str>,
    #[props(default)] opener: Option<&'static str>,
    on_close: EventHandler,
    children: Element,
) -> Element {
    rsx! {
        dialog {
            id, class: "workspace-dialog", "data-layout": "workspace-dialog",
            "data-dialog": id.strip_suffix("-dialog").unwrap_or(id),
            "data-presentation": presentation, "data-anchored": anchor.is_some(), aria_label: label, aria_modal: "true",
            onmounted: move |_| {
                let script = format!(r#"(() => {{
                    const dialog = document.getElementById({id:?});
                    if (!dialog || dialog.open) return;
                    const previous = document.getElementById({opener:?}) || document.activeElement;
                    dialog.showModal();
                    // Some hosts move Tab from the last control to browser chrome.
                    dialog.addEventListener('keydown', event => {{
                        if (event.key !== 'Tab' || event.ctrlKey || event.altKey || event.metaKey) return;
                        const items = [...dialog.querySelectorAll('button, input, select, textarea, a[href], [tabindex]')]
                            .filter(el => el.tabIndex >= 0 && !el.disabled && el.getClientRects().length);
                        const edge = event.shiftKey ? items[0] : items.at(-1);
                        if (edge && document.activeElement === edge) {{
                            event.preventDefault();
                            (event.shiftKey ? items.at(-1) : items[0]).focus();
                        }}
                    }});
                    const anchor = document.getElementById({anchor:?});
                    const position = () => {{ if (anchor) {{
                        const rect = anchor.getBoundingClientRect();
                        dialog.style.setProperty('--anchor-left', rect.left + 'px');
                        dialog.style.setProperty('--anchor-bottom', rect.bottom + 'px');
                        dialog.style.setProperty('--available-x', (innerWidth - dialog.offsetWidth) + 'px');
                        dialog.style.setProperty('--available-y', (innerHeight - dialog.offsetHeight) + 'px');
                    }} }};
                    position();
                    window.addEventListener('resize', position);
                    const cleanup = () => {{
                        window.removeEventListener('resize', position);
                        observer.disconnect();
                        if (previous?.isConnected && previous.getClientRects().length && document.activeElement === document.body) previous.focus({{preventScroll:true}});
                    }};
                    const observer = new MutationObserver(() => {{
                        if (!dialog.isConnected) cleanup();
                    }});
                    observer.observe(document.body, {{childList:true, subtree:true}});
                    dialog.addEventListener('close', cleanup, {{once:true}});
                }})();"#, opener = opener.or(anchor).unwrap_or(""), anchor = anchor.unwrap_or(""));
                let _ = document::eval(&script);
            },
            onkeydown: move |event| {
                // Block the native dialog's default dismissal as well as the
                // Rust close action while the input method is composing text.
                if event.key() == Key::Escape {
                    event.prevent_default();
                    if !event.is_composing() {
                        on_close.call(());
                    }
                }
            },
            oncancel: move |event| {
                // Disabling the focused control can move focus to body, bypassing
                // onkeydown. Native dismissal must still pass through Rust's gate.
                event.prevent_default();
                on_close.call(());
            },
            onclick: move |_| on_close.call(()),
            div { class: "workspace-dialog-body", "data-layout": "dialog-body", onclick: move |event| event.stop_propagation(), {children} }
        }
    }
}
