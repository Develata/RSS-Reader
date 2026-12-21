use std::{sync::Arc, time::Duration};

use super::{LibraryRereads, Timeout};

pub(crate) fn feedback_delay(tone: &str) -> Duration {
    Duration::from_secs(if matches!(tone, "error" | "unknown") { 6 } else { 3 })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobNotice {
    pub message: String,
    pub tone: String,
}

#[derive(Default)]
pub struct JobNotices {
    current: Option<JobNotice>,
    owner: Option<Arc<()>>,
}

impl JobNotices {
    pub fn current(&self) -> Option<&JobNotice> {
        self.current.as_ref()
    }

    pub fn show(&mut self, message: String, tone: String) -> Timeout {
        let delay = feedback_delay(&tone);
        self.current = Some(JobNotice { message, tone });
        Timeout::new(self.owner.insert(Arc::new(())), delay)
    }

    pub fn dismiss(&mut self) {
        *self = Self::default();
    }

    pub fn elapsed(&mut self, timer: Timeout) {
        if timer.belongs_to(&self.owner) {
            self.dismiss();
        }
    }
}

/// Taken before dispatch and consumed on completion, including failure.
#[derive(Debug)]
pub struct RefreshTicket(Arc<()>);

#[derive(Default)]
pub struct ManualRefresh {
    state: ManualRefreshState,
    owner: Option<Arc<()>>,
}

impl ManualRefresh {
    pub fn state(&self) -> &ManualRefreshState {
        &self.state
    }

    pub fn begin(&mut self) -> Option<RefreshTicket> {
        if self.state.is_refreshing() {
            return None;
        }
        self.state = ManualRefreshState::Refreshing;
        Some(RefreshTicket(Arc::clone(self.owner.insert(Arc::new(())))))
    }

    /// The host supplies the last status in the ordered reply. Even an
    /// unsuccessful batch may have committed some subscriptions.
    pub fn finish(
        &mut self,
        ticket: RefreshTicket,
        last_status: Option<(String, String)>,
        rereads: &mut LibraryRereads,
    ) -> Option<Timeout> {
        if !self.owner.as_ref().is_some_and(|id| Arc::ptr_eq(id, &ticket.0)) {
            return None;
        }
        let (message, tone) =
            last_status.unwrap_or_else(|| ("刷新未返回结果。".into(), "error".into()));
        let delay = feedback_delay(&tone);
        self.state = ManualRefreshState::Finished { message, tone };
        rereads.now();
        Some(Timeout { owner: ticket.0, delay })
    }

    pub fn elapsed(&mut self, timer: Timeout) {
        if timer.belongs_to(&self.owner) {
            *self = Self::default();
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum ManualRefreshState {
    #[default]
    Idle,
    Refreshing,
    Finished {
        message: String,
        /// `info`, `error`, or `unknown` for an outcome that may have happened.
        tone: String,
    },
}

impl ManualRefreshState {
    pub fn is_refreshing(&self) -> bool {
        matches!(self, Self::Refreshing)
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Idle => "",
            Self::Refreshing => "正在刷新订阅…",
            Self::Finished { message, .. } => message,
        }
    }

    pub fn phase(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Refreshing => "refreshing",
            Self::Finished { tone, .. } if tone == "error" => "error",
            Self::Finished { tone, .. } if tone == "unknown" => "unknown",
            Self::Finished { .. } => "finished",
        }
    }
}
