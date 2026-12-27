pub(crate) use rssr_presentation::commands::reduce_feeds_page_intent;

#[cfg(test)]
mod tests {
    use super::super::{
        intent::{FeedsPageIntent, FeedsPageSnapshot},
        state::FeedsPageState,
    };
    use super::reduce_feeds_page_intent;
    use crate::ui::{FeedsCommand, ShellCommand, UiCommand};

    use rssr_presentation::subscriptions::exchange::{
        Confirmation, Decision, Format, Submission, Work,
    };

    fn task(commands: Vec<UiCommand>) -> Submission {
        let [UiCommand::Feeds(FeedsCommand::Exchange(work))] = commands.as_slice() else {
            panic!("expected one exchange task, got {commands:?}")
        };
        work.clone()
    }

    fn open_edit(state: &mut FeedsPageState) -> u64 {
        let commands = reduce_feeds_page_intent(state, FeedsPageIntent::EditRequested(42));
        let [UiCommand::Feeds(FeedsCommand::LoadEdit { feed_id: 42, generation })] =
            commands.as_slice()
        else {
            panic!("expected one edit load, got {commands:?}")
        };
        *generation
    }

    fn edit_details() -> rssr_domain::FeedEditDetails {
        rssr_domain::FeedEditDetails {
            revision: rssr_domain::FeedRevision("fixture".into()),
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
                FeedsPageIntent::RemoveFeedRequested {
                    revision: rssr_domain::FeedRevision("fixture".into()),
                    feed_id: 42,
                    feed_title: "Original".into(),
                },
                Some(Confirmation::Remove(42)),
            ),
            (FeedsPageIntent::ImportConfigRequested, Some(Confirmation::ImportConfig)),
        ] {
            assert!(reduce_feeds_page_intent(&mut state, confirmation).is_empty());
            assert_eq!(state.exchange.confirmation(), pending);
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(42));
            assert_eq!(state.exchange.confirmation(), None);
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditClosed);
        }
        assert!(
            reduce_feeds_page_intent(
                &mut state,
                FeedsPageIntent::RemoveFeedRequested {
                    revision: rssr_domain::FeedRevision("fixture".into()),
                    feed_id: 42,
                    feed_title: "Original".into()
                },
            )
            .is_empty(),
            "deleting after an edit must require a fresh confirmation"
        );
    }

    #[test]
    fn queued_actions_cannot_edit_or_refresh_a_row_being_removed() {
        let mut state = FeedsPageState::new();
        let remove = FeedsPageIntent::RemoveFeedRequested {
            revision: rssr_domain::FeedRevision("fixture".into()),
            feed_id: 42,
            feed_title: "A".into(),
        };
        reduce_feeds_page_intent(&mut state, remove.clone());
        let submitted = task(reduce_feeds_page_intent(&mut state, remove));
        for intent in [
            FeedsPageIntent::EditRequested(42),
            FeedsPageIntent::RefreshFeedRequested { feed_id: 42, feed_title: "A".into() },
        ] {
            let before = state.clone();
            assert!(reduce_feeds_page_intent(&mut state, intent).is_empty());
            assert_eq!(state, before);
        }
        assert_eq!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(43)).len(),
            1
        );
        assert!(state.exchange.finish(submitted.ticket(), None));
        let refresh = FeedsPageIntent::RefreshFeedRequested { feed_id: 42, feed_title: "A".into() };
        assert_eq!(reduce_feeds_page_intent(&mut state, refresh).len(), 1);
    }

    #[test]
    fn a_blank_edit_url_cannot_bypass_the_disabled_save_button() {
        let mut state = FeedsPageState::new();
        let generation = state.edit.begin_load(42).unwrap();
        state.edit.finish_load(42, generation, Ok(edit_details()));
        state.edit.change_url("  ".into());
        let before = state.clone();
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested).is_empty()
        );
        assert_eq!(state, before);
    }

    #[test]
    fn rejected_open_during_save_preserves_page_confirmations_and_feedback() {
        let mut state = FeedsPageState::new();
        let generation = open_edit(&mut state);
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded { feed_id: 42, generation, result: Ok(edit_details()) },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested);
        assert_eq!(
            state.exchange.remove(7, "A", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );
        state.feedback.message = "existing".into();
        state.feedback.revision = u64::MAX;
        let before = state.clone();
        assert!(reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditRequested(7)).is_empty());
        assert_eq!(state, before);
    }

    #[test]
    fn accepted_save_success_publishes_reload_and_feedback_once() {
        let mut state = FeedsPageState::new();
        let generation = open_edit(&mut state);
        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::EditLoaded { feed_id: 42, generation, result: Ok(edit_details()) },
        );
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditSaveRequested);
        state.reload_tick = 5;
        state.feedback.revision = 9;
        state.feed_count = 6;
        let complete = FeedsPageIntent::EditSaved { feed_id: 42, generation, result: Ok(()) };
        assert!(reduce_feeds_page_intent(&mut state, complete.clone()).is_empty());
        assert_eq!(state.reload_tick, 6);
        assert_eq!(state.feedback.message, "来源已更新。");
        assert_eq!(state.feedback.tone, "success");
        assert_eq!(state.feedback.revision, 9);
        assert_eq!(state.feed_count, 6);
        assert!(state.edit.feed_id().is_none());
        let completed = state.clone();
        reduce_feeds_page_intent(&mut state, complete);
        assert_eq!(state, completed);
    }

    #[test]
    fn old_edit_load_cannot_replace_reopened_draft_or_release_save_gate() {
        let mut state = FeedsPageState::new();
        let older = open_edit(&mut state);
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::EditClosed);
        let latest = open_edit(&mut state);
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
            FeedsPageIntent::RemoveFeedRequested {
                revision: rssr_domain::FeedRevision("fixture".into()),
                feed_id: 42,
                feed_title: "Example".to_string(),
            },
        );

        assert!(effects.is_empty());
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::Remove(42)));
        assert_eq!(state.feedback.message, "再次点击即可删除订阅：Example");
        assert_eq!(state.feedback.tone, "info");
    }

    #[test]
    fn remove_feed_confirmed_request_emits_execution_command() {
        let mut state = FeedsPageState::new();
        assert_eq!(
            state.exchange.remove(42, "Example", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );

        let effects = reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::RemoveFeedRequested {
                revision: rssr_domain::FeedRevision("fixture".into()),
                feed_id: 42,
                feed_title: "Example".to_string(),
            },
        );

        assert_eq!(effects.len(), 1);
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(state.exchange.removing(), Some(42));
        assert_eq!(
            task(effects).into_work(),
            Work::Remove {
                expected: rssr_domain::FeedRevision("fixture".into()),
                feed_id: 42,
                feed_title: "Example".into()
            }
        );
    }

    #[test]
    fn cancel_delete_only_dismisses_its_own_confirmation_and_requires_a_fresh_one() {
        let mut state = FeedsPageState::new();
        assert_eq!(
            state.exchange.remove(42, "Example", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );

        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(41)).is_empty()
        );
        assert_eq!(
            state.exchange.confirmation(),
            Some(Confirmation::Remove(42)),
            "a stale cancel cannot affect another row"
        );
        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(42)).is_empty()
        );
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(state.feedback.message, "已取消删除订阅。");
        assert!(
            reduce_feeds_page_intent(
                &mut state,
                FeedsPageIntent::RemoveFeedRequested {
                    revision: rssr_domain::FeedRevision("fixture".into()),
                    feed_id: 42,
                    feed_title: "Example".to_string(),
                },
            )
            .is_empty(),
            "cancel must discard the previous destructive confirmation"
        );
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::Remove(42)));
        assert_eq!(state.exchange.removing(), None);
    }

    #[test]
    fn confirmed_delete_cannot_be_cancelled_or_resubmitted_before_completion() {
        let mut state = FeedsPageState::new();
        assert_eq!(
            state.exchange.remove(42, "Example", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );
        let request = FeedsPageIntent::RemoveFeedRequested {
            revision: rssr_domain::FeedRevision("fixture".into()),
            feed_id: 42,
            feed_title: "Example".to_string(),
        };
        let submitted = task(reduce_feeds_page_intent(&mut state, request.clone()));

        assert!(
            reduce_feeds_page_intent(&mut state, FeedsPageIntent::CancelRemoveFeed(42)).is_empty()
        );
        assert_eq!(state.exchange.removing(), Some(42));
        assert!(reduce_feeds_page_intent(&mut state, request.clone()).is_empty());
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::RefreshAllRequested);
        assert_eq!(
            state.exchange.removing(),
            Some(42),
            "other actions cannot release an in-flight delete"
        );
        assert!(reduce_feeds_page_intent(&mut state, request.clone()).is_empty());

        assert!(state.exchange.finish(submitted.ticket(), None));
        assert_eq!(state.exchange.removing(), None);
        assert!(
            reduce_feeds_page_intent(&mut state, request).is_empty(),
            "retrying a failed deletion needs a new confirmation"
        );
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::Remove(42)));
    }

    fn loaded_state() -> FeedsPageState {
        let mut state = FeedsPageState::new();
        state.exchange.show_snapshot(fingerprint());
        state
    }

    fn fingerprint() -> rssr_domain::ConfigFingerprint {
        rssr_domain::ConfigFingerprint::compute(Vec::new(), &rssr_domain::UserSettings::default())
    }

    /// Until a snapshot is shown there is no configuration to replace knowingly.
    #[test]
    fn import_config_waits_for_the_snapshot() {
        let mut state = FeedsPageState::new();
        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.exchange.confirmation(), None);
        assert!(state.feedback.message.contains("尚未载入"));
    }

    #[test]
    fn import_config_first_request_sets_pending_without_command() {
        let mut state = loaded_state();

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::ImportConfig));
        assert_eq!(
            state.feedback.message,
            "导入配置会按配置包覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击才会执行。"
        );
        assert_eq!(state.feedback.tone, "info");
    }

    #[test]
    fn import_config_confirmed_request_emits_execution_command() {
        let mut state = loaded_state();
        state.exchange.change_text(Format::Config, "{\"feeds\":[]}".into());
        assert_eq!(state.exchange.import_config(), Decision::Confirm);
        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);
        assert_eq!(
            task(effects).into_work(),
            Work::ImportConfig { raw: "{\"feeds\":[]}".into(), expected: fingerprint() }
        );
    }

    #[test]
    fn confirmed_import_owns_its_slot_until_the_receipt() {
        let mut state = loaded_state();
        let import = FeedsPageIntent::ImportConfigRequested;
        assert!(reduce_feeds_page_intent(&mut state, import.clone()).is_empty());
        let work = task(reduce_feeds_page_intent(&mut state, import.clone()));
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::ConfigTextChanged("next".into()));
        assert!(state.exchange.importing(Format::Config));
        assert!(reduce_feeds_page_intent(&mut state, import.clone()).is_empty());
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(state.feedback.message, "正在导入配置包…");

        assert!(state.exchange.finish(work.ticket(), None));
        assert_eq!(state.exchange.text(Format::Config), "next");
        assert!(reduce_feeds_page_intent(&mut state, import).is_empty());
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::ImportConfig));
    }

    #[test]
    fn unrelated_user_action_clears_pending_delete_confirmation() {
        let mut state = FeedsPageState::new();
        assert_eq!(
            state.exchange.remove(42, "Example", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::RefreshAllRequested);

        assert_eq!(effects.len(), 1);
        assert_eq!(state.exchange.confirmation(), None);
        match &effects[0] {
            UiCommand::Shell(ShellCommand::ManualRefresh) => {}
            other => panic!("unexpected effect: {other:?}"),
        }
    }

    #[test]
    fn unrelated_user_action_clears_pending_config_import_confirmation() {
        let mut state = loaded_state();
        assert_eq!(state.exchange.import_config(), Decision::Confirm);
        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ExportOpmlRequested);
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(task(effects).into_work(), Work::Export(Format::Opml));
    }

    #[test]
    fn exported_config_text_clears_pending_config_import_confirmation() {
        let mut state = loaded_state();
        let task =
            task(reduce_feeds_page_intent(&mut state, FeedsPageIntent::ExportConfigRequested));
        assert_eq!(state.exchange.import_config(), Decision::Confirm);
        assert!(state.exchange.finish(task.ticket(), Some("exported".into())));
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(state.exchange.text(Format::Config), "exported");
    }

    #[test]
    fn editing_text_retires_only_the_pending_prompt() {
        use FeedsPageIntent::*;
        for ask in [
            ImportConfigRequested,
            RemoveFeedRequested {
                revision: rssr_domain::FeedRevision("fixture".into()),
                feed_id: 7,
                feed_title: "Example".into(),
            },
        ] {
            for change in [
                FeedUrlChanged("next".into()),
                ConfigTextChanged("{".into()),
                OpmlTextChanged("draft".into()),
            ] {
                let mut state = loaded_state();
                reduce_feeds_page_intent(&mut state, ask.clone());
                assert!(state.feedback.message.contains("再次点击"));
                reduce_feeds_page_intent(&mut state, change.clone());
                assert_eq!(state.exchange.confirmation(), None);
                assert!(state.feedback.message.is_empty());

                reduce_feeds_page_intent(&mut state, ask.clone());
                reduce_feeds_page_intent(
                    &mut state,
                    SetStatus { message: "刷新订阅失败".into(), tone: "error".into() },
                );
                reduce_feeds_page_intent(&mut state, change);
                assert_eq!(state.exchange.confirmation(), None);
                assert_eq!(state.feedback.message, "刷新订阅失败");
                assert_eq!(state.feedback.tone, "error");
            }
        }
    }

    #[test]
    fn switching_confirmation_domains_clears_previous_pending_state() {
        let mut state = loaded_state();
        assert_eq!(
            state.exchange.remove(42, "Example", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );

        let effects = reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);

        assert!(effects.is_empty());
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::ImportConfig));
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
        assert_eq!(
            state.exchange.remove(7, "A", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );
        reduce_feeds_page_intent(&mut state, snapshot_of("A"));
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::Remove(7)), "first read");
        reduce_feeds_page_intent(&mut state, FeedsPageIntent::ImportConfigRequested);
        reduce_feeds_page_intent(&mut state, snapshot_of("A"));
        assert_eq!(state.exchange.confirmation(), Some(Confirmation::ImportConfig), "unchanged");
        reduce_feeds_page_intent(&mut state, snapshot_of("B"));
        assert_eq!(state.exchange.confirmation(), None);
        assert_eq!(state.feedback.message, "订阅或设置已变化，请重新确认。");

        assert_eq!(
            state.exchange.remove(7, "A", rssr_domain::FeedRevision("fixture".into())),
            Decision::Confirm
        );
        reduce_feeds_page_intent(&mut state, snapshot_of("C"));
        assert_eq!(state.exchange.confirmation(), None);
    }

    /// An add's results apply to that add only: an older one's end or candidates do not release
    /// the gate of the add now running (C4b item 3, R2-02).
    #[test]
    fn an_add_result_reaches_only_its_operation() {
        let mut state = FeedsPageState::new();
        state.discovery.change_draft("https://example.com".into());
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
        assert!(state.discovery.pending_token().is_some(), "still adding");
        assert!(state.discovery.candidates().is_empty());
        assert_eq!(state.discovery.draft(), "https://example.com");

        reduce_feeds_page_intent(
            &mut state,
            FeedsPageIntent::AddFeedFinished { token, saved: true },
        );
        assert!(state.discovery.pending_token().is_none());
        assert!(state.discovery.draft().is_empty());
    }
}
