//! Compile the subscription state transitions, task ownership and receipts with the real commands.
#![allow(dead_code)] // Other commands and host-facing accessors also exist in these modules.

#[path = "../src/ui/commands/mod.rs"]
mod commands;
#[path = "../src/ui/failure.rs"]
pub(crate) mod failure;
mod ui {
    pub(crate) use crate::commands::{FeedsCommand, SettingsCommand, ShellCommand, UiCommand};
    pub(crate) use crate::failure;
}

#[path = "../src/pages/feeds_page/intent.rs"]
mod intent;
#[path = "../src/pages/feeds_page/off_page.rs"]
mod off_page;
#[path = "../src/pages/feeds_page/reducer.rs"]
mod reducer;
#[path = "../src/pages/feeds_page/request_policy.rs"]
mod request_policy;
#[path = "../src/pages/feeds_page/state.rs"]
mod state;
#[path = "../../rssr-presentation/tests/subscription_exchange.rs"]
mod subscription_exchange;
#[path = "../../rssr-presentation/tests/subscriptions.rs"]
mod subscriptions;
