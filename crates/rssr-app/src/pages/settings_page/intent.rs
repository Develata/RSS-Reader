use rssr_domain::UserSettings;
use rssr_presentation::settings::SaveEvent;

use crate::ui::failure::UiFailure;

#[derive(Debug, Clone)]
pub(crate) enum SettingsPageIntent {
    SettingsLoaded(UserSettings),
    SetStatus {
        message: String,
        tone: String,
    },
    /// A backend call failed (C4b item 1).
    Failed(UiFailure),
}

impl SettingsPageIntent {
    pub(crate) fn into_save_event(self) -> SaveEvent {
        match self {
            Self::SettingsLoaded(settings) => SaveEvent::Stored(settings),
            Self::SetStatus { message, .. } => SaveEvent::Message(message),
            Self::Failed(failure) => {
                SaveEvent::Failed { message: failure.message(), unknown: failure.is_unknown() }
            }
        }
    }

    /// The backend failure this intent carries.
    pub(crate) fn failure(&self) -> Option<&UiFailure> {
        match self {
            Self::Failed(failure) => Some(failure),
            _ => None,
        }
    }
}
