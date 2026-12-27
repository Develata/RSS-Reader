//! Query, filter and selection rules for a single visit to the article list.

mod feedback;
pub mod groups;
pub mod labels;
pub mod projection;
pub mod reader_directory;
mod requests;
mod selection;
mod source_draft;

pub use feedback::{EmptyEntriesReason, FilterFeedback};
pub use requests::{BootstrapRequest, ListRequests, QueryCompletion, QueryRequest, QueryRevisions};
pub use selection::{PageChange, PageSelection, Selection};
pub use source_draft::SourceFilterDraft;

use std::collections::BTreeSet;

use rssr_domain::{
    ArchiveFilter, EntriesWorkspacePatch, EntriesWorkspaceState, EntryQuery, EntrySummary,
    FeedSummary, ReadFilter, StarredFilter,
};
use time::OffsetDateTime;

/// The preferences shown by this visit and the settings used to lay out its rows.
#[derive(Clone, Copy)]
pub struct ListContext<'a> {
    pub workspace: &'a EntriesWorkspaceState,
    pub feed_id: Option<i64>,
    pub archive_after_months: u32,
    pub page_size: u32,
}

/// A host samples its archive clock when this value changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryClockTrigger {
    library_revision: u64,
    reload_revision: u64,
    feed_id: Option<i64>,
    search_title: Option<String>,
    show_archived: bool,
    read_filter: ReadFilter,
    starred_filter: StarredFilter,
    selected_feed_urls: Vec<String>,
    archive_after_months: u32,
}

/// Preserve the submitted title, including its whitespace, unless it is entirely blank.
pub fn query_title(title: String) -> Option<String> {
    (!title.trim().is_empty()).then_some(title)
}

impl ListContext<'_> {
    /// Freeze IDs at the point of leaving the list. A feed page overrides
    /// workspace preferences. A stale selection must never expand to all feeds.
    pub fn reader_feeds(&self, feeds: &[FeedSummary]) -> Option<Vec<i64>> {
        if let Some(id) = self.feed_id {
            return Some(vec![id]);
        }
        let prefs = self.workspace;
        if prefs.selected_feed_urls.is_empty() {
            None
        } else {
            let selected: BTreeSet<_> =
                prefs.selected_feed_urls.iter().map(String::as_str).collect();
            Some(
                feeds
                    .iter()
                    .filter(|feed| selected.contains(feed.url.as_str()))
                    .map(|feed| feed.id)
                    .collect(),
            )
        }
    }

    pub fn query(
        &self,
        feeds: &[FeedSummary],
        search_title: Option<String>,
        now: OffsetDateTime,
    ) -> EntryQuery {
        let prefs = self.workspace;
        let feed_ids = if self.feed_id.is_some() { None } else { self.reader_feeds(feeds) };
        EntryQuery {
            feed_id: self.feed_id,
            feed_ids,
            read_filter: prefs.read_filter,
            starred_filter: prefs.starred_filter,
            archive_filter: if prefs.show_archived {
                ArchiveFilter::All
            } else {
                ArchiveFilter::exclude_archived(now, self.archive_after_months)
            },
            search_title: search_title.and_then(query_title),
            limit: None,
        }
    }

    pub fn clock_trigger(
        &self,
        search_title: Option<String>,
        library_revision: u64,
        reload_revision: u64,
    ) -> QueryClockTrigger {
        QueryClockTrigger {
            library_revision,
            reload_revision,
            feed_id: self.feed_id,
            search_title: search_title.and_then(query_title),
            show_archived: self.workspace.show_archived,
            read_filter: self.workspace.read_filter,
            starred_filter: self.workspace.starred_filter,
            selected_feed_urls: self.workspace.selected_feed_urls.clone(),
            archive_after_months: self.archive_after_months,
        }
    }

    /// Also used by the directory and the host's data-position-key attribute.
    pub fn position_key(&self, search: Option<&str>) -> String {
        let prefs = self.workspace;
        format!(
            "list:{:?}:{:?}:{:?}:{:?}:{}:{}:{}:{:?}:{:?}",
            self.feed_id,
            prefs.read_filter,
            prefs.starred_filter,
            prefs.grouping_mode,
            prefs.show_archived,
            self.archive_after_months,
            self.page_size,
            prefs.selected_feed_urls,
            search.unwrap_or_default().trim()
        )
    }
}

/// A filter click assigns only the fields it changes. Only Clear also edits the shell's title.
pub enum FilterAction {
    ToggleRead { displayed: ReadFilter, option: ReadFilter },
    ToggleStarred { displayed: StarredFilter, option: StarredFilter },
    Clear,
}

pub struct FilterEdit {
    pub search_title: Option<String>,
    pub workspace: EntriesWorkspacePatch,
}

impl FilterAction {
    pub fn edit(self) -> FilterEdit {
        let workspace = match self {
            Self::ToggleRead { displayed, option } => EntriesWorkspacePatch {
                read_filter: Some(if option == displayed { ReadFilter::All } else { option }),
                ..Default::default()
            },
            Self::ToggleStarred { displayed, option } => EntriesWorkspacePatch {
                starred_filter: Some(if option == displayed { StarredFilter::All } else { option }),
                ..Default::default()
            },
            Self::Clear => {
                return FilterEdit {
                    search_title: Some(String::new()),
                    workspace: EntriesWorkspacePatch::clear_filters(),
                };
            }
        };
        FilterEdit { search_title: None, workspace }
    }
}

pub fn matches_current_filters(
    read_filter: ReadFilter,
    starred_filter: StarredFilter,
    entry: &EntrySummary,
) -> bool {
    let matches_read = match read_filter {
        ReadFilter::All => true,
        ReadFilter::UnreadOnly => !entry.is_read,
        ReadFilter::ReadOnly => entry.is_read,
    };
    let matches_starred = match starred_filter {
        StarredFilter::All => true,
        StarredFilter::StarredOnly => entry.is_starred,
        StarredFilter::UnstarredOnly => !entry.is_starred,
    };

    matches_read && matches_starred
}
