//! Public Rust callers can exercise a complete list visit without the app.
use rssr_domain::{
    EntriesWorkspaceState, EntryGroupingPreference, FeedSummary, ReadFilter, StarredFilter,
};
use rssr_presentation::{
    article_list::{
        FilterAction, ListContext, ListRequests, PageChange, PageSelection, QueryCompletion,
        QueryRevisions, Selection, SourceFilterDraft, query_title,
    },
    pagination::{page_count, page_range},
    reading_position::{Fact, FactKind, Point, Restorer, SavedPositions, reader_key},
};
use time::OffsetDateTime;

fn context(prefs: &EntriesWorkspaceState) -> ListContext<'_> {
    ListContext { workspace: prefs, feed_id: None, archive_after_months: 6, page_size: 2 }
}

fn feed(id: i64, url: &str) -> FeedSummary {
    FeedSummary {
        revision: rssr_domain::FeedRevision("fixture".into()),
        id,
        title: "同名".into(),
        url: url.into(),
        unread_count: 0,
        entry_count: 0,
        last_fetched_at: None,
        last_success_at: None,
        fetch_error: None,
    }
}

#[test]
fn splitting_sources_shares_the_snapshot_and_preserves_the_list_projection() {
    use rssr_presentation::article_list::projection::{
        DirectoryInput, EntriesPagePresenter, EntriesPresenterInput,
    };
    use std::sync::Arc;

    let feeds = Arc::new(vec![feed(10, "b"), feed(20, "a")]);
    for feed_id in [None, Some(20)] {
        let input = EntriesPresenterInput {
            directory: DirectoryInput::new(&Arc::default(), 10, EntryGroupingPreference::Time),
            archived_count: 3,
            truncated: false,
            current_page: 1,
            feeds: feeds.clone(),
            feed_id,
        };
        let mut owned = EntriesPagePresenter::from_input(&input);
        let (list, shared) = input.split_sources();
        assert!(list.feeds.is_empty());
        if feed_id.is_none() {
            assert!(Arc::ptr_eq(&feeds, &shared));
        } else {
            assert!(shared.is_empty());
        }
        let rows: Vec<_> = shared
            .iter()
            .map(|row| (row.id, row.title.clone(), row.url.clone(), row.unread_count))
            .collect();
        assert_eq!(rows, std::mem::take(&mut owned.source_filter_options));
        assert!(EntriesPagePresenter::from_input(&list) == owned);
    }
}

#[test]
fn source_scope_and_clear_preserve_explicit_assignments_and_list_identity() {
    let feeds = [feed(10, "b"), feed(20, "a")];
    let mut draft = SourceFilterDraft::begin(["a".into(), "b".into()].into(), &[]);
    draft.set_search(" b ".into());
    assert!(draft.matches("同名", "b"));
    assert!(!draft.matches("同名", "a"));
    draft.toggle_all();
    assert_eq!(draft.apply_value(), None);
    draft.set_selected("a", true);
    let mut prefs = EntriesWorkspaceState {
        grouping_mode: EntryGroupingPreference::Source,
        show_archived: true,
        read_filter: ReadFilter::UnreadOnly,
        starred_filter: StarredFilter::StarredOnly,
        selected_feed_urls: draft.apply_value().unwrap(),
    };
    let list = context(&prefs);
    let title = query_title("  Rust  ".into());
    assert_eq!(title.as_deref(), Some("  Rust  "));
    assert_eq!(
        list.position_key(title.as_deref()),
        r#"list:None:UnreadOnly:StarredOnly:Source:true:6:2:["a"]:"Rust""#
    );
    let now = OffsetDateTime::UNIX_EPOCH;
    assert_eq!(list.query(&feeds, title.clone(), now).feed_ids, Some(vec![20]));
    assert_eq!(list.query(&feeds[..1], title.clone(), now).feed_ids, Some(vec![]));
    assert_eq!(ListContext { feed_id: Some(10), ..list }.query(&feeds, title, now).feed_ids, None);
    let toggle = FilterAction::ToggleRead {
        displayed: ReadFilter::UnreadOnly,
        option: ReadFilter::UnreadOnly,
    }
    .edit();
    assert!(toggle.search_title.is_none());
    assert_eq!(toggle.workspace.read_filter, Some(ReadFilter::All));
    assert!(toggle.workspace.selected_feed_urls.is_none());
    let clear = FilterAction::Clear.edit();
    assert_eq!(clear.search_title.as_deref(), Some(""));
    clear.workspace.apply_to(&mut prefs);
    assert_eq!((prefs.read_filter, prefs.starred_filter), (ReadFilter::All, StarredFilter::All));
    assert!(prefs.show_archived);
    assert_eq!(prefs.grouping_mode, EntryGroupingPreference::Source);
    assert_eq!(context(&prefs).query(&feeds, query_title("  ".into()), now).feed_ids, None);
}

#[test]
fn selection_tracks_actual_pages_and_surviving_ids() {
    let entries = [14, 12, 9, 2];
    let rows = |page| entries[page_range(page, 2, entries.len())].iter().copied();
    let total = page_count(entries.len(), 2);
    let mut selected = PageSelection::default();
    selected.toggle(9, rows(1), false);
    assert_eq!(selected.state(2), Selection::Empty);
    selected.toggle(12, rows(1), false);
    assert_eq!(selected.state(2), Selection::Partial);
    selected.toggle_all(rows(1), true);
    assert_eq!(selected.state(2), Selection::Partial);
    selected.toggle_all(rows(1), false);
    assert_eq!(selected.state(2), Selection::All);
    selected.reconcile(1, PageChange::To(1).page(1, total), PageChange::To(1), [12, 4].into_iter());
    assert_eq!(selected.ids().iter().copied().collect::<Vec<_>>(), [12]);
    let second = PageChange::Next.page(1, total);
    selected.reconcile(1, second, PageChange::Next, rows(second));
    assert_eq!(selected.state(2), Selection::Empty);
    selected.toggle(9, rows(2), false);
    selected.reconcile(2, PageChange::Next.page(2, total), PageChange::Next, rows(2));
    assert!(selected.ids().contains(&9));
    selected.reconcile(2, PageChange::NewScope.page(2, total), PageChange::NewScope, rows(1));
    selected.toggle(12, rows(1), false);
    selected.reconcile(1, 1, PageChange::NewScope, rows(1));
    assert!(selected.ids().is_empty());
}

#[test]
fn explicit_selection_can_be_empty_but_never_crosses_pages_or_clears_a_busy_batch() {
    let mut page = PageSelection::default();
    let rows = || [3, 5].into_iter();
    assert!(!page.in_mode());
    page.toggle_mode(false);
    assert!(page.in_mode() && page.ids().is_empty());
    page.reconcile(1, 1, PageChange::Stay, rows());
    page.toggle_all(rows(), false);
    page.toggle_all(rows(), false);
    assert!(page.in_mode() && page.ids().is_empty());
    page.toggle(3, rows(), false);
    page.toggle_mode(true);
    assert!(page.in_mode() && page.ids().contains(&3));
    page.toggle_mode(false);
    assert!(!page.in_mode() && page.ids().is_empty());
    page.toggle(5, rows(), false);
    assert!(page.in_mode());
    page.remove_applied([5]);
    assert!(!page.in_mode());
    page.toggle_mode(true);
    assert!(!page.in_mode());
    page.toggle_mode(false);
    page.reconcile(1, 2, PageChange::Next, rows());
    assert!(!page.in_mode());
    page.toggle_mode(false);
    page.reconcile(2, 2, PageChange::NewScope, rows());
    assert!(!page.in_mode());
}

fn fact(kind: FactKind, key: &str, page: u32, visit: u64, sequence: u64) -> Fact {
    Fact {
        kind,
        key: key.to_owned(),
        page,
        visit,
        sequence,
        now: 100.0,
        point: Point::default(),
        max_y: 900.0,
        anchor_top: None,
    }
}

#[test]
fn only_the_returning_visit_can_restore_the_page_and_anchor() {
    let prefs = EntriesWorkspaceState::default();
    let key = context(&prefs).position_key(None);
    let mut saved = SavedPositions::default();
    let mut restore = Restorer::default();
    let mut departure = fact(FactKind::Capture, &key, 2, 1, 1);
    departure.point = Point { y: 575.0, anchor: Some("entry-card-9".into()), offset: 42.0 };
    restore.on_fact(&mut saved, departure);
    let reader = reader_key(9);
    restore.on_fact(&mut saved, fact(FactKind::Visit, &reader, 1, 2, 1));
    assert_eq!(
        restore.on_fact(&mut saved, fact(FactKind::Layout, &reader, 1, 2, 2)).unwrap().y,
        Some(0.0)
    );
    assert_eq!(saved.initial_list_page(&key, true), None);
    assert_eq!(saved.initial_list_page(&context(&prefs).position_key(Some("other")), false), None);
    let mut requests = ListRequests::default();
    let revisions = QueryRevisions::default();
    let page = saved.initial_list_page(&key, false);
    let old = requests.begin_query(true, revisions, page).unwrap();
    let current = requests.begin_query(true, revisions, page).unwrap();
    assert_eq!(requests.complete_query(old, revisions), QueryCompletion::Discard);
    assert_eq!(
        requests.complete_query(current, revisions),
        QueryCompletion::Accept { return_page: Some(2) }
    );
    assert!(!restore.on_fact(&mut saved, fact(FactKind::Visit, &key, 1, 3, 1)).unwrap().watch);
    let matched = restore.on_fact(&mut saved, fact(FactKind::Visit, &key, 2, 4, 1)).unwrap();
    assert_eq!(matched.highlight.as_deref(), Some("entry-card-9"));
    assert!(restore.on_fact(&mut saved, fact(FactKind::Layout, &reader, 1, 2, 3)).is_none());
    let mut layout = fact(FactKind::Layout, &key, 2, 4, 2);
    layout.point.y = 100.0;
    layout.anchor_top = Some(210.0);
    let scroll = restore.on_fact(&mut saved, layout).unwrap();
    assert_eq!((scroll.visit, scroll.sequence, scroll.y), (4, 2, Some(268.0)));
    restore.on_fact(&mut saved, fact(FactKind::Input, &key, 2, 4, 3));
    assert_eq!(restore.on_fact(&mut saved, fact(FactKind::Layout, &key, 2, 4, 4)).unwrap().y, None);
}
