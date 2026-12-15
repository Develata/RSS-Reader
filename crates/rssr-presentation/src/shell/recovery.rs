//! Combine failures after the host translates its backend error codes.
//! Storage and navigation stay with the host.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    Failed,
    Unknown,
    /// The session ended, possibly after the server accepted the job.
    SignIn {
        unknown: bool,
    },
    Reload,
}

impl Recovery {
    pub fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown | Self::SignIn { unknown: true })
    }
}

/// Once raised, sign-in outranks reload for the rest of the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppRecovery {
    Reload,
    SignIn,
}

/// Wording for the web host. A blocked draft needs a separate explicit action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebRecoveryPrompt {
    pub message: &'static str,
    pub action: &'static str,
    pub draft_blocked: bool,
}

impl AppRecovery {
    pub fn web_prompt(self, failed_to_keep: Option<Self>) -> WebRecoveryPrompt {
        let draft_blocked = self.draft_blocked(failed_to_keep);
        let (message, action) = match (self, draft_blocked) {
            (Self::SignIn, false) => ("登录已失效，请重新登录。", "去登录"),
            (Self::SignIn, true) => (
                "登录已失效；浏览器暂时无法保留设置草稿，因此没有离开本页。",
                "仍然去登录（草稿会丢失）",
            ),
            (Self::Reload, false) => ("页面版本与服务器不一致，需要重新加载页面。", "重新加载"),
            (Self::Reload, true) => (
                "页面版本与服务器不一致；浏览器暂时无法保留设置草稿，因此没有重新加载。",
                "仍然重新加载（草稿会丢失）",
            ),
        };
        WebRecoveryPrompt { message, action, draft_blocked }
    }

    /// A reload failure does not authorize dropping a draft on a later sign-in.
    pub fn draft_blocked(self, failed_to_keep: Option<Self>) -> bool {
        failed_to_keep == Some(self)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CommandEffects {
    pub recovery: Option<AppRecovery>,
    pub reread: bool,
}

impl CommandEffects {
    /// Unknown outcome and sign-in can both apply to the same accepted job.
    pub fn from_failures(failures: impl IntoIterator<Item = Recovery>) -> Self {
        let mut effects = Self::default();
        for failure in failures {
            effects.reread |= failure.is_unknown();
            let next = match failure {
                Recovery::SignIn { .. } => AppRecovery::SignIn,
                Recovery::Reload => AppRecovery::Reload,
                Recovery::Failed | Recovery::Unknown => continue,
            };
            effects.recovery = effects.recovery.max(Some(next));
        }
        effects
    }

    /// Repeating an active recovery should not trigger navigation again.
    pub fn raise(&self, current: Option<AppRecovery>) -> Option<AppRecovery> {
        self.recovery.filter(|&next| Some(next) > current)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Departure {
    #[default]
    Staying,
    /// Navigation may arrive late or never. Keep tracking this document's edits.
    Following,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftChange {
    Ignore,
    Remove,
    Keep,
}

impl Departure {
    /// Called after the host has tried to preserve any unsaved edits.
    pub fn begin(&mut self, kept: bool) -> bool {
        if kept {
            *self = Self::Following;
        }
        kept
    }

    /// Clearing a saved draft must not end tracking of possible later edits.
    pub fn edited(self, has_edits: bool) -> DraftChange {
        match (self, has_edits) {
            (Self::Staying, _) => DraftChange::Ignore,
            (Self::Following, false) => DraftChange::Remove,
            (Self::Following, true) => DraftChange::Keep,
        }
    }
}
