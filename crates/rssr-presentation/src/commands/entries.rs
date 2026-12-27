use super::UiFailure;
use rssr_domain::{
    EntriesWorkspacePatch, EntriesWorkspaceState, EntryQuery, EntrySummary, FeedSummary,
    UserSettings,
};

#[derive(Debug, Clone)]
pub enum EntriesCommand {
    ApplySelection {
        request: rssr_domain::EntryBatchRequest,
    },
    Bootstrap {
        load_preferences: bool,
        load_feeds: bool,
    },
    /// The page's read-only refresh (C4b item 2): its preferences and subscriptions again.
    Reread,
    LoadEntries {
        query: EntryQuery,
    },
    /// The page opened this subscription: remember it for the startup view.
    RememberOpenedFeed {
        feed_id: i64,
    },
    SetRead {
        entry_id: i64,
        entry_title: String,
        read: bool,
    },
    SetStarred {
        entry_id: i64,
        entry_title: String,
        starred: bool,
    },
    SaveBrowsingPreferences {
        patch: EntriesWorkspacePatch,
    },
}

#[derive(Debug, Clone)]
pub enum EntriesPageIntent {
    ToggleSelected(i64),
    TogglePageSelection,
    ToggleSelectionMode,
    /// The host observed a change to the opened subscription or search text after mounting.
    SearchScopeChanged,
    ReloadEntries,
    EntryWriteFinished(i64),
    SelectionApplied {
        ids: Vec<i64>,
        action: rssr_domain::EntryBatchAction,
        count: u64,
    },
    CancelBulk,
    BulkFailed(UiFailure),

    ApplyLoadedSettings(UserSettings),
    ApplyLoadedWorkspaceState(EntriesWorkspaceState),
    PreferencesLoaded,
    PreferencesUnavailable(UiFailure),
    /// The read-only refresh's preferences (C4b item 2): the settings apply; the browsing
    /// preferences only where the page has none of its own unsaved.
    PreferencesReread {
        settings: UserSettings,
        workspace: EntriesWorkspaceState,
    },
    /// The read-only refresh's read failed.
    PreferencesRereadFailed(UiFailure),
    /// The browsing preferences were saved.
    WorkspaceSaved(EntriesWorkspaceState),
    /// A save of the preferences ended with an unknown outcome: what the library holds is not
    /// known until a read tells again.
    WorkspaceSaveUnknown,
    /// A read of the preferences and subscriptions was issued / the latest one answered.
    BootstrapStarted,
    BootstrapFinished,
    SetFeeds(Vec<FeedSummary>),
    /// 列表查询已发出 / 最新一代查询的结果已落地（成功或失败）。
    EntriesQueryStarted,
    EntriesQueryFinished,
    SetEntries {
        entries: Vec<EntrySummary>,
        archived_count: usize,
        /// More entries matched than the list returns (`rssr_application::MAX_LISTED_ENTRIES`).
        truncated: bool,
    },
    PatchEntryFlags {
        entry_id: i64,
        is_read: Option<bool>,
        is_starred: Option<bool>,
    },
    SetStatus {
        message: String,
        tone: String,
    },
    /// A backend call failed (C4b item 1): a write's failure, kept over later list reads.
    Failed(UiFailure),
    /// A read failed (the list, the subscriptions): the next read replaces it.
    ReadFailed(UiFailure),
    EditWorkspace(EntriesWorkspacePatch),
    SetCurrentPage(u32),
    GoToNextPage,
    GoToPreviousPage,
}

impl EntriesPageIntent {
    /// State patches do not produce notices. A receipt's existing error class/tone
    /// survives navigation, including an uncertain outcome which must not be retried.
    pub fn into_detached_notice(self) -> Option<(String, String)> {
        if let Some(failure) = self.failure() {
            return Some((failure.message(), failure.tone().to_owned()));
        }
        match self {
            EntriesPageIntent::SetStatus { message, tone } => Some((message, tone)),
            EntriesPageIntent::SelectionApplied { action, count, .. } => Some((
                crate::article_writes::selection_applied_message(action, count),
                "success".to_owned(),
            )),
            _ => None,
        }
    }

    pub fn changes_read(&self) -> bool {
        matches!(self, Self::PatchEntryFlags { is_read: Some(_), .. })
    }

    pub fn applied_batch(&self) -> bool {
        matches!(self, Self::SelectionApplied { .. })
    }

    /// The backend failure this intent carries.
    pub fn failure(&self) -> Option<&UiFailure> {
        match self {
            Self::BulkFailed(failure)
            | Self::PreferencesUnavailable(failure)
            | Self::PreferencesRereadFailed(failure)
            | Self::Failed(failure)
            | Self::ReadFailed(failure) => Some(failure),
            _ => None,
        }
    }
}
