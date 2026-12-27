use std::sync::Arc;

use dioxus::prelude::*;
use rssr_presentation::reader::{ImageViewerState, ReaderImage};

use super::{state::ReaderPageState, webview};

pub(super) fn use_reader_image_viewer(
    entry_id: i64,
    reader: Signal<ReaderPageState>,
) -> Signal<ImageViewerState> {
    let mut state = use_signal(ImageViewerState::default);
    crate::ui::use_reactive_side_effect(entry_id, move |_| {
        if matches!(*state.peek(), ImageViewerState::Open(_)) {
            state.write().close();
        }
    });
    let on_image = use_callback(move |activation: webview::ReaderImageActivation| {
        let next = reader.with_peek(|reader| {
            activation.into_viewer(reader.load(entry_id), reader.load_generation)
        });
        if let Some(viewer) = next {
            state.set(viewer);
        }
    });
    webview::use_image_activations(on_image);
    state
}

#[component]
pub(super) fn ReaderImageViewer(image: Arc<ReaderImage>, on_close: EventHandler<()>) -> Element {
    let on_mounted = webview::use_image_dialog(on_close);
    rsx! {
        dialog {
            "data-layout": "reader-image-viewer", "data-presentation": "modal", aria_label: "图片查看器",
            onmounted: move |_| on_mounted.call(()),
            button {
                class: "icon-link-button", "data-action": "close-reader-image", r#type: "button",
                aria_label: "关闭图片", title: "关闭图片", onclick: move |_| on_close.call(()),
                span { "data-part": "icon", aria_hidden: "true", "×" }
                span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "关闭图片" }
            }
            div { "data-layout": "reader-image-viewport",
                img { "data-slot": "reader-image", src: "{image.src}", alt: "{image.alt}" }
            }
        }
    }
}
