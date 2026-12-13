use rssr_domain::FeedSummary;
use rssr_presentation::subscriptions::{Discovery, FeedEditState, exchange::Exchange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FeedPrompt {
    Discovery,
    Confirmation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FeedsPageState {
    pub(super) edit: FeedEditState,
    pub(crate) unread_count: u64,
    pub(crate) archived_count: u64,
    pub(crate) discovery: Discovery<rssr_application::FeedDiscoveryCandidate>,
    pub(crate) exchange: Exchange,
    pub(crate) feeds: Vec<FeedSummary>,
    pub(crate) feed_count: u64,
    pub(crate) entry_count: u64,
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

    /// A fresh receipt must supersede an earlier timer even when its text is identical.
    pub(super) fn publish_status(&mut self, message: impl Into<String>, tone: impl Into<String>) {
        self.status_revision = self.status_revision.wrapping_add(1);
        self.set_status(message, tone);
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
            discovery: Discovery::default(),
            exchange: Exchange::default(),
            feeds: Vec::new(),
            feed_count: 0,
            entry_count: 0,
            status_prompt: None,
            status_revision: 0,
            status: String::new(),
            status_tone: "info".to_string(),
            reload_tick: 0,
        }
    }
}
