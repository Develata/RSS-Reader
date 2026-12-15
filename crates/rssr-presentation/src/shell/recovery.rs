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

impl AppRecovery {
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
