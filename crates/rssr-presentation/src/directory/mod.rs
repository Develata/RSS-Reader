//! Article directory navigation, manual expansion and reset identity.

pub use crate::pagination::page_for_index;

mod articles;
mod controller;
mod navigation;
pub mod window;

pub use articles::{
    EntryCardRef, EntryDirectoryDate, EntryDirectoryMonth, EntryDirectorySource,
    EntryDirectorySourceMonth, EntryGroupNavItem,
};
pub use controller::{Command, DirectoryState, Fact, Kind, Reply};
pub use navigation::{JumpPage, JumpProgress};

use rssr_domain::EntrySummary;
use std::sync::Arc;

/// The ordered directory shared by all pages of the same result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntriesDirectory {
    pub months: Vec<EntryDirectoryMonth>,
    pub sources: Vec<EntryDirectorySource>,
    pub nav_items: Vec<EntryGroupNavItem>,
}

impl EntriesDirectory {
    /// Find the current article without assuming that a grouping or the
    /// virtual window is in storage order. Reject stale row references.
    fn path_for(&self, entries: &[Arc<EntrySummary>], id: i64) -> Option<(usize, &str, &str)> {
        let months = self.months.iter().flat_map(|group| {
            group
                .dates
                .iter()
                .map(move |item| (&group.anchor_id, &item.anchor_id, &item.entry_cards))
        });
        let sources = self.sources.iter().flat_map(|group| {
            group
                .months
                .iter()
                .map(move |item| (&group.anchor_id, &item.anchor_id, &item.entry_cards))
        });
        months.chain(sources).find_map(|(group, item, cards)| {
            let card = cards.iter().find(|card| card.id == id)?;
            (entries.get(card.index)?.id == id).then_some((
                card.index,
                group.as_str(),
                item.as_str(),
            ))
        })
    }

    pub fn article_cards(&self, branch: &str) -> &[EntryCardRef] {
        self.months
            .iter()
            .flat_map(|month| &month.dates)
            .find(|date| date.anchor_id == branch)
            .map(|date| date.entry_cards.as_slice())
            .or_else(|| {
                self.sources
                    .iter()
                    .flat_map(|source| &source.months)
                    .find(|month| month.anchor_id == branch)
                    .map(|month| month.entry_cards.as_slice())
            })
            .unwrap_or_default()
    }

    /// An explicit row takes precedence. Its bounds are checked by the window.
    pub fn reveal_index(
        &self,
        branch: &str,
        index: Option<usize>,
        entry_id: Option<i64>,
    ) -> Option<usize> {
        index.or_else(|| {
            let id = entry_id?;
            self.article_cards(branch).iter().position(|card| card.id == id)
        })
    }
}

/// The part of a page projection that determines directory interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectoryPage {
    pub current_page: u32,
    pub page_size: usize,
    /// One-based inclusive endpoints, both zero for an empty result.
    pub page_start: usize,
    pub page_end: usize,
    pub active_group_anchor: Option<String>,
    pub active_directory_anchor: Option<String>,
    pub directory: Arc<EntriesDirectory>,
}

#[derive(Clone)]
pub struct DirectoryModel {
    pub page: Arc<DirectoryPage>,
    entries: Arc<Vec<Arc<EntrySummary>>>,
    reader_leaf: Option<String>,
}

/// Compare render inputs by snapshot identity so new titles and flags can be displayed.
impl PartialEq for DirectoryModel {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.page, &other.page)
            && Arc::ptr_eq(&self.entries, &other.entries)
            && self.reader_leaf == other.reader_leaf
    }
}

pub struct ResolvedDirectoryArticle<'a> {
    pub entry: &'a Arc<EntrySummary>,
    pub page: u32,
}

impl DirectoryModel {
    pub fn new(page: Arc<DirectoryPage>, entries: Arc<Vec<Arc<EntrySummary>>>) -> Self {
        Self { page, entries, reader_leaf: None }
    }

    pub(crate) fn in_reader(
        directory: Arc<EntriesDirectory>,
        entries: Arc<Vec<Arc<EntrySummary>>>,
        page_size: usize,
        entry_id: i64,
    ) -> Self {
        let path = directory.path_for(&entries, entry_id);
        let current_page = path.map_or(1, |(index, _, _)| page_for_index(index, page_size));
        let range = crate::pagination::page_range(current_page, page_size, entries.len());
        let reader_leaf = path.map(|_| crate::article_list::groups::entry_anchor_id(entry_id));
        let page = Arc::new(DirectoryPage {
            current_page,
            page_size,
            page_start: if range.is_empty() { 0 } else { range.start + 1 },
            page_end: range.end,
            active_group_anchor: path.map(|(_, group, _)| group.to_owned()),
            active_directory_anchor: path.map(|(_, _, item)| item.to_owned()),
            directory,
        });
        Self { page, entries, reader_leaf }
    }

    /// Navigation needs the original index and ID to agree on the latest snapshot.
    pub fn resolve_article(&self, card: &EntryCardRef) -> Option<ResolvedDirectoryArticle<'_>> {
        let entry = self.entries.get(card.index).filter(|entry| entry.id == card.id)?;
        Some(ResolvedDirectoryArticle {
            entry,
            page: page_for_index(card.index, self.page.page_size),
        })
    }

    pub fn reset_identity(&self, context_key: String) -> DirectoryResetIdentity {
        DirectoryResetIdentity {
            context_key,
            page: Arc::clone(&self.page),
            leaf: self.reader_leaf.clone(),
        }
    }
}

/// Equal directory values in the same query and page retain the interaction state.
#[derive(Clone, PartialEq, Eq)]
pub struct DirectoryResetIdentity {
    context_key: String,
    page: Arc<DirectoryPage>,
    leaf: Option<String>,
}

pub fn branch_toggle_label(open: bool, title: &str) -> String {
    let verb = if open { "收起" } else { "展开" };
    format!("{verb}{title}的文章")
}

pub fn read_label(title: &str) -> String {
    format!("阅读文章：{title}")
}

pub fn locate_label(title: &str) -> String {
    format!("定位文章：{title}")
}

pub fn compact_count(subtitle: &str) -> &str {
    subtitle.strip_suffix("篇文章").unwrap_or(subtitle).trim()
}
