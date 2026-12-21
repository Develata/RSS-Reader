use super::UiFailure;
use crate::settings::SaveEvent;
use rssr_application::{RemoteEndpoint, RemoteTarget, SettingsPatch};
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
