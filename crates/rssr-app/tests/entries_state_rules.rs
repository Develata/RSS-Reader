//! Exercise the production list state, reducer and request lifecycles without a UI framework.
#![allow(dead_code)] // Some accessors and intents are only used by the host.

#[path = "../src/ui/failure.rs"]
pub(crate) mod failure;
mod ui {
    pub(crate) use crate::failure;
}

#[path = "../src/pages/entries_page/filter_feedback.rs"]
mod filter_feedback;
#[path = "../src/pages/entries_page/intent.rs"]
mod intent;
#[path = "../src/pages/entries_page/pagination.rs"]
mod pagination;
#[path = "../src/pages/entries_page/reducer.rs"]
mod reducer;
#[path = "../src/pages/entries_page/request_lifecycle.rs"]
mod request_lifecycle;
#[path = "../src/pages/entries_page/state.rs"]
mod state;
#[path = "../src/pages/entries_page/write_feedback.rs"]
mod write_feedback;
#[path = "../src/pages/entries_page/write_lifecycle.rs"]
mod write_lifecycle;
