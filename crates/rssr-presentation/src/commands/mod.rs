//! In-process inputs and ordered replies shared by hosts. Enable `commands`
//! for execution or `command-types` for just the types and page projections.
//! The caller owns the page, jobs, and delivery of late replies.

mod entries;
mod failure;
mod feeds;
mod reader;
mod settings;
mod shell;
mod snapshot;

#[cfg(feature = "commands")]
mod runtime;

pub use crate::datetime::format_timestamp;
#[cfg(feature = "commands")]
pub use runtime::execute;

pub use self::{
    entries::{EntriesCommand, EntriesPageIntent},
    failure::{TONE_UNKNOWN, UiFailure},
    feeds::{FeedsCommand, FeedsPageIntent, FeedsPageSnapshot},
    reader::{ReaderCommand, ReaderPageIntent, ReaderPageLoadedContent},
    settings::{SettingsCommand, SettingsPageIntent},
    shell::ShellCommand,
    snapshot::{AuthenticatedShellSnapshot, UiIntent},
};

#[derive(Debug, Clone)]
pub enum UiCommand {
    Shell(ShellCommand),
    Entries(EntriesCommand),
    Reader(ReaderCommand),
    Feeds(FeedsCommand),
    Settings(SettingsCommand),
}
