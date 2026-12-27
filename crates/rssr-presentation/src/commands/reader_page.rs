//! Check the entire result against the issuing visit before applying it.
//! The host executes work, publishes the updated snapshot and delivers any
//! detached write to the shell. It never needs to parse the status text.
use super::ReaderPageIntent;
use crate::reader::{FlagWriteDelivery, ReaderFlag, ReaderMetadata, ReaderPageState, ReaderVisit};

pub struct ReaderResultScope {
    visit: ReaderVisit,
    reread_generation: Option<u64>,
}

impl ReaderResultScope {
    /// Loads capture after BeginLoading; other commands share the current visit.
    pub fn capture(entry_id: i64, state: &ReaderPageState) -> Self {
        Self {
            visit: ReaderVisit { entry_id, generation: state.load_generation },
            reread_generation: None,
        }
    }

    /// Capture after RereadIssued. A later refresh or applied flag write also retires this read.
    pub fn capture_reread(entry_id: i64, state: &ReaderPageState) -> Self {
        Self { reread_generation: Some(state.reread_generation), ..Self::capture(entry_id, state) }
    }

    pub fn is_current(&self, state: &ReaderPageState) -> bool {
        state.visit().accepts(self.visit, self.reread_generation, state.reread_generation)
    }

    /// A confirmed write outlives its page. Only the issuing visit can release its flag.
    pub fn flag_write_delivery(
        &self,
        current: Option<&ReaderPageState>,
        flag: ReaderFlag,
    ) -> FlagWriteDelivery {
        self.visit.flag_write_delivery(current.map(ReaderPageState::visit), flag)
    }

    pub fn complete<I: IntoIterator<Item = ReaderPageIntent>>(
        self,
        state: &ReaderPageState,
        intents: I,
    ) -> impl Iterator<Item = ReaderPageIntent> + use<I> {
        let current = self.is_current(state);
        // Gate the entire result, including status intents that have no entry ID.
        // Rejected payloads are dropped without traversal; accepted bodies move.
        current.then_some(intents).into_iter().flatten()
    }
}

pub fn reduce_reader_page_intent(state: &mut ReaderPageState, intent: ReaderPageIntent) {
    match intent {
        ReaderPageIntent::BeginLoading { entry_id } => state.begin_loading(entry_id),
        ReaderPageIntent::ApplyLoadedContent { entry_id, content } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.metadata = ReaderMetadata {
                title: content.title,
                source: content.source,
                author: content.author,
                original_url: content.original_url,
                published_at: content.published_at,
            };
            state.content_loaded = true;
            state.body_text = content.body_text.into();
            state.body_html = content.body_html.map(Into::into);
            state.navigation_state = content.navigation_state;
            state.is_read = content.is_read;
            state.is_starred = content.is_starred;
            state.error = None;
            state.clear_reread_status();
        }
        ReaderPageIntent::SetAssetLocalizationRequested => {
            state.asset_localization_requested = true;
        }
        ReaderPageIntent::SetStatus { message, tone } => {
            state.status = message;
            state.status_tone = tone;
            state.status_from_reread = false;
        }
        ReaderPageIntent::SetError { entry_id, error } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.error = error;
            state.error_tone = "error";
        }
        ReaderPageIntent::LoadFailed { entry_id, failure } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.error = Some(failure.message());
            state.error_tone = failure.tone();
        }
        ReaderPageIntent::Failed(failure) => {
            state.status = failure.message();
            state.status_tone = failure.tone().to_string();
            state.status_from_reread = false;
        }
        ReaderPageIntent::RereadFailed { entry_id, failure } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.status = failure.message();
            state.status_tone = failure.tone().to_string();
            state.status_from_reread = true;
        }
        ReaderPageIntent::FlagWriteStarted(flag) => state.set_flag_write_pending(flag, true),
        ReaderPageIntent::FlagWriteFinished(flag) => state.set_flag_write_pending(flag, false),
        ReaderPageIntent::PatchEntryFlags { entry_id, is_read, is_starred } => {
            // 与 ApplyLoadedContent / SetError 同样的归属校验：快速翻页时先发出的切换请求
            // 可能在换文章之后才落地，那时这条结果属于上一篇，必须丢弃。
            if entry_id != state.current_entry_id {
                return;
            }
            state.directory_changes.applied(is_read, is_starred);
            if let Some(is_read) = is_read {
                state.is_read = is_read;
            }
            if let Some(is_starred) = is_starred {
                state.is_starred = is_starred;
            }
            state.reread_generation = state.reread_generation.wrapping_add(1);
        }
        ReaderPageIntent::ApplyReread { entry_id, is_read, is_starred, navigation_state } => {
            if entry_id != state.current_entry_id || !state.content_loaded {
                return;
            }
            state.is_read = is_read;
            state.is_starred = is_starred;
            state.navigation_state = navigation_state;
            state.clear_reread_status();
        }
        ReaderPageIntent::RereadWanted(wanted) => state.reread_wanted = wanted,
        ReaderPageIntent::RereadIssued => {
            state.reread_generation = state.reread_generation.wrapping_add(1);
        }
        ReaderPageIntent::RereadMissing { entry_id } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.status =
                "这篇文章已不在资料库中（可能已被清理或订阅已删除），正文仍可阅读。".into();
            state.status_tone = "error".into();
            state.status_from_reread = true;
        }
    }
}
