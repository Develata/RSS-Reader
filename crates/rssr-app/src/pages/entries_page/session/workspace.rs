//! App-owned preference writer: coalesces choices and orders them with URL edits.
use super::super::intent::EntriesPageIntent;
use super::EntriesPageSession;
use crate::ui::{EntriesCommand, UiCommand, UiIntent, run_ui_command};
use dioxus::prelude::*;
use rssr_domain::EntriesWorkspacePatch;
use std::{cell::Cell, rc::Rc};

/// Coalesce waiting assignments per field. Cloning retains this mailbox after
/// the page is gone without retaining its signals or article snapshots.
#[derive(Clone, Default)]
pub(super) struct WorkspaceSaveQueue(Rc<Cell<Option<EntriesWorkspacePatch>>>);

impl WorkspaceSaveQueue {
    fn enqueue(&self, next: EntriesWorkspacePatch) {
        self.0.set(Some(self.0.take().unwrap_or_default().followed_by(next)));
    }

    fn take(&self) -> Option<EntriesWorkspacePatch> {
        self.0.take()
    }
}

impl EntriesPageSession {
    /// Remember an accepted navigation even if the user immediately leaves.
    pub(crate) fn remember_opened_feed(self, feed_id: i64) {
        self.shell.spawn_in_shell(async move {
            let intents =
                run_ui_command(UiCommand::Entries(EntriesCommand::RememberOpenedFeed { feed_id }))
                    .await;
            for intent in intents.into_iter().filter_map(UiIntent::into_entries_page_intent) {
                if self.state.try_peek().is_ok() {
                    dioxus::core::Runtime::current().in_scope(self.owner, || self.dispatch(intent));
                } else if let Some((message, tone)) = super::super::write_feedback::notice(intent) {
                    self.shell.report_job(message, tone);
                }
            }
        });
    }

    pub(super) fn save_workspace_edit(self, patch: EntriesWorkspacePatch) {
        if self.state.peek().workspace_saving {
            self.workspace_saves.peek().enqueue(patch);
            return;
        }
        self.dispatch(EntriesPageIntent::WorkspaceSaveStarted);
        let pending = self.workspace_saves.peek().clone();
        let order = self.shell.workspace_write_order();
        self.shell.spawn_in_shell(async move {
            // Hold the order through the final queued choice. A feed URL edit, or
            // a newer page's save, cannot overtake the choices from this page.
            let _order = order.lock().await;
            let mut next = patch;
            loop {
                let command =
                    UiCommand::Entries(EntriesCommand::SaveBrowsingPreferences { patch: next });
                let intents = run_ui_command(command).await;
                let failure = intents.iter().find_map(UiIntent::failure);
                let unknown = failure.is_some_and(crate::ui::failure::UiFailure::is_unknown);
                let wanted = pending.take();
                if self.state.try_peek().is_ok() {
                    // Follow-up reads still belong to this page, not the writer's
                    // root scope. Never deliver a receipt to a replacement page.
                    dioxus::core::Runtime::current().in_scope(self.owner, || {
                        for intent in
                            intents.into_iter().filter_map(UiIntent::into_entries_page_intent)
                        {
                            self.dispatch(intent);
                        }
                        if unknown {
                            self.dispatch(EntriesPageIntent::WorkspaceSaveUnknown);
                        }
                        self.dispatch(EntriesPageIntent::WorkspaceSaveEnded);
                        if wanted.is_some() {
                            self.dispatch(EntriesPageIntent::WorkspaceSaveStarted);
                        }
                    });
                } else if let Some(failure) = failure {
                    self.shell.report_job(failure.message(), failure.tone().to_owned());
                }
                match wanted {
                    Some(wanted) => next = wanted,
                    None => break,
                }
            }
            if self.state.try_peek().is_err() {
                self.shell.reread_now();
            }
        });
    }
}
