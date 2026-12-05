//! Project a shared query completion onto the application's intent stream.
use super::intent::EntriesPageIntent;
use rssr_presentation::article_list::QueryCompletion;

/// Restore the page only after a successful list has arrived, so the existing
/// reducer clamps it against the new list. Preserve every other intent's order.
/// Rejected results are dropped without traversing or copying their payload.
pub(super) fn completion_intents(
    completion: QueryCompletion,
    intents: impl IntoIterator<Item = EntriesPageIntent>,
) -> impl Iterator<Item = EntriesPageIntent> {
    let reload =
        matches!(completion, QueryCompletion::Reload).then_some(EntriesPageIntent::ReloadEntries);
    let (accepted, return_page) = match completion {
        QueryCompletion::Accept { return_page } => (Some(intents), return_page),
        QueryCompletion::Discard | QueryCompletion::Reload => (None, None),
    };
    reload.into_iter().chain(accepted.into_iter().flatten().flat_map(move |intent| {
        let restore = if matches!(&intent, EntriesPageIntent::SetEntries { .. }) {
            return_page.map(EntriesPageIntent::SetCurrentPage)
        } else {
            None
        };
        [Some(intent), restore].into_iter().flatten()
    }))
}

#[cfg(test)]
mod tests {
    use super::super::{
        reducer::reduce_entries_page_intent,
        state::{EntriesPageState, PreferencesLoadState},
    };
    use super::*;
    use rssr_domain::{EntryBatchAction, EntrySummary, ReadFilter};
    use rssr_presentation::article_list::{ListRequests, QueryRequest};

    fn loaded(ids: &[i64]) -> EntriesPageIntent {
        EntriesPageIntent::SetEntries {
            entries: ids
                .iter()
                .map(|&id| EntrySummary {
                    id,
                    feed_id: 1,
                    title: format!("Entry {id}"),
                    feed_title: "Feed".into(),
                    published_at: None,
                    is_read: false,
                    is_starred: false,
                })
                .collect(),
            archived_count: 3,
            truncated: false,
        }
    }

    fn ready_state() -> EntriesPageState {
        let mut state = EntriesPageState::new();
        reduce_entries_page_intent(&mut state, EntriesPageIntent::PreferencesLoaded);
        reduce_entries_page_intent(&mut state, loaded(&[1, 2]));
        state
    }

    fn publish(
        lifecycle: &ListRequests,
        request: QueryRequest,
        state: &mut EntriesPageState,
        intents: impl IntoIterator<Item = EntriesPageIntent>,
    ) {
        for intent in
            completion_intents(lifecycle.complete_query(request, state.query_revisions()), intents)
        {
            reduce_entries_page_intent(state, intent);
        }
    }

    #[test]
    fn bootstrap_retries_unavailable_preferences_and_retires_older_requests() {
        let mut lifecycle = ListRequests::default();
        let mut state = EntriesPageState::new();
        let first = lifecycle.begin_bootstrap(state.preferences_load.is_loaded());
        assert!(first.load_preferences);
        state.preferences_load =
            PreferencesLoadState::Unavailable { message: "read failed".into(), tone: "error" };
        let retry = lifecycle.begin_bootstrap(state.preferences_load.is_loaded());
        assert!(retry.load_preferences);
        assert!(!lifecycle.accepts_bootstrap(first));
        assert!(lifecycle.accepts_bootstrap(retry));
        state.preferences_load = PreferencesLoadState::Loaded;
        let refresh = lifecycle.begin_bootstrap(state.preferences_load.is_loaded());
        assert!(!refresh.load_preferences);
        assert!(!lifecycle.accepts_bootstrap(retry));
        assert!(lifecycle.accepts_bootstrap(refresh));
    }

    #[test]
    fn pending_queries_do_not_start_and_unavailable_preferences_still_allow_reading() {
        let mut lifecycle = ListRequests::default();
        let mut state = EntriesPageState::new();
        assert!(
            lifecycle
                .begin_query(
                    state.preferences_load.can_load_entries(),
                    state.query_revisions(),
                    Some(2)
                )
                .is_none()
        );
        state.preferences_load =
            PreferencesLoadState::Unavailable { message: "read failed".into(), tone: "error" };
        let fallback = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        publish(&lifecycle, fallback, &mut state, [loaded(&[1])]);
        assert_eq!(state.entries.len(), 1);
        assert!(!state.preferences_load.is_loaded());
        assert_eq!(state.status_tone, "error");
        assert!(state.status.contains("read failed"));
        // Refusing a new request must not invalidate a previously admitted one.
        state.preferences_load = PreferencesLoadState::Pending;
        assert!(
            lifecycle
                .begin_query(
                    state.preferences_load.can_load_entries(),
                    state.query_revisions(),
                    None
                )
                .is_none()
        );
        assert_eq!(
            lifecycle.complete_query(fallback, state.query_revisions()),
            QueryCompletion::Accept { return_page: None }
        );
    }

    #[test]
    fn bootstrap_and_queries_keep_independent_identities() {
        let mut lifecycle = ListRequests::default();
        let state = ready_state();
        let bootstrap = lifecycle.begin_bootstrap(state.preferences_load.is_loaded());
        let query = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        assert!(lifecycle.accepts_bootstrap(bootstrap));
        let next_bootstrap = lifecycle.begin_bootstrap(state.preferences_load.is_loaded());
        assert_eq!(
            lifecycle.complete_query(query, state.query_revisions()),
            QueryCompletion::Accept { return_page: None }
        );
        let next_query = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        assert!(lifecycle.accepts_bootstrap(next_bootstrap));
        assert!(!lifecycle.accepts_bootstrap(bootstrap));
        assert_eq!(
            lifecycle.complete_query(query, state.query_revisions()),
            QueryCompletion::Discard
        );
        assert_eq!(
            lifecycle.complete_query(next_query, state.query_revisions()),
            QueryCompletion::Accept { return_page: None }
        );
    }

    #[test]
    fn old_success_and_error_cannot_replace_latest_list_or_restore_its_page() {
        for old_result in [
            loaded(&[99]),
            EntriesPageIntent::SetStatus { message: "old error".into(), tone: "error".into() },
        ] {
            let mut lifecycle = ListRequests::default();
            let mut state = ready_state();
            let old = lifecycle
                .begin_query(
                    state.preferences_load.can_load_entries(),
                    state.query_revisions(),
                    Some(9),
                )
                .unwrap();
            let latest = lifecycle
                .begin_query(
                    state.preferences_load.can_load_entries(),
                    state.query_revisions(),
                    None,
                )
                .unwrap();
            publish(&lifecycle, latest, &mut state, [loaded(&[3, 4])]);
            let before = state.clone();
            publish(&lifecycle, old, &mut state, [old_result]);
            assert_eq!(state, before);
        }
    }

    #[test]
    fn completed_flag_write_rejects_stale_rows_and_errors_and_requests_one_reload() {
        for read_filter in [ReadFilter::All, ReadFilter::UnreadOnly] {
            for failed in [false, true] {
                let mut lifecycle = ListRequests::default();
                let mut state = ready_state();
                reduce_entries_page_intent(
                    &mut state,
                    EntriesPageIntent::set_read_filter(read_filter),
                );
                let request = lifecycle
                    .begin_query(
                        state.preferences_load.can_load_entries(),
                        state.query_revisions(),
                        Some(8),
                    )
                    .unwrap();
                reduce_entries_page_intent(
                    &mut state,
                    EntriesPageIntent::PatchEntryFlags {
                        entry_id: 1,
                        is_read: Some(true),
                        is_starred: Some(true),
                    },
                );
                let before = state.clone();
                let result = if failed {
                    EntriesPageIntent::SetStatus {
                        message: "stale error".into(),
                        tone: "error".into(),
                    }
                } else {
                    loaded(&[1, 2])
                };
                publish(&lifecycle, request, &mut state, [result]);
                assert_eq!(state.entries, before.entries);
                assert_eq!(state.current_page, before.current_page);
                assert_eq!(state.status, before.status);
                assert_eq!(state.reload_revision, before.reload_revision + 1);
                assert_eq!(
                    lifecycle.complete_query(request, state.query_revisions()),
                    QueryCompletion::Discard
                );
                let retry = lifecycle
                    .begin_query(
                        state.preferences_load.can_load_entries(),
                        state.query_revisions(),
                        None,
                    )
                    .unwrap();
                publish(&lifecycle, retry, &mut state, [loaded(&[3])]);
                assert_eq!(state.entries[0].id, 3);
            }
        }
    }

    #[test]
    fn bulk_write_reload_is_not_duplicated_and_old_rows_do_not_reappear() {
        let mut lifecycle = ListRequests::default();
        let mut state = ready_state();
        let request = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        reduce_entries_page_intent(
            &mut state,
            EntriesPageIntent::SelectionApplied {
                ids: vec![1],
                action: EntryBatchAction::Archive,
                count: 1,
            },
        );
        let before = state.clone();
        publish(&lifecycle, request, &mut state, [loaded(&[1, 2])]);
        assert_eq!(state, before);
    }

    #[test]
    fn obsolete_query_cannot_request_reload_even_after_a_write() {
        let mut lifecycle = ListRequests::default();
        let mut state = ready_state();
        let old = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        reduce_entries_page_intent(
            &mut state,
            EntriesPageIntent::PatchEntryFlags {
                entry_id: 1,
                is_read: None,
                is_starred: Some(true),
            },
        );
        assert_eq!(
            lifecycle.complete_query(old, state.query_revisions()),
            QueryCompletion::Discard
        );
        assert_eq!(state.reload_revision, 0);
    }

    #[test]
    fn reload_revision_alone_does_not_invalidate_an_otherwise_current_query() {
        let mut lifecycle = ListRequests::default();
        let mut state = ready_state();
        let request = lifecycle
            .begin_query(state.preferences_load.can_load_entries(), state.query_revisions(), None)
            .unwrap();
        reduce_entries_page_intent(&mut state, EntriesPageIntent::ReloadEntries);
        publish(&lifecycle, request, &mut state, [loaded(&[3])]);
        assert_eq!(state.entries[0].id, 3);
    }

    #[test]
    fn successful_list_restores_page_before_following_intents_and_clamps_to_new_rows() {
        let mut lifecycle = ListRequests::default();
        let mut state = ready_state();
        state.entries_page_size = 1;
        let request = lifecycle
            .begin_query(
                state.preferences_load.can_load_entries(),
                state.query_revisions(),
                Some(9),
            )
            .unwrap();
        let completion = lifecycle.complete_query(request, state.query_revisions());
        let intents = completion_intents(
            completion,
            [
                loaded(&[3, 4]),
                EntriesPageIntent::SetStatus {
                    message: "latest status".into(),
                    tone: "info".into(),
                },
            ],
        )
        .collect::<Vec<_>>();
        assert!(matches!(
            intents.as_slice(),
            [
                EntriesPageIntent::SetEntries { .. },
                EntriesPageIntent::SetCurrentPage(9),
                EntriesPageIntent::SetStatus { .. },
            ]
        ));
        for intent in intents {
            reduce_entries_page_intent(&mut state, intent);
        }
        assert_eq!(state.current_page, 2);
        assert_eq!(state.archived_count, 3);
        assert_eq!(state.status, "latest status");
        let empty = lifecycle
            .begin_query(
                state.preferences_load.can_load_entries(),
                state.query_revisions(),
                Some(9),
            )
            .unwrap();
        publish(&lifecycle, empty, &mut state, [loaded(&[])]);
        assert_eq!(state.current_page, 1);
    }

    #[test]
    fn failed_query_does_not_restore_page_and_rejected_payload_is_not_traversed() {
        let mut lifecycle = ListRequests::default();
        let mut state = ready_state();
        let request = lifecycle
            .begin_query(
                state.preferences_load.can_load_entries(),
                state.query_revisions(),
                Some(9),
            )
            .unwrap();
        publish(
            &lifecycle,
            request,
            &mut state,
            [EntriesPageIntent::SetStatus { message: "latest error".into(), tone: "error".into() }],
        );
        assert_eq!(state.current_page, 1);
        assert_eq!(state.status, "latest error");
        for completion in [QueryCompletion::Discard, QueryCompletion::Reload] {
            let never_read = std::iter::from_fn(|| panic!("discarded payload was traversed"));
            let intents = completion_intents(completion, never_read).collect::<Vec<_>>();
            assert_eq!(intents.len(), usize::from(completion == QueryCompletion::Reload));
            assert!(
                intents.iter().all(|intent| matches!(intent, EntriesPageIntent::ReloadEntries))
            );
        }
    }
}
