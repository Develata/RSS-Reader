use super::{Opened, call};
use crate::commands::{AuthenticatedShellSnapshot, ShellCommand, UiFailure, UiIntent};
use crate::navigation::Destination;
use crate::results::{failure_lines, new_entries_message};
use rssr_application::StartupTarget;

pub(super) async fn execute(backend: Opened<'_>, command: ShellCommand) -> Vec<UiIntent> {
    match command {
        ShellCommand::ManualRefresh => match call(backend, |b| b.refresh_all()).await {
            Ok(outcome) => vec![UiIntent::SetStatus {
                message: refresh_message(&outcome),
                tone: if outcome.failed_count == 0 { "info" } else { "error" }.to_string(),
            }],
            Err(error) => vec![UiIntent::Failed(UiFailure::new("刷新", error))],
        },
        ShellCommand::LoadAuthenticatedShell | ShellCommand::LoadSettings => {
            let mut intents = Vec::new();
            let loaded = match backend {
                Ok(backend) => {
                    if matches!(command, ShellCommand::LoadAuthenticatedShell) {
                        // A failed initial read must not suppress the start acknowledgement.
                        backend.ensure_auto_refresh_started();
                        intents.push(UiIntent::AutoRefreshStarted);
                    }
                    backend.load_settings().await
                }
                Err(error) => Err(error),
            };
            intents.push(match loaded {
                Ok(settings) => {
                    UiIntent::AuthenticatedShellLoaded(AuthenticatedShellSnapshot { settings })
                }
                Err(error) => UiIntent::Failed(UiFailure::new("读取设置", error)),
            });
            intents
        }
        ShellCommand::AwaitStartupSync => match call(backend, |b| b.startup_remote_sync()).await {
            Ok(Some(report)) => vec![UiIntent::StartupSyncFinished(report)],
            Ok(None) => Vec::new(),
            Err(error) => vec![UiIntent::Unshown(UiFailure::new("启动同步", error))],
        },
        ShellCommand::ResolveStartupRoute => {
            let target = call(backend, |b| b.resolve_startup_target()).await;
            let (destination, failure) = Destination::startup(target.map(|target| match target {
                StartupTarget::AllEntries => None,
                StartupTarget::FeedEntries { feed_id } => Some(feed_id),
            }));
            let route = UiIntent::StartupRouteResolved(destination);
            match failure {
                Some(error) => vec![UiIntent::Failed(UiFailure::new("解析启动页面", error)), route],
                None => vec![route],
            }
        }
    }
}

fn refresh_message(outcome: &rssr_application::RefreshAllExecutionOutcome) -> String {
    let success = new_entries_message(outcome.inserted_count);
    if outcome.failed_count == 0 {
        return format!("{success}。");
    }
    // The result lists a bounded number of failures; `failed_count` is the full count.
    let unlisted = outcome.failed_count.saturating_sub(outcome.failures.len() as u64);
    let failure = match failure_lines(&outcome.failures) {
        Some(lines) if unlisted > 0 => format!("{lines}（另有 {unlisted} 个未列出）"),
        Some(lines) => lines,
        None => format!("{} 个订阅失败（明细过多，未列出）", outcome.failed_count),
    };
    if outcome.total_count > 0 && outcome.failed_count == outcome.total_count {
        format!("刷新失败：{failure}")
    } else {
        format!("{success}，部分订阅失败：{failure}")
    }
}

#[cfg(test)]
mod tests {
    use rssr_application::{ErrorKind, RefreshAllExecutionOutcome, RefreshFailureItem};

    use super::refresh_message;

    fn outcome(
        total: u64,
        failed: u64,
        listed: usize,
        truncated: bool,
    ) -> RefreshAllExecutionOutcome {
        RefreshAllExecutionOutcome {
            inserted_count: 2,
            total_count: total,
            failed_count: failed,
            failures: (0..listed)
                .map(|index| RefreshFailureItem {
                    feed_id: index as i64,
                    url: format!("https://example.com/{index}.xml"),
                    name: Some(format!("订阅{index}")),
                    kind: ErrorKind::Network,
                    message: "HTTP 500".into(),
                })
                .collect(),
            failures_truncated: truncated,
        }
    }

    /// The status line counts every failure, listed or not (the result lists a bounded number).
    #[test]
    fn unlisted_failures_are_still_reported() {
        assert_eq!(refresh_message(&outcome(5, 0, 0, false)), "新增 2 篇文章。");
        assert_eq!(
            refresh_message(&outcome(5, 1, 1, false)),
            "新增 2 篇文章，部分订阅失败：订阅0: HTTP 500"
        );
        assert_eq!(
            refresh_message(&outcome(500, 300, 1, true)),
            "新增 2 篇文章，部分订阅失败：订阅0: HTTP 500（另有 299 个未列出）"
        );
        assert_eq!(
            refresh_message(&outcome(300, 300, 0, true)),
            "刷新失败：300 个订阅失败（明细过多，未列出）"
        );
    }
}
