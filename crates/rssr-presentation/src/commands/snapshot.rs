use rssr_application::{RemoteSyncReport, RemoteSyncView};
use rssr_domain::UserSettings;

use super::{EntriesPageIntent, FeedsPageIntent, ReaderPageIntent, SettingsPageIntent, UiFailure};
use crate::navigation::Destination;

#[derive(Debug, Clone)]
pub struct AuthenticatedShellSnapshot {
    pub settings: UserSettings,
}

#[derive(Debug, Clone)]
pub enum UiIntent {
    AuthenticatedShellLoaded(AuthenticatedShellSnapshot),
    /// The shell's start got to the backend and started its periodic refresh: later reads of the
    /// settings only read (review C4B-B-07).
    AutoRefreshStarted,
    /// The host maps the destination to its route. On failure the error precedes the fallback.
    StartupRouteResolved(Destination),
    EntriesPage(EntriesPageIntent),
    FeedsPage(FeedsPageIntent),
    ReaderPage(ReaderPageIntent),
    SettingsPage(SettingsPageIntent),
    SetStatus {
        message: String,
        tone: String,
    },
    /// A failed backend call (C4b item 1): each page takes it as its own `Failed`, the shell as
    /// its status.
    Failed(UiFailure),
    /// A failure no page shows (the reader's image localization): only what it asks of the whole
    /// app applies (sign in again, reload).
    Unshown(UiFailure),
    /// Automatic synchronization as the settings page shows it.
    RemoteSyncLoaded(RemoteSyncView),
    /// The synchronization after the start ended with this report.
    StartupSyncFinished(RemoteSyncReport),
}

impl UiIntent {
    pub fn into_status(self) -> Option<(String, String)> {
        match self {
            UiIntent::SetStatus { message, tone } => Some((message, tone)),
            UiIntent::Failed(failure) => Some((failure.message(), failure.tone().to_owned())),
            _ => None,
        }
    }

    /// The backend failure this intent carries, wherever it is.
    pub fn failure(&self) -> Option<&UiFailure> {
        match self {
            UiIntent::Failed(failure) | UiIntent::Unshown(failure) => Some(failure),
            UiIntent::EntriesPage(intent) => intent.failure(),
            UiIntent::FeedsPage(intent) => intent.failure(),
            UiIntent::ReaderPage(intent) => intent.failure(),
            UiIntent::SettingsPage(intent) => intent.failure(),
            UiIntent::AuthenticatedShellLoaded(_)
            | UiIntent::AutoRefreshStarted
            | UiIntent::RemoteSyncLoaded(_)
            | UiIntent::StartupSyncFinished(_)
            | UiIntent::StartupRouteResolved(_)
            | UiIntent::SetStatus { .. } => None,
        }
    }

    pub fn into_entries_page_intent(self) -> Option<EntriesPageIntent> {
        match self {
            UiIntent::EntriesPage(intent) => Some(intent),
            UiIntent::SetStatus { message, tone } => {
                Some(EntriesPageIntent::SetStatus { message, tone })
            }
            UiIntent::Failed(failure) => Some(EntriesPageIntent::Failed(failure)),
            UiIntent::Unshown(_) => None,
            UiIntent::AuthenticatedShellLoaded(_)
            | UiIntent::AutoRefreshStarted
            | UiIntent::RemoteSyncLoaded(_)
            | UiIntent::StartupSyncFinished(_)
            | UiIntent::StartupRouteResolved(_)
            | UiIntent::FeedsPage(_)
            | UiIntent::ReaderPage(_)
            | UiIntent::SettingsPage(_) => None,
        }
    }

    pub fn into_reader_page_intent(self) -> Option<ReaderPageIntent> {
        match self {
            UiIntent::ReaderPage(intent) => Some(intent),
            UiIntent::SetStatus { message, tone } => {
                Some(ReaderPageIntent::SetStatus { message, tone })
            }
            UiIntent::Failed(failure) => Some(ReaderPageIntent::Failed(failure)),
            UiIntent::Unshown(_) => None,
            UiIntent::AuthenticatedShellLoaded(_)
            | UiIntent::AutoRefreshStarted
            | UiIntent::RemoteSyncLoaded(_)
            | UiIntent::StartupSyncFinished(_)
            | UiIntent::StartupRouteResolved(_)
            | UiIntent::EntriesPage(_)
            | UiIntent::FeedsPage(_)
            | UiIntent::SettingsPage(_) => None,
        }
    }

    pub fn into_feeds_page_intent(self) -> Option<FeedsPageIntent> {
        match self {
            UiIntent::FeedsPage(intent) => Some(intent),
            UiIntent::SetStatus { message, tone } => {
                Some(FeedsPageIntent::SetStatus { message, tone })
            }
            UiIntent::Failed(failure) => Some(FeedsPageIntent::Failed(failure)),
            UiIntent::Unshown(_) => None,
            UiIntent::AuthenticatedShellLoaded(_)
            | UiIntent::AutoRefreshStarted
            | UiIntent::RemoteSyncLoaded(_)
            | UiIntent::StartupSyncFinished(_)
            | UiIntent::StartupRouteResolved(_)
            | UiIntent::EntriesPage(_)
            | UiIntent::ReaderPage(_)
            | UiIntent::SettingsPage(_) => None,
        }
    }

    pub fn into_settings_page_intent(self) -> Option<SettingsPageIntent> {
        match self {
            UiIntent::SettingsPage(intent) => Some(intent),
            UiIntent::SetStatus { message, tone } => {
                Some(SettingsPageIntent::SetStatus { message, tone })
            }
            UiIntent::Failed(failure) => Some(SettingsPageIntent::Failed(failure)),
            UiIntent::Unshown(_) => None,
            UiIntent::AuthenticatedShellLoaded(_)
            | UiIntent::AutoRefreshStarted
            | UiIntent::RemoteSyncLoaded(_)
            | UiIntent::StartupSyncFinished(_)
            | UiIntent::StartupRouteResolved(_)
            | UiIntent::EntriesPage(_)
            | UiIntent::FeedsPage(_)
            | UiIntent::ReaderPage(_) => None,
        }
    }
}
