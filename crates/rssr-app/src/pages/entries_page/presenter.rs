//! Select only the host state that affects the shared presentation.
use super::state::EntriesPageState;
use rssr_presentation::article_list::projection::{DirectoryInput, EntriesPresenterInput};
pub(crate) use rssr_presentation::article_list::projection::{
    EntriesDirectoryCache, EntriesPagePresenter,
};

pub(crate) fn from_state(state: &EntriesPageState, feed_id: Option<i64>) -> EntriesPresenterInput {
    EntriesPresenterInput {
        directory: DirectoryInput::new(
            &state.entries,
            state.page_size(),
            state.browsing.grouping_mode,
        ),
        archived_count: state.archived_count,
        truncated: state.entries_truncated,
        current_page: state.current_page,
        feeds: state.feeds.clone(),
        feed_id,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rssr_domain::{EntrySummary, FeedSummary};
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};

    use super::{EntriesDirectoryCache, EntriesPagePresenter, from_state};
    use crate::pages::entries_page::{
        groups::EntryCardRef,
        state::{EntriesPageState, EntryGroupingMode},
    };

    fn parse_datetime(raw: &str) -> OffsetDateTime {
        OffsetDateTime::parse(raw, &Rfc3339).expect("parse datetime")
    }

    fn entry(id: i64, feed_id: i64, feed_title: &str, published_at: &str) -> Arc<EntrySummary> {
        Arc::new(EntrySummary {
            id,
            feed_id,
            title: format!("Entry {id}"),
            feed_title: feed_title.to_string(),
            published_at: Some(parse_datetime(published_at)),
            is_read: false,
            is_starred: false,
        })
    }

    fn feed(id: i64, title: &str, url: &str) -> FeedSummary {
        FeedSummary {
            revision: rssr_domain::FeedRevision("fixture".into()),
            id,
            title: title.to_string(),
            url: url.to_string(),
            unread_count: 0,
            entry_count: 0,
            last_fetched_at: None,
            last_success_at: None,
            fetch_error: None,
        }
    }

    /// 模拟 `PatchEntryFlags`：`Arc::make_mut` 只会换掉被点那一条的 `Arc`。
    fn replace_entry(state: &mut EntriesPageState, position: usize, entry: EntrySummary) {
        Arc::make_mut(&mut state.entries)[position] = Arc::new(entry);
    }

    /// 收集分组树叶子里的引用（两种分组模式各只有一棵树是非空的）。
    fn leaf_cards(presenter: &EntriesPagePresenter) -> Vec<EntryCardRef> {
        presenter
            .time_grouped_entries
            .iter()
            .flat_map(|month| month.dates.iter())
            .flat_map(|date| date.sources.iter())
            .flat_map(|source| source.entry_cards.iter().copied())
            .chain(
                presenter
                    .source_grouped_entries
                    .iter()
                    .flat_map(|group| group.months.iter())
                    .flat_map(|month| month.entry_cards.iter().copied()),
            )
            .collect()
    }

    fn leaf_indices(presenter: &EntriesPagePresenter) -> Vec<usize> {
        leaf_cards(presenter).into_iter().map(|card| card.index).collect()
    }

    #[test]
    fn source_identity_does_not_depend_on_custom_display_names() {
        let mut state = EntriesPageState::new();
        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        for names in [["Same", "Same"], ["A/B", "A B"]] {
            state.entries = vec![
                entry(1, 10, names[0], "2026-04-04T08:00:00Z"),
                entry(2, 20, names[1], "2026-04-04T07:00:00Z"),
            ]
            .into();
            let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
            assert_eq!(
                presenter.directory_page.directory.sources.len(),
                2,
                "different feed IDs keep separate source groups"
            );
            assert_ne!(
                presenter.directory_page.directory.sources[0].anchor_id,
                presenter.directory_page.directory.sources[1].anchor_id,
                "display-name slugs cannot collide"
            );
            let first_anchor = presenter.directory_page.directory.sources[0].anchor_id.clone();
            Arc::make_mut(&mut Arc::make_mut(&mut state.entries)[0]).feed_title = "Renamed".into();
            let renamed = EntriesPagePresenter::from_input(&from_state(&state, None));
            assert_eq!(
                first_anchor, renamed.directory_page.directory.sources[0].anchor_id,
                "renaming keeps the navigation identity"
            );
        }
        state.browsing_mut().grouping_mode = EntryGroupingMode::Time;
        state.entries = vec![
            entry(1, 10, "Same", "2026-04-04T08:00:00Z"),
            entry(2, 20, "Same", "2026-04-04T07:00:00Z"),
        ]
        .into();
        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        assert_eq!(presenter.time_grouped_entries[0].dates[0].sources.len(), 2);
        let original_input = from_state(&state, None);
        Arc::make_mut(&mut Arc::make_mut(&mut state.entries)[0]).feed_id = 30;
        assert!(
            original_input != from_state(&state, None),
            "the grouping memo must track source identity"
        );
    }

    #[test]
    fn directory_cache_reuses_page_and_metadata_updates_and_invalidates_structural_changes() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 1;
        state.entries = vec![
            entry(10, 1, "Same", "2026-03-01T00:30:00+01:00"),
            entry(20, 2, "Same", "2026-02-27T09:00:00Z"),
        ]
        .into();
        let mut cache = EntriesDirectoryCache::default();
        let mut present = |state: &EntriesPageState| {
            EntriesPagePresenter::project(&from_state(state, None), &mut cache)
        };
        let first = present(&state);
        state.current_page = 2;
        state.archived_count = 3;
        state.feeds = vec![feed(2, "Same", "https://example.test/feed")].into();
        let updated = Arc::make_mut(&mut Arc::make_mut(&mut state.entries)[1]);
        updated.title = "New title".into();
        updated.is_read = true;
        updated.is_starred = true;
        let second = present(&state);
        assert!(Arc::ptr_eq(&first.directory_page.directory, &second.directory_page.directory));
        assert_ne!(
            first.directory_page.active_directory_anchor,
            second.directory_page.active_directory_anchor
        );
        assert_eq!(second.archived_count, 3);
        assert_eq!(second.source_filter_options.len(), 1);
        let cards = &second.directory_page.directory.months[1].dates[0].entry_cards;
        assert_eq!(cards[0].resolve(&state.entries).unwrap().title, "New title");
        assert_eq!(second.directory_page.directory.months[1].target_page, 2);

        // The same instant in UTC falls in February. The month and its destination change.
        let updated = Arc::make_mut(&mut Arc::make_mut(&mut state.entries)[0]);
        updated.published_at = Some(updated.published_at.unwrap().to_offset(time::UtcOffset::UTC));
        let moved = present(&state);
        assert!(!Arc::ptr_eq(&second.directory_page.directory, &moved.directory_page.directory));
        assert_eq!(moved.directory_page.directory.months.len(), 1);
        assert_eq!(moved.directory_page.directory.months[0].dates[1].target_page, 2);
        state.entries_page_size = 2;
        let resized = present(&state);
        assert_eq!(resized.directory_page.directory.months[0].dates[1].target_page, 1);

        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        let sources = present(&state);
        assert_eq!(sources.directory_page.directory.sources.len(), 2);
        assert!(sources.directory_page.directory.months.is_empty());
        Arc::make_mut(&mut state.entries).swap(0, 1);
        let reordered = present(&state);
        let first_source_card =
            reordered.directory_page.directory.sources[0].months[0].entry_cards[0];
        assert_eq!((first_source_card.index, first_source_card.id), (1, 10));
        let updated = Arc::make_mut(&mut Arc::make_mut(&mut state.entries)[1]);
        updated.feed_title = "Renamed".into();
        assert_eq!(present(&state).directory_page.directory.sources[0].title, "Renamed");
    }

    /// Reproducible CPU projection probe; excludes storage, browser layout and network.
    /// Run alone in release mode with --ignored --nocapture --test-threads=1.
    #[test]
    #[ignore = "manual performance measurement"]
    fn measure_entries_projection() {
        use std::{hint::black_box, time::Instant};
        for count in [800, 2000, 5000] {
            let mut state = EntriesPageState::new();
            state.entries_page_size = 50;
            state.entries = (0..count)
                .map(|index| {
                    let mut item = entry(
                        index,
                        index % 40,
                        &format!("来源 {}", index % 40),
                        "2026-09-01T08:00:00Z",
                    );
                    Arc::make_mut(&mut item).published_at = Some(
                        parse_datetime("2026-09-01T08:00:00Z") - time::Duration::hours(index * 7),
                    );
                    item
                })
                .collect::<Vec<_>>()
                .into();
            state.feeds = (0..40)
                .map(|index| {
                    feed(index, &format!("来源 {index}"), &format!("https://example.com/{index}"))
                })
                .collect::<Vec<_>>()
                .into();
            let start = Instant::now();
            for _ in 0..10_000 {
                black_box(state.clone());
            }
            println!("entries={count} snapshot_ns={}", start.elapsed().as_nanos() / 10_000);
            let start = Instant::now();
            let original = from_state(&state, None);
            for _ in 0..10_000 {
                let input = from_state(black_box(&state), None);
                black_box(input == original);
            }
            println!("entries={count} input_and_eq_ns={}", start.elapsed().as_nanos() / 10_000);
            for mode in [EntryGroupingMode::Time, EntryGroupingMode::Source] {
                state.browsing_mut().grouping_mode = mode;
                let input = from_state(&state, None);
                let start = Instant::now();
                for _ in 0..300 {
                    black_box(EntriesPagePresenter::from_input(black_box(&input)));
                }
                println!(
                    "entries={count} mode={mode:?} presenter_ns={}",
                    start.elapsed().as_nanos() / 300
                );
                let mut cache = EntriesDirectoryCache::default();
                let mut input = input;
                black_box(EntriesPagePresenter::project(&input, &mut cache));
                let start = Instant::now();
                for turn in 1..=300 {
                    input.current_page = turn % 6 + 1;
                    black_box(EntriesPagePresenter::project(black_box(&input), &mut cache));
                }
                println!(
                    "entries={count} mode={mode:?} warm_page_ns={}",
                    start.elapsed().as_nanos() / 300
                );
            }
        }
    }

    /// memo 链能省下重建的前提：不参与渲染派生的状态变化必须让投影保持**相等**。
    /// 这些字段一旦被误加进 `EntriesPresenterInput`，分组树就会为状态提示之类的变化重建。
    #[test]
    fn presenter_input_excludes_state_that_does_not_change_rendering() {
        let mut state = EntriesPageState::new();
        state.entries = vec![entry(1, 1, "Alpha", "2026-04-04T08:00:00Z")].into();
        let baseline = from_state(&state, None);

        // 每次切换已读/收藏都会附带发一条 SetStatus。
        state.status = "已将《X》标记为已读。".to_string();
        state.status_tone = "info".to_string();
        state.selection.toggle(1, [1].into_iter(), false);
        state.writes.start_entry(1).unwrap();
        state.browsing_mut().show_archived = !state.browsing.show_archived;
        state.browsing_mut().read_filter = rssr_domain::ReadFilter::UnreadOnly;
        state.browsing_mut().starred_filter = rssr_domain::StarredFilter::StarredOnly;
        state.browsing_mut().selected_feed_urls = vec!["https://example.com/a.xml".to_string()];
        state.archive_after_months = 12;
        state.preferences_load = crate::pages::entries_page::state::PreferencesLoadState::Loaded;

        assert!(
            baseline == from_state(&state, None),
            "与分组无关的状态变化不应让 presenter 投影发生变化，否则分组树会被无谓重建"
        );
    }

    /// 条目字段里只有**影响分组结构**的那些才该让投影失效。
    ///
    /// `is_read` / `is_starred` / `title` 只出现在卡片上，而卡片按下标从最新状态解析
    /// （`facade.entry_at`），因此它们变化时应当复用分组树。这正是本轮改动要拿到的收益：
    /// 切换已读/收藏不再重建两棵树。
    #[test]
    fn only_grouping_relevant_entry_fields_invalidate_the_projection() {
        let mut state = EntriesPageState::new();
        state.entries = vec![entry(1, 1, "Alpha", "2026-04-04T08:00:00Z")].into();
        let baseline = from_state(&state, None);
        let original = (*state.entries[0]).clone();

        let mut flagged = state.clone();
        replace_entry(
            &mut flagged,
            0,
            EntrySummary { is_read: true, is_starred: true, ..original.clone() },
        );
        assert!(
            baseline == from_state(&flagged, None),
            "标记切换不应让投影失效，否则分组树会被重建"
        );

        let mut retitled = state.clone();
        replace_entry(
            &mut retitled,
            0,
            EntrySummary { title: "改过的标题".to_string(), ..original.clone() },
        );
        assert!(
            baseline == from_state(&retitled, None),
            "标题不参与分组，刷新改写标题不该重建分组树"
        );

        let mut resourced = state.clone();
        replace_entry(
            &mut resourced,
            0,
            EntrySummary { feed_title: "Beta".to_string(), ..original.clone() },
        );
        assert!(
            baseline != from_state(&resourced, None),
            "来源标题决定分组与分组标题，必须让投影失效"
        );

        let mut republished = state.clone();
        replace_entry(
            &mut republished,
            0,
            EntrySummary {
                published_at: Some(parse_datetime("2026-03-04T08:00:00Z")),
                ..original.clone()
            },
        );
        assert!(baseline != from_state(&republished, None), "发布时间决定时间分组，必须让投影失效");

        let mut reidentified = state.clone();
        replace_entry(&mut reidentified, 0, EntrySummary { id: 9, ..original.clone() });
        assert!(
            baseline != from_state(&reidentified, None),
            "条目 id 参与锚点生成，必须让投影失效"
        );

        // PatchEntryFlags 里的 retain 会因筛选把条目移出列表，那是真正的结构变化。
        let mut shortened = state.clone();
        Arc::make_mut(&mut shortened.entries).clear();
        assert!(baseline != from_state(&shortened, None), "条目数量变化必须让投影失效");
    }

    /// 反面：投影里除条目以外的每个字段变化都必须让投影不相等，否则界面不会更新。
    ///
    /// 注意 `archived_count` 并不影响**分组**，它只是被 presenter 原样透传给
    /// `facade.archived_entry_count()`；它在投影里是因为 presenter 要暴露它，
    /// 所以这里断言的是「投影字段变化能被看见」，不是「它影响分组」。
    #[test]
    fn presenter_input_includes_every_field_that_changes_rendering() {
        let mut state = EntriesPageState::new();
        state.entries = vec![entry(1, 1, "Alpha", "2026-04-04T08:00:00Z")].into();
        let baseline = from_state(&state, None);

        let mut paged = state.clone();
        paged.current_page = 2;
        assert!(baseline != from_state(&paged, None));

        let mut resized = state.clone();
        resized.entries_page_size = 5;
        assert!(baseline != from_state(&resized, None));

        let mut regrouped = state.clone();
        Arc::make_mut(&mut regrouped.browsing).grouping_mode = EntryGroupingMode::Source;
        assert!(baseline != from_state(&regrouped, None));

        let mut counted = state.clone();
        counted.archived_count = 3;
        assert!(baseline != from_state(&counted, None));

        // 订阅列表变化必须被看见，否则来源筛选下拉框不会刷新——这正是本组测试要防的症状。
        let mut refeeded = state.clone();
        refeeded.feeds = vec![feed(1, "Alpha", "https://example.com/alpha.xml")].into();
        assert!(baseline != from_state(&refeeded, None));
    }

    /// `EntriesPageFacade::entry_at` 依赖的不变量：投影相等 ⇒ 缓存里那棵没重算的分组树，
    /// 它的下标仍然指向同一批条目。这条测试就是这条不变量的守卫。
    #[test]
    fn reusing_the_cached_tree_keeps_indices_pointing_at_the_same_entries() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 10;
        state.entries = vec![
            entry(1, 1, "Alpha", "2026-04-04T08:00:00Z"),
            entry(2, 1, "Alpha", "2026-04-03T08:00:00Z"),
            entry(3, 2, "Beta", "2026-04-02T08:00:00Z"),
            entry(4, 2, "Beta", "2026-04-01T08:00:00Z"),
        ]
        .into();
        let ids_before = state.entries.iter().map(|entry| entry.id).collect::<Vec<_>>();

        let before = from_state(&state, None);
        let cached = EntriesPagePresenter::from_input(&before);

        let toggled = (*state.entries[2]).clone();
        replace_entry(&mut state, 2, EntrySummary { is_starred: true, ..toggled });
        let after = from_state(&state, None);
        assert!(before == after, "收藏切换不该让投影失效");

        // 这就是 `entry_at` 的快路径前提：叶子里的 (下标, id) 在新列表上依然自洽。
        let cards = leaf_cards(&cached);
        assert_eq!(cards.len(), state.entries.len(), "叶子必须覆盖当前页的全部条目");
        for card in cards {
            assert!(card.index < state.entries.len(), "缓存下标越界，entry_at 会退化到按 id 查找");
            assert_eq!(
                state.entries[card.index].id, ids_before[card.index],
                "同一下标必须仍指向同一条目，否则卡片会串位"
            );
            assert_eq!(state.entries[card.index].id, card.id, "叶子里的 id 必须与下标处的条目一致");
        }
        assert!(cached == EntriesPagePresenter::from_input(&after), "复用的分组树必须与重建的一致");
    }

    /// 空列表：`page_start_index == page_end_index == 0`，切片 `&keys[0..0]` 必须合法且不 panic，
    /// 活动锚点为 `None`。分页相关标量在这里也有独立取值（`total_pages == 0`、`page_start == 0`）。
    #[test]
    fn empty_entry_list_produces_an_empty_presenter() {
        let mut state = EntriesPageState::new();
        state.current_page = 3;

        for mode in [EntryGroupingMode::Time, EntryGroupingMode::Source] {
            state.browsing_mut().grouping_mode = mode;
            let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));

            assert_eq!(presenter.visible_entries_len, 0);
            assert_eq!(presenter.total_pages, 0);
            assert_eq!(
                presenter.directory_page.current_page, 1,
                "空列表必须把越界的当前页夹回第 1 页"
            );
            assert_eq!(presenter.directory_page.page_start, 0);
            assert_eq!(presenter.directory_page.page_end, 0);
            assert!(leaf_cards(&presenter).is_empty());
            assert!(presenter.directory_page.directory.nav_items.is_empty());
            assert!(presenter.directory_page.active_group_anchor.is_none());
            assert!(presenter.directory_page.active_directory_anchor.is_none());
        }
    }

    /// 渲染树是全量键的子切片，叶子必须是**绝对下标**；
    /// 若退化成页内相对下标，第 2 页的卡片会解析到第 1 页的条目上。
    #[test]
    fn paged_group_leaves_carry_absolute_indices() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 2;
        state.current_page = 2;
        state.entries = vec![
            entry(1, 1, "Alpha", "2026-04-04T08:00:00Z"),
            entry(2, 1, "Alpha", "2026-04-03T08:00:00Z"),
            entry(3, 2, "Beta", "2026-04-02T08:00:00Z"),
            entry(4, 2, "Beta", "2026-04-01T08:00:00Z"),
        ]
        .into();

        let time_presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        assert_eq!(leaf_indices(&time_presenter), vec![2, 3]);

        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        let source_presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        assert_eq!(leaf_indices(&source_presenter), vec![2, 3]);
    }

    /// 「按订阅浏览 ⇒ 无来源筛选项」这条不变量由 `from_input` 强制执行，
    /// 因此 `feed_id` 必须留在投影里，且两条路由要给出不同结果。
    #[test]
    fn browsing_a_single_feed_hides_the_source_filter() {
        let mut state = EntriesPageState::new();
        state.entries = vec![entry(1, 1, "Alpha", "2026-04-04T08:00:00Z")].into();
        state.feeds = vec![feed(1, "Alpha", "https://example.com/alpha.xml")].into();

        let all_feeds = from_state(&state, None);
        let single_feed = from_state(&state, Some(1));
        assert!(all_feeds != single_feed, "路由不同必须让投影不同");

        assert_eq!(EntriesPagePresenter::from_input(&all_feeds).source_filter_options.len(), 1);
        assert!(
            EntriesPagePresenter::from_input(&single_feed).source_filter_options.is_empty(),
            "按订阅浏览时不应再给出来源筛选项"
        );
    }

    #[test]
    fn presenter_uses_page_slice_for_rendering_and_full_scope_for_directory() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 2;
        state.current_page = 2;
        state.browsing_mut().grouping_mode = EntryGroupingMode::Time;
        state.entries = vec![
            entry(1, 1, "Alpha", "2026-04-04T08:00:00Z"),
            entry(2, 1, "Alpha", "2026-04-03T08:00:00Z"),
            entry(3, 2, "Beta", "2026-04-02T08:00:00Z"),
            entry(4, 2, "Beta", "2026-04-01T08:00:00Z"),
        ]
        .into();
        state.feeds = vec![
            feed(1, "Alpha", "https://example.com/alpha.xml"),
            feed(2, "Beta", "https://example.com/beta.xml"),
        ]
        .into();

        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));

        assert_eq!(presenter.visible_entries_len, 4);
        assert_eq!(presenter.directory_page.current_page, 2);
        assert_eq!(presenter.total_pages, 2);
        assert_eq!(presenter.directory_page.page_start, 3);
        assert_eq!(presenter.directory_page.page_end, 4);
        assert!(
            presenter
                .default_expanded_directory_sections
                .contains(&presenter.time_grouped_entries[0].anchor_id)
        );
        let rendered_total = presenter
            .time_grouped_entries
            .iter()
            .flat_map(|month| month.dates.iter())
            .flat_map(|date| date.sources.iter())
            .map(|source| source.entry_cards.len())
            .sum::<usize>();
        assert_eq!(rendered_total, 2);
        assert!(!presenter.directory_page.directory.months.is_empty());
    }

    #[test]
    fn presenter_marks_directory_item_for_current_page_first_entry() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 1;
        state.current_page = 2;
        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        state.entries = vec![
            entry(1, 1, "Alpha", "2026-04-04T08:00:00Z"),
            entry(2, 2, "Beta", "2026-04-03T08:00:00Z"),
        ]
        .into();

        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));

        assert_eq!(presenter.directory_page.active_group_anchor.as_deref(), Some("entry-source-2"));
        assert!(
            presenter.directory_page.directory.nav_items.iter().any(|item| Some(&item.anchor_id)
                == presenter.directory_page.active_group_anchor.as_ref())
        );
        assert!(
            presenter.directory_page.directory.sources.iter().any(|item| Some(&item.anchor_id)
                == presenter.directory_page.active_group_anchor.as_ref())
        );
        assert!(presenter.default_expanded_directory_sections.contains("entry-source-2"));
    }

    #[test]
    fn directory_and_paged_list_share_anchors_when_a_bucket_spans_pages() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 1;
        state.current_page = 2;
        state.entries = vec![
            entry(11, 1, "Alpha", "2026-04-04T08:00:00Z"),
            entry(12, 1, "Alpha", "2026-04-04T07:00:00Z"),
        ]
        .into();
        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        let month = &presenter.directory_page.directory.sources[0].months[0];
        assert_eq!(month.anchor_id, presenter.source_grouped_entries[0].months[0].anchor_id);
        assert_eq!(
            presenter.directory_page.active_directory_anchor.as_deref(),
            Some(month.anchor_id.as_str())
        );
        assert_eq!(month.entry_cards.len(), 2);
        assert_eq!(month.entry_cards[1].index, 1);
        assert_eq!(month.entry_cards[1].id, 12);
        state.browsing_mut().grouping_mode = EntryGroupingMode::Time;
        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        let date = &presenter.directory_page.directory.months[0].dates[0];
        assert_eq!(date.anchor_id, presenter.time_grouped_entries[0].dates[0].anchor_id);
        assert_eq!(
            presenter.directory_page.active_directory_anchor.as_deref(),
            Some(date.anchor_id.as_str())
        );
        assert_eq!(date.entry_cards.len(), 2);
        assert_eq!(date.entry_cards[0].id, 11);
        assert_eq!(date.entry_cards[1].id, 12);
        assert_eq!(date.entry_cards[1].index, 1);
    }

    #[test]
    fn cards_and_directory_use_the_local_month_and_day_across_midnight() {
        let mut state = EntriesPageState::new();
        state.entries_page_size = 1;
        // These adjacent instants share a UTC date and fall in different local months.
        state.entries = vec![
            entry(12, 1, "Alpha", "2026-03-01T00:00:00+08:00"),
            entry(11, 1, "Alpha", "2026-02-28T23:59:59+08:00"),
        ]
        .into();
        state.browsing_mut().grouping_mode = EntryGroupingMode::Time;
        for (page, id, month, date) in
            [(1, 12, "2026 年 03 月", "2026-03-01"), (2, 11, "2026 年 02 月", "2026-02-28")]
        {
            state.current_page = page;
            let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
            assert_eq!(presenter.directory_page.directory.months.len(), 2);
            let directory = &presenter.directory_page.directory.months[(page - 1) as usize];
            assert_eq!((directory.title.as_str(), directory.target_page), (month, page));
            let day = &directory.dates[0];
            assert_eq!((day.title.as_str(), day.target_page), (date, page));
            let cards = leaf_cards(&presenter);
            assert_eq!(cards.len(), 1);
            assert_eq!(day.entry_cards, cards);
            let entry = cards[0].resolve(&state.entries).unwrap();
            assert_eq!(entry.id, id);
            assert_eq!(
                rssr_presentation::datetime::format_date(entry.published_at).as_deref(),
                Some(date)
            );
        }

        state.browsing_mut().grouping_mode = EntryGroupingMode::Source;
        let presenter = EntriesPagePresenter::from_input(&from_state(&state, None));
        let months = &presenter.directory_page.directory.sources[0].months;
        let jumps: Vec<_> = months.iter().map(|m| (m.title.as_str(), m.target_page)).collect();
        assert_eq!(jumps, [("2026 年 03 月", 1), ("2026 年 02 月", 2)]);
    }

    #[test]
    fn every_directory_branch_is_the_concatenation_of_its_pages_reading_order() {
        use std::collections::BTreeMap;

        // Read the public projections, independently of their grouping helpers.
        // Branch identity and (index, id) order must commute with pagination in
        // both modes, including duplicate feed names and missing dates.
        type Branches = BTreeMap<String, Vec<EntryCardRef>>;
        fn directory(presenter: &EntriesPagePresenter) -> Branches {
            presenter
                .directory_page
                .directory
                .months
                .iter()
                .flat_map(|month| &month.dates)
                .map(|date| (date.anchor_id.clone(), date.entry_cards.clone()))
                .chain(
                    presenter
                        .directory_page
                        .directory
                        .sources
                        .iter()
                        .flat_map(|source| &source.months)
                        .map(|month| (month.anchor_id.clone(), month.entry_cards.clone())),
                )
                .collect()
        }
        let entries: Vec<_> = (0..137)
            .map(|index| {
                let source = index % 4;
                Arc::new(EntrySummary {
                    id: 1000 - index,
                    feed_id: source + 1,
                    feed_title: ["Zulu", "Alpha", "Same", "Same"][source as usize].into(),
                    title: format!("Article {index}"),
                    published_at: match index {
                        0..=69 => Some(parse_datetime("2026-09-02T12:00:00Z")),
                        70..=102 => Some(parse_datetime("2026-09-01T12:00:00Z")),
                        103..=126 => Some(parse_datetime("2026-08-01T12:00:00Z")),
                        _ => None,
                    },
                    is_read: false,
                    is_starred: false,
                })
            })
            .collect();
        for mode in [EntryGroupingMode::Time, EntryGroupingMode::Source] {
            for page_size in [0, 1, 2, 7, 50, 100, 1000] {
                for len in [0, 1, 31, entries.len()] {
                    let mut state = EntriesPageState::new();
                    state.browsing_mut().grouping_mode = mode;
                    state.entries_page_size = page_size;
                    state.entries = entries[..len].to_vec().into();
                    let mut cache = EntriesDirectoryCache::default();
                    let baseline =
                        EntriesPagePresenter::project(&from_state(&state, None), &mut cache);
                    let expected = directory(&baseline);
                    let mut read: Branches = BTreeMap::new();
                    for page in 1..=baseline.total_pages {
                        state.current_page = page;
                        let presenter =
                            EntriesPagePresenter::project(&from_state(&state, None), &mut cache);
                        assert!(Arc::ptr_eq(
                            &baseline.directory_page.directory,
                            &presenter.directory_page.directory
                        ));
                        assert_eq!(
                            directory(&presenter),
                            expected,
                            "changing pages cannot reorder the full directory"
                        );
                        for card in leaf_cards(&presenter) {
                            assert_eq!(state.entries[card.index].id, card.id);
                            assert_eq!(card.index / page_size.max(1) as usize + 1, page as usize);
                        }
                        for date in
                            presenter.time_grouped_entries.iter().flat_map(|month| &month.dates)
                        {
                            read.entry(date.anchor_id.clone()).or_default().extend(
                                date.sources.iter().flat_map(|source| &source.entry_cards).copied(),
                            );
                        }
                        for month in presenter
                            .source_grouped_entries
                            .iter()
                            .flat_map(|source| &source.months)
                        {
                            read.entry(month.anchor_id.clone())
                                .or_default()
                                .extend(&month.entry_cards);
                        }
                    }
                    assert_eq!(read, expected, "mode={mode:?}, page_size={page_size}, len={len}");
                    let mut indices: Vec<_> =
                        read.values().flatten().map(|card| card.index).collect();
                    indices.sort_unstable();
                    assert_eq!(
                        indices,
                        (0..len).collect::<Vec<_>>(),
                        "each article must occur exactly once, including off-page articles"
                    );
                }
            }
        }
    }
}
