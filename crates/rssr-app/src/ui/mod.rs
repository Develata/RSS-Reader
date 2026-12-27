#[cfg_attr(all(not(target_arch = "wasm32"), not(test)), path = "drafts_native.rs")]
pub(crate) mod drafts;
pub(crate) mod failure;
mod helpers;
pub(crate) mod page_layout;
pub(crate) mod reader_shortcuts;
pub(crate) mod reading_position;
pub(crate) mod recovery;
pub(crate) mod runtime;
mod shell;
pub(crate) mod shell_browser;
mod shell_prefs;

// Kept local to each Eval. No globals or lifetime shared by page listeners.
pub(crate) const READABLE_VIEWPORT: &str = include_str!("readable_viewport.js");

pub(crate) use self::{
    helpers::{apply_projected_ui_intents, use_reactive_side_effect, use_reactive_task},
    recovery::run_ui_command,
    runtime::execute_ui_command,
    shell::{
        AppShellState, use_app_nav_shell, use_app_shell_state, use_authenticated_shell_bus,
        use_reread_triggers, use_startup_route_bus,
    },
    shell_browser::wait_for_refresh_feedback,
};
pub(crate) use rssr_presentation::commands::{
    EntriesCommand, FeedsCommand, ReaderCommand, SettingsCommand, ShellCommand, UiCommand, UiIntent,
};
