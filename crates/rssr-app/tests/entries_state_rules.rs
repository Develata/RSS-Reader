//! Compile the production list state, request lifecycles and grouped projections together.
#![allow(dead_code)] // Some accessors and intents are only used by the host.

#[path = "../src/datetime/date.rs"]
mod datetime;

#[path = "../src/ui"]
mod ui {
    pub(crate) mod failure;
}

#[path = "../src/pages"]
mod pages {
    pub(crate) mod entries_page {
        pub(crate) mod filter_feedback;
        pub(crate) mod groups;
        pub(crate) mod intent;
        pub(crate) mod pagination;
        pub(crate) mod preferences_policy;
        pub(crate) mod presenter;
        pub(crate) mod reducer;
        pub(crate) mod request_lifecycle;
        pub(crate) mod state;
        pub(crate) mod write_feedback;
        pub(crate) mod write_lifecycle;
    }
}
