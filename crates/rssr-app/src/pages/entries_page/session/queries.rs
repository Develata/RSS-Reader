//! Page-owned bootstrap and article reads; request policy is framework-independent.
use super::super::{intent::EntriesPageIntent, request_lifecycle::completion_intents};
use super::EntriesPageSession;
use crate::ui::{EntriesCommand, UiCommand, UiIntent, run_ui_command};
use dioxus::prelude::*;
use rssr_domain::EntryQuery;
use rssr_presentation::article_list::QueryCompletion;
use std::future::Future;
use std::sync::Arc;

impl EntriesPageSession {
    pub(crate) fn bootstrap(self) {
        self.spawn_bootstrap(move |_| run_ui_command(self.bootstrap_command()));
    }

    pub(super) fn spawn_bootstrap<F: Future<Output = Vec<UiIntent>> + 'static>(
        mut self,
        bootstrap: impl FnOnce(bool) -> F,
    ) {
        let request = self.state.with_peek(|state| {
            self.requests
                .with_mut(|requests| requests.begin_bootstrap(state.preferences_load.is_loaded()))
        });
        let bootstrap = bootstrap(request.load_preferences);
        self.dispatch(EntriesPageIntent::BootstrapStarted);
        let order = self.shell.workspace_write_order();
        spawn(async move {
            // A page opened during an earlier save/URL edit must read its committed
            // baseline before it can save filters. Do not hold the boundary during
            // this read: generations still allow a newer read to supersede it.
            drop(order.lock().await);
            let intents = bootstrap.await;
            if !self.requests.peek().accepts_bootstrap(request) {
                return;
            }
            self.dispatch(EntriesPageIntent::BootstrapFinished);
            for intent in intents.into_iter().filter_map(UiIntent::into_entries_page_intent) {
                self.dispatch(intent);
            }
        });
    }

    /// The page's read-only refresh (C4b item 2): the preferences and subscriptions again,
    /// superseding a start's read still on its way (the reducer then takes it as the start's).
    pub(crate) fn reread(self) {
        self.spawn_bootstrap(|_| run_ui_command(UiCommand::Entries(EntriesCommand::Reread)));
    }

    /// The first run reads the page's start; later ones are its read-only refresh.
    pub(crate) fn bootstrap_or_reread(self) {
        if !self.requests.peek().has_started() {
            self.bootstrap();
        } else {
            self.reread();
        }
    }

    fn bootstrap_command(self) -> UiCommand {
        // Reading readiness must not subscribe the bootstrap effect to its own
        // completion and start a second feed-summary query.
        let load_preferences = !self.state.peek().preferences_load.is_loaded();
        UiCommand::Entries(EntriesCommand::Bootstrap { load_preferences, load_feeds: true })
    }

    pub(crate) fn load_entries_query(self, query: EntryQuery) {
        let key = self.state.peek().position_key(self.feed_id, query.search_title.as_deref());
        let return_page =
            crate::ui::reading_position::initial_list_page(&key, self.state.peek().entries_loaded);
        // Preserve the full query of the rows that actually arrive, including
        // the sampled archive cutoff. A later editor may already differ.
        let listed_query = query.clone();
        self.spawn_entries_query_with_return(
            run_ui_command(UiCommand::Entries(EntriesCommand::LoadEntries { query })),
            return_page,
            listed_query,
        );
    }

    #[cfg(test)]
    pub(super) fn spawn_entries_query(self, query: impl Future<Output = Vec<UiIntent>> + 'static) {
        self.spawn_entries_query_with_return(query, None, EntryQuery::default());
    }

    pub(super) fn spawn_entries_query_with_return(
        mut self,
        query: impl Future<Output = Vec<UiIntent>> + 'static,
        return_page: Option<u32>,
        listed_query: EntryQuery,
    ) {
        let request = self.state.with_peek(|state| {
            self.requests.with_mut(|requests| {
                requests.begin_query(
                    state.preferences_load.can_load_entries(),
                    state.query_revisions(),
                    return_page,
                )
            })
        });
        let Some(request) = request else {
            return;
        };
        self.dispatch(EntriesPageIntent::EntriesQueryStarted);
        spawn(async move {
            let intents = query.await;
            let completion = self.state.with_peek(|state| {
                self.requests.peek().complete_query(request, state.query_revisions())
            });
            if completion == QueryCompletion::Discard {
                return;
            }
            let listed_query = Arc::new(listed_query);
            for intent in completion_intents(
                completion,
                intents.into_iter().filter_map(UiIntent::into_entries_page_intent),
            ) {
                if matches!(intent, EntriesPageIntent::SetEntries { .. }) {
                    // Only accepted row replacements publish a new scope. A failed,
                    // superseded or invalidated read leaves the old links intact.
                    self.state.with_mut(|state| {
                        state.listed_query = Some(Arc::clone(&listed_query));
                        super::super::reducer::reduce_entries_page_intent(state, intent);
                    });
                } else {
                    self.dispatch(intent);
                }
            }
            self.dispatch(EntriesPageIntent::EntriesQueryFinished);
        });
    }
}
