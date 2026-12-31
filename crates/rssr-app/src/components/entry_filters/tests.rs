//! Redraw a real, closed chooser. Alternate quick actions to exercise the
//! component boundary, including prop preparation and comparisons.
use super::*;
use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

#[derive(Clone)]
struct Fixture {
    sources: Arc<Vec<FeedSummary>>,
    applied: Arc<Vec<String>>,
    renders: Rc<Cell<usize>>,
}

fn harness(fixture: Fixture) -> Element {
    let open = use_signal(|| false);
    let mut filters = Filters::default();
    fixture.renders.set(fixture.renders.get() + 1);
    filters.quick = fixture.renders.get().is_multiple_of(2);
    rsx! {
        EntryFilters {
            source_filter_open: open,
            filters,
            options: rsx!{},
            read_filter: ReadFilter::All,
            starred_filter: StarredFilter::All,
            available_sources: fixture.sources,
            selected_feed_urls: fixture.applied,
            on_toggle_read_filter: |_| {},
            on_toggle_starred_filter: |_| {},
            on_change_selected_feed_urls: |_| {},
        }
    }
}

#[test]
#[ignore = "local Dioxus redraw measurement"]
fn measure_closed_source_filter() {
    const RENDERS: usize = 100;
    println!("sources,selected,trial,ns_per_render,edits");
    for count in [123, 1000, 5000] {
        let sources = Arc::new(
            (0..count)
                .map(|id| FeedSummary {
                    id,
                    revision: rssr_domain::FeedRevision("fixture".into()),
                    title: format!("来源 {id}"),
                    url: format!("https://example.com/source/{id}.xml"),
                    unread_count: 3,
                    entry_count: 3,
                    last_fetched_at: None,
                    last_success_at: None,
                    fetch_error: None,
                })
                .collect::<Vec<_>>(),
        );
        for selected in [0, count as usize / 2] {
            let applied =
                Arc::new(sources.iter().take(selected).map(|item| item.url.clone()).collect());
            let renders = Rc::new(Cell::new(0));
            let mut dom = VirtualDom::new_with_props(
                harness,
                Fixture { sources: sources.clone(), applied, renders: renders.clone() },
            );
            dom.rebuild_in_place();
            for trial in 1..=5 {
                let before = renders.get();
                let mut edits = 0;
                let start = Instant::now();
                for _ in 0..RENDERS {
                    dom.mark_dirty(ScopeId::APP);
                    edits += dom.render_immediate_to_vec().edits.len();
                }
                let ns = start.elapsed().as_nanos() / RENDERS as u128;
                assert_eq!(renders.get() - before, RENDERS);
                assert!(edits >= RENDERS);
                println!("{count},{selected},{trial},{ns},{edits}");
            }
        }
    }
}
