//! Reader's current WebView adapter. Selectors, mount timing, synchronous input
//! handling, modal focus/scroll and bridge cleanup belong here. Page rules only
//! receive image values, raw keys and close requests; this is not a general host API.
use std::rc::Rc;

use dioxus::prelude::*;

use crate::ui::{reader_shortcuts, use_listener_cleanup};

mod image_activation;
pub(super) use image_activation::ReaderImageActivation;

fn reading_controls_script() -> String {
    let rules = rssr_presentation::reader::ReadingControls::default();
    let rules = serde_json::to_string(&rules).expect("control rules contain only values");
    format!("const controls = {rules};\n{}", include_str!("reading_controls.js"))
}

/// Reading gestures only change the current document's presentation.
pub(super) fn use_reading_controls() -> Callback<()> {
    let bridge = use_listener_cleanup();
    use_callback(move |()| {
        bridge.set(Some(document::eval(&reading_controls_script())));
    })
}

pub(super) fn use_image_activations(on_image: Callback<ReaderImageActivation>) {
    let bridge = use_listener_cleanup();
    use_future(move || {
        let bridge = Rc::clone(&bridge);
        async move {
            let mut eval = document::eval(include_str!("image_events.js"));
            bridge.set(Some(eval));
            while let Ok(image) = eval.recv::<ReaderImageActivation>().await {
                on_image.call(image);
            }
        }
    });
}

/// Called after the dialog is mounted. The view need not know about Eval,
/// native dialog cancellation, scroll locking or the bridge's stop message.
pub(super) fn use_image_dialog(on_close: Callback<()>) -> Callback<()> {
    let bridge = use_listener_cleanup();
    use_callback(move |()| {
        let mut eval = document::eval(include_str!("image_dialog.js"));
        bridge.set(Some(eval));
        spawn(async move {
            if eval.recv::<()>().await.is_ok() {
                on_close.call(());
            }
        });
    })
}

pub(super) fn use_shortcut_keys(on_key: Callback<String>) {
    let bridge = use_listener_cleanup();
    use_future(move || {
        let bridge = Rc::clone(&bridge);
        async move {
            let mut eval = document::eval(&reader_shortcuts::webview::script(include_str!(
                "reader_shortcuts.js"
            )));
            bridge.set(Some(eval));
            while let Ok(key) = eval.recv::<String>().await {
                on_key.call(key);
            }
        }
    });
}

#[cfg(test)]
#[test]
fn standalone_gesture_probes_use_the_policy_in_the_live_listener() {
    let expected: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../scripts/browser/fixtures/reader-controls.json"
    ))
    .unwrap();
    let script = reading_controls_script();
    let policy = script
        .lines()
        .next()
        .unwrap()
        .strip_prefix("const controls = ")
        .unwrap()
        .strip_suffix(';')
        .unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(policy).unwrap(), expected);
}
