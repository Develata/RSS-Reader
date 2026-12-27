use std::time::Duration;

use rssr_domain::FeedSummary;
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshState {
    Never,
    Attempted,
    Success,
    Failed,
}

impl RefreshState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Attempted => "attempted",
            Self::Success => "success",
            Self::Failed => "failed",
        }
    }
}

/// The text label and split rendering must refer to the same attempts.
pub struct RefreshTimes {
    pub attempt: Option<String>,
    pub success: Option<String>,
}

impl RefreshTimes {
    pub const ATTEMPT: &'static str = "最近尝试：";
    pub const SUCCESS: &'static str = "最近成功：";
    pub const NEVER: &'static str = "尚未刷新";

    pub fn label(&self) -> String {
        match (&self.attempt, &self.success) {
            (Some(at), Some(ok)) => format!("{}{at} · {}{ok}", Self::ATTEMPT, Self::SUCCESS),
            (Some(at), None) => format!("{}{at}", Self::ATTEMPT),
            (None, Some(ok)) => format!("{}{ok}", Self::SUCCESS),
            (None, None) => Self::NEVER.into(),
        }
    }
}

/// The card and refresh button share one local-time label.
#[derive(Debug, PartialEq, Eq)]
pub struct RefreshSummary {
    pub state: RefreshState,
    pub label: String,
}

impl RefreshSummary {
    pub fn for_feed(
        feed: &FeedSummary,
        format_local: impl Fn(OffsetDateTime) -> Option<String>,
    ) -> Self {
        Self::with_times(feed, format_local).0
    }

    pub fn with_times(
        feed: &FeedSummary,
        format_local: impl Fn(OffsetDateTime) -> Option<String>,
    ) -> (Self, RefreshTimes) {
        let success = feed.last_success_at;
        let attempt = feed.last_fetched_at.filter(|time| success.is_none_or(|last| *time > last));
        let state = if feed.fetch_error.is_some() {
            RefreshState::Failed
        } else if attempt.is_some() {
            RefreshState::Attempted
        } else if success.is_some() {
            RefreshState::Success
        } else {
            RefreshState::Never
        };
        let local = |time| format_local(time).unwrap_or_else(|| "未知".into());
        let times = RefreshTimes { attempt: attempt.map(local), success: success.map(local) };
        (Self { state, label: times.label() }, times)
    }
}

/// Capture the displayed status after dispatching a single feed's entire
/// reply. The host schedules the timer and checks the originating page again.
#[derive(Debug, Clone)]
pub struct RefreshFeedback {
    revision: u64,
    message: String,
    pub delay: Duration,
}

impl RefreshFeedback {
    pub fn capture(revision: u64, message: &str, tone: &str) -> Self {
        Self { revision, message: message.to_owned(), delay: crate::shell::feedback_delay(tone) }
    }

    pub fn matches(&self, current_revision: u64, current_message: &str) -> bool {
        self.revision == current_revision && self.message == current_message
    }
}
