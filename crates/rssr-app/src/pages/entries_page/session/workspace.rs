//! App-owned execution and ordering of browsing preference writes.
use super::super::intent::EntriesPageIntent;
use super::EntriesPageSession;
use crate::ui::{EntriesCommand, UiCommand, UiIntent, run_ui_command};
use dioxus::prelude::*;
use rssr_domain::EntriesWorkspacePatch;
use rssr_presentation::write_receipts::ListWrite;

impl EntriesPageSession {
    pub(crate) fn remember_opened_feed(self, feed_id: i64) {
        self.shell.spawn_in_shell(async move {
            let intents =
                run_ui_command(UiCommand::Entries(EntriesCommand::RememberOpenedFeed { feed_id }))
                    .await;
            self.deliver_write(ListWrite::RememberOpenedFeed, intents, |intents| {
                for intent in intents.into_iter().filter_map(UiIntent::into_entries_page_intent) {
                    self.dispatch(intent);
                }
            });
        });
    }

    pub(super) fn save_workspace_edit(self, patch: EntriesWorkspacePatch) {
        // Retain the queue alone when its originating page is destroyed.
        let queue = self.workspace_saves.peek().clone();
        let loaded = self.state.peek().preferences_load.is_loaded();
        let Some(mut next) = queue.borrow_mut().submit(patch, loaded) else { return };
        let order = self.shell.workspace_write_order();
        self.shell.spawn_in_shell(async move {
            // Later pages and URL edits share this guard through the final queued choice.
            let _order = order.lock().await;
            loop {
                let command =
                    UiCommand::Entries(EntriesCommand::SaveBrowsingPreferences { patch: next });
                let intents = run_ui_command(command).await;
                let waiting = queue.borrow_mut().complete();
                let write = ListWrite::BrowsingPreferences { queue_drained: waiting.is_none() };
                self.deliver_write(write, intents, |intents| {
                    let unknown = intents
                        .iter()
                        .find_map(UiIntent::failure)
                        .is_some_and(crate::ui::failure::UiFailure::is_unknown);
                    for intent in intents.into_iter().filter_map(UiIntent::into_entries_page_intent)
                    {
                        self.dispatch(intent);
                    }
                    if unknown {
                        self.dispatch(EntriesPageIntent::WorkspaceSaveUnknown);
                    }
                });
                let Some(wanted) = waiting else { break };
                next = wanted;
            }
        });
    }
}
