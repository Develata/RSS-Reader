//! The pages' read-only refresh through the real runtime (phase C, C4b item 2): what each page
//! issues when the shell asks it to re-read only reads, and what it reads back only updates what
//! is shown. The hooks that issue these commands are the pages' (`library_revision`); that a
//! focus, a visible page or the network coming back trigger them is the browser acceptance's
//! (C4c).

use rssr_api::{BackendError, ErrorCode};
use rssr_domain::EntryQuery;

use super::execute_ui_command;
use super::fake_backend::Scripted;
use crate::pages::entries_page::{
    intent::EntriesPageIntent, reducer::reduce_entries_page_intent, state::EntriesPageState,
};
use crate::pages::feeds_page::{
    intent::FeedsPageIntent, reducer::reduce_feeds_page_intent, state::FeedsPageState,
};
use crate::ui::UiIntent;
use crate::ui::runtime::backend::test_host;
use crate::ui::{
    EntriesCommand, FeedsCommand, ReaderCommand, SettingsCommand, ShellCommand, UiCommand,
};
use rssr_presentation::commands::TONE_UNKNOWN;

/// What each page's read-only refresh issues: the shell's settings, the entries page's
/// preferences and list, the subscriptions, the settings page's settings, the reader's entry.
fn rereads() -> Vec<UiCommand> {
    vec![
        UiCommand::Shell(ShellCommand::LoadSettings),
        UiCommand::Entries(EntriesCommand::Reread),
        UiCommand::Entries(EntriesCommand::LoadEntries { query: EntryQuery::default() }),
        UiCommand::Feeds(FeedsCommand::LoadSnapshot),
        UiCommand::Settings(SettingsCommand::Load),
        UiCommand::Settings(SettingsCommand::LoadRemoteSync),
        UiCommand::Reader(ReaderCommand::RereadEntry { entry_id: 1 }),
    ]
}

/// A read-only refresh of every page writes nothing and starts nothing (R2-07: "零写入").
#[tokio::test(flavor = "current_thread")]
async fn a_reread_only_reads() {
    let backend = Scripted::over_new_library();
    let _host = test_host::install(backend.clone());
    for command in rereads() {
        execute_ui_command(command).await;
    }
    // A positive trace also catches new operations missing from a list of known writes.
    assert_eq!(
        backend.operations(),
        [
            "load_settings",
            "bootstrap_entries",
            "list_entries",
            "load_feeds_snapshot",
            "load_settings",
            "load_remote_sync",
            "load_reader_entry",
        ]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn only_the_start_that_reaches_the_backend_acknowledges_auto_refresh() {
    let backend = Scripted::over_new_library();
    let _host = test_host::install(backend.clone());
    let error = BackendError::new(ErrorCode::Storage, "读取失败").with_request_id("opening");
    let start = UiCommand::Shell(ShellCommand::LoadAuthenticatedShell);
    test_host::fail_open(Some(error.clone()));
    let failed_open = execute_ui_command(start.clone()).await;
    test_host::fail_open(None);
    assert!(matches!(&failed_open[..], [UiIntent::Failed(e)] if e.error == error));
    assert!(backend.operations().is_empty());

    backend.fail("load_settings", error.clone());
    let failed_read = execute_ui_command(start).await;
    assert!(matches!(
        &failed_read[..], [UiIntent::AutoRefreshStarted, UiIntent::Failed(e)] if e.error == error
    ));
    assert_eq!(backend.operations(), ["ensure_auto_refresh_started", "load_settings"]);
}

#[tokio::test(flavor = "current_thread")]
async fn clearing_sync_reads_back_once_only_after_success_and_never_retries_the_write() {
    for (failed, expected) in [
        (Some("clear_remote_sync"), &["clear_remote_sync"][..]),
        (Some("load_remote_sync"), &["clear_remote_sync", "load_remote_sync"][..]),
        (None, &["clear_remote_sync", "load_remote_sync"][..]),
    ] {
        let backend = Scripted::over_new_library();
        let _host = test_host::install(backend.clone());
        let error = BackendError::new(ErrorCode::Unavailable, "不可用");
        if let Some(method) = failed {
            backend.fail(method, error.clone());
        }
        let result =
            execute_ui_command(UiCommand::Settings(SettingsCommand::ClearRemoteSync)).await;
        assert_eq!(backend.operations(), expected);
        if failed.is_some() {
            assert!(matches!(&result[..], [UiIntent::Failed(e)] if e.error == error));
        } else {
            assert!(matches!(
                &result[..],
                [UiIntent::RemoteSyncLoaded(_), UiIntent::SettingsPage(_)]
            ));
        }
    }
}

/// A write whose outcome is unknown, then a successful read-only refresh: the page does not turn
/// the read into the write's success, and the write is not sent again (R2-07).
#[tokio::test(flavor = "current_thread")]
async fn a_read_after_an_unknown_write_claims_no_success() {
    let backend = Scripted::over_new_library();
    let _host = test_host::install(backend.clone());
    let unknown = BackendError::new(ErrorCode::OutcomeUnknown, "结果未知，请刷新查看");

    // The entry list: a flag write.
    backend.fail("set_entry_read", unknown.clone());
    let mut entries = EntriesPageState::new();
    reduce_entries_page_intent(&mut entries, EntriesPageIntent::PreferencesLoaded);
    let write = UiCommand::Entries(EntriesCommand::SetRead {
        entry_id: 1,
        entry_title: "甲".into(),
        read: true,
    });
    let reread = [
        UiCommand::Entries(EntriesCommand::Reread),
        UiCommand::Entries(EntriesCommand::LoadEntries { query: EntryQuery::default() }),
    ];
    for command in std::iter::once(write).chain(reread) {
        for intent in execute_ui_command(command).await {
            if let Some(intent) = intent.into_entries_page_intent() {
                reduce_entries_page_intent(&mut entries, intent);
            }
        }
    }
    assert!(entries.entries_loaded, "the list was read");
    assert_eq!(entries.status_tone, TONE_UNKNOWN, "{}", entries.status);
    assert!(entries.status.contains(&unknown.message));
    assert_eq!(backend.calls("set_entry_read"), 1);

    // The subscriptions: adding one.
    backend.fail("add_subscription", unknown.clone());
    let mut feeds = FeedsPageState::new();
    feeds.discovery.change_draft("https://example.com/feed.xml".into());
    let mut commands = reduce_feeds_page_intent(&mut feeds, FeedsPageIntent::AddFeedRequested);
    let write = commands.pop().expect("the submitted add");
    for command in [write, UiCommand::Feeds(FeedsCommand::LoadSnapshot)] {
        for intent in execute_ui_command(command).await {
            if let Some(intent) = intent.into_feeds_page_intent() {
                reduce_feeds_page_intent(&mut feeds, intent);
            }
        }
    }
    assert!(feeds.exchange.fingerprint().is_some(), "the snapshot was read");
    assert_eq!(feeds.feedback.tone, TONE_UNKNOWN, "{}", feeds.feedback.message);
    assert_eq!(feeds.discovery.draft(), "https://example.com/feed.xml", "the address is kept");
    assert_eq!(backend.calls("add_subscription"), 1);
}
