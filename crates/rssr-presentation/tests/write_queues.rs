//! Import the production write rules as an independent host.
use rssr_domain::{EntriesWorkspacePatch, EntriesWorkspaceState, EntryBatchAction, ReadFilter};
use rssr_presentation::{
    article_writes::{ArticleWrites, BatchPhase, WriteEffect},
    browsing_preferences::{PreferenceEdits, WorkspaceSaveQueue},
    write_receipts::{DetachedFeedback, ListWrite, ReceiptDestination},
};

#[test]
fn receipt_adopts_remote_fields_and_keeps_later_local_choices() {
    let stored = EntriesWorkspaceState {
        show_archived: true,
        selected_feed_urls: vec!["new".into()],
        ..Default::default()
    };
    let choices = EntriesWorkspacePatch {
        read_filter: Some(ReadFilter::UnreadOnly),
        show_archived: Some(true),
        ..Default::default()
    };
    let mut visible = EntriesWorkspaceState::default();
    let mut edits = PreferenceEdits::default();
    edits.edit(&mut visible, choices);
    let visible = edits.accept(stored);
    assert_eq!(visible.selected_feed_urls, ["new"]);
    assert!(visible.show_archived);
    assert_eq!(visible.read_filter, ReadFilter::UnreadOnly);
    assert_eq!(
        edits.local(),
        &EntriesWorkspacePatch { read_filter: Some(ReadFilter::UnreadOnly), ..Default::default() }
    );
}

#[test]
fn queues_from_two_pages_apply_only_their_own_fields_in_either_order() {
    let unread =
        EntriesWorkspacePatch { read_filter: Some(ReadFilter::UnreadOnly), ..Default::default() };
    let archived = EntriesWorkspacePatch { show_archived: Some(true), ..Default::default() };
    for choices in [[&unread, &archived], [&archived, &unread]] {
        let mut stored = EntriesWorkspaceState::default();
        let issued = choices.map(|choice| {
            let mut page = WorkspaceSaveQueue::default();
            let patch = page.submit(choice.clone(), true).unwrap();
            (page, patch)
        });
        for (mut page, patch) in issued {
            patch.apply_to(&mut stored);
            assert!(page.complete().is_none());
        }
        assert_eq!(stored.read_filter, ReadFilter::UnreadOnly);
        assert!(stored.show_archived);
    }
}

#[test]
fn queue_preserves_clear_and_explicit_reversals_even_after_an_unknown_outcome() {
    let mut queue = WorkspaceSaveQueue::default();
    let unread =
        EntriesWorkspacePatch { read_filter: Some(ReadFilter::UnreadOnly), ..Default::default() };
    assert!(queue.submit(unread.clone(), false).is_none());
    assert!(!queue.is_saving());
    assert_eq!(queue.submit(unread.clone(), true), Some(unread.clone()));
    let later = EntriesWorkspacePatch {
        show_archived: Some(true),
        selected_feed_urls: Some(vec!["feed".into()]),
        ..Default::default()
    };
    assert!(queue.submit(later, true).is_none());
    assert!(queue.submit(EntriesWorkspacePatch::clear_filters(), true).is_none());
    assert!(
        queue
            .submit(
                EntriesWorkspacePatch { show_archived: Some(false), ..Default::default() },
                true
            )
            .is_none()
    );
    let expected = EntriesWorkspacePatch {
        show_archived: Some(false),
        ..EntriesWorkspacePatch::clear_filters()
    };
    // The first result could have been lost after commit. Only the waiting choices issue.
    assert_eq!(queue.complete(), Some(expected));
    assert!(queue.is_saving());
    assert!(queue.complete().is_none());
    assert!(!queue.is_saving());
    assert_eq!(queue.submit(unread.clone(), true), Some(unread));
}

#[test]
fn source_migration_and_a_lost_receipt_preserve_outstanding_local_choices() {
    let mut edits = PreferenceEdits::default();
    let mut shown = edits.initialize(EntriesWorkspaceState {
        selected_feed_urls: vec!["old".into()],
        ..Default::default()
    });
    edits.edit(
        &mut shown,
        EntriesWorkspacePatch { show_archived: Some(true), ..Default::default() },
    );
    let migrated =
        EntriesWorkspaceState { selected_feed_urls: vec!["new".into()], ..Default::default() };
    edits.forget_confirmation();
    assert!(edits.confirmed().is_none());
    assert!(edits.sources_changed(&shown, &migrated));
    shown = edits.accept(migrated.clone());
    assert!(shown.show_archived);
    assert_eq!(shown.selected_feed_urls, ["new"]);
    assert_eq!(edits.confirmed(), Some(&migrated));
    edits.edit(&mut shown, EntriesWorkspacePatch::clear_filters());
    assert!(!edits.sources_changed(&shown, &migrated));
    assert!(edits.accept(migrated).selected_feed_urls.is_empty());
}

#[test]
fn article_receipt_unlocks_the_original_id_and_batch_rejects_retired_results() {
    use WriteEffect::{FinishEntry, Publish, Reread};
    let mut writes = ArticleWrites::default();
    let ids = [7, 10].into();
    let row = writes.start_entry(7).unwrap();
    assert!(writes.start_entry(7).is_none());
    assert!(!writes.can_start_batch(&ids));
    // The host has paged away from 7 while it waits.
    let effects: Vec<_> =
        row.complete(["status", "read", "read"], |event| *event == "read").collect();
    assert_eq!(
        effects,
        [Publish("status"), Publish("read"), Publish("read"), FinishEntry(7), Reread]
    );
    writes.finish_entry(7);
    let (old, _) =
        writes.start_batch(&ids, EntryBatchAction::MarkRead, BatchPhase::Preview).unwrap();
    writes.cancel_preview();
    let (current, request) =
        writes.start_batch(&ids, EntryBatchAction::Archive, BatchPhase::Writing).unwrap();
    assert_eq!(request.entry_ids, [7, 10]);
    let obsolete = std::iter::from_fn(|| -> Option<bool> { panic!("consumed a retired receipt") });
    assert_eq!(old.complete(&writes, obsolete, |v| *v).count(), 0);
    writes.cancel_preview();
    assert_eq!(
        current.complete(&writes, [true, false], |v| *v).collect::<Vec<_>>(),
        [Publish(true), Reread, Publish(false)]
    );
}

#[test]
fn only_the_origin_receives_page_results_and_detached_rereads_follow_write_kind() {
    use DetachedFeedback::{FailureOnly, OperationNotices};
    use ReceiptDestination::{Application, OriginPage};
    for (write, feedback, reread) in [
        (ListWrite::Article, OperationNotices, true),
        (ListWrite::BrowsingPreferences { queue_drained: false }, FailureOnly, false),
        (ListWrite::BrowsingPreferences { queue_drained: true }, FailureOnly, true),
        (ListWrite::RememberOpenedFeed, OperationNotices, false),
    ] {
        assert_eq!(write.destination(true), OriginPage);
        assert_eq!(write.destination(false), Application { feedback, reread });
    }
}

#[test]
fn a_flag_receipt_preserves_other_rows_and_can_invalidate_membership() {
    use rssr_domain::EntrySummary;
    use rssr_presentation::{article_list::ReadAfterWrite, article_writes::apply_flag_patch};
    use std::sync::Arc;

    let entry = |id| {
        Arc::new(EntrySummary {
            id,
            feed_id: 1,
            title: id.to_string(),
            feed_title: "same".into(),
            published_at: None,
            is_read: false,
            is_starred: false,
        })
    };
    let original = Arc::new(vec![entry(1), entry(2), entry(3)]);
    let mut rows = original.clone();
    let mut workspace = EntriesWorkspaceState::default();
    assert!(apply_flag_patch(&mut rows, &workspace, 2, None, Some(true)));
    assert!(rows[1].is_starred && !original[1].is_starred);
    for index in [0, 2] {
        assert!(Arc::ptr_eq(&rows[index], &original[index]));
    }
    workspace.read_filter = ReadFilter::UnreadOnly;
    assert!(apply_flag_patch(&mut rows, &workspace, 2, Some(true), None));
    assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), [1, 3]);
    assert!(!apply_flag_patch(&mut rows, &workspace, 2, Some(false), None));
    assert_eq!(ReadAfterWrite::flags(false, false), ReadAfterWrite::Requery);
    assert_eq!(ReadAfterWrite::flags(false, true), ReadAfterWrite::Keep);
    for listed in [false, true] {
        assert_eq!(ReadAfterWrite::flags(true, listed), ReadAfterWrite::ReplaceQuery);
    }
    for (pending, changed) in [(false, true), (true, true), (true, false)] {
        assert_eq!(
            ReadAfterWrite::preferences(pending, changed),
            ReadAfterWrite::RereadPreferences
        );
    }
    assert_eq!(ReadAfterWrite::preferences(false, false), ReadAfterWrite::Keep);
}

#[test]
fn fallback_is_read_only_and_does_not_overwrite_or_consume_a_later_write() {
    use rssr_presentation::article_list::PreferencesLoadState;
    let mut load = PreferencesLoadState::Pending;
    assert!(!load.can_load_entries());
    load = PreferencesLoadState::Unavailable { message: "offline".into(), tone: "error" };
    assert!(load.can_load_entries() && !load.is_loaded());
    let mut bulk = Some("applied".into());
    assert_eq!(load.list_status(4, true, &mut bulk), None);
    assert_eq!(load.list_status(4, false, &mut bulk), Some(("applied".into(), "success")));
    let warning = load.list_status(4, false, &mut bulk).unwrap();
    assert!(warning.0.starts_with("offline"));
    assert_eq!(warning.1, "error");
    assert_eq!(load.confirm(4), Some(("共 4 篇文章。".into(), "info")));
    assert!(load.is_loaded());
    assert!(load.confirm(4).is_none());
}
