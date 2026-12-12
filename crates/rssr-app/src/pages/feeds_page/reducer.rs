use super::{
    intent::FeedsPageIntent,
    request_policy::refresh_status_matches,
    state::{ConfigImportState, FeedPrompt, FeedsPageState},
};
use crate::ui::{FeedsCommand, ShellCommand, UiCommand};

pub(crate) fn reduce_feeds_page_intent(
    state: &mut FeedsPageState,
    intent: FeedsPageIntent,
) -> Vec<UiCommand> {
    match intent {
        FeedsPageIntent::EditRequested(feed_id) => {
            let Some(generation) = state.edit.begin_load(feed_id) else {
                return Vec::new();
            };
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::LoadEdit { feed_id, generation })]
        }
        FeedsPageIntent::EditLoaded { feed_id, generation, result } => {
            state.edit.finish_load(feed_id, generation, result.map_err(|error| error.message()));
            Vec::new()
        }
        FeedsPageIntent::EditTitleChanged(title) => {
            state.edit.change_title(title);
            Vec::new()
        }
        FeedsPageIntent::EditUrlChanged(url) => {
            state.edit.change_url(url);
            Vec::new()
        }
        FeedsPageIntent::EditClosed => {
            state.edit.close();
            Vec::new()
        }
        FeedsPageIntent::EditSaveRequested => {
            let Some(submission) = state.edit.begin_save() else {
                return Vec::new();
            };
            vec![UiCommand::Feeds(FeedsCommand::SaveEdit {
                generation: submission.generation,
                edit: submission.request,
            })]
        }
        FeedsPageIntent::EditSaved { feed_id, generation, result } => {
            if state.edit.finish_save(feed_id, generation, result.map_err(|error| error.message()))
            {
                state.reload_tick += 1;
                state.set_status("来源已更新。", "success");
            }
            Vec::new()
        }
        FeedsPageIntent::FeedCandidates { token, page_url, candidates } => {
            if token == state.add_token
                && state.adding_feed_url.as_deref() == Some(state.feed_url.as_str())
            {
                state.feed_candidates = Some((page_url, candidates));
                state.show_prompt(FeedPrompt::Discovery, "发现多个订阅，请选择一个地址。");
            }
            Vec::new()
        }
        FeedsPageIntent::CancelFeedCandidates => {
            state.feed_candidates = None;
            state.dismiss_prompt(FeedPrompt::Discovery);
            Vec::new()
        }
        FeedsPageIntent::SelectFeedCandidate(index) => {
            if state.adding_feed_url.is_some() {
                return Vec::new();
            }
            let Some((page_url, candidates)) = &state.feed_candidates else {
                return Vec::new();
            };
            let Some(candidate) = candidates.get(index) else {
                return Vec::new();
            };
            state.add_token = state.add_token.wrapping_add(1);
            let command = FeedsCommand::AddFeed {
                raw_url: candidate.url.to_string(),
                fallback_site_url: Some(page_url.clone()),
                token: state.add_token,
            };
            state.adding_feed_url = Some(state.feed_url.clone());
            state.feed_candidates = None;
            state.dismiss_prompt(FeedPrompt::Discovery);
            vec![UiCommand::Feeds(command)]
        }

        FeedsPageIntent::ClearRefreshStatus { revision, message } => {
            if refresh_status_matches(revision, &message, state.status_revision, &state.status) {
                state.status.clear();
            }
            Vec::new()
        }
        FeedsPageIntent::LoadRequested => vec![UiCommand::Feeds(FeedsCommand::LoadSnapshot)],
        FeedsPageIntent::FeedUrlChanged(value) => {
            clear_pending_confirmations(state);
            state.feed_candidates = None;
            state.dismiss_prompt(FeedPrompt::Discovery);
            state.feed_url = value;
            Vec::new()
        }
        FeedsPageIntent::ConfigTextChanged(value) => {
            clear_pending_confirmations(state);
            state.config_text = value;
            Vec::new()
        }
        FeedsPageIntent::OpmlTextChanged(value) => {
            clear_pending_confirmations(state);
            state.opml_text = value;
            Vec::new()
        }
        FeedsPageIntent::AddFeedRequested => {
            if state.adding_feed_url.is_some() {
                return Vec::new();
            }
            clear_pending_confirmations(state);
            state.adding_feed_url = Some(state.feed_url.clone());
            state.add_token = state.add_token.wrapping_add(1);
            vec![UiCommand::Feeds(FeedsCommand::AddFeed {
                raw_url: state.feed_url.clone(),
                fallback_site_url: None,
                token: state.add_token,
            })]
        }
        FeedsPageIntent::AddFeedFinished { token, saved } => {
            if token != state.add_token {
                return Vec::new();
            }
            // Adding includes the first network refresh. Keep a new address typed while
            // that request was running; only the successfully submitted draft is cleared.
            if let Some(submitted_url) = state.adding_feed_url.take()
                && saved
                && state.feed_url == submitted_url
            {
                state.feed_url.clear();
            }
            Vec::new()
        }
        FeedsPageIntent::RefreshAllRequested => {
            clear_pending_confirmations(state);
            vec![UiCommand::Shell(ShellCommand::ManualRefresh)]
        }
        FeedsPageIntent::RefreshFeedRequested { feed_id, feed_title } => {
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::RefreshFeed { feed_id, feed_title })]
        }
        FeedsPageIntent::RemoveFeedRequested { feed_id, feed_title } => {
            if state.removing_feed.is_some() {
                return Vec::new();
            }
            state.config_import.cancel_confirmation();
            state.dismiss_prompt(FeedPrompt::Import);
            if state.pending_delete_feed != Some(feed_id) {
                state.pending_delete_feed = Some(feed_id);
                state
                    .show_prompt(FeedPrompt::Remove, format!("再次点击即可删除订阅：{feed_title}"));
                return Vec::new();
            }

            state.pending_delete_feed = None;
            state.dismiss_prompt(FeedPrompt::Remove);
            state.removing_feed = Some(feed_id);
            vec![UiCommand::Feeds(FeedsCommand::RemoveFeed { feed_id, feed_title })]
        }
        FeedsPageIntent::CancelRemoveFeed(feed_id) => {
            if state.pending_delete_feed == Some(feed_id) && state.removing_feed.is_none() {
                state.pending_delete_feed = None;
                state.status_revision = state.status_revision.wrapping_add(1);
                state.set_status("已取消删除订阅。", "info");
            }
            Vec::new()
        }
        FeedsPageIntent::ExportConfigRequested => {
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::ExportConfig)]
        }
        FeedsPageIntent::ImportConfigRequested => {
            if state.config_import == ConfigImportState::Importing {
                return Vec::new();
            }
            state.pending_delete_feed = None;
            state.dismiss_prompt(FeedPrompt::Remove);
            let Some(expected) = state.fingerprint.clone() else {
                state.config_import.cancel_confirmation();
                state.set_status("订阅列表尚未载入，载入后再导入配置。", "info");
                return Vec::new();
            };
            if state.config_import == ConfigImportState::Idle {
                state.config_import = ConfigImportState::Confirming;
                state.show_prompt(FeedPrompt::Import, "导入配置会按配置包覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击才会执行。");
                return Vec::new();
            }

            state.config_import = ConfigImportState::Importing;
            state.set_status("正在导入配置包…", "info");
            vec![UiCommand::Feeds(FeedsCommand::ImportConfig {
                raw: state.config_text.clone(),
                expected,
            })]
        }
        FeedsPageIntent::ExportOpmlRequested => {
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::ExportOpml)]
        }
        FeedsPageIntent::ImportOpmlRequested => {
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::ImportOpml { raw: state.opml_text.clone() })]
        }
        FeedsPageIntent::SnapshotLoaded(result) => {
            match result {
                Ok(snapshot) => {
                    // A confirmation was asked against the configuration shown; it changed, so
                    // the destructive step asks again (C4b item 2).
                    let changed = state
                        .fingerprint
                        .as_ref()
                        .is_some_and(|shown| *shown != snapshot.fingerprint);
                    if changed
                        && (state.config_import == ConfigImportState::Confirming
                            || state.pending_delete_feed.is_some())
                    {
                        clear_pending_confirmations(state);
                        state.status_revision = state.status_revision.wrapping_add(1);
                        state.set_status("订阅或设置已变化，请重新确认。", "info");
                    }
                    state.feed_count = snapshot.feed_count;
                    state.entry_count = snapshot.entry_count;
                    state.unread_count = snapshot.unread_count;
                    state.archived_count = snapshot.archived_count;
                    state.feeds = snapshot.feeds;
                    state.fingerprint = Some(snapshot.fingerprint);
                }
                Err(failure) => {
                    state.set_status(failure.message(), failure.tone());
                }
            }
            Vec::new()
        }
        FeedsPageIntent::ConfigTextExported(raw) => {
            state.config_import.cancel_confirmation();
            state.config_text = raw;
            Vec::new()
        }
        FeedsPageIntent::OpmlTextExported(raw) => {
            state.opml_text = raw;
            Vec::new()
        }
        FeedsPageIntent::ConfigImportFinished => {
            state.config_import = ConfigImportState::Idle;
            Vec::new()
        }
        FeedsPageIntent::PendingDeleteFeedSet(pending) => {
            state.pending_delete_feed = pending;
            if pending.is_none() {
                // Both success and failure release the existing runtime's delete gate.
                state.removing_feed = None;
            }
            Vec::new()
        }
        FeedsPageIntent::SetStatus { message, tone } => {
            state.status_revision = state.status_revision.wrapping_add(1);
            state.set_status(message, tone);
            Vec::new()
        }
        FeedsPageIntent::Failed(failure) => {
            state.status_revision = state.status_revision.wrapping_add(1);
            state.set_status(failure.message(), failure.tone());
            Vec::new()
        }
        FeedsPageIntent::BumpReload => {
            state.reload_tick += 1;
            Vec::new()
        }
        // 外观属于 shell 而不是订阅页状态，`FeedsPageSession` 在进入 reducer 之前处理。
        FeedsPageIntent::SettingsReplaced(_) => Vec::new(),
    }
}

fn clear_pending_confirmations(state: &mut FeedsPageState) {
    state.dismiss_prompt(FeedPrompt::Remove);
    state.dismiss_prompt(FeedPrompt::Import);
    state.config_import.cancel_confirmation();
    state.pending_delete_feed = None;
}

#[cfg(test)]
mod tests {
    use super::super::intent::FeedsPageSnapshot;
    use super::*;

    #[test]
    fn confirmed_import_owns_its_slot_until_the_receipt() {
        let mut state = loaded_state();
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested).is_empty()
        );
        assert_eq!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested).len(),
            1
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::ConfigTextChanged("next".into()));
        assert_eq!(state.config_import, ConfigImportState::Importing);
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested).is_empty()
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::ConfigImportFinished);
        assert_eq!(state.config_text, "next");
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested).is_empty()
        );
        assert_eq!(state.config_import, ConfigImportState::Confirming);
    }

    #[test]
    fn editing_text_retires_only_the_pending_prompt() {
        let mut state = FeedsPageState::new();
        let ask =
            FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Original".into() };
        reduce_feeds_page_intent(&mut state, ask.clone());
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::ConfigTextChanged("{".into()));
        assert!(state.status.is_empty());
        assert_eq!(state.pending_delete_feed, None);

        reduce_feeds_page_intent(&mut state, ask);
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::SetStatus {
                message: "刷新订阅失败".into(), tone: "error".into()
            },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::FeedUrlChanged("x".into()));
        assert_eq!(state.status, "刷新订阅失败");
        assert_eq!(state.status_tone, "error");
        assert_eq!(state.pending_delete_feed, None);
    }

    fn edit_details() -> rssr_domain::FeedEditDetails {
        rssr_domain::FeedEditDetails {
            feed_id: 42,
            url: "https://example.com/feed".into(),
            original_title: Some("Original".into()),
            custom_title: None,
        }
    }

    #[test]
    fn editing_clears_previous_destructive_confirmations() {
        let mut state = loaded_state();
        for (confirmation, pending) in [
            (
                FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Original".into() },
                (Some(42), false),
            ),
            (FeedsPageIntent::ImportConfigRequested, (None, true)),
        ] {
            assert!(reduce_feeds_page_intent(&mut state, confirmation).is_empty());
            assert_eq!(
                (state.pending_delete_feed, state.config_import == ConfigImportState::Confirming),
                pending
            );
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
            assert_eq!(state.pending_delete_feed, None);
            assert_eq!(state.config_import, ConfigImportState::Idle);
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditClosed);
        }
        assert!(
            reduce_feeds_page_intent(
                &mut state,
                FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Original".into() },
            )
            .is_empty(),
            "deleting after an edit must require a fresh confirmation"
        );
    }

    #[test]
    fn rejected_open_during_save_preserves_page_confirmations_and_feedback() {
        let mut state = FeedsPageState::new();
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
        let generation = state.edit.generation();
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded { feed_id: 42, generation, result: Ok(edit_details()) },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested);
        state.pending_delete_feed = Some(7);
        state.config_import = ConfigImportState::Confirming;
        state.status = "existing".into();
        state.status_revision = u64::MAX;
        let before = state.clone();
        assert!(reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(7)).is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn accepted_save_success_publishes_reload_and_feedback_once() {
        let mut state = FeedsPageState::new();
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
        let generation = state.edit.generation();
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded { feed_id: 42, generation, result: Ok(edit_details()) },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested);
        state.reload_tick = 5;
        state.status_revision = 9;
        state.feed_count = 6;
        let complete = FeedsPageIntent::EditSaved { feed_id: 42, generation, result: Ok(()) };
        assert!(reduce_feeds_page_intent(&mut state, complete.clone()).is_empty());
        assert_eq!(state.reload_tick, 6);
        assert_eq!(state.status, "来源已更新。");
        assert_eq!(state.status_tone, "success");
        assert_eq!(state.status_revision, 9);
        assert_eq!(state.feed_count, 6);
        assert!(state.edit.feed_id().is_none());
        let completed = state.clone();
        reduce_feeds_page_intent(&mut state, complete);
        assert_eq!(state, completed);
    }

    #[test]
    fn old_edit_load_cannot_replace_reopened_draft_or_release_save_gate() {
        let mut state = FeedsPageState::new();
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
        let older = state.edit.generation();
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditClosed);
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
        let latest = state.edit.generation();
        assert_ne!(older, latest);
        // A late failure must not dismiss the new visit's loading state either.
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded {
                feed_id: 42,
                generation: older,
                result: Err(crate::ui::failure::plain("old read failed")),
            },
        );
        assert!(state.edit.is_busy());
        assert!(state.edit.error().is_none());
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded {
                feed_id: 42,
                generation: latest,
                result: Ok(edit_details()),
            },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditTitleChanged("My draft".into()));
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested);
        // The first visit's read finishes after the second visit has started saving.
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded {
                feed_id: 42,
                generation: older,
                result: Ok(edit_details()),
            },
        );
        assert_eq!(state.edit.details().unwrap().custom_title.as_deref(), Some("My draft"));
        assert!(state.edit.is_busy(), "a stale read must not make an in-flight save dismissible");
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditSaved { feed_id: 42, generation: older, result: Ok(()) },
        );
        assert_eq!(state.edit.feed_id(), Some(42));
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditClosed);
        assert_eq!(state.edit.feed_id(), Some(42), "saving still blocks dismissal");
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditSaved {
                feed_id: 42,
                generation: latest,
                result: Err(crate::ui::failure::plain("save failed")),
            },
        );
        assert!(!state.edit.is_busy());
        assert_eq!(state.edit.error(), Some("测试失败：save failed"));
        assert_eq!(state.edit.details().unwrap().custom_title.as_deref(), Some("My draft"));
    }

    #[test]
    fn remove_feed_first_request_sets_pending_without_command() {
        let mut state = FeedsPageState::new();

        let effects = reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Example".to_string() },
        );

        assert!(effects.is_empty());
        assert_eq!(state.pending_delete_feed, Some(42));
        assert_eq!(state.status, "再次点击即可删除订阅：Example");
        assert_eq!(state.status_tone, "info");
    }

    #[test]
    fn remove_feed_confirmed_request_emits_execution_command() {
        let mut state = FeedsPageState::new();
        state.pending_delete_feed = Some(42);

        let effects = reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Example".to_string() },
        );

        assert_eq!(effects.len(), 1);
        assert_eq!(state.pending_delete_feed, None);
        assert_eq!(state.removing_feed, Some(42));
        match &effects[0] {
            UiCommand::Feeds(FeedsCommand::RemoveFeed { feed_id, feed_title }) => {
                assert_eq!(*feed_id, 42);
                assert_eq!(feed_title, "Example");
            }
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    #[test]
    fn cancel_delete_only_dismisses_its_own_confirmation_and_requires_a_fresh_one() {
        let mut state = FeedsPageState::new();
        state.pending_delete_feed = Some(42);

        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(41)).is_empty()
        );
        assert_eq!(state.pending_delete_feed, Some(42), "a stale cancel cannot affect another row");
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(42)).is_empty()
        );
        assert_eq!(state.pending_delete_feed, None);
        assert_eq!(state.status, "已取消删除订阅。");
        assert!(
            reduce_feeds_page_intent(
                &mut state,
                FeedsPageIntent::RemoveFeedRequested {
                    feed_id: 42,
                    feed_title: "Example".to_string(),
                },
            )
            .is_empty(),
            "cancel must discard the previous destructive confirmation"
        );
        assert_eq!(state.pending_delete_feed, Some(42));
        assert_eq!(state.removing_feed, None);
    }

    #[test]
    fn confirmed_delete_cannot_be_cancelled_or_resubmitted_before_completion() {
        let mut state = FeedsPageState::new();
        state.pending_delete_feed = Some(42);
        let request =
            FeedsPageIntent::RemoveFeedRequested { feed_id: 42, feed_title: "Example".to_string() };
        assert_eq!(reduce_feeds_page_intent(&mut state, request.clone()).len(), 1);

        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(42)).is_empty()
        );
        assert_eq!(state.removing_feed, Some(42));
        assert!(reduce_feeds_page_intent(&mut state, request.clone()).is_empty());
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::RefreshAllRequested);
        assert_eq!(
            state.removing_feed,
            Some(42),
            "other actions cannot release an in-flight delete"
        );
        assert!(reduce_feeds_page_intent(&mut state, request.clone()).is_empty());

        reduce_feeds_page_intent(&mut state, FeedsPageIntent::PendingDeleteFeedSet(None));
        assert_eq!(state.removing_feed, None);
        assert!(
            reduce_feeds_page_intent(&mut state, request).is_empty(),
            "retrying a failed deletion needs a new confirmation"
        );
        assert_eq!(state.pending_delete_feed, Some(42));
    }

    fn loaded_state() -> FeedsPageState {
        let mut state = FeedsPageState::new();
        state.fingerprint = Some(fingerprint());
        state
    }

    fn fingerprint() -> rssr_domain::ConfigFingerprint {
        rssr_domain::ConfigFingerprint::compute(Vec::new(), &rssr_domain::UserSettings::default())
    }

    /// Until a snapshot is shown there is no configuration to replace knowingly.
    #[test]
    fn import_config_waits_for_the_snapshot() {
        let mut state = FeedsPageState::new();
        state.config_import = ConfigImportState::Confirming;

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.config_import, ConfigImportState::Idle);
        assert!(state.status.contains("尚未载入"));
    }

    #[test]
    fn import_config_first_request_sets_pending_without_command() {
        let mut state = loaded_state();

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.config_import, ConfigImportState::Confirming);
        assert_eq!(
            state.status,
            "导入配置会按配置包覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击才会执行。"
        );
        assert_eq!(state.status_tone, "info");
    }

    #[test]
    fn import_config_confirmed_request_emits_execution_command() {
        let mut state = loaded_state();
        state.config_import = ConfigImportState::Confirming;
        state.config_text = "{\"feeds\":[]}".to_string();

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert_eq!(effects.len(), 1);
        match &effects[0] {
            UiCommand::Feeds(FeedsCommand::ImportConfig { raw, expected }) => {
                assert_eq!(raw, "{\"feeds\":[]}");
                assert_eq!(expected, &fingerprint());
            }
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    #[test]
    fn unrelated_user_action_clears_pending_delete_confirmation() {
        let mut state = FeedsPageState::new();
        state.pending_delete_feed = Some(42);

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::RefreshAllRequested);

        assert_eq!(effects.len(), 1);
        assert_eq!(state.pending_delete_feed, None);
        match &effects[0] {
            UiCommand::Shell(ShellCommand::ManualRefresh) => {}
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    #[test]
    fn unrelated_user_action_clears_pending_config_import_confirmation() {
        let mut state = FeedsPageState::new();
        state.config_import = ConfigImportState::Confirming;

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ExportOpmlRequested);

        assert_eq!(effects.len(), 1);
        assert_eq!(state.config_import, ConfigImportState::Idle);
        match &effects[0] {
            UiCommand::Feeds(FeedsCommand::ExportOpml) => {}
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    #[test]
    fn exported_config_text_clears_pending_config_import_confirmation() {
        let mut state = FeedsPageState::new();
        state.config_import = ConfigImportState::Confirming;

        let effects = reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::ConfigTextExported("{\"feeds\":[]}".to_string()),
        );

        assert!(effects.is_empty());
        assert_eq!(state.config_import, ConfigImportState::Idle);
        assert_eq!(state.config_text, "{\"feeds\":[]}");
    }

    #[test]
    fn switching_confirmation_domains_clears_previous_pending_state() {
        let mut state = loaded_state();
        state.pending_delete_feed = Some(42);

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.pending_delete_feed, None);
        assert_eq!(state.config_import, ConfigImportState::Confirming);
    }

    fn snapshot_of(title: &str) -> FeedsPageIntent {
        let feed = rssr_domain::FingerprintFeed {
            id: 7,
            url: "https://example.com/feed.xml",
            generation: 1,
            custom_title: Some(title),
            folder: None,
        };
        FeedsPageIntent::SnapshotLoaded(Ok(FeedsPageSnapshot {
            unread_count: 0,
            archived_count: 0,
            feeds: Vec::new(),
            feed_count: 1,
            entry_count: 0,
            fingerprint: rssr_domain::ConfigFingerprint::compute(
                vec![feed],
                &rssr_domain::UserSettings::default(),
            ),
        }))
    }

    /// A confirmation asked against the configuration shown is dropped when a read shows it
    /// changed (another browser, a job): the destructive step asks again (C4b item 2). The same
    /// configuration read again keeps it; the first read has nothing to compare.
    #[test]
    fn a_changed_configuration_drops_waiting_confirmations() {
        let mut state = FeedsPageState::new();
        state.config_import = ConfigImportState::Confirming;
        reduce_feeds_page_intent(&mut state, snapshot_of("A"));
        assert_eq!(state.config_import, ConfigImportState::Confirming, "the first read");

        reduce_feeds_page_intent(&mut state, snapshot_of("A"));
        assert_eq!(state.config_import, ConfigImportState::Confirming, "unchanged");

        reduce_feeds_page_intent(&mut state, snapshot_of("B"));
        assert_eq!(state.config_import, ConfigImportState::Idle);
        assert_eq!(state.status, "订阅或设置已变化，请重新确认。");

        state.pending_delete_feed = Some(7);
        reduce_feeds_page_intent(&mut state, snapshot_of("C"));
        assert_eq!(state.pending_delete_feed, None);
    }

    /// An add's results apply to that add only: an older one's end or candidates do not release
    /// the gate of the add now running (C4b item 3, R2-02).
    #[test]
    fn an_add_result_reaches_only_its_operation() {
        let mut state = FeedsPageState::new();
        state.feed_url = "https://example.com".into();
        let commands = reduce_feeds_page_intent(&mut state, FeedsPageIntent::AddFeedRequested);
        let [UiCommand::Feeds(FeedsCommand::AddFeed { token, .. })] = commands.as_slice() else {
            panic!("{commands:?}")
        };
        let token = *token;
        let older = token.wrapping_sub(1);
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::FeedCandidates {
                token: older,
                page_url: "https://example.com".parse().unwrap(),
                candidates: Vec::new(),
            },
        );
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::AddFeedFinished { token: older, saved: true },
        );
        assert!(state.adding_feed_url.is_some(), "still adding");
        assert!(state.feed_candidates.is_none());
        assert_eq!(state.feed_url, "https://example.com");

        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::AddFeedFinished { token, saved: true },
        );
        assert!(state.adding_feed_url.is_none());
        assert!(state.feed_url.is_empty());
    }
}
