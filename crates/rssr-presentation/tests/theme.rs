use rssr_presentation::{
    settings::{
        NumericField, SaveEvent, SettingsPatch, SettingsSession, ThemeAction, ThemeImport,
        ThemeUpdate, UserSettings,
    },
    theme::{BomPolicy, Preset, ThemeChoice, decode_css_file},
};

fn open(css: &str) -> SettingsSession {
    SettingsSession::new(
        UserSettings { custom_css: css.into(), ..Default::default() },
        Default::default(),
    )
}

#[test]
fn decoding_inline_style_and_original_bytes_are_distinct() {
    let raw = "\u{feff}\u{feff}/* 中文\u{feff} */\r\n";
    let bytes = raw.as_bytes().to_vec();
    let once = raw.strip_prefix('\u{feff}').unwrap();
    assert_eq!(decode_css_file(bytes.clone(), BomPolicy::Preserve).unwrap(), raw);
    assert_eq!(decode_css_file(bytes, BomPolicy::StripOne).unwrap(), once);
    let form = open(raw);
    assert_eq!(form.appearance().inline_css(), Some(once));
    assert_eq!(form.stored().custom_css, raw);
    assert_eq!(form.begin_theme_export().unwrap().css(), raw);
    assert_eq!(open("\u{feff}\r\n").appearance().inline_css(), None);
    for policy in [BomPolicy::Preserve, BomPolicy::StripOne] {
        assert!(
            decode_css_file(vec![0xff], policy)
                .unwrap_err()
                .starts_with("CSS 文件不是有效 UTF-8：")
        );
    }
}

#[test]
fn restored_historical_selection_never_migrates_or_applies_css_by_itself() {
    let legacy =
        include_str!("../../../assets/themes/legacy/forest-desk-v1.css").replace('\n', "\r\n");
    let choice = ThemeChoice::AmethystGlass;
    let mut form = SettingsSession::new(
        UserSettings { custom_css: "/* stored */".into(), ..Default::default() },
        SettingsPatch { custom_css: Some(legacy.clone()), ..Default::default() },
    );
    let card = choice.card(form.preset());
    assert!(card.active);
    assert_eq!(card.accessible_name, "当前已选：Amethyst Glass");
    assert_eq!(form.appearance().custom_css, "/* stored */");
    assert_eq!(form.begin_theme_export().unwrap().css(), legacy);
    assert!(matches!(
        form.preview_theme(ThemeAction::Editor),
        ThemeUpdate::Preview { editor_changed: false, .. }
    ));
    assert_eq!(form.appearance().custom_css, legacy);
    assert!(matches!(
        form.preview_theme(ThemeAction::Select(choice)),
        ThemeUpdate::Preview { editor_changed: true, .. }
    ));
    assert_eq!(form.draft().custom_css, choice.css());
    form.preview_theme(ThemeAction::Select(ThemeChoice::Default));
    assert_eq!(form.appearance().custom_css, "");
    form.set_custom_css("body {".into());
    assert_eq!(form.preset(), Preset::Custom);
    assert!(
        matches!(form.preview_theme(ThemeAction::Editor),ThemeUpdate::Feedback(n) if n.tone == "error")
    );
    assert_eq!(form.appearance().custom_css, "");
    assert_eq!(form.stored().custom_css, "/* stored */");
}

#[test]
fn cancellation_and_foreign_or_replayed_tickets_cannot_revive_an_import() {
    let mut old = open("");
    let mut current = open("");
    let foreign = old.begin_theme_import();
    let first = current.begin_theme_import();
    let last = current.begin_theme_import();
    assert!(current.finish_theme_import(foreign, ThemeImport::Failed("foreign".into())).is_none());
    assert!(current.is_theme_import_current(&last));
    assert!(current.finish_theme_import(last.clone(), ThemeImport::Dismissed).is_none());
    for ticket in [last, first] {
        assert!(!current.is_theme_import_current(&ticket));
        assert!(
            current.finish_theme_import(ticket, ThemeImport::Css("/* stale */".into())).is_none()
        );
    }
    for result in [
        ThemeImport::Cancelled,
        ThemeImport::Failed("missing".into()),
        ThemeImport::Css("}".into()),
    ] {
        let ticket = current.begin_theme_import();
        assert!(matches!(
            current.finish_theme_import(ticket.clone(), result),
            Some(ThemeUpdate::Feedback(_))
        ));
        assert!(!current.is_theme_import_current(&ticket));
    }
    assert_eq!(current.unsaved(), None);
    assert_eq!(current.appearance().custom_css, "");
}

#[test]
fn invalid_equal_and_rejected_inputs_have_distinct_effects_on_imports() {
    let mut form = open("body {");
    let first = form.begin_theme_import();
    assert!(!form.set_custom_css("body {".into()));
    assert!(!form.is_theme_import_current(&first));
    let second = form.begin_theme_import();
    form.preview_theme(ThemeAction::Editor);
    assert!(!form.is_theme_import_current(&second));
    let third = form.begin_theme_import();
    assert!(!form.edit_numeric(NumericField::EntriesPageSize, ""));
    assert!(!form.is_theme_import_current(&third));
    let fourth = form.begin_theme_import();
    form.show_stored(form.stored().clone());
    assert!(form.is_theme_import_current(&fourth));
    form.show_stored(UserSettings::default());
    assert!(!form.is_theme_import_current(&fourth));
    let fifth = form.begin_theme_import();
    let pull = form.begin_pull().unwrap();
    assert!(!form.is_theme_import_current(&fifth));
    let new = form.begin_theme_import();
    assert!(form.begin_pull().is_none());
    assert!(form.is_theme_import_current(&new));
    assert!(form.begin_save(String::new(), form.preset().key()).is_err());
    assert!(!form.is_theme_import_current(&new));
    form.finish_pull(pull, None).unwrap();
    form.set_custom_css("body {".into());
    let invalid = form.begin_theme_import();
    assert!(form.begin_save(String::new(), form.preset().key()).is_err());
    assert!(!form.is_theme_import_current(&invalid));
}

#[test]
fn a_save_receipt_cannot_replace_a_later_import_or_unpreviewed_edit() {
    let mut form = open("");
    form.set_custom_css("/* first */".into());
    let save = form.begin_save(String::new(), form.preset().key()).unwrap();
    let stored = save.patch.applied(form.stored());
    let stale = form.begin_theme_import();
    assert!(form.begin_save(String::new(), form.preset().key()).is_err());
    assert!(!form.is_theme_import_current(&stale));
    let read = form.begin_theme_import();
    let imported = "/* next */\r\n";
    assert!(matches!(
        form.finish_theme_import(read.clone(), ThemeImport::Css(imported.into())),
        Some(ThemeUpdate::Preview { editor_changed: true, .. })
    ));
    assert!(!form.is_theme_import_current(&read));
    form.set_custom_css("/* last */".into());
    form.finish_save(save.ticket, [SaveEvent::Stored(stored)], form.preset().key()).unwrap();
    assert_eq!(form.appearance().custom_css, imported);
    assert_eq!(form.stored().custom_css, "/* first */");
    assert_eq!(form.pending().custom_css.as_deref(), Some("/* last */"));
}

#[test]
fn independent_exports_freeze_invalid_drafts_without_affecting_import_admission() {
    let mut form = open(" \n");
    assert_eq!(form.begin_theme_export().unwrap_err().tone, "info");
    form.set_custom_css("body {\r\n".into());
    let first = form.begin_theme_export().unwrap();
    form.set_custom_css("/* next */".into());
    let read = form.begin_theme_import();
    let second = form.begin_theme_export().unwrap();
    assert_eq!(first.css(), "body {\r\n");
    assert_eq!(second.css(), "/* next */");
    assert_eq!(
        form.finish_theme_export(second, Ok(false)).unwrap().message,
        "已取消导出 CSS 文件。"
    );
    assert_eq!(form.finish_theme_export(first, Err("denied".into())).unwrap().tone, "error");
    assert!(form.is_theme_import_current(&read));
    let reopened = open("/* next */");
    assert!(reopened.finish_theme_export(form.begin_theme_export().unwrap(), Ok(true)).is_none());
    assert_eq!(form.stored().custom_css, " \n");
}
