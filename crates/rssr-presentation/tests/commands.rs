//! Public API checks. A host that failed to open a library has no backend or executor to install.
use std::task::{Context, Poll, Waker};

use rssr_api::{BackendError, ErrorCode};
use rssr_presentation::commands::{
    EntriesCommand, EntriesPageIntent, FeedsCommand, FeedsPageIntent, ReaderCommand,
    ReaderPageIntent, SettingsCommand, SettingsPageIntent, ShellCommand, UiCommand, UiIntent,
    execute,
};
use rssr_presentation::navigation::Destination;
use rssr_presentation::shell::recovery::Recovery;

fn failed_open(command: UiCommand, error: BackendError) -> Vec<UiIntent> {
    let mut future = std::pin::pin!(execute(Err(error), command, |_| panic!("no article to time")));
    let Poll::Ready(reply) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("an opening error needs no backend work");
    };
    reply
}

#[test]
fn opening_failure_precedes_the_fallback_and_does_not_acknowledge_a_start() {
    let error = BackendError::new(ErrorCode::Storage, "打开失败").with_request_id("library-1");
    let run = |cmd| failed_open(UiCommand::Shell(cmd), error.clone());
    assert!(matches!(
        &run(ShellCommand::LoadAuthenticatedShell)[..],
        [UiIntent::Failed(e)] if e.action == "读取设置" && e.error == error
    ));
    assert!(matches!(
        &run(ShellCommand::ResolveStartupRoute)[..],
        [UiIntent::Failed(e), UiIntent::StartupRouteResolved(Destination::Entries)]
            if e.action == "解析启动页面" && e.error == error
    ));
}

#[test]
fn page_failures_keep_their_request_and_do_not_cross_pages() {
    let error = BackendError::new(ErrorCode::Storage, "无法打开");
    let run = |cmd| {
        let [reply]: [_; 1] = failed_open(cmd, error.clone()).try_into().unwrap();
        assert_eq!(reply.failure().unwrap().error, error);
        reply
    };
    let entries = run(UiCommand::Entries(EntriesCommand::Reread));
    assert!(entries.clone().into_reader_page_intent().is_none());
    assert!(matches!(
        entries.into_entries_page_intent(),
        Some(EntriesPageIntent::PreferencesRereadFailed(_))
    ));
    let reader = run(UiCommand::Reader(ReaderCommand::LoadEntry { entry_id: 17 }));
    assert!(reader.clone().into_feeds_page_intent().is_none());
    assert!(matches!(
        reader.into_reader_page_intent(),
        Some(ReaderPageIntent::LoadFailed { entry_id: 17, .. })
    ));
    let feed = run(UiCommand::Feeds(FeedsCommand::LoadEdit { feed_id: 19, generation: 3 }));
    assert!(feed.clone().into_settings_page_intent().is_none());
    assert!(matches!(
        feed.into_feeds_page_intent(),
        Some(FeedsPageIntent::EditLoaded { feed_id: 19, generation: 3, result: Err(_) })
    ));
    let settings = run(UiCommand::Settings(SettingsCommand::Load));
    assert!(
        matches!(settings.into_settings_page_intent(), Some(SettingsPageIntent::Failed(e)) if e.action == "读取设置")
    );
}

#[test]
fn an_unshown_failure_still_exposes_both_recovery_conditions() {
    let error = BackendError::new(ErrorCode::OutcomeUnknown, "结果未知")
        .with_reason(ErrorCode::Unauthenticated)
        .with_request_id("asset-2");
    let replies = failed_open(
        UiCommand::Reader(ReaderCommand::LocalizeEntryAssets { entry_id: 3 }),
        error.clone(),
    );
    let [reply] = &replies[..] else { panic!("missing localization result") };
    assert!(matches!(reply, UiIntent::Unshown(e) if e.error == error));
    assert_eq!(reply.failure().unwrap().recovery(), Recovery::SignIn { unknown: true });
    assert!(reply.clone().into_status().is_none());
    assert!(reply.clone().into_reader_page_intent().is_none());
}

#[test]
fn shared_status_moves_to_the_calling_page_but_specific_results_stay_local() {
    let status = UiIntent::SetStatus { message: "完成".into(), tone: "info".into() };
    assert!(
        matches!(status.clone().into_entries_page_intent(), Some(EntriesPageIntent::SetStatus { message, .. }) if message == "完成")
    );
    assert!(
        matches!(status.clone().into_reader_page_intent(), Some(ReaderPageIntent::SetStatus { tone, .. }) if tone == "info")
    );
    assert!(matches!(
        status.clone().into_feeds_page_intent(),
        Some(FeedsPageIntent::SetStatus { .. })
    ));
    assert!(matches!(
        status.into_settings_page_intent(),
        Some(SettingsPageIntent::SetStatus { .. })
    ));
    let local = UiIntent::SettingsPage(SettingsPageIntent::SetStatus {
        message: "已保存".into(),
        tone: "info".into(),
    });
    assert!(local.into_entries_page_intent().is_none());
}

#[test]
fn read_fallback_preserves_the_original_error_and_tone() {
    use rssr_presentation::commands::{ReadFallback, UiFailure};

    let failure = UiFailure::new("读取设置", BackendError::new(ErrorCode::Storage, "不可用"));
    assert_eq!(
        failure.message_with_fallback(ReadFallback::PreviousSettings),
        "读取设置失败：不可用（显示的是之前读到的设置）"
    );
    assert_eq!(
        failure.message_with_fallback(ReadFallback::DefaultAppearance),
        "读取设置失败：不可用（暂用默认外观）"
    );
    assert_eq!(failure.message(), "读取设置失败：不可用");
    let unknown = UiFailure::new("启动", BackendError::new(ErrorCode::OutcomeUnknown, "中断"));
    assert_eq!(
        unknown.message_with_fallback(ReadFallback::AllEntries),
        "启动：中断（已打开全部文章）"
    );
    assert_eq!(unknown.tone(), "unknown");
}
