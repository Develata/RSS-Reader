//! Public subscription rules, exercised without an application or renderer.
use rssr_presentation::subscriptions::{
    Delivery, Discovery, FeedEditDetails, FeedEditState, FeedSummary, RefreshFeedback,
    RefreshState, RefreshSummary, Request, row_available,
};
use std::time::Duration;

const SITE: &str = "https://example.test/";
const NEWS: &str = "https://example.test/news";
const REVIEWS: &str = "https://example.test/reviews";

#[test]
fn only_the_matching_discovery_can_offer_choices_and_release_the_form() {
    let mut form = Discovery::default();
    form.change_draft(SITE.into());
    assert_eq!(form.add_label(), "添加订阅");
    let first = form.begin_add().unwrap();
    assert_eq!(form.add_label(), "正在添加…");
    assert_eq!(first.raw_url, SITE);
    assert!(first.fallback_site_url.is_none());
    assert!(form.begin_add().is_none());
    form.change_draft(NEWS.into());
    assert!(!form.offer(first.token, SITE.parse().unwrap(), vec![NEWS]));
    form.finish(first.token, true);
    assert_eq!(form.draft(), NEWS);

    form.change_draft(SITE.into());
    let second = form.begin_add().unwrap();
    assert_ne!(first.token, second.token);
    assert!(form.offer(second.token, SITE.parse().unwrap(), vec![NEWS, REVIEWS]));
    assert!(!form.offer(first.token, SITE.parse().unwrap(), vec![NEWS]));
    form.finish(first.token, true);
    assert_eq!(form.pending_token(), Some(second.token));
    assert_eq!(form.add_label(), "正在添加…");
    assert!(form.select(0, |_| panic!("still adding")).is_none());
    form.finish(second.token, false);
    assert!(!form.offer(second.token, SITE.parse().unwrap(), vec![]));
    assert!(form.select(2, |_| panic!("out of range")).is_none());
    assert_eq!(form.candidates(), &[NEWS, REVIEWS]);
    let selection = form.select(1, |url| url.parse().unwrap()).unwrap();
    assert_eq!(selection.raw_url, REVIEWS);
    assert_eq!(selection.fallback_site_url.unwrap().as_str(), SITE);
    assert_ne!(selection.token, second.token);
    assert!(form.candidates().is_empty());
    form.finish(second.token, true);
    assert_eq!(form.draft(), SITE);
    form.finish(selection.token, true);
    assert_eq!(form.draft(), "");
}

#[test]
fn failure_unknown_and_cancelling_choices_keep_the_draft() {
    let mut form = Discovery::default();
    form.change_draft(SITE.into());
    let token = form.begin_add().unwrap().token;
    assert!(form.offer(token, SITE.parse().unwrap(), vec![NEWS, REVIEWS]));
    form.finish(token, false);
    form.cancel_choices();
    assert_eq!(form.draft(), SITE);
    assert!(form.candidates().is_empty());
    let retry = form.begin_add().unwrap();
    form.finish(retry.token, false);
    assert_eq!(form.draft(), SITE);
    assert!(form.pending_token().is_none());
}

#[test]
fn matching_editor_keeps_its_draft_and_accepts_one_success_on_retry() {
    let mut editor = FeedEditState::default();
    let old = editor.begin_load(7).unwrap();
    editor.close();
    let generation = editor.begin_load(7).unwrap();
    editor.finish_load(7, old, Err("late".into()));
    assert!(editor.is_busy());
    editor.finish_load(
        7,
        generation,
        Ok(FeedEditDetails {
            revision: rssr_domain::FeedRevision("fixture".into()),
            feed_id: 7,
            url: NEWS.into(),
            original_title: None,
            custom_title: None,
        }),
    );
    assert_eq!(editor.title_placeholder(), "使用来源原名");
    assert_eq!(editor.original_title_value(), "尚未获取");
    assert_eq!(editor.original_title_label(), "原始名称：尚未获取");
    editor.change_url("  ".into());
    assert!(!editor.can_save());
    assert!(editor.begin_save().is_none());
    editor.change_url(REVIEWS.into());
    let first = editor.begin_save().unwrap();
    editor.close();
    assert!(!editor.can_save());
    assert!(!editor.finish_save(7, old, Ok(())));
    assert!(editor.is_saving());
    assert_eq!(editor.save_label(), "正在保存…");
    assert!(!editor.finish_save(7, first.generation, Err("conflict".into())));
    assert_eq!(editor.save_label(), "保存");
    let retry = editor.begin_save().unwrap();
    assert_eq!(first.generation, retry.generation);
    assert_eq!(retry.request.url, REVIEWS);
    assert!(editor.finish_save(7, retry.generation, Ok(())));
    assert!(!editor.finish_save(7, retry.generation, Ok(())));
    assert!(row_available(7, Some(8)));
    assert!(!row_available(7, Some(7)));
}

#[test]
fn stale_batches_are_discarded_before_any_status_is_published() {
    let snapshot = Request::next_snapshot(u64::MAX);
    assert_eq!(snapshot.delivery(true, || 0, || panic!()), Delivery::Page);
    assert_eq!(snapshot.delivery(true, || 1, || panic!()), Delivery::Discard);
    let add = Request::Add { token: 5 };
    assert_eq!(add.delivery(true, || panic!(), || Some(5)), Delivery::Page);
    assert_eq!(add.delivery(true, || panic!(), || Some(6)), Delivery::Discard);
    assert_eq!(add.delivery(true, || panic!(), || None), Delivery::Discard);
    for request in [Request::SingleRefresh, Request::SaveEdit, Request::LoadEdit] {
        assert_eq!(request.delivery(true, || panic!(), || panic!()), Delivery::Page);
    }
}

#[test]
fn leaving_never_reads_the_new_page_even_if_counters_repeat() {
    for request in [
        Request::Add { token: 1 },
        Request::SaveEdit,
        Request::ImportConfig,
        Request::SingleRefresh,
        Request::ManualRefresh,
    ] {
        assert!(request.outlives_page());
        assert_eq!(request.delivery(false, || panic!(), || panic!()), Delivery::Shell);
        assert_eq!(request.requires_workspace_order(), request == Request::SaveEdit);
    }
    for request in [Request::next_snapshot(1), Request::LoadEdit, Request::PageTask] {
        assert!(!request.outlives_page());
        assert_eq!(request.delivery(false, || panic!(), || panic!()), Delivery::Discard);
    }
}

#[test]
fn delayed_feedback_needs_the_same_message_and_revision() {
    for (tone, seconds) in
        [("error", 6), ("unknown", 6), ("info", 3), ("success", 3), ("Error", 3), ("", 3)]
    {
        for initial in ["", "saved"] {
            let mut message = initial.to_string();
            let feedback = RefreshFeedback::capture(u64::MAX, &message, tone);
            message.push('!');
            assert_eq!(feedback.delay, Duration::from_secs(seconds));
            assert!(feedback.matches(u64::MAX, initial));
            assert!(!feedback.matches(0, initial));
            assert!(!feedback.matches(u64::MAX, &message));
        }
    }
}

#[test]
fn refresh_card_keeps_attempt_and_success_distinct() {
    let mut feed = FeedSummary {
        revision: rssr_domain::FeedRevision("fixture".into()),
        id: 7,
        title: "News".into(),
        url: NEWS.into(),
        entry_count: 0,
        unread_count: 0,
        last_success_at: None,
        last_fetched_at: None,
        fetch_error: None,
    };
    let summary = |feed: &FeedSummary| {
        RefreshSummary::for_feed(feed, |time| Some(time.unix_timestamp().to_string()))
    };
    assert_eq!(summary(&feed).state, RefreshState::Never);
    assert_eq!(summary(&feed).label, "尚未刷新");
    let first = time::OffsetDateTime::UNIX_EPOCH;
    feed.last_fetched_at = Some(first);
    assert_eq!(summary(&feed).state, RefreshState::Attempted);
    assert_eq!(summary(&feed).label, "最近尝试：0");
    feed.last_success_at = Some(first);
    assert_eq!(summary(&feed).state, RefreshState::Success);
    assert_eq!(summary(&feed).label, "最近成功：0");
    feed.last_fetched_at = Some(first + Duration::from_secs(5));
    assert_eq!(summary(&feed).state, RefreshState::Attempted);
    feed.fetch_error = Some("timeout".into());
    assert_eq!(summary(&feed).state, RefreshState::Failed);
    assert_eq!(summary(&feed).label, "最近尝试：5 · 最近成功：0");
    let (refresh, times) =
        RefreshSummary::with_times(&feed, |at| Some(at.unix_timestamp().to_string()));
    assert_eq!(times.attempt.as_deref(), Some("5"));
    assert_eq!(times.success.as_deref(), Some("0"));
    assert_eq!(refresh.state.as_str(), "failed");
    assert_eq!(times.label(), summary(&feed).label);
    assert_eq!(RefreshSummary::for_feed(&feed, |_| None).label, "最近尝试：未知 · 最近成功：未知");
    feed.last_success_at = None;
    assert_eq!(summary(&feed).state, RefreshState::Failed);
    assert_eq!(summary(&feed).label, "最近尝试：5");
}

#[test]
fn only_the_latest_feedback_owner_can_clear_a_prompt_or_identical_refresh() {
    use rssr_presentation::subscriptions::{FeedFeedback, FeedPrompt};
    let mut feedback = FeedFeedback::default();
    feedback.publish_status("done", "success");
    let old = feedback.refresh_timer();
    feedback.publish_status("done", "success");
    feedback.expire_refresh(&old);
    assert_eq!(feedback.message, "done");
    let current = feedback.refresh_timer();
    feedback.expire_refresh(&current);
    assert!(feedback.message.is_empty());

    // Even equal words cannot give a refresh timer ownership of a prompt.
    feedback.publish_status("choose", "info");
    let old = feedback.refresh_timer();
    feedback.show_prompt(FeedPrompt::Discovery, "choose");
    feedback.expire_refresh(&old);
    assert_eq!(feedback.message, "choose");
    feedback.show_prompt(FeedPrompt::Confirmation, "confirm");
    feedback.dismiss_prompt(FeedPrompt::Discovery);
    assert_eq!(feedback.message, "confirm");
    feedback.publish_status("confirm", "error");
    feedback.dismiss_prompt(FeedPrompt::Confirmation);
    assert_eq!((feedback.message.as_str(), feedback.tone.as_str()), ("confirm", "error"));
    feedback.show_prompt(FeedPrompt::Confirmation, "remove");
    feedback.dismiss_prompt(FeedPrompt::Confirmation);
    assert!(feedback.message.is_empty());
}
