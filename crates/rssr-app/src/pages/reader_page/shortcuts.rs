use dioxus::prelude::*;
use rssr_presentation::reader::{ReaderAction, resolve_shortcut};

use super::{ReaderPageSession, webview};
use crate::router::AppRoute;

/// Both input paths use the current session. WebView still filters editable
/// targets, repeats, modifiers, composition and dialogs synchronously.
pub(super) fn use_reader_actions(
    session: ReaderPageSession,
) -> impl Fn(ReaderAction) + Copy + 'static {
    let navigator = use_navigator();
    let dispatch = move |action, via_shortcut| match action {
        ReaderAction::Navigate(target) => {
            if let Some(entry_id) = session.target(target) {
                navigator.push(AppRoute::ReaderPage { entry_id });
            }
        }
        ReaderAction::Toggle(flag) => session.toggle(flag, via_shortcut),
    };
    // One listener survives route changes. Refresh its callback on each render.
    let handle = use_callback(move |key: String| {
        if let Some(action) = resolve_shortcut(false, false, || &key) {
            dispatch(action, true);
        }
    });
    webview::use_shortcut_keys(handle);
    move |action| dispatch(action, false)
}
