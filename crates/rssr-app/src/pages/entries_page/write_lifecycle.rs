//! Exercise the shared write transitions with the production list reducer and receipt types.
#[cfg(test)]
mod tests {
    use super::super::{
        intent::{self, EntriesPageIntent},
        reducer::reduce_entries_page_intent as reduce,
        state::EntriesPageState,
    };
    use rssr_domain::EntryBatchAction;
    use rssr_domain::{EntrySummary, ReadFilter};
    use rssr_presentation::article_writes::{
        BatchPhase, BatchWrite, EntryWriteAvailability, WriteEffect,
    };

    fn state() -> EntriesPageState {
        let mut state = EntriesPageState::new();
        reduce(&mut state, EntriesPageIntent::PreferencesLoaded);
        reduce(
            &mut state,
            EntriesPageIntent::SetEntries {
                entries: (1..=3)
                    .map(|id| EntrySummary {
                        id,
                        feed_id: 1,
                        title: format!("Entry {id}"),
                        feed_title: "Feed".into(),
                        published_at: None,
                        is_read: false,
                        is_starred: false,
                    })
                    .collect(),
                archived_count: 0,
                truncated: false,
            },
        );
        state
    }

    fn start_bulk(state: &mut EntriesPageState, writing: bool) -> BatchWrite {
        let phase = if writing { BatchPhase::Writing } else { BatchPhase::Preview };
        state.writes.start_batch(state.selection.ids(), EntryBatchAction::Archive, phase).unwrap().0
    }

    fn apply(
        state: &mut EntriesPageState,
        effects: impl Iterator<Item = WriteEffect<EntriesPageIntent>>,
    ) -> usize {
        let mut refreshes = 0;
        for effect in effects {
            match effect {
                WriteEffect::Publish(intent) => reduce(state, intent),
                WriteEffect::FinishEntry(id) => {
                    reduce(state, EntriesPageIntent::EntryWriteFinished(id))
                }
                WriteEffect::Reread => refreshes += 1,
            }
        }
        refreshes
    }

    #[test]
    fn separate_rows_can_write_while_duplicates_and_batches_wait() {
        use EntryWriteAvailability::{BlockedByBatch, Pending, Ready};

        let mut state = state();
        assert!(!state.writes.can_start_batch(state.selection.ids()));
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        assert!(state.writes.can_start_batch(state.selection.ids()));
        assert_eq!(state.writes.availability(1), Ready);
        let first = state.writes.start_entry(1).unwrap();

        assert_eq!(state.writes.availability(1), Pending);
        assert_eq!(state.writes.availability(2), Ready);
        assert!(state.writes.start_entry(1).is_none());
        assert!(!state.writes.can_start_batch(state.selection.ids()));
        let second = state.writes.start_entry(2).unwrap();

        apply(&mut state, first.complete([], EntriesPageIntent::changes_read));
        assert_eq!(state.writes.availability(1), EntryWriteAvailability::Ready);
        assert!(state.writes.start_entry(2).is_none());
        assert!(!state.writes.can_start_batch(state.selection.ids()));
        apply(&mut state, second.complete([], EntriesPageIntent::changes_read));
        assert!(state.writes.can_start_batch(state.selection.ids()));
        let _batch = start_bulk(&mut state, true);
        assert_eq!(state.writes.availability(3), BlockedByBatch);
        assert!(state.writes.start_entry(3).is_none());
        assert!(!state.writes.can_start_batch(state.selection.ids()));
    }

    #[test]
    fn read_success_publishes_results_then_unlocks_then_refreshes_once() {
        let mut state = state();
        let request = state.writes.start_entry(1).unwrap();

        let effects = request
            .complete(
                [
                    EntriesPageIntent::SetStatus {
                        message: "saved".into(),
                        tone: "success".into(),
                    },
                    EntriesPageIntent::PatchEntryFlags {
                        entry_id: 1,
                        is_read: Some(true),
                        is_starred: None,
                    },
                ],
                EntriesPageIntent::changes_read,
            )
            .collect::<Vec<_>>();
        assert!(matches!(
            effects.as_slice(),
            [
                WriteEffect::Publish(EntriesPageIntent::SetStatus { .. }),
                WriteEffect::Publish(EntriesPageIntent::PatchEntryFlags { .. }),
                WriteEffect::FinishEntry(1),
                WriteEffect::Reread,
            ]
        ));
        assert_eq!(apply(&mut state, effects.into_iter()), 1);
        assert!(state.entries[0].is_read);
        assert_eq!(state.writes.availability(1), EntryWriteAvailability::Ready);
    }

    #[test]
    fn failed_and_starred_writes_unlock_without_refreshing_sources() {
        for failed in [false, true] {
            let mut state = state();
            let request = state.writes.start_entry(1).unwrap();

            let result = if failed {
                EntriesPageIntent::SetStatus { message: "failed".into(), tone: "error".into() }
            } else {
                EntriesPageIntent::PatchEntryFlags {
                    entry_id: 1,
                    is_read: None,
                    is_starred: Some(true),
                }
            };
            assert_eq!(
                apply(&mut state, request.complete([result], EntriesPageIntent::changes_read)),
                0
            );
            assert_eq!(state.entries[0].is_starred, !failed);
            assert!(!state.entries[0].is_read);
            assert_eq!(state.writes.availability(1), EntryWriteAvailability::Ready);
        }
    }

    #[test]
    fn batch_selection_is_an_owned_snapshot_of_only_the_selected_ids() {
        let mut state = state();
        assert!(
            state
                .writes
                .start_batch(state.selection.ids(), EntryBatchAction::Archive, BatchPhase::Writing)
                .is_none()
        );
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        reduce(&mut state, EntriesPageIntent::ToggleSelected(3));
        let (_, request) = state
            .writes
            .start_batch(state.selection.ids(), EntryBatchAction::Archive, BatchPhase::Writing)
            .unwrap();
        reduce(&mut state, EntriesPageIntent::SearchScopeChanged);
        state.writes.finish_batch();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(2));
        assert_eq!(state.selection.ids().iter().copied().collect::<Vec<_>>(), [2]);
        assert_eq!(request.entry_ids, [1, 3]);
        assert_eq!(request.action, EntryBatchAction::Archive);
    }

    #[test]
    fn a_rendered_selection_cannot_start_an_overlapping_write() {
        let mut state = state();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(3));
        let rendered = state.clone();
        let row = state.writes.start_entry(1).unwrap();

        let action = EntryBatchAction::Archive;
        assert!(rendered.writes.can_start_batch(rendered.selection.ids()));
        assert!(
            state.writes.start_batch(state.selection.ids(), action, BatchPhase::Writing).is_none(),
            "a different row is writing"
        );
        apply(&mut state, row.complete([], EntriesPageIntent::changes_read));
        let (_batch, request) =
            state.writes.start_batch(state.selection.ids(), action, BatchPhase::Writing).unwrap();
        assert_eq!(request.entry_ids, [3]);
        assert!(
            state.writes.start_batch(state.selection.ids(), action, BatchPhase::Writing).is_none(),
            "a batch is writing"
        );
    }

    #[test]
    fn filter_changes_do_not_cancel_a_committing_batch() {
        let mut state = state();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        let request = start_bulk(&mut state, true);
        reduce(&mut state, intent::set_read_filter(ReadFilter::UnreadOnly));
        reduce(&mut state, EntriesPageIntent::CancelBulk);
        assert!(state.writes.batch_busy());
        let effects = request.complete(
            &state.writes,
            [EntriesPageIntent::SelectionApplied {
                ids: vec![1],
                action: EntryBatchAction::MarkRead,
                count: 1,
            }],
            EntriesPageIntent::applied_batch,
        );
        assert_eq!(apply(&mut state, effects), 1);
        assert!(!state.writes.batch_busy());
        assert_eq!(state.reload_revision, 1);
        assert_eq!(state.flags_revision, 1);
        assert_eq!(state.browsing.read_filter, ReadFilter::UnreadOnly);
    }

    #[test]
    fn retired_batch_success_and_failure_cannot_unlock_a_later_batch() {
        for failed in [false, true] {
            let mut state = state();
            reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
            let old = start_bulk(&mut state, false);
            reduce(&mut state, EntriesPageIntent::CancelBulk);
            let _current = start_bulk(&mut state, true);
            let before = state.clone();
            let result = if failed {
                EntriesPageIntent::BulkFailed(crate::ui::failure::plain("old failure"))
            } else {
                EntriesPageIntent::SelectionApplied {
                    ids: vec![1],
                    action: EntryBatchAction::Archive,
                    count: 1,
                }
            };
            let effects = old.complete(&state.writes, [result], EntriesPageIntent::applied_batch);
            assert_eq!(apply(&mut state, effects), 0);
            assert_eq!(state, before);
        }
    }

    #[test]
    fn failed_batch_retains_selection_and_unlocks_retry_without_refresh() {
        let mut state = state();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        let request = start_bulk(&mut state, true);
        let effects = request.complete(
            &state.writes,
            [EntriesPageIntent::BulkFailed(crate::ui::failure::plain("failed"))],
            EntriesPageIntent::applied_batch,
        );
        assert_eq!(apply(&mut state, effects), 0);
        assert_eq!(state.selection.ids().iter().copied().collect::<Vec<_>>(), [1]);
        assert!(state.writes.can_start_batch(state.selection.ids()));
        assert_eq!(state.status, "测试失败：failed");
        assert_eq!(state.flags_revision, 0);
        assert_eq!(state.reload_revision, 0);
    }

    #[test]
    fn batch_success_refreshes_after_publication_before_following_intents() {
        let mut state = state();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        let request = start_bulk(&mut state, true);
        let effects = request
            .complete(
                &state.writes,
                [
                    EntriesPageIntent::SelectionApplied {
                        ids: vec![1],
                        action: EntryBatchAction::Archive,
                        count: 1,
                    },
                    EntriesPageIntent::SetStatus { message: "next".into(), tone: "info".into() },
                ],
                EntriesPageIntent::applied_batch,
            )
            .collect::<Vec<_>>();
        assert!(matches!(
            effects.as_slice(),
            [
                WriteEffect::Publish(EntriesPageIntent::SelectionApplied { .. }),
                WriteEffect::Reread,
                WriteEffect::Publish(EntriesPageIntent::SetStatus { .. }),
            ]
        ));
    }

    #[test]
    fn rejected_batch_does_not_traverse_its_payload() {
        let mut state = state();
        reduce(&mut state, EntriesPageIntent::ToggleSelected(1));
        let request = start_bulk(&mut state, false);
        reduce(&mut state, EntriesPageIntent::CancelBulk);
        let never_read = std::iter::from_fn(|| panic!("obsolete batch payload was read"));
        assert_eq!(
            request.complete(&state.writes, never_read, EntriesPageIntent::applied_batch).count(),
            0
        );
    }
}
