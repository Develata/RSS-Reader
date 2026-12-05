//! Display the scope of the list's actual query, including an empty set of source IDs.

use std::borrow::Cow;

use rssr_domain::{ArchiveFilter, EntryQuery, FeedSummary, ReadFilter, StarredFilter};

pub struct FilterFeedback {
    pub summary: Option<String>,
    pub empty_reason: EmptyEntriesReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyEntriesReason {
    SelectedSourcesGone,
    NoMatches,
    Archived,
    EmptyFeed,
    NoSubscriptions,
    NoEntries,
}

impl EmptyEntriesReason {
    pub fn message(self) -> &'static str {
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
    pub fn from_query(
        query: &EntryQuery,
        feeds: &[FeedSummary],
        selected_count: usize,
        archived_count: usize,
    ) -> Self {
        let summary = filter_summary(query, feeds, selected_count);
        let empty_reason = if matches!(query.feed_ids.as_deref(), Some([])) {
            EmptyEntriesReason::SelectedSourcesGone
        } else if summary.is_some() {
            EmptyEntriesReason::NoMatches
        } else if archived_count > 0
            && matches!(
                query.archive_filter,
                ArchiveFilter::ExcludeManual | ArchiveFilter::ExcludeArchived { .. }
            )
        {
            EmptyEntriesReason::Archived
        } else if query.feed_id.is_some() {
            EmptyEntriesReason::EmptyFeed
        } else if feeds.is_empty() {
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
