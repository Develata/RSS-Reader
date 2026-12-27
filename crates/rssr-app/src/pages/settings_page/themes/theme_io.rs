#[cfg(not(target_arch = "wasm32"))]
use dioxus::prelude::spawn;
#[cfg(not(target_arch = "wasm32"))]
use std::future::Future;

use crate::pages::settings_page::facade::SettingsPageFacade;
use rssr_presentation::settings::{ThemeImport, ThemeImportTicket};

#[cfg(not(target_arch = "wasm32"))]
use super::theme_file_io::{pick_css_file_contents, save_css_file};

#[cfg(target_arch = "wasm32")]
use super::theme_file_io::save_css_file_in_browser;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn import_css_file(facade: &SettingsPageFacade) {
    #[cfg(target_os = "android")]
    import_android_css_file_with(
        facade,
        super::theme_android_import::reserve_css_import(),
        pick_css_file_contents,
    );
    #[cfg(not(target_os = "android"))]
    import_css_file_with(facade, pick_css_file_contents);
}

#[cfg(any(target_os = "android", all(test, not(target_arch = "wasm32"))))]
fn import_android_css_file_with<F>(
    facade: &SettingsPageFacade,
    reservation: Result<super::theme_android_import::ImportWait<'static>, String>,
    open: impl FnOnce(super::theme_android_import::ImportWait<'static>) -> F,
) where
    F: Future<Output = anyhow::Result<Option<String>>> + 'static,
{
    // A rejected tap is not a new picker. Keep the first page ticket current.
    match reservation {
        Ok(slot) => import_css_file_with(facade, || open(slot)),
        Err(error) => {
            let notice = ThemeImport::failure_notice(&error);
            facade.set_status(notice.message, notice.tone);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn import_css_file_with<F>(facade: &SettingsPageFacade, open: impl FnOnce() -> F)
where
    F: Future<Output = anyhow::Result<Option<String>>> + 'static,
{
    let request = facade.begin_theme_import();
    let read = open();
    let facade = facade.clone();
    spawn(async move {
        if !facade.is_theme_import_current(&request) {
            return;
        }
        complete_css_import(&facade, request, read.await);
    });
}

pub(super) fn complete_css_import(
    facade: &SettingsPageFacade,
    request: ThemeImportTicket,
    result: anyhow::Result<Option<String>>,
) {
    let outcome = match result {
        Ok(Some(raw)) => ThemeImport::Css(raw),
        Ok(None) => ThemeImport::Cancelled,
        Err(err) => ThemeImport::Failed(err.to_string()),
    };
    facade.finish_theme_import(request, outcome);
}

#[cfg(target_arch = "wasm32")]
pub(super) fn export_css_file(facade: &SettingsPageFacade) {
    let Some(job) = facade.begin_theme_export() else { return };
    let result = save_css_file_in_browser(job.css()).map(|()| true);
    facade.finish_theme_export(job, result);
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn export_css_file(facade: &SettingsPageFacade) {
    export_css_file_with(facade, save_css_file);
}

#[cfg(not(target_arch = "wasm32"))]
fn export_css_file_with(
    facade: &SettingsPageFacade,
    save: impl AsyncFnOnce(&str) -> anyhow::Result<bool> + 'static,
) {
    let Some(job) = facade.begin_theme_export() else { return };
    let facade = facade.clone();
    spawn(async move {
        let result = save(job.css()).await;
        facade.finish_theme_export(job, result);
    });
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        pages::settings_page::{
            save::SettingsPageSaveSession, session::SettingsPageSession,
            sync::SettingsPageSyncSession,
        },
        theme::ThemeController,
    };
    use dioxus::prelude::*;
    use rssr_domain::UserSettings;
    use rssr_presentation::{settings::ThemeAction, theme::ThemeChoice};
    use tokio::sync::oneshot;

    fn harness() -> Element {
        let theme = crate::theme::use_theme_controller();
        theme.store(UserSettings {
            custom_css: "/* persisted */".into(),
            ..UserSettings::default()
        });
        let page = SettingsPageSession::new(theme);
        let save = SettingsPageSaveSession::new(page);
        let sync = SettingsPageSyncSession::new(page, crate::ui::use_app_shell_state());
        use_context_provider(|| SettingsPageFacade::new(page, save, save.snapshot(), sync));
        use_context_provider(|| theme);
        rsx! {}
    }

    fn setup() -> (VirtualDom, SettingsPageFacade, ThemeController) {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        let (facade, theme) = dom.in_scope(ScopeId::APP, || (consume_context(), consume_context()));
        (dom, facade, theme)
    }

    #[test]
    fn import_feedback_requires_current_request_and_preserves_applied_theme() {
        for (result, message, tone) in [
            (Ok(None), "已取消载入 CSS 文件。", "info"),
            (Err(anyhow::anyhow!("file vanished")), "载入 CSS 文件失败：file vanished", "error"),
            (Ok(Some("body {".into())), "自定义 CSS 格式无效：", "error"),
        ] {
            for edited in [false, true] {
                let (mut dom, facade, theme) = setup();
                let (sender, receiver) = oneshot::channel();
                dom.in_scope(ScopeId::APP, || {
                    import_css_file_with(&facade, || async move { receiver.await.unwrap() });
                });
                dom.render_immediate_to_vec();
                if edited {
                    dom.in_scope(ScopeId::APP, || {
                        facade.set_custom_css("/* later draft */".into());
                        facade.set_status("new feedback", "info");
                    });
                }
                // Recreate the result because anyhow::Error is intentionally not Clone.
                let outcome = match &result {
                    Ok(value) => Ok(value.clone()),
                    Err(error) => Err(anyhow::anyhow!(error.to_string())),
                };
                sender.send(outcome).unwrap();
                dom.render_immediate_to_vec();
                dom.in_scope(ScopeId::APP, || {
                    assert_eq!(
                        facade.custom_css(),
                        if edited { "/* later draft */" } else { "/* persisted */" }
                    );
                    assert_eq!(theme.settings.peek().custom_css, "/* persisted */");
                    assert!(facade.status_message().starts_with(if edited {
                        "new feedback"
                    } else {
                        message
                    }));
                    assert_eq!(facade.status_tone(), if edited { "info" } else { tone });
                    assert!(!facade.save_display().is_pending());
                });
            }
        }
    }

    #[test]
    fn newer_cancelled_import_permanently_rejects_an_older_failure() {
        let (mut dom, facade, _) = setup();
        let (old_sender, old_receiver) = oneshot::channel();
        let (new_sender, new_receiver) = oneshot::channel();
        dom.in_scope(ScopeId::APP, || {
            import_css_file_with(&facade, || async move { old_receiver.await.unwrap() })
        });
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            import_css_file_with(&facade, || async move { new_receiver.await.unwrap() })
        });
        dom.render_immediate_to_vec();
        new_sender.send(Ok(None)).unwrap();
        dom.render_immediate_to_vec();
        old_sender.send(Err(anyhow::anyhow!("obsolete error"))).unwrap();
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(facade.status_message(), "已取消载入 CSS 文件。");
            assert_eq!(facade.status_tone(), "info");
        });
    }

    #[test]
    fn current_file_import_previews_without_saving_other_edits() {
        let (mut dom, facade, theme) = setup();
        let (sender, receiver) = oneshot::channel();
        dom.in_scope(ScopeId::APP, || {
            facade.update_draft(|draft| draft.entries_page_size = 80);
            import_css_file_with(&facade, || async move { receiver.await.unwrap() });
        });
        dom.render_immediate_to_vec();
        sender.send(Ok(Some("/* imported */".into()))).unwrap();
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(facade.custom_css(), "/* imported */");
            assert_eq!(facade.draft().entries_page_size, 80);
            assert_eq!(theme.appearance().custom_css, "/* imported */");
            assert_eq!(theme.settings.peek().custom_css, "/* persisted */");
            assert_eq!(
                theme.settings.peek().entries_page_size,
                UserSettings::default().entries_page_size
            );
            assert!(facade.has_unsaved_changes());
            assert!(!facade.save_display().is_pending());
            assert_eq!(facade.status_message(), "已从文件载入并预览自定义 CSS。 尚未保存。");
        });
    }

    #[test]
    fn later_preview_attempt_retires_held_file_even_when_the_preview_is_invalid() {
        for css in ["/* latest preview */", "body {"] {
            let (mut dom, facade, theme) = setup();
            let (sender, receiver) = oneshot::channel();
            dom.in_scope(ScopeId::APP, || {
                facade.set_custom_css(css.into());
                import_css_file_with(&facade, || async move { receiver.await.unwrap() });
            });
            dom.render_immediate_to_vec();
            let (draft, appearance, status) = dom.in_scope(ScopeId::APP, || {
                facade.preview_theme(ThemeAction::Editor);
                (facade.custom_css(), theme.appearance().custom_css, facade.status_message())
            });
            sender.send(Ok(Some("/* obsolete file */".into()))).unwrap();
            dom.render_immediate_to_vec();
            dom.in_scope(ScopeId::APP, || {
                assert_eq!(facade.custom_css(), draft);
                assert_eq!(theme.appearance().custom_css, appearance);
                assert_eq!(facade.status_message(), status);
                assert_eq!(theme.settings.peek().custom_css, "/* persisted */");
                assert!(!facade.save_display().is_pending());
            });
        }
    }

    #[test]
    fn submit_during_click_and_apply_early_completion_only_from_page_task() {
        let (mut dom, facade, _) = setup();
        let (sender, receiver) = oneshot::channel();
        let mut submitted = false;
        dom.in_scope(ScopeId::APP, || {
            import_css_file_with(&facade, || {
                submitted = true;
                async move { receiver.await.unwrap() }
            });
            assert!(submitted);
            sender.send(Ok(Some("/* early */".into()))).unwrap();
            assert_eq!(facade.custom_css(), "/* persisted */");
        });
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || assert_eq!(facade.custom_css(), "/* early */"));
    }

    #[test]
    fn busy_android_tap_preserves_the_only_picker_before_and_after_first_poll() {
        use super::super::theme_android_import::ImportRequests;
        static REQUESTS: ImportRequests = ImportRequests::new();
        for (poll_first, edit_after) in [(false, false), (true, false), (true, true)] {
            let (mut dom, facade, theme) = setup();
            let opened = std::rc::Rc::new(std::cell::Cell::new(None));
            let tap = || {
                let slot = REQUESTS.begin(|_| panic!("first picker cancelled"));
                import_android_css_file_with(&facade, slot, |wait| {
                    let observed = opened.clone();
                    let read = wait.launch(move |id| {
                        assert_eq!(observed.replace(Some(id)), None, "second picker opened");
                        Ok(())
                    });
                    async move { Ok(read.await?.map(String::from_utf8).transpose()?) }
                });
            };
            dom.in_scope(ScopeId::APP, tap);
            if poll_first {
                dom.render_immediate_to_vec();
            }
            dom.in_scope(ScopeId::APP, tap);
            dom.render_immediate_to_vec();
            let first = opened.get().expect("picker not opened");
            dom.in_scope(ScopeId::APP, || {
                assert!(facade.status_message().contains("已有主题文件正在载入"));
                assert_eq!(facade.status_tone(), "error");
                assert_eq!(facade.custom_css(), "/* persisted */");
                if edit_after {
                    facade.set_custom_css("/* newer edit */".into());
                }
            });
            REQUESTS.complete(first, Ok(Some(b"/* first */".to_vec())));
            dom.render_immediate_to_vec();
            dom.in_scope(ScopeId::APP, || {
                assert_eq!(theme.settings.peek().custom_css, "/* persisted */");
                if edit_after {
                    assert_eq!(facade.custom_css(), "/* newer edit */");
                    assert_eq!(theme.appearance().custom_css, "/* persisted */");
                    assert_eq!(facade.status_message(), "");
                } else {
                    assert_eq!(facade.custom_css(), "/* first */");
                    assert_eq!(theme.appearance().custom_css, "/* first */");
                    assert!(facade.status_message().contains("已从文件载入并预览"));
                }
            });
        }
    }

    #[test]
    fn superseded_import_does_not_poll_the_picker_future() {
        use std::{cell::Cell, rc::Rc};
        let (mut dom, facade, _) = setup();
        let polled = Rc::new(Cell::new(false));
        let observed = polled.clone();
        dom.in_scope(ScopeId::APP, || {
            import_css_file_with(&facade, || async move {
                observed.set(true);
                Ok(None)
            });
            facade.preview_theme(ThemeAction::Select(ThemeChoice::AmethystGlass));
        });
        dom.render_immediate_to_vec();
        assert!(!polled.get());
    }

    #[test]
    fn export_uses_clicked_draft_and_reports_each_outcome_without_saving_settings() {
        for (result, message, tone) in [
            (Ok(true), "已导出当前自定义 CSS。", "info"),
            (Ok(false), "已取消导出 CSS 文件。", "info"),
            (Err(anyhow::anyhow!("write denied")), "导出 CSS 文件失败：write denied", "error"),
        ] {
            let (mut dom, facade, theme) = setup();
            let (sender, receiver) = oneshot::channel();
            dom.in_scope(ScopeId::APP, || {
                facade.set_custom_css("/* clicked draft */".into());
                export_css_file_with(&facade, async move |raw| {
                    assert_eq!(raw, "/* clicked draft */");
                    receiver.await.unwrap()
                });
                facade.set_custom_css("/* later draft */".into());
            });
            dom.render_immediate_to_vec();
            sender.send(result).unwrap();
            dom.render_immediate_to_vec();
            dom.in_scope(ScopeId::APP, || {
                assert_eq!(facade.custom_css(), "/* later draft */");
                assert_eq!(theme.settings.peek().custom_css, "/* persisted */");
                assert_eq!(facade.status_message(), message);
                assert_eq!(facade.status_tone(), tone);
                assert!(!facade.save_display().is_pending());
            });
        }
    }

    #[test]
    fn empty_export_reports_no_content_without_opening_a_picker() {
        let (dom, facade, _) = setup();
        dom.in_scope(ScopeId::APP, || {
            facade.set_custom_css(" \r\n ".into());
            export_css_file(&facade);
            assert_eq!(facade.status_message(), "当前没有可导出的自定义 CSS。");
        });
    }

    #[test]
    fn page_disposal_cancels_import_and_export_waiters() {
        let (mut dom, facade, _) = setup();
        let (import_sender, import_receiver) = oneshot::channel();
        let (export_sender, export_receiver) = oneshot::channel();
        dom.in_scope(ScopeId::APP, || {
            import_css_file_with(&facade, || async move { import_receiver.await.unwrap() });
            export_css_file_with(&facade, async move |_| export_receiver.await.unwrap());
        });
        dom.render_immediate_to_vec();
        assert!(!import_sender.is_closed());
        assert!(!export_sender.is_closed());
        drop(dom);
        assert!(import_sender.is_closed());
        assert!(export_sender.is_closed());
    }
}
