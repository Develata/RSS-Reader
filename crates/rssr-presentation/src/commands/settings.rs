use super::{UiFailure, UiIntent};
use crate::settings::SaveEvent;
use rssr_application::{RemoteEndpoint, RemoteSyncView, RemoteTarget, SettingsPatch};
use rssr_domain::UserSettings;

#[derive(Debug, Clone)]
pub enum SettingsCommand {
    Load,
    /// Saves only the fields the page changed; the reply carries every stored field.
    UpdateSettings {
        patch: SettingsPatch,
        success_message: String,
    },
    PushConfig {
        target: RemoteTarget,
    },
    PullConfig {
        target: RemoteTarget,
    },
    /// Reads whether automatic synchronization is available and its saved endpoint.
    LoadRemoteSync,
    /// Keeps the endpoint for automatic synchronization.
    SaveRemoteSync(RemoteEndpoint),
    /// Forgets the saved endpoint and its credentials.
    ClearRemoteSync,
}

#[derive(Debug, Clone)]
pub enum SettingsPageIntent {
    SettingsLoaded(UserSettings),
    SetStatus {
        message: String,
        tone: String,
    },
    /// A backend call failed (C4b item 1).
    Failed(UiFailure),
}

impl SettingsPageIntent {
    pub fn into_save_event(self) -> SaveEvent {
        match self {
            Self::SettingsLoaded(settings) => SaveEvent::Stored(settings),
            Self::SetStatus { message, .. } => SaveEvent::Message(message),
            Self::Failed(failure) => {
                SaveEvent::Failed { message: failure.message(), unknown: failure.is_unknown() }
            }
        }
    }

    /// The backend failure this intent carries.
    pub fn failure(&self) -> Option<&UiFailure> {
        match self {
            Self::Failed(failure) => Some(failure),
            _ => None,
        }
    }
}

/// Keep the last settings snapshot while delivering notices in command order.
/// A transfer retains only the last notice until its ticket chooses a recipient.
pub fn settings_reply(
    intents: impl IntoIterator<Item = SettingsPageIntent>,
    mut notify: impl FnMut(String, String),
) -> Option<UserSettings> {
    let mut stored = None;
    for intent in intents {
        match intent {
            SettingsPageIntent::SettingsLoaded(settings) => stored = Some(settings),
            SettingsPageIntent::SetStatus { message, tone } => notify(message, tone),
            SettingsPageIntent::Failed(failure) => notify(failure.message(), failure.tone().into()),
        }
    }
    stored
}

/// Profile reads and writes have two independent outputs. Only an accepted
/// ticket may publish the last page reply or schedule a follow-up.
pub fn profile_reply(
    intents: impl IntoIterator<Item = UiIntent>,
) -> (Option<RemoteSyncView>, Option<SettingsPageIntent>) {
    let mut view = None;
    let mut status = None;
    for intent in intents {
        match intent {
            UiIntent::RemoteSyncLoaded(loaded) => view = Some(loaded),
            other => {
                if let Some(intent) = other.into_settings_page_intent() {
                    status = Some(intent);
                }
            }
        }
    }
    (view, status)
}
