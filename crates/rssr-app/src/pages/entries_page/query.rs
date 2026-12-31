//! Project the visible filters and the requested list. Keep the accepted rows'
//! query separate until the request owner accepts a result.
use super::{state::EntriesPageState, use_sampled_clock};
use dioxus::prelude::*;
use rssr_domain::EntryQuery;
use std::sync::Arc;
use time::OffsetDateTime;

#[derive(PartialEq)]
pub(super) struct ListScope {
    pub(super) selected_urls: Arc<Vec<String>>,
    pub(super) position_key: String,
}

pub(super) fn use_list_query(
    state: &EntriesPageState,
    feed_id: Option<i64>,
    search: Option<String>,
    library_revision: u64,
    sample: fn() -> OffsetDateTime,
) -> (Arc<EntryQuery>, Arc<ListScope>) {
    let input = state.list_input(feed_id);
    let (trigger, scope) = use_memo(use_reactive!(|input, search, library_revision| {
        let scope = ListScope {
            selected_urls: Arc::new(input.browsing.selected_feed_urls.clone()),
            position_key: input.context().position_key(search.as_deref()),
        };
        let trigger = input.query_clock_trigger(search, library_revision);
        (Arc::new(trigger), Arc::new(scope))
    }))
    .cloned();
    let now = use_sampled_clock(trigger, sample);

    // An address may disappear or move to another feed ID without a clock tick.
    let feeds = state.feeds.clone();
    let query = use_memo(use_reactive!(|input, feeds, search, now| {
        Arc::new(input.entry_query(&feeds, search, now))
    }));
    (query.cloned(), scope)
}

#[cfg(test)]
mod tests;
