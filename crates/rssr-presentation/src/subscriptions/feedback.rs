//! Only the operation that still owns a prompt may withdraw it. A timer
//! belongs to the version of the message it observed, even for identical text.
use super::RefreshFeedback;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedPrompt {
    Discovery,
    Confirmation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedFeedback {
    prompt: Option<FeedPrompt>,
    pub revision: u64,
    pub message: String,
    pub tone: String,
}

impl Default for FeedFeedback {
    fn default() -> Self {
        Self { prompt: None, revision: 0, message: String::new(), tone: "info".into() }
    }
}

impl FeedFeedback {
    pub fn set_status(&mut self, message: impl Into<String>, tone: impl Into<String>) {
        self.prompt = None;
        self.message = message.into();
        self.tone = tone.into();
    }

    /// A fresh receipt must supersede an earlier timer even when its text is identical.
    pub fn publish_status(&mut self, message: impl Into<String>, tone: impl Into<String>) {
        self.revision = self.revision.wrapping_add(1);
        self.set_status(message, tone);
    }

    pub fn show_prompt(&mut self, prompt: FeedPrompt, message: impl Into<String>) {
        self.set_status(message, "info");
        self.prompt = Some(prompt);
    }

    pub fn dismiss_prompt(&mut self, prompt: FeedPrompt) {
        if self.prompt == Some(prompt) {
            self.prompt = None;
            self.message.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn refresh_timer(&self) -> RefreshFeedback {
        RefreshFeedback::capture(self.revision, &self.message, &self.tone)
    }

    pub fn expire_refresh(&mut self, timer: &RefreshFeedback) {
        if self.prompt.is_none() && timer.matches(self.revision, &self.message) {
            self.message.clear();
        }
    }
}
