use rssr_domain::{
    EntriesWorkspacePatch, EntriesWorkspaceState, EntrySummary, FeedSummary, ReadFilter,
    StarredFilter, UserSettings,
};

use crate::ui::failure::UiFailure;

#[derive(Debug, Clone)]
pub(crate) enum EntriesPageIntent {
    ToggleSelected(i64),
    TogglePageSelection,
    /// The host observed a change to the opened subscription or search text after mounting.
    SearchScopeChanged,
    ReloadEntries,
    EntryWriteStarted(i64),
    EntryWriteFinished(i64),
    SelectionApplied {
        ids: Vec<i64>,
        action: rssr_domain::EntryBatchAction,
        count: u64,
    },
    BeginBulk {
        writing: bool,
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
    /// A save of the browsing preferences was sent / ended (saved or not).
    WorkspaceSaveStarted,
    WorkspaceSaveEnded,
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
    pub(super) fn set_read_filter(value: ReadFilter) -> Self {
        Self::EditWorkspace(EntriesWorkspacePatch {
            read_filter: Some(value),
            ..Default::default()
        })
    }

    pub(super) fn set_starred_filter(value: StarredFilter) -> Self {
        Self::EditWorkspace(EntriesWorkspacePatch {
            starred_filter: Some(value),
            ..Default::default()
        })
    }

    pub(super) fn toggle_read_filter(displayed: ReadFilter, option: ReadFilter) -> Self {
        Self::set_read_filter(if option == displayed { ReadFilter::All } else { option })
    }

    pub(super) fn toggle_starred_filter(displayed: StarredFilter, option: StarredFilter) -> Self {
        Self::set_starred_filter(if option == displayed { StarredFilter::All } else { option })
    }

    /// The backend failure this intent carries.
    pub(crate) fn failure(&self) -> Option<&UiFailure> {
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
