//! Display the scope of the list's actual query, including an empty set of source IDs.

use std::borrow::Cow;

use rssr_domain::{ArchiveFilter, EntryQuery, FeedSummary, ReadFilter, StarredFilter};

use super::state::EntriesPageState;

pub(super) struct FilterFeedback {
    pub(super) summary: Option<String>,
    pub(super) empty_reason: EmptyEntriesReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmptyEntriesReason {
    SelectedSourcesGone,
    NoMatches,
    Archived,
    EmptyFeed,
    NoSubscriptions,
    NoEntries,
}

impl EmptyEntriesReason {
    pub(super) fn message(self) -> &'static str {
        match self {
            Self::SelectedSourcesGone => "所选来源都已删除，可清除筛选后查看全部文章。",
            Self::NoMatches => "当前筛选没有匹配的文章，可清除筛选后查看。",
            Self::Archived => "当前结果中的文章都已归档，勾选“显示已归档文章”即可查看。",
            Self::EmptyFeed => "这个订阅还没有文章，可刷新订阅获取内容。",
            Self::NoSubscriptions => "还没有订阅，前往订阅页添加订阅并刷新。",
            Self::NoEntries => "暂无文章，可刷新订阅获取内容。",
        }
    }
}

impl FilterFeedback {
    pub(super) fn from_query(query: &EntryQuery, state: &EntriesPageState) -> Self {
        let summary = filter_summary(query, &state.feeds, state.selected_feed_urls.len());
        let empty_reason = if matches!(query.feed_ids.as_deref(), Some([])) {
            EmptyEntriesReason::SelectedSourcesGone
        } else if summary.is_some() {
            EmptyEntriesReason::NoMatches
        } else if state.archived_count > 0
            && matches!(
                query.archive_filter,
                ArchiveFilter::ExcludeManual | ArchiveFilter::ExcludeArchived { .. }
            )
        {
            EmptyEntriesReason::Archived
        } else if query.feed_id.is_some() {
            EmptyEntriesReason::EmptyFeed
        } else if state.feeds.is_empty() {
            EmptyEntriesReason::NoSubscriptions
        } else {
            EmptyEntriesReason::NoEntries
        };
        Self { summary, empty_reason }
    }
}

fn filter_summary(
    query: &EntryQuery,
    feeds: &[FeedSummary],
    selected_count: usize,
) -> Option<String> {
    let mut parts: Vec<Cow<'_, str>> = Vec::new();
    if let Some(title) = query.search_title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(format!("标题：{title}").into());
    }
    match query.read_filter {
        ReadFilter::UnreadOnly => parts.push("仅未读".into()),
        ReadFilter::ReadOnly => parts.push("仅已读".into()),
        ReadFilter::All => {}
    }
    match query.starred_filter {
        StarredFilter::StarredOnly => parts.push("仅收藏".into()),
        StarredFilter::UnstarredOnly => parts.push("仅未收藏".into()),
        StarredFilter::All => {}
    }
    if let Some(ids) = &query.feed_ids {
        let named_feed = match (selected_count, ids.first()) {
            (1, Some(id)) => feeds.iter().find(|feed| feed.id == *id),
            _ => None,
        };
        parts.push(
            match named_feed {
                Some(feed) => format!("来源：{}", feed.title),
                None => format!("来源：{selected_count} 个订阅"),
            }
            .into(),
        );
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use time::OffsetDateTime;

    fn library() -> EntriesPageState {
        let mut state = EntriesPageState::new();
        state.feeds = Arc::new(vec![FeedSummary {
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
        let query = state.entry_query(feed, title.map(str::to_owned), OffsetDateTime::UNIX_EPOCH);
        FilterFeedback::from_query(&query, state)
    }

    #[test]
    fn summary_uses_the_query_facets_and_the_original_number_of_selected_sources() {
        let mut state = library();
        state.selected_feed_urls.push(state.feeds[0].url.clone());
        state.read_filter = ReadFilter::UnreadOnly;
        state.starred_filter = StarredFilter::UnstarredOnly;
        let filters = feedback(&state, None, Some("  Rust  "));
        assert_eq!(filters.summary.as_deref(), Some("标题：Rust · 仅未读 · 仅未收藏 · 来源：阅读"));
        assert_eq!(filters.empty_reason, EmptyEntriesReason::NoMatches);

        state.read_filter = ReadFilter::ReadOnly;
        state.starred_filter = StarredFilter::StarredOnly;
        state.selected_feed_urls.push("https://gone.example/feed".into());
        let filters = feedback(&state, None, Some("  "));
        assert_eq!(filters.summary.as_deref(), Some("仅已读 · 仅收藏 · 来源：2 个订阅"));
        assert_eq!(filters.empty_reason, EmptyEntriesReason::NoMatches);
    }

    #[test]
    fn missing_sources_take_precedence_globally_and_are_ignored_on_a_feed_route() {
        let mut state = library();
        state.selected_feed_urls = vec!["https://gone.example/feed".into()];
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
        state.show_archived = true;
        let included = feedback(&state, Some(7), None);
        assert!(included.summary.is_none());
        assert_eq!(included.empty_reason, EmptyEntriesReason::EmptyFeed);
    }
}
