mod entries;
mod entry_flags;
mod feeds;
mod reader;
mod settings;
mod shell;

use super::{UiCommand, UiIntent};
use rssr_api::Backend;
use time::OffsetDateTime;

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
