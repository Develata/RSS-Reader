//! Directory model and Dioxus binding for the renderer-independent controller.
//! See `directory/README.md` for ownership, DOM contracts, and validation entrypoints.
use std::{cell::Cell, rc::Rc};

use dioxus::prelude::*;

use crate::ui::use_reactive_side_effect;
pub(super) use rssr_presentation::directory::{DirectoryModel, DirectoryState};
use rssr_presentation::directory::{JumpPage, JumpProgress};

mod transport;
mod view;
mod virtual_articles;
pub(super) use view::DirectoryRail;

// Project the Rust transitions once. A committed DOM page must be observed even
// while its navigation acknowledgement is held by the transport.
fn adapter_script() -> String {
    let transitions = |progress: JumpProgress| {
        serde_json::json!({
            "origin": progress.observe(JumpPage::Origin),
            "target": progress.observe(JumpPage::Target),
            "elsewhere": progress.observe(JumpPage::Elsewhere),
        })
    };
    let policy = serde_json::json!({
        "waiting": transitions(JumpProgress::Waiting),
        "arrived": transitions(JumpProgress::Arrived),
    });
    format!(
        "const jumpTransitions = {policy};\n{}\n{}",
        crate::ui::READABLE_VIEWPORT,
        include_str!("directory/adapter.js")
    )
}

#[derive(Clone, Copy)]
struct DirectoryStore {
    state: Signal<DirectoryState>,
    read: Option<EventHandler<i64>>,
}

pub(super) fn use_directory_store(state: Signal<DirectoryState>, read: Option<EventHandler<i64>>) {
    use_context_provider(|| DirectoryStore { state, read });
    // A viewport change can move the rail into a modal. Keep measured article heights
    // with the page so reopening restores the same logical row.
    use_context_provider(virtual_articles::Cache::default);
}

#[component]
pub(super) fn DirectoryBridge(
    model: Option<DirectoryModel>,
    context_key: String,
    on_page: Option<EventHandler<u32>>,
) -> Element {
    let DirectoryStore { mut state, .. } = use_context();
    let identity = model.map(|model| model.reset_identity(context_key));
    use_reactive_side_effect(identity, move |identity| {
        if let Some(identity) = identity {
            state.write().set_page(identity);
        }
    });
    let bridge = use_hook(|| Rc::new(Cell::new(None::<document::Eval>)));
    let cleanup = bridge.clone();
    use_drop(move || {
        if let Some(eval) = cleanup.get() {
            let _ = eval.send(serde_json::Value::Null);
        }
    });
    use_future(move || {
        let bridge = bridge.clone();
        async move {
            let mut eval = document::eval(&adapter_script());
            bridge.set(Some(eval));
            // Within an epoch this copy is the only writer. The reset effect is
            // the only other writer and always advances the epoch. Publish only
            // render changes, not every observation/sequence acknowledgement.
            let mut current = state.peek().clone();
            while let Ok(fact) = transport::receive_fact(&mut eval).await {
                if current.epoch() != state.peek().epoch() {
                    current = state.peek().clone();
                }
                let reply = current.receive(&fact);
                if let (Some(page), Some(change)) = (reply.set_page, on_page) {
                    change.call(page);
                }
                if reply.publish {
                    state.set(current.clone());
                }
                if eval.send(reply.command).is_err() {
                    break;
                }
            }
            // A closed transport must also release the adapter's listeners and
            // pending work. Ordinary malformed facts are handled inside recv.
            let _ = eval.send(serde_json::Value::Null);
            bridge.set(None);
        }
    });
    let epoch = state.read().epoch();
    rsx! { span { hidden: true, "data-directory-controller": "true", "data-directory-epoch": "{epoch}" } }
}
