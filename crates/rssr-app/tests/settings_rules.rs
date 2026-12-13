//! Compile the production Settings rules without Dioxus, host adapters or substitute state.
//! `scripts/check_settings_rule_boundary.py` also builds this harness with rustc using only
//! the API, application, domain and presentation dependencies.
#![allow(dead_code)]

#[path = "../src/ui/failure.rs"]
pub(crate) mod failure;
mod ui {
    pub(crate) use crate::failure;
}

#[path = "../src/pages/settings_page/intent.rs"]
mod intent;

use intent::SettingsPageIntent;
use rssr_api::{BackendError, ErrorCode};
use rssr_application::SettingsPatch;
use rssr_domain::{DEFAULT_ENTRIES_PAGE_SIZE, ThemeMode, UserSettings};
use rssr_presentation::settings::{LoadProjection, NumericField, SaveOutcome, SettingsSession};

fn revisions(session: &SettingsSession) -> [u64; 4] {
    NumericField::ALL.map(|field| session.field_revision(field))
}

#[test]
fn stored_projection_retires_only_hints_for_fields_it_supplies() {
    for edited in NumericField::ALL {
        let mut form = SettingsSession::new(UserSettings::default(), SettingsPatch::default());
        assert!(form.edit_numeric(edited, "2"));
        for field in NumericField::ALL {
            assert!(!form.edit_numeric(field, ""));
        }
        form.show_stored(UserSettings::default());
        for field in NumericField::ALL {
            assert_eq!(form.invalid_input(field), (field == edited).then_some(""));
        }
        assert!(!form.edit_numeric(edited, "2"), "same value clears the hint");
        assert_eq!(form.invalid_input(edited), None);
    }
}

#[test]
fn save_receipt_keeps_later_fields_and_retires_the_held_read() {
    let stored = UserSettings::default();
    let mut form = SettingsSession::new(
        stored.clone(),
        SettingsPatch {
            entries_page_size: Some(0),
            custom_css: Some("/* submitted */".into()),
            ..Default::default()
        },
    );
    let read = form.begin_load(3);
    let job = form.begin_save("设置已保存。".into(), "none").unwrap();
    assert_eq!(job.patch.entries_page_size, Some(DEFAULT_ENTRIES_PAGE_SIZE));
    assert_eq!(form.draft().entries_page_size, 0, "normalization does not change input");
    form.edit(|draft| {
        draft.refresh_interval_minutes = 75;
        draft.custom_css = "/* typed later */".into();
    });
    assert!(form.finish_load(read.clone(), Some(stored.clone())).is_none());
    assert!(form.begin_pull().is_none(), "save and pull cannot overlap");
    let saved = job.patch.applied(&UserSettings { theme: ThemeMode::Dark, ..stored });
    let events = [
        SettingsPageIntent::SettingsLoaded(saved.clone()),
        SettingsPageIntent::SetStatus { message: job.success_message, tone: "info".into() },
    ]
    .map(SettingsPageIntent::into_save_event);
    let Some(SaveOutcome::Saved { projection, message }) =
        form.finish_save(job.ticket, events, "custom")
    else {
        panic!("receipt")
    };
    assert_eq!(form.draft().theme, ThemeMode::Dark);
    assert_eq!(form.draft().entries_page_size, DEFAULT_ENTRIES_PAGE_SIZE);
    assert_eq!(form.draft().refresh_interval_minutes, 75);
    assert_eq!(form.draft().custom_css, "/* typed later */");
    assert_eq!(revisions(&form), [0, 1, 1, 1]);
    assert!(!projection.css_changed);
    assert!(!projection.refresh_preset && !projection.clear_css_preview);
    assert!(message.contains("新修改仍保留"));
    assert!(!form.accepts_load(&read), "stale failures/statuses are fenced as well");
    assert_eq!(form.unsaved(), Some(form.pending().clone()));
    let retry = form.begin_save(String::new(), "custom").unwrap();
    assert_eq!(&retry.patch.applied(&saved), form.draft(), "explicit retry sends later edits");
}

#[test]
fn failed_save_restores_edits_over_the_current_source_after_releasing_a_held_read() {
    for code in [ErrorCode::Network, ErrorCode::OutcomeUnknown] {
        for app_changed in [false, true] {
            let mut form = SettingsSession::new(
                UserSettings::default(),
                SettingsPatch {
                    entries_page_size: Some(80),
                    custom_css: Some("/* submitted */".into()),
                    ..Default::default()
                },
            );
            let read = form.begin_load(7);
            let job = form.begin_save(String::new(), "").unwrap();
            form.edit_numeric(NumericField::EntriesPageSize, "90");
            let loaded = UserSettings { refresh_interval_minutes: 60, ..Default::default() };
            assert!(form.finish_load(read, Some(loaded.clone())).is_none());
            let event = SettingsPageIntent::Failed(failure::UiFailure::new(
                "保存设置",
                BackendError::new(code, "请重新读取确认"),
            ))
            .into_save_event();
            let Some(SaveOutcome::Unsaved { notice, held }) =
                form.finish_save(job.ticket.clone(), [event], "")
            else {
                panic!("no receipt")
            };
            let tone = notice.tone;
            let message = notice.message;
            assert_eq!(tone, if code == ErrorCode::OutcomeUnknown { "unknown" } else { "error" });
            assert_eq!(message.contains("保存设置失败"), code != ErrorCode::OutcomeUnknown);
            assert!(message.ends_with("草稿已保留，可修改后重试。"));
            let held = held.expect("latest read survives a failed save");
            let resolved = held.resolve(if app_changed { 8 } else { 7 });
            let source = if app_changed {
                assert_eq!(
                    resolved,
                    LoadProjection::ShowCurrent,
                    "do not store the old read again"
                );
                UserSettings { refresh_interval_minutes: 120, ..Default::default() }
            } else {
                assert_eq!(resolved, LoadProjection::Apply(loaded.clone()));
                loaded
            };
            let projection = form.show_stored(source.clone());
            assert_eq!(form.draft().entries_page_size, 90);
            assert_eq!(form.draft().custom_css, "/* submitted */");
            assert_eq!(form.draft().refresh_interval_minutes, source.refresh_interval_minutes);
            assert_eq!(revisions(&form), [1, 1, 0, 1]);
            assert!(!projection.css_changed);
            assert!(!projection.refresh_preset && !projection.clear_css_preview);
            assert!(form.finish_save(job.ticket, [], "").is_none(), "held read is consumed once");
            let retry = form.begin_save(String::new(), "").unwrap();
            assert_eq!(&retry.patch.applied(&source), form.draft());
        }
    }
}

#[test]
fn theme_preview_follows_current_page_and_stored_fallback() {
    use rssr_presentation::theme::ThemePreview;
    let stored = UserSettings { custom_css: "/* persisted */".into(), ..Default::default() };
    let mut page = SettingsSession::new(stored, Default::default());
    let (_, stale) = ThemePreview::open();
    let (preview, current) = ThemePreview::open();
    page.edit(|draft| {
        draft.theme = ThemeMode::Dark;
        draft.reader_font_scale = f32::NAN;
        draft.custom_css = "/* not applied */".into();
    });
    let shown = preview.updated(&current, page.appearance()).unwrap();
    assert!(shown.ended(&stale).is_none());
    let appearance = shown.appearance().unwrap();
    assert_eq!(appearance.theme, ThemeMode::Dark);
    assert_eq!(appearance.reader_font_scale, page.stored().reader_font_scale);
    assert_eq!(appearance.inline_css(), Some("/* persisted */"));
    let closed = shown.ended(&current).unwrap();
    assert!(closed.updated(&current, page.appearance()).is_none());
}

#[test]
fn late_import_and_export_do_not_publish_on_a_reopened_page() {
    use rssr_presentation::settings::ThemeImport;
    let mut old = SettingsSession::new(UserSettings::default(), Default::default());
    old.set_custom_css("/* clicked */".into());
    let export = old.begin_theme_export().unwrap();
    let earlier = old.begin_theme_import();
    let mut new = SettingsSession::new(UserSettings::default(), Default::default());
    let latest = new.begin_theme_import();
    assert!(new.finish_theme_import(earlier, ThemeImport::Css("/* stale */".into())).is_none());
    assert!(new.finish_theme_export(export, Ok(true)).is_none());
    assert!(new.is_theme_import_current(&latest));
    assert!(new.unsaved().is_none());
}
