//! In-process inputs and ordered replies shared by hosts. Enable `commands`
//! for execution or `command-types` for just the types and page projections.
//! The caller owns the page, jobs, and delivery of late replies.

mod entries;
mod failure;
mod feeds;
mod feeds_page;
mod off_page;
mod reader;
mod reader_page;
mod request_policy;
mod settings;
mod shell;
mod snapshot;

#[cfg(feature = "commands")]
mod runtime;

pub use crate::datetime::format_timestamp;
#[cfg(feature = "commands")]
pub use runtime::execute;

pub use self::{
    entries::{DirectoryNotice, DirectoryRows, EntriesCommand, EntriesPageIntent, list_completion},
    failure::{ReadFallback, TONE_UNKNOWN, UiFailure},
    feeds::{FeedsCommand, FeedsPageIntent, FeedsPageSnapshot},
    feeds_page::{FeedsPageState, reduce_feeds_page_intent},
    off_page::finish as finish_detached_feed,
    reader::{ReaderCommand, ReaderPageIntent, ReaderPageLoadedContent},
    reader_page::{ReaderResultScope, reduce_reader_page_intent},
    request_policy::for_command as feed_request,
    settings::{SettingsCommand, SettingsPageIntent, profile_reply, settings_reply},
    shell::{ShellCommand, manual_refresh_status, startup_resolution},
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
