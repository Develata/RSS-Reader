mod tests {
    use super::super::state::EntriesPageState;
    use rssr_domain::{FeedSummary, ReadFilter, StarredFilter};
    use rssr_presentation::article_list::{EmptyEntriesReason, FilterFeedback};
    use std::sync::Arc;
    use time::OffsetDateTime;

    fn library() -> EntriesPageState {
        let mut state = EntriesPageState::new();
        state.feeds = Arc::new(vec![FeedSummary {
            revision: rssr_domain::FeedRevision("fixture".into()),
            id: 7,
            title: "阅读".into(),
            url: "https://example.org/reading".into(),
            entry_count: 0,
            unread_count: 0,
            last_fetched_at: None,
            last_success_at: None,
            fetch_error: None,
        }]);
        state
    }

    fn feedback(
        state: &EntriesPageState,
        feed: Option<i64>,
        title: Option<&str>,
    ) -> FilterFeedback {
        let query = state.list_input(feed).entry_query(
            &state.feeds,
            title.map(str::to_owned),
            OffsetDateTime::UNIX_EPOCH,
        );
        FilterFeedback::from_query(
            &query,
            &state.feeds,
            state.browsing.selected_feed_urls.len(),
            state.archived_count,
        )
    }

    #[test]
    fn summary_uses_the_query_facets_and_the_original_number_of_selected_sources() {
        let mut state = library();
        state.browsing_mut().selected_feed_urls = vec![state.feeds[0].url.clone()];
        state.browsing_mut().read_filter = ReadFilter::UnreadOnly;
        state.browsing_mut().starred_filter = StarredFilter::UnstarredOnly;
        let filters = feedback(&state, None, Some("  Rust  "));
        assert_eq!(filters.summary.as_deref(), Some("标题：Rust · 仅未读 · 仅未收藏 · 来源：阅读"));
        assert_eq!(filters.empty_reason, EmptyEntriesReason::NoMatches);

        state.browsing_mut().read_filter = ReadFilter::ReadOnly;
        state.browsing_mut().starred_filter = StarredFilter::StarredOnly;
        state.browsing_mut().selected_feed_urls.push("https://gone.example/feed".into());
        let filters = feedback(&state, None, Some("  "));
        assert_eq!(filters.summary.as_deref(), Some("仅已读 · 仅收藏 · 来源：2 个订阅"));
        assert_eq!(filters.empty_reason, EmptyEntriesReason::NoMatches);
    }

    #[test]
    fn missing_sources_take_precedence_globally_and_are_ignored_on_a_feed_route() {
        let mut state = library();
        state.browsing_mut().selected_feed_urls = vec!["https://gone.example/feed".into()];
        state.archived_count = 2;
        let global = feedback(&state, None, Some("Rust"));
        assert_eq!(global.empty_reason, EmptyEntriesReason::SelectedSourcesGone);
        assert_eq!(global.summary.as_deref(), Some("标题：Rust · 来源：1 个订阅"));

        let single = feedback(&state, Some(7), Some("Rust"));
        assert_eq!(single.empty_reason, EmptyEntriesReason::NoMatches);
        assert_eq!(single.summary.as_deref(), Some("标题：Rust"));
        let single = feedback(&state, Some(7), None);
        assert!(single.summary.is_none());
        assert_eq!(single.empty_reason, EmptyEntriesReason::Archived);
    }

    #[test]
    fn unfiltered_empty_results_explain_archiving_the_route_or_the_library() {
        let state = EntriesPageState::new();
        let empty = feedback(&state, None, None);
        assert!(empty.summary.is_none());
        assert_eq!(empty.empty_reason, EmptyEntriesReason::NoSubscriptions);

        let mut state = library();
        assert_eq!(feedback(&state, None, None).empty_reason, EmptyEntriesReason::NoEntries);
        assert_eq!(feedback(&state, Some(7), None).empty_reason, EmptyEntriesReason::EmptyFeed);
        state.archived_count = 1;
        for months in [0, 12] {
            state.archive_after_months = months;
            let hidden = feedback(&state, Some(7), None);
            assert!(hidden.summary.is_none());
            assert_eq!(hidden.empty_reason, EmptyEntriesReason::Archived);
        }
        state.browsing_mut().show_archived = true;
        let included = feedback(&state, Some(7), None);
        assert!(included.summary.is_none());
        assert_eq!(included.empty_reason, EmptyEntriesReason::EmptyFeed);
    }
}
