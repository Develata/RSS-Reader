use super::UiFailure;
use rssr_domain::FeedSummary;

#[derive(Debug, Clone)]
pub enum FeedsCommand {
    LoadEdit {
        feed_id: i64,
        generation: u64,
    },
    SaveEdit {
        edit: rssr_domain::FeedEditRequest,
        generation: u64,
    },
    LoadSnapshot,
    /// `token`: the page's operation it answers (C4b item 3); its results carry it back.
    AddFeed {
        raw_url: String,
        fallback_site_url: Option<url::Url>,
        token: u64,
    },
    RefreshFeed {
        feed_id: i64,
        feed_title: String,
    },
    Exchange(crate::subscriptions::exchange::Submission),
}

#[derive(Debug, Clone)]
pub struct FeedsPageSnapshot {
    pub unread_count: u64,
    pub archived_count: u64,
    pub feeds: Vec<FeedSummary>,
    pub feed_count: u64,
    pub entry_count: u64,
    pub fingerprint: rssr_domain::ConfigFingerprint,
}

#[derive(Debug, Clone)]
pub enum FeedsPageIntent {
    EditRequested(i64),
    EditLoaded {
        feed_id: i64,
        generation: u64,
        result: Result<rssr_domain::FeedEditDetails, UiFailure>,
    },
    EditTitleChanged(String),
    EditUrlChanged(String),
    EditClosed,
    EditSaveRequested,
    EditSaved {
        feed_id: i64,
        generation: u64,
        result: Result<(), UiFailure>,
    },
    FeedCandidates {
        token: u64,
        page_url: url::Url,
        candidates: Vec<rssr_application::FeedDiscoveryCandidate>,
    },
    SelectFeedCandidate(usize),
    CancelFeedCandidates,

    ClearRefreshStatus(crate::subscriptions::RefreshFeedback),
    LoadRequested,
    FeedUrlChanged(String),
    ConfigTextChanged(String),
    OpmlTextChanged(String),
    AddFeedRequested,
    /// The add `token` named ended (C4b item 3: only that operation's gate and draft).
    AddFeedFinished {
        token: u64,
        saved: bool,
    },
    RefreshAllRequested,
    RefreshFeedRequested {
        feed_id: i64,
        feed_title: String,
    },
    RemoveFeedRequested {
        revision: rssr_domain::FeedRevision,
        feed_id: i64,
        feed_title: String,
    },
    CancelRemoveFeed(i64),
    ExportConfigRequested,
    ImportConfigRequested,
    ExportOpmlRequested,
    ImportOpmlRequested,
    SnapshotLoaded(Result<FeedsPageSnapshot, UiFailure>),
    ConfigTextExported(String),
    OpmlTextExported(String),
    SetStatus {
        message: String,
        tone: String,
    },
    /// A backend call failed (C4b item 1).
    Failed(UiFailure),
    BumpReload,
    /// 配置包替换了持久化设置；由 session 写入全局 `ThemeController`，订阅页状态不变。
    SettingsReplaced(rssr_domain::UserSettings),
}

impl FeedsPageIntent {
    /// The backend failure this intent carries.
    pub fn failure(&self) -> Option<&UiFailure> {
        match self {
            Self::SnapshotLoaded(Err(failure))
            | Self::Failed(failure)
            | Self::EditLoaded { result: Err(failure), .. }
            | Self::EditSaved { result: Err(failure), .. } => Some(failure),
            _ => None,
        }
    }
}
