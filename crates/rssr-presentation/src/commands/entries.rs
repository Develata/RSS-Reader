use super::UiFailure;
use crate::article_list::QueryCompletion;
use rssr_domain::{
    EntriesWorkspacePatch, EntriesWorkspaceState, EntryQuery, EntrySummary, FeedSummary,
    UserSettings,
};
use std::sync::Arc;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryNotice<'a> {
    Pending,
    Empty,
    Error(&'a str),
    Truncated,
}

impl<'a> DirectoryNotice<'a> {
    pub fn for_read(
        listing: &crate::article_list::reader_directory::ReaderListing,
        current: Option<&'a Result<DirectoryRows, String>>,
    ) -> Option<Self> {
        if listing.is_empty_scope() {
            return Some(Self::Empty);
        }
        match current {
            None => Some(Self::Pending),
            Some(Err(message)) => Some(Self::Error(message)),
            Some(Ok(rows)) if rows.entries.is_empty() => Some(Self::Empty),
            Some(Ok(rows)) if rows.truncated => Some(Self::Truncated),
            Some(Ok(_)) => None,
        }
    }

    pub fn message(self) -> &'a str {
        match self {
            Self::Pending => "正在读取目录…",
            Self::Empty => "此范围内没有文章",
            Self::Error(message) => message,
            Self::Truncated => "仅显示列表返回的文章",
        }
    }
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

/// Restore the page only after a successful list has arrived, so the existing
/// reducer clamps it against the new list. Preserve every other intent's order.
/// Rejected results are dropped without traversing or copying their payload.
pub fn list_completion(
    completion: QueryCompletion,
    intents: impl IntoIterator<Item = EntriesPageIntent>,
) -> impl Iterator<Item = EntriesPageIntent> {
    let reload =
        matches!(completion, QueryCompletion::Reload).then_some(EntriesPageIntent::ReloadEntries);
    let (accepted, return_page) = match completion {
        QueryCompletion::Accept { return_page } => (Some(intents), return_page),
        QueryCompletion::Discard | QueryCompletion::Reload => (None, None),
    };
    reload.into_iter().chain(accepted.into_iter().flatten().flat_map(move |intent| {
        let restore = if matches!(&intent, EntriesPageIntent::SetEntries { .. }) {
            return_page.map(EntriesPageIntent::SetCurrentPage)
        } else {
            None
        };
        [Some(intent), restore].into_iter().flatten()
    }))
}

/// A read-only reader directory receives the same list replies, but cannot
/// publish them to the list, move its page or update its selection.
#[derive(Debug)]
pub struct DirectoryRows {
    pub entries: Arc<Vec<Arc<EntrySummary>>>,
    pub truncated: bool,
}

impl DirectoryRows {
    pub fn from_replies(
        intents: impl IntoIterator<Item = EntriesPageIntent>,
    ) -> Result<Self, String> {
        for intent in intents {
            match intent {
                EntriesPageIntent::SetEntries { entries, truncated, .. } => {
                    return Ok(Self {
                        entries: Arc::new(entries.into_iter().map(Arc::new).collect()),
                        truncated,
                    });
                }
                EntriesPageIntent::ReadFailed(failure) => return Err(failure.message()),
                _ => {}
            }
        }
        Err("无法读取文章目录".into())
    }
}
