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
        let label = match (attempt, success) {
            (Some(at), Some(ok)) => format!("最近尝试：{} · 最近成功：{}", local(at), local(ok)),
            (Some(at), None) => format!("最近尝试：{}", local(at)),
            (None, Some(ok)) => format!("最近成功：{}", local(ok)),
            (None, None) => "尚未刷新".into(),
        };
        Self { state, label }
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
        Self {
            revision,
            message: message.to_owned(),
            delay: Duration::from_secs(if matches!(tone, "error" | "unknown") { 6 } else { 3 }),
        }
    }

    pub fn matches(&self, current_revision: u64, current_message: &str) -> bool {
        self.revision == current_revision && self.message == current_message
    }
}
