//! Entries page session: owns UI task scopes and publishes reducer intents.
//! Read coordination, preference saving and article mutations stay in private
//! modules; callers use this single session interface. See session/README.md.

use crate::ui::UiIntent;
use rssr_presentation::article_list::{
    ListRequests, ReadAfterWrite, reader_directory::ReaderListing,
};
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

    pub(super) fn stage_reader(self, id: i64, listing: ReaderListing) {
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
        let edit = match &intent {
            EntriesPageIntent::EditWorkspace(patch) => Some(patch.clone()),
            _ => None,
        };
        let saving = matches!(&intent, EntriesPageIntent::PreferencesReread { .. })
            && self.workspace_saves.peek().borrow().is_saving();
        let after_write =
            self.state.with_mut(|state| reduce_with_workspace_write(state, intent, saving));
        if let Some(edit) = edit {
            self.save_workspace_edit(edit);
        }
        match after_write {
            ReadAfterWrite::ReplaceQuery => self.requests.with_mut(ListRequests::invalidate_query),
            ReadAfterWrite::RereadPreferences => self.reread(),
            // The existing revision effect initiates the new query.
            ReadAfterWrite::Keep | ReadAfterWrite::Requery => {}
        }
    }
}

#[cfg(test)]
mod tests;
