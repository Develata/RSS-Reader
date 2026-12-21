//! Compile the production rules together without the app's Dioxus assembly.
//! `scripts/check_rule_boundary.py reader` also runs the public reader cases
//! against the Cargo-built library and its production HTML pipeline.
#![allow(dead_code)]

#[path = "../src/ui/failure.rs"]
pub(crate) mod failure;
mod ui {
    pub(crate) use crate::failure;
}

#[path = "../src/pages/reader_page/webview/image_activation.rs"]
mod image_activation;
#[path = "../src/pages/reader_page/intent.rs"]
pub(crate) mod intent;
#[path = "../../rssr-presentation/tests/reader_actions.rs"]
mod reader_actions;
#[path = "../../rssr-presentation/tests/reader_metadata.rs"]
mod reader_metadata;
#[path = "../../rssr-presentation/tests/reader.rs"]
mod reader_presentation;
#[path = "../src/pages/reader_page/reducer.rs"]
pub(crate) mod reducer;
#[path = "../src/pages/reader_page/result_lifecycle.rs"]
mod result_lifecycle;
#[path = "../src/pages/reader_page/state.rs"]
pub(crate) mod state;

// Preserve the paths used by the existing production-module tests, not their types.
mod pages {
    pub(crate) mod reader_page {
        pub(crate) use crate::{reducer, state};
    }
}
