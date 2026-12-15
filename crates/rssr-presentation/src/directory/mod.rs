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
}

/// Compare render inputs by snapshot identity so new titles and flags can be displayed.
impl PartialEq for DirectoryModel {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.page, &other.page) && Arc::ptr_eq(&self.entries, &other.entries)
    }
}

pub struct ResolvedDirectoryArticle<'a> {
    pub entry: &'a Arc<EntrySummary>,
    pub page: u32,
}

impl DirectoryModel {
    pub fn new(page: Arc<DirectoryPage>, entries: Arc<Vec<Arc<EntrySummary>>>) -> Self {
        Self { page, entries }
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
        DirectoryResetIdentity { context_key, page: Arc::clone(&self.page) }
    }
}

/// Equal directory values in the same query and page retain the interaction state.
#[derive(Clone, PartialEq, Eq)]
pub struct DirectoryResetIdentity {
    context_key: String,
    page: Arc<DirectoryPage>,
}

pub fn branch_toggle_label(open: bool, title: &str) -> String {
    let verb = if open { "收起" } else { "展开" };
    format!("{verb}{title}的文章")
}

pub fn locate_label(title: &str) -> String {
    format!("定位文章：{title}")
}

pub fn compact_count(subtitle: &str) -> &str {
    subtitle.strip_suffix("篇文章").unwrap_or(subtitle).trim()
}
