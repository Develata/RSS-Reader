//! Exercise the public API with no renderer, service or clock.
use rssr_presentation::settings::{
    PullOutcome, SaveEvent, SettingsSession, UserSettings,
    webdav::{
        DOWNLOAD_CONFIRMATION, Direction, Edit, FOLLOW_INTERVAL, FollowTicket, Profile,
        ProfileResult, ProfileUpdate, Reread, Target, TransferTicket,
    },
};

fn open() -> SettingsSession {
    SettingsSession::new(UserSettings::default(), Default::default())
}

fn confirm(page: &mut SettingsSession) {
    let notice = page.begin_transfer(Direction::Download, |_| Ok(())).err().unwrap();
    assert_eq!((notice.tone, notice.message.as_str()), ("info", DOWNLOAD_CONFIRMATION));
    assert!(page.webdav().confirming());
    assert_eq!(page.webdav().download_label(), "确认下载并覆盖");
}

fn download(page: &mut SettingsSession) -> TransferTicket {
    let transfer = page.begin_transfer(Direction::Download, |_| Ok(())).unwrap();
    assert!(!page.webdav().confirming());
    assert_eq!(page.webdav().download_label(), "下载配置");
    transfer.ticket
}

fn saved(endpoint: &str, path: &str, syncing: bool) -> ProfileUpdate {
    ProfileUpdate {
        profile: Profile::Saved {
            endpoint: endpoint.into(),
            remote_path: path.into(),
            status: if syncing { "running" } else { "done" }.into(),
            attention: !syncing,
        },
        syncing,
    }
}

fn read(page: &mut SettingsSession, update: ProfileUpdate) -> Option<FollowTicket> {
    let ticket = page.begin_profile_read().unwrap();
    let ProfileResult::Applied { follow } = page.finish_profile(ticket, Some(update)) else {
        panic!("current request")
    };
    follow
}

#[test]
fn validation_precedes_confirmation_and_only_input_or_dispatch_cancels_it() {
    let mut page = open();
    let refused = page.begin_transfer::<()>(Direction::Download, |_| Err("invalid".into()));
    assert_eq!(refused.err().unwrap().tone, "error");
    assert!(!page.webdav().confirming());
    for edit in [
        Edit::Endpoint("https://invalid:private@host/".into()),
        Edit::Username("typed".into()),
        Edit::Password("never-log-this".into()),
    ] {
        confirm(&mut page);
        page.edit_webdav(edit);
        assert!(!page.webdav().confirming());
    }
    confirm(&mut page);
    page.edit_webdav(Edit::TogglePassword);
    assert!(page.webdav().password_visible() && page.webdav().confirming());
    assert!(page.unsaved().is_none());
    let shown = format!("{:?}", page.webdav().input());
    assert!(!shown.contains("private") && !shown.contains("never-log-this"));
    let rejected = page.begin_transfer::<()>(Direction::Upload, |_| Err("invalid".into()));
    assert!(rejected.is_err() && page.webdav().confirming());
    let push = page
        .begin_transfer(Direction::Upload, |target| {
            let Target::Typed(input) = target else { panic!("no profile") };
            assert_eq!(input.username(), "typed");
            Ok(input.username().to_owned())
        })
        .unwrap();
    assert!(!page.webdav().confirming());
    page.edit_webdav(Edit::Username("new".into()));
    assert_eq!(push.target, "typed");
    assert!(matches!(push.ticket.finish(Some(&mut page), None), Reread::Page(None)));
    let reopened = open();
    assert_eq!(reopened.webdav().input().password(), "");
    assert!(!reopened.webdav().password_visible());
}

#[test]
fn confirmation_binds_both_saved_fields_but_not_progress_or_report() {
    let mut page = open();
    confirm(&mut page);
    read(&mut page, saved("A", "one", false));
    assert!(!page.webdav().confirming());
    confirm(&mut page);
    read(&mut page, saved("A", "one", true));
    assert!(page.webdav().confirming());
    read(&mut page, saved("A", "two", false));
    assert!(!page.webdav().confirming());
    confirm(&mut page);
    read(&mut page, saved("B", "two", false));
    assert!(!page.webdav().confirming());
    confirm(&mut page);
    let pull = page
        .begin_transfer(Direction::Download, |target| {
            assert!(matches!(target, Target::Saved { endpoint: "B", remote_path: "two" }));
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        pull.ticket.finish(Some(&mut page), None),
        Reread::Page(Some(PullOutcome::Unchanged(None)))
    ));
    confirm(&mut page);
    read(&mut page, ProfileUpdate { profile: Profile::Unsaved, syncing: false });
    assert!(!page.webdav().confirming());
}

#[test]
fn save_blocks_dispatch_without_spending_confirmation_or_retiring_file_input() {
    let mut page = open();
    page.edit(|s| s.entries_page_size = 23);
    let save = page.begin_save("ok".into(), "").unwrap();
    let import = page.begin_theme_import();
    confirm(&mut page);
    let denied = page.begin_transfer(Direction::Download, |_| Ok(())).err().unwrap();
    assert!(denied.message.contains("设置仍在保存"));
    assert!(page.webdav().confirming() && page.is_theme_import_current(&import));
    let event = SaveEvent::Failed { message: "unknown".into(), unknown: true };
    assert!(page.finish_save(save.ticket, [event], "").is_some());
    let ticket = download(&mut page);
    assert!(!page.is_theme_import_current(&import));
    assert!(page.begin_save("ok".into(), "").unwrap_err().message.contains("WebDAV"));
    confirm(&mut page);
    assert!(page.begin_transfer(Direction::Download, |_| Ok(())).is_err());
    assert!(page.webdav().confirming());
    let read = page.begin_load(7);
    assert!(page.finish_load(read, Some(UserSettings::default())).is_none());
    assert!(matches!(
        ticket.finish(Some(&mut page), None),
        Reread::Page(Some(PullOutcome::Unchanged(Some(_))))
    ));
    assert_eq!(page.draft().entries_page_size, 23);
    assert!(page.begin_save("ok".into(), "").is_ok());
}

#[test]
fn transfer_ends_at_its_owner_or_the_shell_and_never_releases_a_new_writer() {
    let mut first = open();
    let mut second = open();
    confirm(&mut first);
    confirm(&mut second);
    let old = download(&mut first);
    let current = download(&mut second);
    let push = first.begin_transfer(Direction::Upload, |_| Ok(())).unwrap();
    drop(first);
    let imported = UserSettings { entries_page_size: 13, ..Default::default() };
    let draft = second.draft().clone();
    assert!(matches!(old.finish(Some(&mut second), Some(imported.clone())),
        Reread::Shell(Some(s)) if s == imported));
    assert_eq!(second.draft(), &draft);
    assert!(second.begin_save("ok".into(), "").is_err());
    assert!(matches!(push.ticket.finish(None, None), Reread::Shell(None)));
    assert!(matches!(
        current.finish(Some(&mut second), Some(imported.clone())),
        Reread::Page(Some(PullOutcome::Stored(_)))
    ));
    assert_eq!(second.stored(), &imported);
    assert!(second.begin_save("ok".into(), "").is_ok());
}

#[test]
fn request_ownership_is_single_use_for_profiles_including_failures_and_remounts() {
    let mut old = open();
    let mut page = open();
    let foreign = old.begin_profile_read().unwrap();
    let first = page.begin_profile_read().unwrap();
    let second = page.begin_profile_read().unwrap();
    for stale in [foreign, first] {
        assert!(matches!(page.finish_profile(stale, None), ProfileResult::Stale));
    }
    assert!(matches!(
        page.finish_profile(second.clone(), Some(saved("A", "x", false))),
        ProfileResult::Applied { .. }
    ));
    assert!(matches!(page.finish_profile(second, None), ProfileResult::Stale));
    confirm(&mut page);
    let pending = page.begin_profile_read().unwrap();
    let write = page.begin_profile_write().unwrap();
    assert!(page.begin_profile_read().is_none() && page.begin_profile_write().is_err());
    let foreign = old.begin_profile_write().unwrap();
    assert!(matches!(page.finish_profile(foreign, None), ProfileResult::Stale));
    assert!(page.begin_profile_write().is_err());
    assert!(matches!(page.finish_profile(write.clone(), None), ProfileResult::Applied { .. }));
    assert!(matches!(
        page.finish_profile(pending, Some(saved("B", "x", true))),
        ProfileResult::Stale
    ));
    assert!(page.webdav().confirming());
    let next = page.begin_profile_write().unwrap();
    assert!(matches!(page.finish_profile(write, None), ProfileResult::Stale));
    assert!(page.begin_profile_read().is_none());
    assert!(matches!(
        page.finish_profile(next, Some(saved("B", "x", false))),
        ProfileResult::Applied { .. }
    ));
    assert!(!page.webdav().confirming());
}

#[test]
fn a_follow_timer_is_unique_and_rechecks_owner_progress_and_writes() {
    assert_eq!(FOLLOW_INTERVAL.as_secs(), 2);
    let mut old = open();
    let mut page = open();
    let active = || saved("A", "x", true);
    let foreign = read(&mut old, active()).unwrap();
    let timer = read(&mut page, active()).unwrap();
    assert!(page.follow_profile(foreign).is_none());
    assert!(read(&mut page, active()).is_none());
    let read_again = page.follow_profile(timer).unwrap();
    let ProfileResult::Applied { follow: Some(timer) } =
        page.finish_profile(read_again, Some(active()))
    else {
        panic!("still running")
    };
    let write = page.begin_profile_write().unwrap();
    assert!(page.follow_profile(timer).is_none());
    let ProfileResult::Applied { follow: Some(timer) } = page.finish_profile(write, None) else {
        panic!("keep following after rejected write")
    };
    assert!(read(&mut page, saved("A", "x", false)).is_none());
    assert!(page.follow_profile(timer).is_none(), "already finished");
    let timer = read(&mut page, active()).unwrap();
    let retry = page.follow_profile(timer).unwrap();
    assert!(matches!(page.finish_profile(retry, None), ProfileResult::Applied { follow: None }));
}

#[test]
fn profile_description_only_identifies_the_saved_endpoint_or_problem() {
    assert_eq!(Profile::Unavailable.description(), None);
    assert_eq!(Profile::Unsaved.description(), None);
    assert_eq!(
        Profile::Damaged("损坏".into()).description().as_deref(),
        Some("保存的自动同步设置无法读取：损坏")
    );
    let profile = saved("https://example.test", "private/other.json", false).profile;
    assert_eq!(
        profile.description().as_deref(),
        Some(
            "已记住 https://example.test。启动后和修改配置后自动同步；两边都改过时不会自动处理，需要手动上传或下载。"
        )
    );
}
