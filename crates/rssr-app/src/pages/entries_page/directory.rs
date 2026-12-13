//! Directory model and Dioxus binding for the renderer-independent controller.
//! See `directory/README.md` for ownership, DOM contracts, and validation entrypoints.
use std::{cell::Cell, rc::Rc};

use dioxus::prelude::*;

use super::{intent::EntriesPageIntent, session::EntriesPageSession};
use crate::ui::use_reactive_side_effect;
pub(super) use rssr_presentation::directory::{DirectoryModel, DirectoryState};
use rssr_presentation::directory::{JumpPage, JumpProgress};

mod transport;
mod view;
mod virtual_articles;
mod window;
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
    format!("const jumpTransitions = {policy};\n{}", include_str!("directory/adapter.js"))
}

#[derive(Clone, Copy)]
struct DirectoryStore(Signal<DirectoryState>);

pub(super) fn use_directory_store(state: Signal<DirectoryState>) {
    use_context_provider(|| DirectoryStore(state));
    // A viewport change can move the rail into a modal. Keep measured article heights
    // with the page so reopening restores the same logical row.
    use_context_provider(virtual_articles::Cache::default);
}

#[component]
pub(super) fn DirectoryBridge(
    model: DirectoryModel,
    context_key: String,
    session: EntriesPageSession,
) -> Element {
    let DirectoryStore(mut state) = use_context();
    use_reactive_side_effect(model.reset_identity(context_key), move |identity| {
        state.write().set_page(identity);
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
                if let Some(page) = reply.set_page {
                    session.dispatch(EntriesPageIntent::SetCurrentPage(page));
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

#[cfg(test)]
mod tests {
    use super::*;

    use crate::pages::entries_page::presenter::EntriesPagePresenter;
    use rssr_presentation::directory::EntryCardRef;
    use std::sync::Arc;

    #[test]
    fn reset_identity_ignores_feed_summary_but_tracks_page_and_directory_structure() {
        use crate::pages::entries_page::{
            groups::EntryGroupNavItem, presenter::EntriesPresenterInput, state::EntriesPageState,
        };
        let presenter = EntriesPagePresenter::from_input(&EntriesPresenterInput::from_state(
            &EntriesPageState::new(),
            None,
        ));
        let identity = |presenter: &EntriesPagePresenter| {
            DirectoryModel::new(Arc::clone(&presenter.directory_page), Arc::default())
                .reset_identity("all".into())
        };
        let mut state = DirectoryState::default();
        assert!(state.set_page(identity(&presenter)));
        let mut after = presenter.clone();
        after.source_filter_options.push((1, "Feed".into(), "https://feed.test".into(), 11));
        assert!(!state.set_page(identity(&after)));
        Arc::make_mut(&mut after.directory_page).current_page += 1;
        assert!(state.set_page(identity(&after)));
        let page = Arc::make_mut(&mut after.directory_page);
        Arc::make_mut(&mut page.directory).nav_items.push(EntryGroupNavItem {
            anchor_id: "new-group".into(),
            title: "New group".into(),
            subtitle: "1".into(),
            target_page: 1,
        });
        assert!(state.set_page(identity(&after)));
    }

    fn article_model(page_size: usize) -> DirectoryModel {
        use crate::pages::entries_page::{
            presenter::EntriesPresenterInput, state::EntriesPageState,
        };
        let mut presenter = EntriesPagePresenter::from_input(&EntriesPresenterInput::from_state(
            &EntriesPageState::new(),
            None,
        ));
        Arc::make_mut(&mut presenter.directory_page).page_size = page_size;
        let entries = (1..=5)
            .map(|id| {
                Arc::new(rssr_domain::EntrySummary {
                    id,
                    feed_id: 1,
                    title: format!("Article {id}"),
                    feed_title: "Feed".into(),
                    published_at: None,
                    is_read: false,
                    is_starred: false,
                })
            })
            .collect();
        DirectoryModel::new(presenter.directory_page, Arc::new(entries))
    }

    #[test]
    fn article_resolution_rejects_stale_and_out_of_bounds_references() {
        let model = article_model(2);
        assert!(model.resolve_article(&EntryCardRef { index: 0, id: 99 }).is_none());
        assert!(model.resolve_article(&EntryCardRef { index: 5, id: 6 }).is_none());
        let resolved = model.resolve_article(&EntryCardRef { index: 4, id: 5 }).unwrap();
        assert_eq!(resolved.entry.title, "Article 5");
    }

    #[test]
    fn article_resolution_uses_global_index_for_page_boundaries() {
        let model = article_model(2);
        for (index, page) in [(0, 1), (1, 1), (2, 2), (4, 3)] {
            let resolved =
                model.resolve_article(&EntryCardRef { index, id: index as i64 + 1 }).unwrap();
            assert_eq!(resolved.page, page);
        }
        let zero_page_size = article_model(0);
        assert_eq!(
            zero_page_size.resolve_article(&EntryCardRef { index: 4, id: 5 }).unwrap().page,
            5
        );
    }
}
