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
