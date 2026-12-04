use serde::{Deserialize, Serialize};

use crate::entry::{ReadFilter, StarredFilter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryGroupingPreference {
    #[default]
    Time,
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntriesWorkspaceState {
    pub grouping_mode: EntryGroupingPreference,
    pub show_archived: bool,
    pub read_filter: ReadFilter,
    pub starred_filter: StarredFilter,
    pub selected_feed_urls: Vec<String>,
}

impl Default for EntriesWorkspaceState {
    fn default() -> Self {
        Self {
            grouping_mode: EntryGroupingPreference::Time,
            show_archived: false,
            read_filter: ReadFilter::All,
            starred_filter: StarredFilter::All,
            selected_feed_urls: Vec::new(),
        }
    }
}

/// Explicit assignments made by one browsing action. An omitted field has no effect.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntriesWorkspacePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grouping_mode: Option<EntryGroupingPreference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_archived: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_filter: Option<ReadFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starred_filter: Option<StarredFilter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_feed_urls: Option<Vec<String>>,
}

impl EntriesWorkspacePatch {
    pub fn clear_filters() -> Self {
        Self {
            read_filter: Some(ReadFilter::All),
            starred_filter: Some(StarredFilter::All),
            selected_feed_urls: Some(Vec::new()),
            ..Self::default()
        }
    }

    /// Combine queued actions in the order the user made them.
    pub fn followed_by(self, next: Self) -> Self {
        Self {
            grouping_mode: next.grouping_mode.or(self.grouping_mode),
            show_archived: next.show_archived.or(self.show_archived),
            read_filter: next.read_filter.or(self.read_filter),
            starred_filter: next.starred_filter.or(self.starred_filter),
            selected_feed_urls: next.selected_feed_urls.or(self.selected_feed_urls),
        }
    }

    pub fn apply_to(self, state: &mut EntriesWorkspaceState) {
        if let Some(value) = self.grouping_mode {
            state.grouping_mode = value;
        }
        if let Some(value) = self.show_archived {
            state.show_archived = value;
        }
        if let Some(value) = self.read_filter {
            state.read_filter = value;
        }
        if let Some(value) = self.starred_filter {
            state.starred_filter = value;
        }
        if let Some(value) = self.selected_feed_urls {
            state.selected_feed_urls = value;
        }
    }
}

impl From<EntriesWorkspaceState> for EntriesWorkspacePatch {
    fn from(state: EntriesWorkspaceState) -> Self {
        Self {
            grouping_mode: Some(state.grouping_mode),
            show_archived: Some(state.show_archived),
            read_filter: Some(state.read_filter),
            starred_filter: Some(state.starred_filter),
            selected_feed_urls: Some(state.selected_feed_urls),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppStateSnapshot {
    pub last_opened_feed_id: Option<i64>,
    pub entries_workspace: EntriesWorkspaceState,
}

/// Result of a mutation evaluated against one committed library snapshot.
pub struct AppStateUpdate {
    pub snapshot: AppStateSnapshot,
    pub changed: bool,
}

impl AppStateSnapshot {
    pub fn updated(&self, mutate: impl FnOnce(&mut Self)) -> AppStateUpdate {
        let mut snapshot = self.clone();
        mutate(&mut snapshot);
        AppStateUpdate { changed: snapshot != *self, snapshot }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_choices_commute_and_repeated_assignments_are_idempotent() {
        let read = EntriesWorkspacePatch {
            read_filter: Some(ReadFilter::UnreadOnly),
            ..Default::default()
        };
        let archive = EntriesWorkspacePatch { show_archived: Some(true), ..Default::default() };
        let combined = read.clone().followed_by(archive.clone());
        assert_eq!(combined, archive.followed_by(read));
        let mut state = EntriesWorkspaceState::default();
        combined.clone().apply_to(&mut state);
        let first = state.clone();
        combined.apply_to(&mut state);
        assert_eq!(state, first);
        assert_eq!(state.read_filter, ReadFilter::UnreadOnly);
        assert!(state.show_archived);
    }

    #[test]
    fn clear_overrides_waiting_filters_including_explicit_empty_sources() {
        let all = EntriesWorkspaceState {
            grouping_mode: EntryGroupingPreference::Source,
            show_archived: true,
            read_filter: ReadFilter::ReadOnly,
            starred_filter: StarredFilter::StarredOnly,
            selected_feed_urls: vec!["old".into()],
        };
        let mut state = EntriesWorkspaceState::default();
        EntriesWorkspacePatch::from(all)
            .followed_by(EntriesWorkspacePatch::clear_filters())
            .apply_to(&mut state);
        assert_eq!(
            state,
            EntriesWorkspaceState {
                grouping_mode: EntryGroupingPreference::Source,
                show_archived: true,
                ..Default::default()
            }
        );
    }
}
