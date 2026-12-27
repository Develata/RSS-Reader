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
fn the_same_list_read_can_drive_a_return_or_a_read_only_directory() {
    use rssr_domain::{EntryGroupingPreference, EntrySummary};
    use rssr_presentation::{
        article_list::{QueryCompletion, reader_directory::ReaderListing},
        commands::{DirectoryNotice, DirectoryRows, list_completion},
    };
    let scope = ReaderListing::from_list(Default::default(), EntryGroupingPreference::Time, 8);
    let loaded = |truncated| EntriesPageIntent::SetEntries {
        entries: vec![EntrySummary {
            id: 9,
            feed_id: 3,
            title: "Example".into(),
            feed_title: "Feed".into(),
            published_at: None,
            is_read: false,
            is_starred: false,
        }],
        archived_count: 0,
        truncated,
    };
    let accept = QueryCompletion::Accept { return_page: Some(3) };
    let list: Vec<_> = list_completion(accept, [loaded(false)]).collect();
    assert!(matches!(
        &list[..],
        [EntriesPageIntent::SetEntries { .. }, EntriesPageIntent::SetCurrentPage(3)]
    ));
    let directory = DirectoryRows::from_replies(list);
    assert_eq!(directory.as_ref().unwrap().entries[0].id, 9);
    assert_eq!(DirectoryNotice::for_read(&scope, Some(&directory)), None);
    assert_eq!(DirectoryNotice::for_read(&scope, None), Some(DirectoryNotice::Pending));

    let truncated = DirectoryRows::from_replies([loaded(true)]);
    assert_eq!(
        DirectoryNotice::for_read(&scope, Some(&truncated)),
        Some(DirectoryNotice::Truncated)
    );
    let failure = failed_open(
        UiCommand::Entries(EntriesCommand::LoadEntries { query: Default::default() }),
        BackendError::new(ErrorCode::Storage, "无法打开"),
    );
    let reply = DirectoryRows::from_replies(
        failure.into_iter().filter_map(UiIntent::into_entries_page_intent),
    );
    assert!(
        matches!(DirectoryNotice::for_read(&scope, Some(&reply)), Some(DirectoryNotice::Error(message)) if message.contains("无法打开"))
    );
    for rejected in [QueryCompletion::Discard, QueryCompletion::Reload] {
        let never = std::iter::from_fn(|| panic!("rejected data must stay unread"));
        assert_eq!(
            list_completion(rejected, never).count(),
            usize::from(rejected == QueryCompletion::Reload)
        );
    }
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

#[test]
fn edit_reopens_with_a_new_generation_and_refresh_withdraws_the_confirmation() {
    use rssr_presentation::commands::{FeedsPageState, reduce_feeds_page_intent as apply};
    let mut state = FeedsPageState::new();
    let open = |state: &mut FeedsPageState| {
        let load = apply(state, FeedsPageIntent::EditRequested(7));
        let [UiCommand::Feeds(FeedsCommand::LoadEdit { feed_id: 7, generation })] = &load[..]
        else {
            panic!("expected a single load for feed 7")
        };
        *generation
    };
    let first = open(&mut state);
    assert_ne!(first, open(&mut state));
    apply(&mut state, FeedsPageIntent::EditClosed);
    state
        .exchange
        .show_snapshot(rssr_domain::ConfigFingerprint::compute(Vec::new(), &Default::default()));
    assert!(apply(&mut state, FeedsPageIntent::ImportConfigRequested).is_empty());
    assert!(state.exchange.confirmation().is_some());
    let refresh = apply(&mut state, FeedsPageIntent::RefreshAllRequested);
    assert!(matches!(&refresh[..], [UiCommand::Shell(ShellCommand::ManualRefresh)]));
    assert!(state.exchange.confirmation().is_none());
    assert!(state.feedback.message.is_empty());
}

#[test]
fn the_reader_keeps_the_body_but_rejects_prior_visit_and_pre_write_results() {
    use rssr_presentation::{
        commands::{
            ReaderPageLoadedContent, ReaderResultScope, reduce_reader_page_intent as apply,
        },
        reader::{FlagWriteDelivery, ReaderFlag, ReaderPageState},
    };
    let mut reader = ReaderPageState::new();
    reader.begin_loading(7);
    let old = ReaderResultScope::capture(7, &reader);
    reader.begin_loading(8);
    reader.begin_loading(7);
    let stale = std::iter::from_fn(|| panic!("retired result was consumed"));
    assert_eq!(
        old.flag_write_delivery(Some(&reader), ReaderFlag::Starred),
        FlagWriteDelivery::NotifyShellAndReread
    );
    assert_eq!(old.complete(&reader, stale).count(), 0);
    apply(
        &mut reader,
        ReaderPageIntent::ApplyLoadedContent {
            entry_id: 7,
            content: ReaderPageLoadedContent {
                title: "Article".into(),
                body_text: "Text".into(),
                body_html: Some("<p>Text</p>".into()),
                source: "Feed".into(),
                author: None,
                original_url: None,
                published_at: String::new(),
                navigation_state: Default::default(),
                is_read: false,
                is_starred: false,
            },
        },
    );
    let before = reader.clone();
    apply(&mut reader, ReaderPageIntent::RereadIssued);
    let refresh = ReaderResultScope::capture_reread(7, &reader);
    apply(
        &mut reader,
        ReaderPageIntent::PatchEntryFlags { entry_id: 7, is_read: Some(true), is_starred: None },
    );
    assert!(!refresh.is_current(&reader));
    assert!(reader.is_read);
    assert!(std::sync::Arc::ptr_eq(&reader.body_text, &before.body_text));
    assert!(std::sync::Arc::ptr_eq(
        reader.body_html.as_ref().unwrap(),
        before.body_html.as_ref().unwrap()
    ));
}

#[test]
fn settings_messages_keep_order_and_profiles_do_not_drop_the_last_relevant_status() {
    use rssr_presentation::commands::{UiFailure, profile_reply, settings_reply};
    let fail = UiFailure::new("读取设置", BackendError::new(ErrorCode::OutcomeUnknown, "中断"));
    let loaded = |n| {
        SettingsPageIntent::SettingsLoaded(rssr_domain::UserSettings {
            entries_page_size: n,
            ..Default::default()
        })
    };
    let mut notices = Vec::new();
    let result = settings_reply(
        [
            loaded(10),
            SettingsPageIntent::SetStatus { message: "first".into(), tone: "info".into() },
            SettingsPageIntent::Failed(fail.clone()),
            loaded(20),
        ],
        |message, tone| notices.push((message, tone)),
    );
    assert_eq!(result.unwrap().entries_page_size, 20);
    assert_eq!(
        notices,
        [
            ("first".to_string(), "info".to_string()),
            ("读取设置：中断".to_string(), "unknown".to_string()),
        ]
    );
    let (view, status) = profile_reply([
        UiIntent::RemoteSyncLoaded(Default::default()),
        UiIntent::SetStatus { message: "first".into(), tone: "success".into() },
        UiIntent::RemoteSyncLoaded(rssr_application::RemoteSyncView {
            syncing: true,
            ..Default::default()
        }),
        UiIntent::Failed(fail),
        UiIntent::AutoRefreshStarted,
    ]);
    assert!(view.unwrap().syncing);
    assert!(matches!(status, Some(SettingsPageIntent::Failed(e)) if e.is_unknown()));
}

#[test]
fn shell_uses_the_last_route_and_failure_independently_and_last_visible_refresh_notice() {
    use rssr_presentation::commands::{UiFailure, manual_refresh_status, startup_resolution};
    let fail = |text| UiFailure::new("启动", BackendError::new(ErrorCode::Storage, text));
    let (route, error) = startup_resolution([
        UiIntent::Failed(fail("earlier")),
        UiIntent::StartupRouteResolved(Destination::FeedEntries { feed_id: 7 }),
        UiIntent::Failed(fail("later")),
        UiIntent::StartupRouteResolved(Destination::Entries),
        UiIntent::Unshown(fail("private")),
    ]);
    assert_eq!(route, Some(Destination::Entries));
    assert_eq!(error.unwrap().error.message, "later");
    let final_status = manual_refresh_status(vec![
        UiIntent::Failed(fail("first")),
        UiIntent::SetStatus { message: "last".into(), tone: "success".into() },
        UiIntent::AutoRefreshStarted,
        UiIntent::Unshown(fail("private")),
    ]);
    assert_eq!(final_status, Some(("last".to_string(), "success".to_string())));
    assert!(manual_refresh_status(vec![UiIntent::AutoRefreshStarted]).is_none());
    assert!(Destination::Reader { entry_id: 9 }.is_reader());
    assert!(!Destination::FeedEntries { feed_id: 7 }.is_reader());
}
