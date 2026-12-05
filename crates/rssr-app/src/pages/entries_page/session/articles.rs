//! Execute accepted article writes in the app and publish their ordered effects.
use super::super::intent::EntriesPageIntent;
use super::EntriesPageSession;
use crate::ui::{EntriesCommand, UiCommand, UiIntent, run_ui_command};
use dioxus::prelude::*;
use rssr_presentation::{
    article_writes::{BatchPhase, WriteEffect},
    write_receipts::ListWrite,
};
use std::future::Future;

impl EntriesPageSession {
    pub(crate) fn apply_selection(mut self, action: rssr_domain::EntryBatchAction) {
        let accepted = self.state.with_mut(|state| {
            state.writes.start_batch(state.selection.ids(), action, BatchPhase::Writing)
        });
        let Some((batch, request)) = accepted else { return };
        let command = EntriesCommand::ApplySelection { request };
        self.spawn_article_mutation(run_ui_command(UiCommand::Entries(command)), move |intents| {
            let effects = self.state.with_peek(|state| {
                batch.complete(&state.writes, intents, EntriesPageIntent::applied_batch)
            });
            self.apply_write_effects(effects);
        });
    }

    pub(crate) fn toggle_read(self, entry_id: i64, entry_title: String, currently_read: bool) {
        self.spawn_entry_write(entry_id, move || {
            run_ui_command(UiCommand::Entries(EntriesCommand::SetRead {
                entry_id,
                entry_title,
                read: !currently_read,
            }))
        });
    }

    pub(crate) fn toggle_starred(
        self,
        entry_id: i64,
        entry_title: String,
        currently_starred: bool,
    ) {
        self.spawn_entry_write(entry_id, move || {
            run_ui_command(UiCommand::Entries(EntriesCommand::SetStarred {
                entry_id,
                entry_title,
                starred: !currently_starred,
            }))
        });
    }

    pub(super) fn spawn_entry_write<F: Future<Output = Vec<UiIntent>> + 'static>(
        mut self,
        entry_id: i64,
        write: impl FnOnce() -> F + 'static,
    ) {
        let Some(request) = self.state.with_mut(|state| state.writes.start_entry(entry_id)) else {
            return;
        };
        self.spawn_article_mutation(async move { write().await }, move |intents| {
            self.apply_write_effects(request.complete(intents, EntriesPageIntent::changes_read));
        });
    }

    fn apply_write_effects(self, effects: impl Iterator<Item = WriteEffect<EntriesPageIntent>>) {
        for effect in effects {
            match effect {
                WriteEffect::Publish(intent) => self.dispatch(intent),
                WriteEffect::FinishEntry(id) => {
                    self.dispatch(EntriesPageIntent::EntryWriteFinished(id))
                }
                WriteEffect::Reread => self.reread(),
            }
        }
    }

    fn spawn_article_mutation(
        self,
        write: impl Future<Output = Vec<UiIntent>> + 'static,
        complete: impl FnOnce(Vec<EntriesPageIntent>) + 'static,
    ) {
        self.shell.spawn_in_shell(async move {
            self.deliver_write(ListWrite::Article, write.await, |intents| {
                complete(
                    intents.into_iter().filter_map(UiIntent::into_entries_page_intent).collect(),
                );
            });
        });
    }
}
