//! Renderer-free consumer of the same projection, including directory tracing.
use std::sync::Arc;

use rssr_domain::{EntryGroupingPreference, EntryQuery, EntrySummary};
use rssr_presentation::{
    article_list::{
        groups::entry_anchor_id, projection::EntriesDirectoryCache, reader_directory::ReaderListing,
    },
    directory::{DirectoryState, Fact, Kind},
};
use time::OffsetDateTime;

fn row(id: i64) -> Arc<EntrySummary> {
    let feed_id = id % 3 + 1;
    Arc::new(EntrySummary {
        id,
        feed_id,
        title: format!("Entry {id}"),
        feed_title: format!("Feed {feed_id}"),
        published_at: Some(OffsetDateTime::UNIX_EPOCH),
        is_read: false,
        is_starred: false,
    })
}

#[test]
fn use_the_exact_leaf_across_pages_and_never_highlight_an_absent_article() {
    for grouping in [EntryGroupingPreference::Time, EntryGroupingPreference::Source] {
        let mut cache = EntriesDirectoryCache::default();
        let rows = Arc::new((1..=17).rev().map(row).collect::<Vec<_>>());
        let listing = ReaderListing::from_list(Arc::new(EntryQuery::default()), grouping, 8);
        let first = cache.reader_model(&listing, &rows, 17);
        let mut state = DirectoryState::default();
        for (id, page, start, end) in [(17, 1, 1, 8), (10, 1, 1, 8), (9, 2, 9, 16), (1, 3, 17, 17)]
        {
            let model = cache.reader_model(&listing, &rows, id);
            assert!(Arc::ptr_eq(&model.page.directory, &first.page.directory));
            assert_eq!(
                (model.page.current_page, model.page.page_start, model.page.page_end),
                (page, start, end)
            );
            // The same key and branch with a different article must still follow the new ID.
            assert!(state.set_page(model.reset_identity("reader".into())));
            assert!(!state.is_manual());
            assert_eq!(state.active_leaf(), Some(entry_anchor_id(id).as_str()));
            let item = state.active_item().unwrap().to_owned();
            let card =
                model.page.directory.article_cards(&item).iter().find(|c| c.id == id).unwrap();
            assert_eq!(model.resolve_article(card).unwrap().page, page);
            assert_eq!(card.index, (17 - id) as usize);
            let mut collapse = Fact::new(state.epoch(), 1, Kind::SetOpen);
            collapse.rendered_group = state.active_group().map(str::to_owned);
            collapse.rendered_item = Some(item.clone());
            collapse.anchor = Some(item.clone());
            assert!(state.receive(&collapse).publish);
            assert!(state.is_manual());
            assert!(!state.is_open(&item));
            assert!(!state.set_page(model.reset_identity("reader".into())));
            assert!(state.is_manual());
            let mut resize = Fact::new(state.epoch(), 2, Kind::Visibility);
            resize.visible = true;
            resize.reflow = true;
            assert!(!state.receive(&resize).command.align);
        }
        let absent = cache.reader_model(&listing, &rows, 99);
        assert!(state.set_page(absent.reset_identity("reader".into())));
        assert_eq!(
            (state.active_leaf(), state.active_item(), state.active_group()),
            (None, None, None)
        );
    }
}

#[test]
fn a_fresh_snapshot_can_reuse_grouping_but_must_read_current_titles() {
    let mut cache = EntriesDirectoryCache::default();
    let listing = ReaderListing::from_list(Arc::default(), EntryGroupingPreference::Source, 1);
    let before = Arc::new(vec![row(3), row(2), row(1)]);
    let mut after = before.clone();
    Arc::make_mut(&mut Arc::make_mut(&mut after)[1]).title = "Revised title".into();
    let first = cache.reader_model(&listing, &before, 2);
    let refreshed = cache.reader_model(&listing, &after, 2);
    assert!(Arc::ptr_eq(&first.page.directory, &refreshed.page.directory));
    let item = refreshed.page.active_directory_anchor.as_deref().unwrap();
    let card = refreshed.page.directory.article_cards(item).first().unwrap();
    assert_eq!(refreshed.resolve_article(card).unwrap().entry.title, "Revised title");
    let mut stale = *card;
    stale.index = 2;
    assert!(refreshed.resolve_article(&stale).is_none());
}
