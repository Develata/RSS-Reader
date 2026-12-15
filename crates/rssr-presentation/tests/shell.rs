use std::time::Duration;

use rssr_presentation::shell::{
    JobNotices, LibraryRereads, ManualRefresh,
    recovery::{AppRecovery, CommandEffects, Departure, DraftChange, Recovery},
    settings_read::{SettingsReadLifecycle, StartupSync},
};

#[test]
fn a_burst_arms_one_timer_without_postponing_it() {
    let mut reads = LibraryRereads::default();
    let timer = reads.request().unwrap();
    assert_eq!(timer.delay, Duration::from_millis(200));
    for _ in 0..20 {
        assert!(reads.request().is_none());
    }
    assert_eq!(reads.revision(), 0);
    reads.elapsed(timer);
    assert_eq!(reads.revision(), 1);
    let next = reads.request().unwrap();
    reads.elapsed(next);
    assert_eq!(reads.revision(), 2);
}

#[test]
fn an_immediate_read_covers_only_the_requests_before_it() {
    let mut reads = LibraryRereads::default();
    let first = reads.request().unwrap();
    reads.now();
    let later = reads.request().unwrap();
    reads.elapsed(first);
    assert_eq!(reads.revision(), 1);
    assert!(reads.request().is_none());
    reads.elapsed(later);
    assert_eq!(reads.revision(), 2);
}

#[test]
fn all_refresh_results_cover_pending_reads_and_release_admission() {
    let mut refresh = ManualRefresh::default();
    let mut reads = LibraryRereads::default();
    assert_eq!(refresh.state().phase(), "idle");
    for (i, (tone, phase, seconds)) in
        [("info", "finished", 3), ("error", "error", 6), ("unknown", "unknown", 6)]
            .into_iter()
            .enumerate()
    {
        let pending = reads.request().unwrap();
        let job = refresh.begin().unwrap();
        assert_eq!(refresh.state().label(), "正在刷新订阅…");
        for _ in 0..10 {
            assert!(refresh.begin().is_none());
        }
        let timer = refresh.finish(job, Some(("结果".into(), tone.into())), &mut reads).unwrap();
        assert_eq!(timer.delay, Duration::from_secs(seconds));
        assert_eq!(refresh.state().phase(), phase);
        assert_eq!(refresh.state().label(), "结果");
        assert_eq!(reads.revision(), i as u64 + 1);
        reads.elapsed(pending);
        assert_eq!(reads.revision(), i as u64 + 1);
        refresh.elapsed(timer);
        assert_eq!(refresh.state().label(), "");
    }
}

#[test]
fn a_missing_result_is_an_error_and_a_foreign_receipt_cannot_finish_the_active_job() {
    let mut refresh = ManualRefresh::default();
    let mut reads = LibraryRereads::default();
    let foreign = ManualRefresh::default().begin().unwrap();
    let current = refresh.begin().unwrap();
    assert!(refresh.finish(foreign, None, &mut reads).is_none());
    assert!(refresh.state().is_refreshing());
    assert_eq!(reads.revision(), 0);
    let timer = refresh.finish(current, None, &mut reads).unwrap();
    assert_eq!(timer.delay, Duration::from_secs(6));
    assert_eq!(refresh.state().label(), "刷新未返回结果。");
    assert_eq!(refresh.state().phase(), "error");
    assert_eq!(reads.revision(), 1);
}

#[test]
fn a_timeout_cannot_clear_a_running_or_identical_later_refresh() {
    let mut refresh = ManualRefresh::default();
    let mut reads = LibraryRereads::default();
    let result = || Some(("相同结果".into(), "info".into()));
    let one = refresh.begin().unwrap();
    let old = refresh.finish(one, result(), &mut reads).unwrap();
    let two = refresh.begin().unwrap();
    refresh.elapsed(old);
    assert!(refresh.state().is_refreshing());
    let other = refresh.finish(two, result(), &mut reads).unwrap();
    let three = refresh.begin().unwrap();
    let last = refresh.finish(three, result(), &mut reads).unwrap();
    refresh.elapsed(other);
    assert_eq!(refresh.state().phase(), "finished");
    refresh.elapsed(last);
    assert_eq!(refresh.state().phase(), "idle");
}

#[test]
fn expiry_tracks_the_exact_notice_even_across_dismissal_and_replacement() {
    let mut notices = JobNotices::default();
    let dismissed = notices.show("旧".into(), "info".into());
    assert_eq!(dismissed.delay, Duration::from_secs(3));
    notices.dismiss();
    assert!(notices.current().is_none());
    let error = notices.show("失败".into(), "error".into());
    assert_eq!(error.delay, Duration::from_secs(6));
    let same = notices.show("未知".into(), "unknown".into());
    let current = notices.show("未知".into(), "unknown".into());
    assert_eq!(current.delay, Duration::from_secs(6));
    for old in [dismissed, error, same] {
        notices.elapsed(old);
        assert_eq!(notices.current().unwrap().message, "未知");
    }
    notices.elapsed(current);
    assert!(notices.current().is_none());
}

#[test]
fn the_timer_of_another_channel_or_host_cannot_take_effect() {
    let mut reads = LibraryRereads::default();
    let mut notices = JobNotices::default();
    let timer = reads.request().unwrap();
    let feedback = notices.show("ok".into(), "info".into());
    notices.elapsed(timer);
    assert!(notices.current().is_some());
    reads.elapsed(feedback);
    reads.elapsed(LibraryRereads::default().request().unwrap());
    assert_eq!(reads.revision(), 0);
    assert!(reads.request().is_none());
}

#[test]
fn a_job_accepted_before_sign_out_needs_both_sign_in_and_a_read() {
    let effects = CommandEffects::from_failures([Recovery::SignIn { unknown: true }]);
    assert_eq!(effects.raise(Some(AppRecovery::Reload)), Some(AppRecovery::SignIn));
    assert!(effects.reread);
    assert_eq!(effects.raise(Some(AppRecovery::SignIn)), None);
    for failures in [
        [Recovery::Unknown, Recovery::Reload, Recovery::SignIn { unknown: false }],
        [Recovery::SignIn { unknown: false }, Recovery::Unknown, Recovery::Reload],
    ] {
        assert_eq!(CommandEffects::from_failures(failures), effects);
    }
    let reload = CommandEffects::from_failures([Recovery::Reload]);
    assert!(!reload.reread);
    assert_eq!(reload.raise(Some(AppRecovery::SignIn)), None);
    assert_eq!(reload.raise(None), Some(AppRecovery::Reload));
    assert_eq!(CommandEffects::from_failures([Recovery::Failed]), CommandEffects::default());
}

#[test]
fn a_blocked_departure_requires_its_own_decision_and_late_edits_follow_a_kept_draft() {
    let mut page = Departure::default();
    assert!(!page.begin(false));
    assert_eq!(page.edited(true), DraftChange::Ignore);
    assert!(AppRecovery::Reload.draft_blocked(Some(AppRecovery::Reload)));
    assert!(!AppRecovery::SignIn.draft_blocked(Some(AppRecovery::Reload)));
    assert!(page.begin(true));
    assert_eq!(page.edited(true), DraftChange::Keep);
    assert_eq!(page.edited(false), DraftChange::Remove);
    assert_eq!(page.edited(true), DraftChange::Keep);
}

#[test]
fn first_ack_starts_one_sync_wait_and_a_download_with_a_warning_still_rereads() {
    let mut settings = SettingsReadLifecycle::<()>::default();
    assert!(settings.auto_refresh_started());
    assert!(!settings.auto_refresh_started());
    for (downloaded, attention, tone) in [
        (false, false, None),
        (false, true, Some("error")),
        (true, false, Some("info")),
        (true, true, Some("error")),
    ] {
        let plan = StartupSync::plan(downloaded, attention);
        assert_eq!(plan.reread, downloaded);
        assert_eq!(plan.notice_tone, tone);
    }
}

#[test]
fn explicit_draft_loss_belongs_to_the_failed_navigation_only() {
    use AppRecovery::{Reload, SignIn};
    for (active, other, keep, discard) in [
        (SignIn, Reload, "去登录", "仍然去登录（草稿会丢失）"),
        (Reload, SignIn, "重新加载", "仍然重新加载（草稿会丢失）"),
    ] {
        let regular = active.web_prompt(None);
        assert_eq!(regular, active.web_prompt(Some(other)));
        assert_eq!(regular.action, keep);
        assert!(!regular.draft_blocked);
        assert!(!regular.message.contains("草稿"));
        let blocked = active.web_prompt(Some(active));
        assert!(blocked.draft_blocked);
        assert_eq!(blocked.action, discard);
        assert!(blocked.message.contains("浏览器暂时无法保留设置草稿"));
    }
}
