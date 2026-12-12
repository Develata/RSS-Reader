use super::edit_state::FeedEditState;
use rssr_domain::FeedSummary;

/// Instructions that stop applying when the corresponding interaction ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FeedPrompt {
    Discovery,
    Remove,
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConfigImportState {
    Idle,
    Confirming,
    Importing,
}

impl ConfigImportState {
    pub(super) fn cancel_confirmation(&mut self) {
        if *self == Self::Confirming {
            *self = Self::Idle;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FeedsPageState {
    pub(super) edit: FeedEditState,
    pub(crate) unread_count: u64,
    pub(crate) archived_count: u64,
    pub(crate) feed_candidates: Option<(url::Url, Vec<rssr_application::FeedDiscoveryCandidate>)>,
    pub(crate) feed_url: String,
    pub(crate) adding_feed_url: Option<String>,
    /// The latest add's operation token: only its results apply (C4b item 3).
    pub(crate) add_token: u64,
    pub(crate) config_text: String,
    pub(crate) opml_text: String,
    pub(super) config_import: ConfigImportState,
    pub(crate) pending_delete_feed: Option<i64>,
    /// A confirmed delete cannot be cancelled or submitted a second time.
    pub(crate) removing_feed: Option<i64>,
    pub(crate) feeds: Vec<FeedSummary>,
    pub(crate) feed_count: u64,
    pub(crate) entry_count: u64,
    /// The configuration the shown snapshot reflects; an import expects it.
    pub(crate) fingerprint: Option<rssr_domain::ConfigFingerprint>,
    status_prompt: Option<FeedPrompt>,
    pub(crate) status_revision: u64,
    pub(crate) status: String,
    pub(crate) status_tone: String,
    pub(crate) reload_tick: u64,
}

impl FeedsPageState {
    pub(super) fn set_status(&mut self, message: impl Into<String>, tone: impl Into<String>) {
        self.status_prompt = None;
        self.status = message.into();
        self.status_tone = tone.into();
    }

    pub(super) fn show_prompt(&mut self, prompt: FeedPrompt, message: impl Into<String>) {
        self.set_status(message, "info");
        self.status_prompt = Some(prompt);
    }

    pub(super) fn dismiss_prompt(&mut self, prompt: FeedPrompt) {
        if self.status_prompt == Some(prompt) {
            self.status_prompt = None;
            self.status.clear();
            self.status_revision = self.status_revision.wrapping_add(1);
        }
    }

    pub(crate) fn new() -> Self {
        Self {
            edit: FeedEditState::new(),
            unread_count: 0,
            archived_count: 0,
            feed_candidates: None,
            feed_url: String::new(),
            adding_feed_url: None,
            add_token: 0,
            config_text: String::new(),
            opml_text: String::new(),
            config_import: ConfigImportState::Idle,
            pending_delete_feed: None,
            removing_feed: None,
            feeds: Vec::new(),
            feed_count: 0,
            entry_count: 0,
            fingerprint: None,
            status_prompt: None,
            status_revision: 0,
            status: String::new(),
            status_tone: "info".to_string(),
            reload_tick: 0,
        }
    }
}
