use super::super::{intent::EntriesPageIntent, reducer::reduce_entries_page_intent};
use super::*;
use rssr_domain::{
    ArchiveFilter, EntriesWorkspacePatch, EntriesWorkspaceState, EntryGroupingPreference,
    FeedRevision, FeedSummary, ReadFilter,
};
use std::{
    cell::{Cell, RefCell},
    hint::black_box,
    rc::Rc,
    time::Instant,
};

fn feed(id: i64) -> FeedSummary {
    FeedSummary {
        id,
        revision: FeedRevision("fixture".into()),
        title: format!("来源 {id}"),
        url: format!("https://example.com/source/{id}.xml"),
        unread_count: 1,
        entry_count: 1,
        last_fetched_at: None,
        last_success_at: None,
        fetch_error: None,
    }
}

fn fixture(n: i64, selected: usize) -> EntriesPageState {
    let mut state = EntriesPageState::new();
    state.feeds = Arc::new((1..=n).map(feed).collect());
    let selected_feed_urls = state.feeds.iter().take(selected).map(|f| f.url.clone()).collect();
    state.initialize_workspace(EntriesWorkspaceState { selected_feed_urls, ..Default::default() });
    state
}

thread_local! {
    static SAMPLES: Cell<i64> = const { Cell::new(0) };
}

fn sample() -> OffsetDateTime {
    SAMPLES.set(SAMPLES.get() + 1);
    OffsetDateTime::UNIX_EPOCH + time::Duration::days(20000 + SAMPLES.get())
}

struct Probe {
    state: EntriesPageState,
    feed_id: Option<i64>,
    search: Option<String>,
    revision: u64,
    seen: Option<(Arc<EntryQuery>, Arc<ListScope>)>,
}

fn probe_list(probe: Rc<RefCell<Probe>>) -> Element {
    let mut p = probe.borrow_mut();
    p.seen = Some(use_list_query(&p.state, p.feed_id, p.search.clone(), p.revision, sample));
    rsx! {}
}

#[test]
fn source_membership_and_archive_time_change_independently_on_the_first_render() {
    SAMPLES.set(0);
    let mut state = fixture(3, 1);
    state.archive_after_months = 3;
    let probe = Rc::new(RefCell::new(Probe {
        state,
        feed_id: None,
        search: None,
        revision: 0,
        seen: None,
    }));
    let mut dom = VirtualDom::new_with_props(probe_list, probe.clone());
    dom.rebuild_in_place();
    let (initial, initial_scope) = probe.borrow_mut().seen.take().unwrap();
    assert_eq!(initial.feed_ids, Some(vec![1]));
    assert!(matches!(initial.archive_filter, ArchiveFilter::ExcludeArchived { .. }));

    let mut redraw = |change: fn(&mut Probe), samples: i64| {
        change(&mut probe.borrow_mut());
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate_to_vec();
        let mut p = probe.borrow_mut();
        let (query, scope) = p.seen.take().unwrap();
        assert_eq!(SAMPLES.get(), samples);
        assert_eq!(scope.position_key, p.state.position_key(p.feed_id, p.search.as_deref()));
        assert_eq!(*scope.selected_urls, p.state.browsing.selected_feed_urls);
        (query, scope)
    };
    let (same, scope) = redraw(
        |p| {
            p.state.status = "已收藏".into();
            p.state.flags_revision += 1;
            p.state.current_page = 2;
        },
        1,
    );
    assert!(Arc::ptr_eq(&initial, &same));
    assert!(Arc::ptr_eq(&initial_scope, &scope));

    let (gone, _) = redraw(|p| Arc::make_mut(&mut p.state.feeds)[0].url = feed(9).url, 1);
    assert_eq!(gone.feed_ids, Some(vec![]));
    assert_eq!(gone.archive_filter, initial.archive_filter);
    let (reassigned, _) = redraw(|p| Arc::make_mut(&mut p.state.feeds)[1].url = feed(1).url, 1);
    assert_eq!(reassigned.feed_ids, Some(vec![2]));
    let (removed, _) = redraw(
        |p| {
            Arc::make_mut(&mut p.state.feeds).remove(1);
        },
        1,
    );
    assert_eq!(removed.feed_ids, Some(vec![]));

    let (_, regrouped) = redraw(
        |p| {
            p.state.browsing_mut().grouping_mode = EntryGroupingPreference::Source;
            p.state.entries_page_size += 1;
        },
        1,
    );
    assert_ne!(initial_scope.position_key, regrouped.position_key);
    let (route, _) = redraw(|p| p.feed_id = Some(3), 2);
    assert_eq!((route.feed_id, &route.feed_ids), (Some(3), &None));
    assert_ne!(initial.archive_filter, route.archive_filter);
    let (fresh, _) = redraw(|p| p.revision += 1, 3);
    assert_ne!(route.archive_filter, fresh.archive_filter);
    let (again, _) = redraw(|p| p.state.reload_revision += 1, 4);
    assert_ne!(fresh.archive_filter, again.archive_filter);
    let (filtered, _) = redraw(
        |p| {
            p.feed_id = None;
            p.search = Some("  Rust ".into());
            let visible = p.state.browsing_mut();
            visible.selected_feed_urls.clear();
            visible.show_archived = true;
            visible.read_filter = ReadFilter::UnreadOnly;
        },
        5,
    );
    assert_eq!(filtered.feed_id, None);
    assert_eq!(filtered.feed_ids, None);
    assert_eq!(filtered.search_title.as_deref(), Some("  Rust "));
    assert_eq!(filtered.read_filter, ReadFilter::UnreadOnly);
    assert_eq!(filtered.archive_filter, ArchiveFilter::All);
}

#[test]
fn previous_snapshots_keep_their_visible_pending_and_confirmed_sources() {
    let mut current = fixture(2, 1);
    let original = current.clone();
    assert!(Arc::ptr_eq(&current.browsing, &original.browsing));
    assert!(Arc::ptr_eq(&current.preference_edits, &original.preference_edits));

    let urls = vec![feed(2).url];
    let edit =
        EntriesWorkspacePatch { selected_feed_urls: Some(urls.clone()), ..Default::default() };
    reduce_entries_page_intent(&mut current, EntriesPageIntent::EditWorkspace(edit));
    let pending = current.clone();
    let saved = (*current.browsing).clone();
    reduce_entries_page_intent(&mut current, EntriesPageIntent::WorkspaceSaved(saved));
    assert_eq!(original.browsing.selected_feed_urls, [feed(1).url]);
    assert!(original.preference_edits.local().selected_feed_urls.is_none());
    assert_eq!(pending.browsing.selected_feed_urls, urls);
    assert_eq!(pending.preference_edits.local().selected_feed_urls.as_ref(), Some(&urls));
    assert_eq!(pending.preference_edits.confirmed(), Some(&*original.browsing));
    assert_eq!(current.preference_edits.confirmed(), Some(&*pending.browsing));
    assert!(current.preference_edits.local().selected_feed_urls.is_none());
}

#[derive(Clone)]
struct Fixture {
    state: Arc<EntriesPageState>,
    renders: Rc<Cell<usize>>,
}

fn query_harness(probe: Fixture) -> Element {
    let mut state = probe.state.as_ref().clone();
    probe.renders.set(probe.renders.get() + 1);
    state.status = format!("state {}", probe.renders.get());
    let (query, scope) = use_list_query(&state, None, None, 1, super::super::current_time_utc);
    assert_eq!(query.feed_ids.as_ref().map_or(0, Vec::len), scope.selected_urls.len());
    black_box((
        query,
        scope.selected_urls.clone(),
        scope.position_key.clone(),
        scope.position_key.clone(),
    ));
    rsx! {}
}

#[test]
#[ignore = "local list snapshot and query measurement"]
fn measure_list_query_redraw() {
    const RUNS: usize = 100;
    println!("sources,selected,trial,ns_per_render");
    for count in [123, 1000, 5000] {
        for selected in [0, count as usize / 2] {
            let state = Arc::new(fixture(count, selected));
            let renders = Rc::new(Cell::new(0));
            let mut dom = VirtualDom::new_with_props(
                query_harness,
                Fixture { state, renders: renders.clone() },
            );
            dom.rebuild_in_place();
            for trial in 1..=5 {
                let previous = renders.get();
                let start = Instant::now();
                for _ in 0..RUNS {
                    dom.mark_dirty(ScopeId::APP);
                    dom.render_immediate_to_vec();
                }
                let ns = start.elapsed().as_nanos() / RUNS as u128;
                assert_eq!(renders.get() - previous, RUNS);
                println!("{count},{selected},{trial},{ns}");
            }
        }
    }
}
