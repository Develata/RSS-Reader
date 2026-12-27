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
            "data-presentation": presentation, "data-anchored": anchor.is_some() && presentation == "popover", aria_label: label, aria_modal: presentation != "inline",
            onmounted: move |_| {
                let _ = document::eval(&format!(
                    "({})({id:?}, {anchor_id:?}, {opener_id:?});",
                    include_str!("dialog.js"),
                    anchor_id = anchor.unwrap_or(""),
                    opener_id = opener.or(anchor).unwrap_or(""),
                ));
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
