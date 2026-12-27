use super::{UiFailure, UiIntent};
use crate::navigation::Destination;

#[derive(Debug, Clone)]
pub enum ShellCommand {
    LoadAuthenticatedShell,
    /// Reads the settings again, nothing more: the shell's read-only refresh (C4b item 2).
    LoadSettings,
    ResolveStartupRoute,
    ManualRefresh,
    /// Waits for the synchronization after this process's first periodic refresh.
    AwaitStartupSync,
}

/// A fallback route does not clear the failure which caused it. Each is
/// resolved independently, including when the command emits multiple replies.
pub fn startup_resolution(
    intents: impl IntoIterator<Item = UiIntent>,
) -> (Option<Destination>, Option<UiFailure>) {
    let (mut route, mut failure) = (None, None);
    for intent in intents {
        match intent {
            UiIntent::StartupRouteResolved(destination) => route = Some(destination),
            UiIntent::Failed(failed) => failure = Some(failed),
            _ => {}
        }
    }
    (route, failure)
}

/// Only the last shell-visible notice determines this refresh's badge.
pub fn manual_refresh_status(intents: Vec<UiIntent>) -> Option<(String, String)> {
    intents.into_iter().rev().find_map(UiIntent::into_status)
}
