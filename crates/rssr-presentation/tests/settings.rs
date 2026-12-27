use rssr_presentation::settings::{
    LoadProjection, NumericField, PullOutcome, SaveEvent, SaveOutcome, SaveState, SettingsSession,
    UserSettings,
};

fn open() -> SettingsSession {
    SettingsSession::new(UserSettings::default(), Default::default())
}

#[test]
fn reopening_does_not_admit_a_foreign_first_receipt_or_a_replayed_save() {
    let mut old = open();
    let mut form = open();
    let old_read = old.begin_load(0);
    let read = form.begin_load(0);
    assert!(!form.accepts_load(&old_read));
    assert!(form.finish_load(old_read, Some(UserSettings::default())).is_none());
    assert!(form.accepts_load(&read));
    assert!(form.finish_load(read.clone(), None).is_none());
    assert!(!form.accepts_load(&read));

    let foreign = old.begin_save("old".into(), "").unwrap();
    form.edit_numeric(NumericField::EntriesPageSize, "80");
    let current = form.begin_save("current".into(), "").unwrap();
    assert!(
        form.finish_save(foreign.ticket, [SaveEvent::Stored(UserSettings::default())], "")
            .is_none()
    );
    assert_eq!(form.save_state(), SaveState::Pending);
    assert!(form.begin_save("duplicate".into(), "").is_err());
    assert!(form.begin_pull().is_none());
    assert_eq!(form.unsaved().unwrap(), current.patch);
    let stored = current.patch.applied(form.stored());
    assert!(matches!(
        form.finish_save(current.ticket.clone(), [SaveEvent::Stored(stored)], ""),
        Some(SaveOutcome::Saved { .. })
    ));
    assert_eq!(form.save_state(), SaveState::Clean);
    form.edit_numeric(NumericField::EntriesPageSize, "90");
    let next = form.begin_save("next".into(), "").unwrap();
    assert!(form.finish_save(current.ticket, [], "").is_none());
    assert_eq!(form.save_state(), SaveState::Pending);
    assert!(matches!(
        form.finish_save(next.ticket, [SaveEvent::Message("ok".into())], ""),
        Some(SaveOutcome::Unsaved { .. })
    ));
    assert_eq!(form.save_state(), SaveState::Dirty);
    assert_eq!(form.stored().entries_page_size, 80);
    assert_eq!(form.pending().entries_page_size, Some(90));
}

#[test]
fn only_the_matching_pull_releases_a_held_read_and_success_discards_it() {
    let mut form = open();
    let other = open().begin_pull().unwrap();
    let pull = form.begin_pull().unwrap();
    assert!(form.begin_save(String::new(), "").is_err());
    let read = form.begin_load(7);
    assert!(form.finish_load(read, Some(UserSettings::default())).is_none());
    let remote = UserSettings { entries_page_size: 80, ..Default::default() };
    assert!(form.finish_pull(other, Some(remote.clone())).is_none());
    assert_eq!(form.draft(), &UserSettings::default());
    assert!(form.begin_pull().is_none());
    let Some(PullOutcome::Unchanged(Some(held))) = form.finish_pull(pull.clone(), None) else {
        panic!("failed pull must return the held read");
    };
    assert_eq!(held.resolve(8), LoadProjection::ShowCurrent);
    let next = form.begin_pull().unwrap();
    let read = form.begin_load(8);
    assert!(form.finish_load(read, Some(UserSettings::default())).is_none());
    assert!(form.finish_pull(pull, Some(remote.clone())).is_none());
    assert!(matches!(form.finish_pull(next, Some(remote.clone())), Some(PullOutcome::Stored(_))));
    assert_eq!(form.draft(), &remote);
}

#[test]
fn invalid_css_does_not_acquire_the_writer_and_invalid_text_keeps_last_valid_input() {
    let mut form = open();
    assert_eq!(form.save_state().label(), "没有未保存修改");
    form.edit(|draft| draft.custom_css = "}".into());
    assert_eq!(form.begin_save(String::new(), "").unwrap_err().tone, "error");
    form.edit(|draft| draft.custom_css.clear());
    let field = NumericField::EntriesPageSize;
    assert!(form.edit_numeric(field, "0"));
    assert!(!form.edit_numeric(field, ""));
    assert_eq!(form.invalid_input(field), Some(""));
    assert_eq!(form.save_state().label(), "有未保存修改");
    let save = form.begin_save("保存".into(), "").unwrap();
    assert_eq!(form.save_state().button_label(), "正在保存…");
    assert_eq!(save.patch.entries_page_size, Some(UserSettings::default().entries_page_size));
    assert_eq!(form.unsaved().unwrap().entries_page_size, Some(0));
    form.edit_numeric(field, "75");
    let events = [SaveEvent::Failed { message: "无法确认".into(), unknown: true }];
    let Some(SaveOutcome::Unsaved { notice, .. }) = form.finish_save(save.ticket, events, "")
    else {
        panic!("missing failure");
    };
    assert_eq!(notice.tone, "unknown");
    assert_eq!(form.pending().entries_page_size, Some(75));
    assert_eq!(form.invalid_input(field), None);
    assert_eq!(form.pending().custom_css.as_deref(), Some(""));
}

#[test]
fn restored_drafts_and_a_rejected_picker_describe_the_action_without_consuming_a_ticket() {
    use rssr_presentation::settings::{
        SETTINGS_SAVED, SettingsPatch, SettingsSession, ThemeImport,
    };
    assert_eq!(SETTINGS_SAVED, "设置已保存。");
    let restored = |patch| SettingsSession::new(Default::default(), patch);
    assert_eq!(restored(SettingsPatch::default()).restored_message(), "");
    let ordinary = SettingsPatch { entries_page_size: Some(10), ..Default::default() };
    assert_eq!(
        restored(ordinary).restored_message(),
        "已恢复重新加载前未保存的设置修改，尚未保存。"
    );
    let mut page =
        restored(SettingsPatch { custom_css: Some("main {}".into()), ..Default::default() });
    assert!(page.restored_message().ends_with("CSS 草稿已恢复，需重新预览。"));
    let request = page.begin_theme_import();
    let notice = ThemeImport::failure_notice("busy");
    assert_eq!((notice.message.as_str(), notice.tone), ("载入 CSS 文件失败：busy", "error"));
    assert!(page.is_theme_import_current(&request));
}
