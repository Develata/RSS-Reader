//! Notices about the whole app above every page (phase C, C4b items 1, 3 and 5): the session
//! ended (the page goes to the sign-in page), the page is of another build than the server
//! (reload it), a job ended after its page was left, or the settings could not be read at start
//! (retry).

use dioxus::prelude::*;
use rssr_presentation::commands::ReadFallback;

use crate::components::status_banner::StatusBanner;
use crate::theme::ThemeController;
use crate::ui::{
    AppShellState, drafts,
    recovery::{APP_RECOVERY, AppRecovery, DRAFT_NOT_KEPT},
    shell_browser::{reload_page, sign_in_again},
};

/// Leaves with the settings draft kept (C4b item 4); returns false when it could not be kept.
/// Should the navigation be stopped, the app runs on and the stored draft follows the settings
/// page's edits (`drafts::follow`).
fn leave(shell: AppShellState, go: fn()) -> bool {
    drafts::leave_keeping(shell.settings_draft().as_ref(), go)
}

#[component]
pub fn AppNotices() -> Element {
    let shell = use_context::<AppShellState>();
    let theme = use_context::<ThemeController>();
    use_effect(move || {
        if APP_RECOVERY() == Some(AppRecovery::SignIn) && !leave(shell, sign_in_again) {
            *DRAFT_NOT_KEPT.write() = Some(AppRecovery::SignIn);
        }
    });
    let recovery = APP_RECOVERY();
    let settings_failure = shell.settings_failure(theme);
    let reread_failure = shell.settings_reread_failure(theme);
    let startup_failure = shell.startup_failure();
    let job_notice = shell.job_notice();
    let loading = shell.settings_loading();

    rsx! {
        if let Some(active) = recovery {
            {render_recovery(shell, active)}
        }
        if let Some(notice) = job_notice {
            aside { "data-slot": "app-notice", "data-notice": "job",
                StatusBanner { message: notice.message, tone: notice.tone, announce: true }
                button { class: "button", "data-action": "dismiss-job-notice",
                    onclick: move |_| shell.dismiss_job_notice(), super::icon::Icon { name: "check", alternative: true } span { "data-part": "text", "知道了" } }
            }
        }
        if let Some(failure) = startup_failure {
            aside { "data-slot": "app-notice", "data-notice": "startup-route", role: "alert",
                StatusBanner {
                    message: failure.message_with_fallback(ReadFallback::AllEntries),
                    tone: failure.tone().to_string(),
                }
                button { class: "button", "data-action": "dismiss-startup-failure",
                    onclick: move |_| shell.dismiss_startup_failure(), super::icon::Icon { name: "check", alternative: true } span { "data-part": "text", "知道了" } }
            }
        }
        if let Some(failure) = reread_failure {
            aside { "data-slot": "app-notice", "data-notice": "settings-reread", role: "alert",
                StatusBanner {
                    message: failure.message_with_fallback(ReadFallback::PreviousSettings),
                    tone: failure.tone().to_string(),
                }
                button { class: "button", "data-action": "retry-settings-reread", disabled: loading, aria_busy: loading,
                    onclick: move |_| shell.retry_settings_read(theme), super::icon::Icon { name: "refresh", alternative: true } span { "data-part": "text", "重试" } }
            }
        }
        if let Some(failure) = settings_failure {
            aside { "data-slot": "app-notice", "data-notice": "settings-load", role: "alert",
                StatusBanner {
                    message: failure.message_with_fallback(ReadFallback::DefaultAppearance),
                    tone: failure.tone().to_string(),
                }
                button { class: "button", "data-action": "retry-settings-load", disabled: loading, aria_busy: loading,
                    onclick: move |_| shell.load_settings(theme), super::icon::Icon { name: "refresh", alternative: true } span { "data-part": "text", "重试" } }
            }
        }
    }
}

fn render_recovery(shell: AppShellState, active: AppRecovery) -> Element {
    let prompt = active.web_prompt(DRAFT_NOT_KEPT());
    let (kind, keep, discard, go): (_, _, _, fn()) = match active {
        AppRecovery::SignIn => ("sign-in", "sign-in", "sign-in-anyway", sign_in_again),
        AppRecovery::Reload => ("reload", "reload-page", "reload-anyway", reload_page),
    };
    rsx! {
        aside { "data-slot": "app-notice", "data-notice": kind, role: "alert",
            StatusBanner { message: prompt.message.to_string(), tone: "error".to_string() }
            if prompt.draft_blocked {
                button { class: "button", "data-action": discard,
                    onclick: move |_| go(), super::icon::Icon { name: "refresh", alternative: true } span { "data-part": "text", {prompt.action} } }
            } else {
                button { class: "button", "data-action": keep,
                    onclick: move |_| {
                        if !leave(shell, go) {
                            *DRAFT_NOT_KEPT.write() = Some(active);
                        }
                    },
                    super::icon::Icon { name: "refresh", alternative: true } span { "data-part": "text", {prompt.action} }
                }
            }
        }
    }
}
