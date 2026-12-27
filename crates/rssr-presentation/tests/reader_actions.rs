use rssr_presentation::reader::{
    EntryNavigation, FlagWriteDelivery,
    ReaderAction::{Navigate, Toggle},
    ReaderFlag::{Read, Starred},
    ReaderLoad,
    ReaderTarget::*,
    ReaderVisit, RereadPlan, resolve_shortcut,
};

#[test]
fn plain_keys_keep_the_existing_actions_and_case_handling() {
    for (key, expected) in [
        ("ArrowLeft", Some(Navigate(PreviousUnread))),
        ("k", Some(Navigate(PreviousUnread))),
        ("K", Some(Navigate(PreviousUnread))),
        ("ArrowRight", Some(Navigate(NextUnread))),
        ("j", Some(Navigate(NextUnread))),
        ("J", Some(Navigate(NextUnread))),
        ("m", Some(Toggle(Read))),
        ("M", Some(Toggle(Read))),
        ("f", Some(Toggle(Starred))),
        ("F", Some(Toggle(Starred))),
        ("ｍ", None),
        ("K", None),
        ("r", None),
        ("", None),
        ("jk", None),
        ("arrowleft", None),
        ("ARROWRIGHT", None),
    ] {
        assert_eq!(resolve_shortcut(false, false, || key), expected);
    }
}

#[test]
fn only_navigation_captures_position_before_dispatch() {
    for key in ["ArrowLeft", "ArrowRight", "j", "J", "k", "K"] {
        assert!(resolve_shortcut(false, false, || key).unwrap().captures_position());
    }
    for key in ["m", "M", "f", "F"] {
        assert!(!resolve_shortcut(false, false, || key).unwrap().captures_position());
    }
}

#[test]
fn modifiers_and_composition_bypass_even_key_decoding() {
    for (modified, composing) in [(true, false), (false, true), (true, true)] {
        assert_eq!(resolve_shortcut(modified, composing, || panic!("must not decode")), None);
    }
}

#[test]
fn feed_and_unread_neighbours_never_substitute_for_each_other() {
    for mask in 0..16 {
        let id = |bit, value| (mask & bit != 0).then_some(value);
        let neighbours = EntryNavigation {
            previous_feed_entry_id: id(1, 70),
            next_feed_entry_id: id(2, 58),
            previous_unread_entry_id: id(4, 65),
            next_unread_entry_id: id(8, 63),
        };
        assert_eq!(PreviousInFeed.entry_id(&neighbours), id(1, 70));
        assert_eq!(NextInFeed.entry_id(&neighbours), id(2, 58));
        assert_eq!(PreviousUnread.entry_id(&neighbours), id(4, 65));
        assert_eq!(NextUnread.entry_id(&neighbours), id(8, 63));
    }
}

#[test]
fn only_the_current_loaded_article_can_toggle_or_request_images() {
    for (entry, loaded, error, phase, refresh) in [
        (8, true, true, ReaderLoad::OtherEntry, RereadPlan::Ignore),
        (8, true, false, ReaderLoad::OtherEntry, RereadPlan::Ignore),
        (7, false, false, ReaderLoad::Loading, RereadPlan::AfterLoad),
        (7, true, true, ReaderLoad::Failed, RereadPlan::RecoverLoad),
        (7, false, true, ReaderLoad::Failed, RereadPlan::RecoverLoad),
        (7, true, false, ReaderLoad::Loaded, RereadPlan::ReadFlagsAndNeighbours),
    ] {
        let current = ReaderLoad::for_entry(7, entry, loaded, error);
        assert_eq!(current, phase);
        assert_eq!(current.reread(), refresh);
        for shown in [true, false] {
            assert_eq!(
                current.toggle_value(shown, false),
                (phase == ReaderLoad::Loaded).then_some(!shown)
            );
            assert_eq!(current.toggle_value(shown, true), None);
        }
        assert_eq!(current.should_localize(true, false), phase == ReaderLoad::Loaded);
        assert!(!current.should_localize(false, false));
        assert!(!current.should_localize(true, true));
    }
}

#[test]
fn reread_order_does_not_retire_writes_and_a_return_does_not_revive_them() {
    let original = ReaderVisit { entry_id: 72, generation: 1 };
    let another = ReaderVisit { entry_id: 71, generation: 1 };
    let reopened = ReaderVisit { entry_id: 72, generation: 3 };
    assert!(original.accepts(original, Some(1), 1));
    assert!(!original.accepts(original, Some(1), 2));
    assert!(original.accepts(original, None, 2));
    for current in [another, reopened] {
        assert!(!current.accepts(original, None, 1));
        assert!(!current.accepts(original, Some(1), 1));
    }
    for flag in [Read, Starred] {
        assert_eq!(
            original.flag_write_delivery(Some(original), flag),
            FlagWriteDelivery::FinishVisit(flag)
        );
        for current in [Some(another), Some(reopened), None] {
            assert_eq!(
                original.flag_write_delivery(current, flag),
                FlagWriteDelivery::NotifyShellAndReread
            );
        }
    }
}

#[test]
fn control_effects_distinguish_focus_from_a_new_visit_and_allow_native_word_selection() {
    use rssr_presentation::reader::{Bars, ReadingControls};
    let rules = ReadingControls::default();
    assert_eq!((rules.tap_slop_px, rules.max_tap_ms, rules.word_selection_ms), (8, 450, 280));
    assert_eq!(rules.tap.bars, Bars::Toggle);
    assert!(rules.pointer_down.cancel_tap && !rules.pointer_down.forget_click);
    assert!(rules.multi_touch.cancel_tap && rules.multi_touch.end_scroll);
    assert_eq!(rules.word_selection.bars, Bars::Restore);
    assert!(rules.word_selection.forget_click);
    assert!(rules.focus_controls.cancel_tap && rules.focus_controls.end_scroll);
    assert!(rules.focus_content.end_scroll && !rules.focus_content.cancel_tap);
    assert!(rules.reset.cancel_tap && rules.reset.forget_click && rules.reset.end_scroll);
    assert!(rules.scroll_start.cancel_tap && rules.scroll_start.forget_click);
    assert_eq!(rules.scroll_line.bars, Bars::Hide);
    assert_eq!(rules.reached_edge.bars, Bars::Show);
}
