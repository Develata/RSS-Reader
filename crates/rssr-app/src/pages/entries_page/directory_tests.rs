use super::directory::{DirectoryModel, DirectoryState};

use crate::pages::entries_page::presenter::EntriesPagePresenter;
use rssr_presentation::directory::EntryCardRef;
use std::sync::Arc;

#[test]
fn reset_identity_ignores_feed_summary_but_tracks_page_and_directory_structure() {
    use crate::pages::entries_page::{
        groups::EntryGroupNavItem, presenter::from_state, state::EntriesPageState,
    };
    let presenter = EntriesPagePresenter::from_input(&from_state(&EntriesPageState::new(), None));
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
    use crate::pages::entries_page::{presenter::from_state, state::EntriesPageState};
    let mut presenter =
        EntriesPagePresenter::from_input(&from_state(&EntriesPageState::new(), None));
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
    assert_eq!(zero_page_size.resolve_article(&EntryCardRef { index: 4, id: 5 }).unwrap().page, 5);
}
