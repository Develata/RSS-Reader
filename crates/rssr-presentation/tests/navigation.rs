use std::time::Instant;

use rssr_presentation::navigation::{
    Destination::{self, *},
    EntrySearch, NavAction, NavCommand, NavMode,
    back::{Action, BackPolicy, EXIT_CONFIRM_WINDOW, Event, HintRound, ListOverlay, Navigation},
};

const PAGES: [Destination; 6] =
    [Startup, Entries, Feeds, FeedEntries { feed_id: 7 }, Reader { entry_id: 9 }, Settings];

#[test]
fn startup_preserves_the_selected_scope_or_the_original_failure() {
    assert_eq!(Destination::startup::<()>(Ok(None)), (Entries, None));
    assert_eq!(Destination::startup::<()>(Ok(Some(7))), (FeedEntries { feed_id: 7 }, None));
    let failure = Box::new("startup");
    assert_eq!(Destination::startup(Err(failure)), (Entries, Some(Box::new("startup"))));
}

#[test]
fn home_refreshes_only_on_the_global_list_and_search_never_refreshes() {
    for page in PAGES {
        let (action, label) = if page == Entries {
            (NavAction::ManualRefresh, "Read / 刷新全部订阅")
        } else {
            (NavAction::Push(Entries), "Read / 首页")
        };
        assert_eq!(page.action(NavCommand::Home), action);
        assert_eq!(page.home_label(), label);
        assert_eq!(page.action(NavCommand::SubmitSearch), NavAction::Push(Entries));
    }
}

#[test]
fn first_frame_uses_device_text_and_only_explicit_replacement_recreates_the_editor() {
    let raw = "  中文 Alpha  ";
    let mut search = EntrySearch::restore(Some(raw.to_owned()));
    assert_eq!(search.text(), raw);
    assert_eq!(search.editor_revision(), 0);
    for text in ["中", "中文", "中文", ""] {
        search.input(text.into());
        assert_eq!(search.text(), text);
        assert_eq!(search.editor_revision(), 0);
    }
    search.replace(String::new());
    assert_eq!(search.editor_revision(), 1);
    search.replace("next".into());
    assert_eq!(search.text(), "next");
    let reopened = EntrySearch::restore(Some(search.text().into()));
    assert_eq!(reopened.text(), "next");
    assert_eq!(reopened.editor_revision(), 0);
    assert_eq!(EntrySearch::restore(None).text(), "");
}

#[test]
fn collapse_closes_search_and_only_an_unmodified_escape_outside_composition_returns_focus() {
    use NavMode::*;
    assert_eq!(NavMode::default(), Normal);
    assert_eq!(Normal.toggle_search(), Search);
    assert_eq!(Search.toggle_search(), Normal);
    assert_eq!(Collapsed.toggle_search(), Collapsed);
    assert_eq!(Search.toggle_collapsed(), Collapsed);
    assert_eq!(Normal.toggle_collapsed(), Collapsed);
    assert_eq!(Collapsed.toggle_collapsed(), Normal);
    for (mode, label) in [(Normal, "normal"), (Search, "search"), (Collapsed, "collapsed")] {
        assert_eq!(mode.as_str(), label);
        assert_eq!(mode.escape(false, false), (mode == Search).then_some(Normal));
        for (modified, composing) in [(true, false), (false, true), (true, true)] {
            assert_eq!(mode.escape(modified, composing), None);
        }
    }
}

#[test]
fn overlays_and_home_do_not_probe_history() {
    use ListOverlay::*;
    assert_eq!(ListOverlay::top(true, true), Some(SourceFilter));
    assert_eq!(ListOverlay::top(true, false), Some(SourceFilter));
    assert_eq!(ListOverlay::top(false, true), Some(Directory));
    assert_eq!(ListOverlay::top(false, false), None);
    let at = Instant::now();
    for page in PAGES {
        let unexpected = || panic!("should not read history");
        assert_eq!(Event::press(page, at, true, unexpected), Event::Consumed);
        match page {
            Entries => assert_eq!(Event::press(page, at, false, unexpected), Event::Home(at)),
            Startup => assert_eq!(Event::press(page, at, false, unexpected), Event::Consumed),
            _ => assert_eq!(
                Event::press(page, at, false, || Navigation::History),
                Event::Navigate(Navigation::History)
            ),
        }
    }
}

fn show_hint(policy: &mut BackPolicy) -> HintRound {
    show_hint_at(policy, Instant::now())
}

fn show_hint_at(policy: &mut BackPolicy, at: Instant) -> HintRound {
    let Action::ArmHintTimeout(round) = policy.handle(Event::Home(at)) else {
        panic!("the first home back must arm a prompt");
    };
    assert!(policy.hint_visible());
    round
}

#[test]
fn history_precedes_fallback_and_an_identical_fallback_is_not_a_target() {
    use Destination::*;
    for (page, target) in [
        (FeedEntries { feed_id: 7 }, Feeds),
        (Reader { entry_id: 42 }, Entries),
        (Settings, Entries),
        (Feeds, Entries),
    ] {
        assert_eq!(
            Navigation::resolve(page, true, |_| panic!("history wins")),
            Navigation::History
        );
        assert_eq!(Navigation::resolve(page, false, |_| false), Navigation::Replace(target));
        assert_eq!(Navigation::resolve(page, false, |dest| dest == target), Navigation::Stay);
    }
    for page in [Startup, Entries] {
        assert_eq!(Navigation::resolve(page, false, |_| panic!("no fallback")), Navigation::Stay);
    }
}

#[test]
fn routed_back_never_arms_the_home_prompt_even_without_a_target() {
    let mut policy = BackPolicy::default();
    for (navigation, expected) in [
        (Navigation::History, Action::Navigate),
        (Navigation::Replace(Destination::Entries), Action::Navigate),
        (Navigation::Stay, Action::None),
    ] {
        assert_eq!(policy.handle(Event::Navigate(navigation)), expected);
        assert!(!policy.hint_visible());
    }
}

#[test]
fn consumed_back_does_not_navigate_or_change_the_prompt_or_its_deadline() {
    let mut policy = BackPolicy::default();
    assert_eq!(policy.handle(Event::Consumed), Action::None);
    assert!(!policy.hint_visible());
    let round = show_hint(&mut policy);
    for _ in 0..3 {
        assert_eq!(policy.handle(Event::Consumed), Action::None);
        assert!(policy.hint_visible());
    }
    assert_eq!(policy.handle(Event::HintExpired(round)), Action::None);
    assert!(!policy.hint_visible());
}

#[test]
fn home_back_shows_then_finishes_and_a_third_press_starts_over() {
    let mut policy = BackPolicy::default();
    assert!(!policy.hint_visible());
    let first = show_hint(&mut policy);
    assert_eq!(policy.handle(Event::Home(Instant::now())), Action::FinishTask);
    assert!(!policy.hint_visible());
    assert_ne!(show_hint(&mut policy), first);
}

#[test]
fn key_timestamps_enforce_the_deadline_even_if_the_timeout_is_still_queued() {
    let mut policy = BackPolicy::default();
    let at = Instant::now();
    let press = Event::Home;
    let Action::ArmHintTimeout(first) = policy.handle(press(at)) else { panic!("first hint") };
    let Action::ArmHintTimeout(next) = policy.handle(press(first.expires_at)) else {
        panic!("a press at the deadline starts a fresh round");
    };
    policy.handle(Event::HintExpired(first));
    assert!(policy.hint_visible());
    assert_eq!(
        policy.handle(press(next.expires_at - std::time::Duration::from_millis(1))),
        Action::FinishTask
    );
}

#[test]
fn a_key_pressed_before_the_deadline_can_reach_the_policy_after_the_timer() {
    let mut policy = BackPolicy::default();
    let first = show_hint(&mut policy);
    policy.handle(Event::HintExpired(first));
    assert!(!policy.hint_visible());
    let at = first.expires_at - std::time::Duration::from_millis(1);
    assert_eq!(policy.handle(Event::Home(at)), Action::FinishTask);
}

#[test]
fn expired_prompt_requires_two_new_presses() {
    let mut policy = BackPolicy::default();
    let first = show_hint(&mut policy);
    assert_eq!(policy.handle(Event::HintExpired(first)), Action::None);
    assert!(!policy.hint_visible());
    let second = show_hint_at(&mut policy, first.expires_at);
    assert_ne!(second, first);
    assert_eq!(policy.handle(Event::Home(first.expires_at)), Action::FinishTask);
    assert!(!policy.hint_visible());
    assert_eq!(EXIT_CONFIRM_WINDOW, std::time::Duration::from_secs(5));
}

#[test]
fn stale_and_repeated_timeouts_cannot_clear_a_later_prompt() {
    let mut policy = BackPolicy::default();
    let first = show_hint(&mut policy);
    policy.handle(Event::HintExpired(first));
    let second = show_hint_at(&mut policy, first.expires_at);
    for _ in 0..3 {
        assert_eq!(policy.handle(Event::HintExpired(first)), Action::None);
        assert!(policy.hint_visible());
    }
    policy.handle(Event::HintExpired(second));
    policy.handle(Event::HintExpired(second));
    assert!(!policy.hint_visible());
}

#[test]
fn resume_clears_the_prompt_without_reusing_its_timer_identity() {
    let mut policy = BackPolicy::default();
    let first = show_hint(&mut policy);
    for _ in 0..3 {
        assert_eq!(policy.handle(Event::Resumed), Action::None);
        assert!(!policy.hint_visible());
    }
    let second = show_hint(&mut policy);
    assert_ne!(first, second);
    policy.handle(Event::HintExpired(first));
    assert!(policy.hint_visible());
    assert_eq!(policy.handle(Event::Home(Instant::now())), Action::FinishTask);
    policy.handle(Event::Resumed);
    policy.handle(Event::HintExpired(second));
    assert!(!policy.hint_visible());
    show_hint(&mut policy);
}
