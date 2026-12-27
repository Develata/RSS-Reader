//! One subscription page. The caller owns the async jobs, their originating
//! page handles and the timer scheduled after a refresh has fully published.
use super::{FeedsCommand, FeedsPageIntent, ShellCommand, UiCommand};
use crate::subscriptions::{
    AddRequest, Discovery, FeedEditState, FeedFeedback, FeedPrompt, FeedSummary,
    exchange::{Decision, Exchange, Format, Submission},
    labels, row_available,
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeedsPageState {
    pub edit: FeedEditState,
    pub unread_count: u64,
    pub archived_count: u64,
    pub discovery: Discovery<rssr_application::FeedDiscoveryCandidate>,
    pub exchange: Exchange,
    pub feeds: Vec<FeedSummary>,
    pub feed_count: u64,
    pub entry_count: u64,
    pub feedback: FeedFeedback,
    pub reload_tick: u64,
}

impl FeedsPageState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub fn reduce_feeds_page_intent(
    state: &mut FeedsPageState,
    intent: FeedsPageIntent,
) -> Vec<UiCommand> {
    match intent {
        FeedsPageIntent::EditRequested(feed_id)
        | FeedsPageIntent::RefreshFeedRequested { feed_id, .. }
            if !row_available(feed_id, state.exchange.removing()) =>
        {
            Vec::new()
        }
        FeedsPageIntent::EditRequested(feed_id) => {
            let Some(generation) = state.edit.begin_load(feed_id) else {
                return Vec::new();
            };
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::LoadEdit { feed_id, generation })]
        }
        FeedsPageIntent::EditLoaded { feed_id, generation, result } => {
            state.edit.finish_load(feed_id, generation, result.map_err(|error| error.message()));
            Vec::new()
        }
        FeedsPageIntent::EditTitleChanged(title) => {
            state.edit.change_title(title);
            Vec::new()
        }
        FeedsPageIntent::EditUrlChanged(url) => {
            state.edit.change_url(url);
            Vec::new()
        }
        FeedsPageIntent::EditClosed => {
            state.edit.close();
            Vec::new()
        }
        FeedsPageIntent::EditSaveRequested => {
            let Some(submission) = state.edit.begin_save() else {
                return Vec::new();
            };
            vec![UiCommand::Feeds(FeedsCommand::SaveEdit {
                generation: submission.generation,
                edit: submission.request,
            })]
        }
        FeedsPageIntent::EditSaved { feed_id, generation, result } => {
            if state.edit.finish_save(feed_id, generation, result.map_err(|error| error.message()))
            {
                state.reload_tick += 1;
                state.feedback.set_status(labels::SOURCE_UPDATED, "success");
            }
            Vec::new()
        }
        FeedsPageIntent::FeedCandidates { token, page_url, candidates } => {
            if state.discovery.offer(token, page_url, candidates) {
                state.feedback.show_prompt(FeedPrompt::Discovery, labels::CHOOSE_FEED);
            }
            Vec::new()
        }
        FeedsPageIntent::CancelFeedCandidates => {
            state.discovery.cancel_choices();
            state.feedback.dismiss_prompt(FeedPrompt::Discovery);
            Vec::new()
        }
        FeedsPageIntent::SelectFeedCandidate(index) => {
            let Some(request) = state.discovery.select(index, |candidate| candidate.url) else {
                return Vec::new();
            };
            state.feedback.dismiss_prompt(FeedPrompt::Discovery);
            clear_pending_confirmations(state);
            vec![add_command(request)]
        }
        FeedsPageIntent::ClearRefreshStatus(feedback) => {
            state.feedback.expire_refresh(&feedback);
            Vec::new()
        }
        FeedsPageIntent::LoadRequested => vec![UiCommand::Feeds(FeedsCommand::LoadSnapshot)],
        FeedsPageIntent::FeedUrlChanged(value) => {
            clear_pending_confirmations(state);
            state.discovery.change_draft(value);
            state.feedback.dismiss_prompt(FeedPrompt::Discovery);
            Vec::new()
        }
        FeedsPageIntent::ConfigTextChanged(value) => {
            state.exchange.change_text(Format::Config, value);
            state.feedback.dismiss_prompt(FeedPrompt::Confirmation);
            Vec::new()
        }
        FeedsPageIntent::OpmlTextChanged(value) => {
            state.exchange.change_text(Format::Opml, value);
            state.feedback.dismiss_prompt(FeedPrompt::Confirmation);
            Vec::new()
        }
        FeedsPageIntent::AddFeedRequested => {
            let Some(request) = state.discovery.begin_add() else {
                return Vec::new();
            };
            clear_pending_confirmations(state);
            vec![add_command(request)]
        }
        FeedsPageIntent::AddFeedFinished { token, saved } => {
            state.discovery.finish(token, saved);
            Vec::new()
        }
        FeedsPageIntent::RefreshAllRequested => {
            clear_pending_confirmations(state);
            vec![UiCommand::Shell(ShellCommand::ManualRefresh)]
        }
        FeedsPageIntent::RefreshFeedRequested { feed_id, feed_title } => {
            clear_pending_confirmations(state);
            vec![UiCommand::Feeds(FeedsCommand::RefreshFeed { feed_id, feed_title })]
        }
        FeedsPageIntent::RemoveFeedRequested { feed_id, feed_title, revision } => {
            let decision = state.exchange.remove(feed_id, &feed_title, revision);
            exchange_decision(state, decision, || labels::removal_prompt(&feed_title))
        }
        FeedsPageIntent::CancelRemoveFeed(feed_id) => {
            if state.exchange.cancel_remove(feed_id) {
                state.feedback.publish_status(labels::REMOVE_CANCELLED, "info");
            }
            Vec::new()
        }
        FeedsPageIntent::ImportConfigRequested => {
            let decision = state.exchange.import_config();
            exchange_decision(state, decision, || labels::CONFIG_PROMPT.into())
        }
        FeedsPageIntent::ExportConfigRequested => {
            let task = state.exchange.export(Format::Config);
            submit(state, task)
        }
        FeedsPageIntent::ExportOpmlRequested => {
            let task = state.exchange.export(Format::Opml);
            submit(state, task)
        }
        FeedsPageIntent::ImportOpmlRequested => {
            let task = state.exchange.import_opml();
            submit(state, task)
        }
        FeedsPageIntent::SnapshotLoaded(result) => {
            match result {
                Ok(snapshot) => {
                    if state.exchange.show_snapshot(snapshot.fingerprint) {
                        state.feedback.publish_status(labels::SNAPSHOT_CHANGED, "info");
                    }
                    state.feed_count = snapshot.feed_count;
                    state.entry_count = snapshot.entry_count;
                    state.unread_count = snapshot.unread_count;
                    state.archived_count = snapshot.archived_count;
                    state.feeds = snapshot.feeds;
                }
                Err(failure) => {
                    state.feedback.publish_status(failure.message(), failure.tone());
                }
            }
            Vec::new()
        }
        // The originating task consumes the exported document with its ticket.
        FeedsPageIntent::ConfigTextExported(_) | FeedsPageIntent::OpmlTextExported(_) => Vec::new(),
        FeedsPageIntent::SetStatus { message, tone } => {
            state.feedback.publish_status(message, tone);
            Vec::new()
        }
        FeedsPageIntent::Failed(failure) => {
            state.feedback.publish_status(failure.message(), failure.tone());
            Vec::new()
        }
        FeedsPageIntent::BumpReload => {
            state.reload_tick += 1;
            Vec::new()
        }
        // Applying settings is owned by the shell. The page has no copy.
        FeedsPageIntent::SettingsReplaced(_) => Vec::new(),
    }
}

fn add_command(AddRequest { raw_url, fallback_site_url, token }: AddRequest) -> UiCommand {
    UiCommand::Feeds(FeedsCommand::AddFeed { raw_url, fallback_site_url, token })
}

fn clear_pending_confirmations(state: &mut FeedsPageState) {
    state.exchange.dismiss();
    state.feedback.dismiss_prompt(FeedPrompt::Confirmation);
}

fn exchange_decision(
    state: &mut FeedsPageState,
    decision: Decision,
    prompt: impl FnOnce() -> String,
) -> Vec<UiCommand> {
    match decision {
        Decision::Busy => {}
        Decision::NeedsSnapshot => state.feedback.set_status(labels::NEEDS_SNAPSHOT, "info"),
        Decision::Confirm => state.feedback.show_prompt(FeedPrompt::Confirmation, prompt()),
        Decision::Run(task) => return submit(state, Some(task)),
    }
    Vec::new()
}

fn submit(state: &mut FeedsPageState, task: Option<Submission>) -> Vec<UiCommand> {
    let Some(task) = task else { return Vec::new() };
    state.feedback.dismiss_prompt(FeedPrompt::Confirmation);
    if task.ticket().request() == crate::subscriptions::Request::ImportConfig {
        state.feedback.set_status(labels::CONFIG_PENDING, "info");
    }
    vec![UiCommand::Feeds(FeedsCommand::Exchange(task))]
}
