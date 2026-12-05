use rssr_domain::EntrySummary;
use rssr_presentation::directory::*;
use std::sync::Arc;

fn entry(id: i64) -> Arc<EntrySummary> {
    Arc::new(EntrySummary {
        id,
        feed_id: 2,
        title: format!("Entry {id}"),
        feed_title: "Feed".into(),
        published_at: None,
        is_read: false,
        is_starred: false,
    })
}

fn page() -> DirectoryPage {
    let first = EntryCardRef { index: 0, id: 10 };
    let last = EntryCardRef { index: 2, id: 30 };
    let branch = |anchor: &str, cards: Vec<EntryCardRef>| EntryDirectorySourceMonth {
        anchor_id: anchor.into(),
        title: anchor.into(),
        subtitle: cards.len().to_string(),
        target_page: 1,
        entry_cards: cards,
    };
    let directory = EntriesDirectory {
        sources: vec![EntryDirectorySource {
            anchor_id: "feed-2".into(),
            title: "Feed".into(),
            subtitle: "3".into(),
            target_page: 1,
            months: vec![
                branch("March", vec![first, last]),
                branch("April", vec![EntryCardRef { index: 1, id: 20 }]),
            ],
        }],
        ..Default::default()
    };
    DirectoryPage {
        current_page: 1,
        page_size: 2,
        page_start: 1,
        page_end: 2,
        active_group_anchor: Some("feed-2".into()),
        active_directory_anchor: Some("March".into()),
        directory: Arc::new(directory),
    }
}

#[test]
fn directory_targets_keep_their_absolute_identity_and_reveals_stay_in_the_branch() {
    let entries = Arc::new(vec![entry(10), entry(20), entry(30)]);
    let model = DirectoryModel::new(Arc::new(page()), Arc::clone(&entries));
    let directory = &model.page.directory;
    let card = directory.article_cards("March")[1];
    let target = model.resolve_article(&card).unwrap();
    assert!(Arc::ptr_eq(target.entry, &entries[2]));
    assert_eq!(target.page, 2);
    assert_eq!(directory.reveal_index("March", None, Some(30)), Some(1));
    assert_eq!(directory.reveal_index("April", None, Some(30)), None);
    assert_eq!(directory.reveal_index("removed", None, Some(30)), None);
    assert_eq!(directory.reveal_index("March", Some(99), Some(30)), Some(99));
    let moved = DirectoryModel::new(
        Arc::clone(&model.page),
        Arc::new(vec![entry(30), entry(20), entry(10)]),
    );
    assert!(moved.resolve_article(&card).is_none());
    assert!(model.resolve_article(&EntryCardRef { index: 3, id: 30 }).is_none());
    assert_eq!(page_for_index(2, 0), 3);
}

fn identity(page: DirectoryPage, context: &str) -> DirectoryResetIdentity {
    DirectoryModel::new(Arc::new(page), Arc::default()).reset_identity(context.into())
}

#[test]
fn value_equal_directories_preserve_manual_expansion_and_real_changes_retire_old_input() {
    let original = page();
    let mut state = DirectoryState::default();
    assert!(state.set_page(identity(original.clone(), "all")));
    let epoch = state.epoch();
    let mut open = Fact::new(epoch, 1, Kind::SetOpen);
    open.anchor = Some("April".into());
    open.open = true;
    state.receive(&open);
    let mut equal = original.clone();
    equal.directory = Arc::new((*original.directory).clone());
    assert!(!state.set_page(identity(equal, "all")));
    assert_eq!(state.epoch(), epoch);
    assert!(state.is_manual() && state.is_open("April"));
    for change in [
        DirectoryPage { current_page: 2, ..original.clone() },
        DirectoryPage { page_size: 1, ..original.clone() },
        DirectoryPage { page_start: 0, ..original.clone() },
        DirectoryPage { page_end: 1, ..original.clone() },
        DirectoryPage { active_group_anchor: None, ..original.clone() },
        DirectoryPage { active_directory_anchor: None, ..original.clone() },
        DirectoryPage { directory: Arc::default(), ..original.clone() },
    ] {
        let mut changed = state.clone();
        assert!(changed.set_page(identity(change, "all")));
        assert!(!changed.is_manual() && !changed.is_open("April"));
    }
    assert!(state.set_page(identity(original, "filtered")));
    assert_eq!(state.epoch(), epoch + 1);
    assert!(state.is_open("March") && !state.is_open("April"));
    let mut stale = Fact::new(epoch, 2, Kind::Navigate);
    stale.anchor = Some("entry-card-30".into());
    stale.page = Some(2);
    let reply = state.receive(&stale);
    assert!(reply.set_page.is_none() && reply.command.navigate.is_none() && !reply.publish);
}

#[test]
fn a_jump_cannot_resume_after_visiting_a_third_page_or_leaving_its_target() {
    use JumpPage::{Elsewhere, Origin, Target};
    use JumpProgress::{Arrived, Cancelled, Waiting};
    assert_eq!(Waiting.observe(Origin).observe(Origin).observe(Target).observe(Target), Arrived);
    for interrupted in
        [Waiting.observe(Elsewhere), Arrived.observe(Elsewhere), Arrived.observe(Origin)]
    {
        assert_eq!(interrupted, Cancelled);
        assert_eq!(interrupted.observe(Origin).observe(Target), Cancelled);
    }
}
