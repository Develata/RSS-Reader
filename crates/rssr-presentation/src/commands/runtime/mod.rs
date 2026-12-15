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

fn new_entries_message(inserted_count: u64) -> String {
    if inserted_count == 0 {
        "没有新文章".into()
    } else {
        format!("新增 {inserted_count} 篇文章")
    }
}

/// One failed subscription as the status line shows it: its name, or its address when it has
/// none (B2-D7).
fn failure_line(failure: &rssr_application::RefreshFailureItem) -> String {
    format!("{}: {}", failure.name.as_deref().unwrap_or(&failure.url), failure.message)
}

/// Every failed subscription on one status line; `None` when nothing failed.
fn failure_lines(failures: &[rssr_application::RefreshFailureItem]) -> Option<String> {
    (!failures.is_empty())
        .then(|| failures.iter().map(failure_line).collect::<Vec<_>>().join(" | "))
}

/// What a configuration import changed, for the status line.
fn config_import_summary(outcome: &rssr_application::ConfigImportOutcome) -> String {
    let settings = if outcome.settings_updated { "设置已更新" } else { "设置未变化" };
    format!(
        "导入 {} 个订阅，清理 {} 个缺失订阅，{settings}",
        outcome.imported_feed_count, outcome.removed_feed_count
    )
}

#[cfg(test)]
mod failure_line_tests {
    use rssr_application::{ErrorKind, RefreshFailureItem};

    #[test]
    fn a_failure_names_the_subscription_or_its_address() {
        let failure = |name: Option<&str>| RefreshFailureItem {
            feed_id: 1,
            url: "https://example.com/feed.xml".into(),
            name: name.map(str::to_string),
            kind: ErrorKind::Network,
            message: "HTTP 404".into(),
        };
        assert_eq!(super::failure_line(&failure(Some("技术资讯"))), "技术资讯: HTTP 404");
        assert_eq!(super::failure_line(&failure(None)), "https://example.com/feed.xml: HTTP 404");
        assert_eq!(
            super::failure_lines(&[failure(Some("甲")), failure(None)]).as_deref(),
            Some("甲: HTTP 404 | https://example.com/feed.xml: HTTP 404")
        );
    }
}
