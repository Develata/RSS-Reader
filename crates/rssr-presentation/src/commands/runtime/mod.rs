mod entries;
mod entry_flags;
mod feeds;
mod reader;
mod settings;
mod shell;

use super::{UiCommand, UiIntent};
use rssr_api::Backend;
use time::{OffsetDateTime, UtcOffset, macros::format_description};

type Opened<'a> = rssr_api::Result<&'a dyn Backend>;
type LocalTime = fn(OffsetDateTime) -> OffsetDateTime;

// Use the same error path for opening and executing, without cloning the
// error, retrying the operation, or boxing another future.
async fn call<'a, T, F>(
    backend: Opened<'a>,
    operation: impl FnOnce(&'a dyn Backend) -> F,
) -> rssr_api::Result<T>
where
    F: Future<Output = rssr_api::Result<T>>,
{
    operation(backend?).await
}

/// Run one command against the caller's backend. Pass the original opening error
/// through `Err` so each operation can classify and deliver its own failure.
/// The future only borrows the backend. The caller drives it, handles app-wide
/// failures and then projects the ordered replies for the originating page.
///
/// `local_time` must preserve the instant, applying the offset at publication.
pub async fn execute(
    backend: rssr_api::Result<&dyn Backend>,
    command: UiCommand,
    local_time: fn(OffsetDateTime) -> OffsetDateTime,
) -> Vec<UiIntent> {
    match command {
        UiCommand::Shell(command) => shell::execute(backend, command).await,
        UiCommand::Entries(command) => entries::execute(backend, command, local_time).await,
        UiCommand::Reader(command) => reader::execute(backend, command, local_time).await,
        UiCommand::Feeds(command) => feeds::execute(backend, command).await,
        UiCommand::Settings(command) => settings::execute(backend, command).await,
    }
}

/// Display an already localized publication time, including its offset.
pub fn format_timestamp(at: OffsetDateTime) -> Option<String> {
    let date = at.format(format_description!("[year]-[month]-[day] [hour]:[minute]")).ok()?;
    let offset = at.offset();
    if offset == UtcOffset::UTC {
        return Some(format!("{date} UTC"));
    }
    let seconds = offset.whole_seconds();
    let magnitude = seconds.unsigned_abs();
    let mut suffix = format!(
        "UTC{}{:02}:{:02}",
        if seconds < 0 { '-' } else { '+' },
        magnitude / 3600,
        magnitude / 60 % 60
    );
    if !magnitude.is_multiple_of(60) {
        suffix.push_str(&format!(":{:02}", magnitude % 60));
    }
    Some(format!("{date} {suffix}"))
}
