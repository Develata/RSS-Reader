//! What the user reads about WebDAV automatic synchronization: the settings page's last result
//! and the shell's notice after the start (`docs/design/webdav-auto-sync.md`).

use super::{DOWNLOAD_CONFIRMATION, Profile, ProfileUpdate};
use crate::{datetime::format_timestamp, shell::settings_read::StartupSync};
use rssr_application::{RemoteSyncOutcome, RemoteSyncReport, RemoteSyncTrigger, RemoteSyncView};
use time::OffsetDateTime;

fn outcome_text(outcome: &RemoteSyncOutcome) -> String {
    match outcome {
        RemoteSyncOutcome::UpToDate => "两边配置一致，无需传输。".to_string(),
        RemoteSyncOutcome::Pushed { exported_feed_count } => {
            format!("已上传本机配置：{exported_feed_count} 个订阅。")
        }
        RemoteSyncOutcome::Pulled { imported_feed_count, removed_feed_count } => {
            if *removed_feed_count == 0 {
                format!("已下载远端配置：{imported_feed_count} 个订阅。")
            } else {
                format!(
                    "已下载远端配置：{imported_feed_count} 个订阅，移除 {removed_feed_count} 个本机订阅。"
                )
            }
        }
        RemoteSyncOutcome::NeedsChoice => {
            "首次同步时本机与远端配置不同，请手动上传或下载一次。".to_string()
        }
        RemoteSyncOutcome::NeedsArticleRemovalConfirmation => DOWNLOAD_CONFIRMATION.to_string(),
        RemoteSyncOutcome::Conflict => {
            "本机和远端都改过配置，未自动同步；请手动选择上传或下载。".to_string()
        }
        RemoteSyncOutcome::Failed { message } => format!("同步失败：{message}"),
    }
}

/// Whether the user has to act (choose a direction) or should know it failed.
fn needs_attention(outcome: &RemoteSyncOutcome) -> bool {
    matches!(
        outcome,
        RemoteSyncOutcome::NeedsChoice
            | RemoteSyncOutcome::NeedsArticleRemovalConfirmation
            | RemoteSyncOutcome::Conflict
            | RemoteSyncOutcome::Failed { .. }
    )
}

fn trigger_text(trigger: RemoteSyncTrigger) -> &'static str {
    match trigger {
        RemoteSyncTrigger::Startup => "启动后",
        RemoteSyncTrigger::AfterChange => "修改配置后",
        RemoteSyncTrigger::Manual => "手动",
    }
}

/// Said after a result whose base could not be stored.
const UNRECORDED: &str = "同步状态未能保存，自动同步暂不可靠，请稍后再手动上传或下载一次。";

/// What a report says: its outcome, and that it was not recorded when it was not.
fn report_body(report: &RemoteSyncReport) -> String {
    let outcome = outcome_text(&report.outcome);
    if report.unrecorded { format!("{outcome}{UNRECORDED}") } else { outcome }
}

/// The settings page's line about the last synchronization.
fn report_text(
    report: &RemoteSyncReport,
    local_time: impl FnOnce(OffsetDateTime) -> OffsetDateTime,
) -> String {
    let at = format_timestamp(local_time(report.at)).unwrap_or_default();
    format!("最近一次（{}，{at}）：{}", trigger_text(report.trigger), report_body(report))
}

/// Whether the report needs the user: a direction to choose, a failure, or a base not stored.
fn report_needs_attention(report: &RemoteSyncReport) -> bool {
    report.unrecorded || needs_attention(&report.outcome)
}

pub fn startup_plan(report: &RemoteSyncReport) -> StartupSync {
    StartupSync::plan(
        matches!(report.outcome, RemoteSyncOutcome::Pulled { .. }),
        report_needs_attention(report),
    )
}

pub fn startup_text(report: &RemoteSyncReport) -> String {
    format!("WebDAV 自动同步：{}", report_body(report))
}

/// Present a saved profile without reinterpreting its endpoint or exposing credentials.
pub fn summary(
    view: RemoteSyncView,
    local_time: impl FnOnce(OffsetDateTime) -> OffsetDateTime,
) -> ProfileUpdate {
    let profile = if let Some(problem) = view.problem {
        Profile::Damaged(problem)
    } else if let Some(saved) = view.profile {
        let status = match &saved.last_report {
            Some(report) => report_text(report, local_time),
            None if saved.has_base => String::new(),
            None => "尚未同步：请先手动上传或下载一次，之后会自动同步。".to_string(),
        };
        Profile::Saved {
            endpoint: saved.endpoint,
            remote_path: saved.remote_path,
            status,
            attention: saved.last_report.as_ref().is_some_and(report_needs_attention),
        }
    } else if view.available {
        Profile::Unsaved
    } else {
        Profile::Unavailable
    };
    ProfileUpdate { profile, syncing: view.syncing }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: RemoteSyncOutcome) -> RemoteSyncReport {
        RemoteSyncReport {
            at: time::OffsetDateTime::UNIX_EPOCH,
            trigger: RemoteSyncTrigger::Startup,
            outcome,
            unrecorded: false,
        }
    }

    #[test]
    fn the_start_interrupts_only_for_a_download_or_what_needs_the_user() {
        assert_eq!(startup_plan(&report(RemoteSyncOutcome::UpToDate)).notice_tone, None);
        assert_eq!(
            startup_plan(&report(RemoteSyncOutcome::Pushed { exported_feed_count: 2 })).notice_tone,
            None
        );
        let pulled = RemoteSyncOutcome::Pulled { imported_feed_count: 3, removed_feed_count: 1 };
        assert_eq!(startup_plan(&report(pulled)).notice_tone, Some("info"));
        for outcome in [
            RemoteSyncOutcome::NeedsChoice,
            RemoteSyncOutcome::Conflict,
            RemoteSyncOutcome::Failed { message: "无法访问远端".into() },
        ] {
            assert_eq!(startup_plan(&report(outcome)).notice_tone, Some("error"));
        }
    }

    #[test]
    fn a_result_not_recorded_keeps_what_happened_and_says_so() {
        let pulled = RemoteSyncOutcome::Pulled { imported_feed_count: 3, removed_feed_count: 0 };
        let mut report = report(pulled);
        report.unrecorded = true;
        let text = startup_text(&report);
        let tone = startup_plan(&report).notice_tone.expect("worth a notice");
        assert_eq!(tone, "error");
        assert!(text.contains("已下载远端配置") && text.contains("未能保存"), "{text}");
        report.outcome = RemoteSyncOutcome::UpToDate;
        assert!(startup_plan(&report).notice_tone.is_some(), "even with nothing transferred");
    }

    #[test]
    fn a_report_names_its_trigger_and_result() {
        let text =
            report_text(&report(RemoteSyncOutcome::Failed { message: "离线".into() }), |at| {
                at.to_offset(time::UtcOffset::from_hms(-3, -30, 0).unwrap())
            });
        assert_eq!(text, "最近一次（启动后，1969-12-31 20:30 UTC-03:30）：同步失败：离线");
    }
}
