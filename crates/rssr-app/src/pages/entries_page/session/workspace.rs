//! App-owned preference writer: coalesces choices and orders them with URL edits.
use super::super::{
    intent::EntriesPageIntent,
    preferences_policy::{self, SaveAction},
};
use super::EntriesPageSession;
use crate::ui::{EntriesCommand, UiCommand, UiIntent, run_ui_command};
use dioxus::prelude::*;
use rssr_domain::EntriesWorkspaceState;
use std::{cell::Cell, rc::Rc};

/// Only the latest waiting choice survives. Cloning retains this mailbox after
/// the page is gone without retaining its signals or article snapshots.
#[derive(Clone, Default)]
pub(super) struct WorkspaceSaveQueue(Rc<Cell<Option<EntriesWorkspaceState>>>);

impl WorkspaceSaveQueue {
    fn replace(&self, next: EntriesWorkspaceState) {
        self.0.set(Some(next));
    }

    fn take(&self) -> Option<EntriesWorkspaceState> {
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

    pub(crate) fn save_browsing_preferences(
        self,
        preferences_loaded: bool,
        next: EntriesWorkspaceState,
    ) {
        if !self.can_save_browsing_preferences(preferences_loaded) {
            return;
        }
        let plan = self.state.with_peek(|state| {
            preferences_policy::plan_choice(
                &next,
                state.workspace_saving,
                state.stored_workspace.as_ref(),
                state.recovered_edits.as_ref(),
            )
        });
        if plan.consume_recovered {
            self.dispatch(EntriesPageIntent::RecoveredEditsHandled);
        }
        match plan.action {
            SaveAction::Skip => {}
            SaveAction::ReplacePending => {
                self.workspace_saves.peek().replace(next.clone());
                self.dispatch(EntriesPageIntent::WorkspaceWanted(next));
            }
            SaveAction::Start => self.start_workspace_save(next),
        }
    }

    fn start_workspace_save(self, next: EntriesWorkspaceState) {
        let mut stored = self.state.peek().stored_workspace.clone();
        self.dispatch(EntriesPageIntent::WorkspaceSaveStarted);
        let pending = self.workspace_saves.peek().clone();
        let order = self.shell.workspace_write_order();
        self.shell.spawn_in_shell(async move {
            // Hold the order through the final queued choice. A feed URL edit, or
            // a newer page's save, cannot overtake the choices from this page.
            let _order = order.lock().await;
            let mut next = next;
            loop {
                let command =
                    UiCommand::Entries(EntriesCommand::SaveBrowsingPreferences { workspace: next });
                let intents = run_ui_command(command).await;
                let failure = intents.iter().find_map(UiIntent::failure);
                let unknown = failure.is_some_and(crate::ui::failure::UiFailure::is_unknown);
                let confirmed = intents.iter().rev().find_map(|intent| match intent {
                    UiIntent::EntriesPage(EntriesPageIntent::WorkspaceSaved(saved)) => Some(saved),
                    _ => None,
                });
                let wanted = preferences_policy::next_after_save(
                    &mut stored,
                    confirmed,
                    unknown,
                    pending.take(),
                );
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

    pub(super) fn can_save_browsing_preferences(self, preferences_loaded: bool) -> bool {
        // The captured flag also matters: an effect queued before bootstrap
        // finished still contains default values, even if the live state is ready.
        preferences_policy::can_schedule_save(
            preferences_loaded,
            self.state.peek().preferences_load.is_loaded(),
        )
    }
}
