use rssr_presentation::article_list::reader_directory::ReaderListing;
//! Entries page session: owns UI task scopes and publishes reducer intents.
//! Read coordination, preference saving and article mutations stay in private
//! modules; callers use this single session interface. See session/README.md.

use crate::ui::UiIntent;
use rssr_presentation::article_list::ListRequests;
use rssr_presentation::write_receipts::{DetachedFeedback, ListWrite, ReceiptDestination};

mod articles;
mod queries;
mod workspace;

use dioxus::prelude::*;

use super::{
    intent::EntriesPageIntent, reducer::reduce_with_workspace_write, state::EntriesPageState,
};
use rssr_presentation::browsing_preferences::WorkspaceSaveQueue;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct EntriesPageSession {
    feed_id: Option<i64>,
    state: Signal<EntriesPageState>,
    requests: Signal<ListRequests>,
    workspace_saves: Signal<Rc<RefCell<WorkspaceSaveQueue>>>,
    shell: crate::ui::AppShellState,
    owner: ScopeId,
}

/// Allocate each coordinator once for this page, independently of render count.
pub(super) fn use_entries_page_session(feed_id: Option<i64>) -> EntriesPageSession {
    let state = use_signal(EntriesPageState::new);
    let requests = use_signal(ListRequests::default);
    let workspace_saves = use_signal(Default::default);
    EntriesPageSession::new(feed_id, state, requests, workspace_saves)
}

impl EntriesPageSession {
    fn new(
        feed_id: Option<i64>,
        state: Signal<EntriesPageState>,
        requests: Signal<ListRequests>,
        workspace_saves: Signal<Rc<RefCell<WorkspaceSaveQueue>>>,
    ) -> Self {
        Self {
            feed_id,
            state,
            requests,
            workspace_saves,
            shell: consume_context(),
            owner: dioxus::core::current_scope_id(),
        }
    }

    pub(super) fn stage_reader(
        self,
        id: i64,
        listing: ReaderListing,
    ) {
        self.shell.stage_reader(id, listing);
    }

    pub(crate) fn snapshot(self) -> EntriesPageState {
        (self.state)()
    }

    /// 借用状态而不是克隆整份。
    ///
    /// `snapshot()` 会克隆 `EntriesPageState`（集合以 Arc 共享，但 status / selected_feed_urls 仍需复制），
    /// 用在「每次状态变化都要跑一遍」的投影里代价白扔。`Readable::with` 同样会建立订阅。
    pub(crate) fn with_state<R>(self, read: impl FnOnce(&EntriesPageState) -> R) -> R {
        self.state.with(read)
    }

    pub(crate) fn feed_id(self) -> Option<i64> {
        self.feed_id
    }

    fn deliver_write(
        self,
        write: ListWrite,
        intents: Vec<UiIntent>,
        publish: impl FnOnce(Vec<UiIntent>),
    ) {
        // Release the signal read before the destination publishes into the same state.
        let origin_is_mounted = self.state.try_peek().is_ok();
        match write.destination(origin_is_mounted) {
            ReceiptDestination::OriginPage => {
                // Follow-up reads belong to this exact page and stop on navigation.
                dioxus::core::Runtime::current().in_scope(self.owner, || publish(intents));
            }
            ReceiptDestination::Application { feedback, reread } => {
                match feedback {
                    DetachedFeedback::OperationNotices => {
                        for (message, tone) in intents
                            .into_iter()
                            .filter_map(UiIntent::into_entries_page_intent)
                            .filter_map(EntriesPageIntent::into_detached_notice)
                        {
                            self.shell.report_job(message, tone);
                        }
                    }
                    DetachedFeedback::FailureOnly => {
                        if let Some(failure) = intents.iter().find_map(UiIntent::failure) {
                            self.shell.report_job(failure.message(), failure.tone().to_owned());
                        }
                    }
                }
                if reread {
                    self.shell.reread_now();
                }
            }
        }
    }

    pub(crate) fn dispatch(mut self, intent: EntriesPageIntent) {
        let supersedes_query = matches!(intent, EntriesPageIntent::PatchEntryFlags { .. })
            && self.state.peek().query_in_flight;
        // A read of the preferences still on its way when a save of them landed, or ended with an
        // unknown outcome, may have read the store before the save: its answer would put the
        // saved filters back, or tell an old baseline for an unknown one. A new read replaces it
        // (C4b item 2, R2-03; review C4B-B-R3-02).
        let supersedes_reread = matches!(
            intent,
            EntriesPageIntent::WorkspaceSaved(_) | EntriesPageIntent::WorkspaceSaveUnknown
        ) && self.state.peek().bootstrap_in_flight;
        let edit = match &intent {
            EntriesPageIntent::EditWorkspace(patch) => Some(patch.clone()),
            _ => None,
        };
        // Another page may have changed the URL of a selected source. Refresh the URL-to-ID
        // mapping when a receipt reveals such a change alongside this page's own edit.
        let migrated_sources = matches!(&intent, EntriesPageIntent::WorkspaceSaved(saved)
            if self.state.with_peek(|state| state.preference_edits.sources_changed(&state.browsing, saved)));
        let saving = matches!(&intent, EntriesPageIntent::PreferencesReread { .. })
            && self.workspace_saves.peek().borrow().is_saving();
        self.state.with_mut(|state| reduce_with_workspace_write(state, intent, saving));
        if let Some(edit) = edit {
            self.save_workspace_edit(edit);
        }
        if supersedes_query {
            // 写入成功时还在途的查询可能读的是写入前的存储：丢弃它的结果，由 reducer 递增的
            // requery_revision 触发的新查询接替（审计 A3）。
            self.requests.with_mut(ListRequests::invalidate_query);
        }
        if supersedes_reread || migrated_sources {
            self.reread();
        }
    }
}

#[cfg(test)]
mod tests;
