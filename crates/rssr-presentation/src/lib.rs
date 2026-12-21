//! Presentation rules for RSS-Reader hosts. The default features are synchronous.
//! The optional `reader-html` feature reuses the HTML pipeline in `rssr-infra`.

pub mod article_list;
pub mod article_writes;
pub mod browsing_preferences;
#[cfg(feature = "command-types")]
pub mod commands;
pub mod datetime;
pub mod directory;
pub mod navigation;
pub mod pagination;
pub mod pull_refresh;
pub mod reader;
pub mod reading_position;
#[cfg(feature = "results")]
pub mod results;
pub mod settings;
pub mod shell;
pub mod subscriptions;
pub mod theme;
pub mod write_receipts;
