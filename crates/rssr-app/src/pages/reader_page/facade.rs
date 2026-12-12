use rssr_presentation::reader::{ReaderMessage, ReaderStatus, ReaderTarget, reader_status};

use super::state::{ReaderFlag, ReaderPageState};

/// Borrows the current render only. Long-lived handlers capture the session instead.
pub(super) struct ReaderPageFacade<'a> {
    snapshot: &'a ReaderPageState,
}

impl<'a> ReaderPageFacade<'a> {
    pub(super) fn new(snapshot: &'a ReaderPageState) -> Self {
        Self { snapshot }
    }

    pub(crate) fn positions_ready(&self, entry_id: i64) -> bool {
        self.snapshot.ready(entry_id)
    }

    pub(crate) fn load_state(&self, entry_id: i64) -> &'static str {
        self.snapshot.load_state(entry_id)
    }

    pub(super) fn load_generation(&self) -> u64 {
        self.snapshot.load_generation
    }

    pub(crate) fn can_write_flag(&self, entry_id: i64, flag: ReaderFlag) -> bool {
        self.snapshot.can_write_flag(entry_id, flag)
    }

    pub(crate) fn flag_write_pending(&self, flag: ReaderFlag) -> bool {
        self.snapshot.flag_write_pending(flag)
    }

    pub(crate) fn title(&self) -> &str {
        &self.snapshot.metadata.title
    }

    pub(crate) fn author(&self) -> Option<&str> {
        self.snapshot.metadata.author.as_deref()
    }

    pub(crate) fn original_url(&self) -> Option<&str> {
        self.snapshot.metadata.original_url.as_deref()
    }

    pub(crate) fn source(&self) -> &str {
        &self.snapshot.metadata.source
    }

    pub(crate) fn published_at(&self) -> &str {
        &self.snapshot.metadata.published_at
    }

    pub(crate) fn body_text(&self) -> &str {
        &self.snapshot.body_text
    }

    pub(crate) fn body_html(&self) -> Option<&str> {
        self.snapshot.body_html.as_deref()
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.snapshot.error.as_deref()
    }

    pub(crate) fn status(&self) -> ReaderStatus<'_> {
        present_status(self.snapshot)
    }

    pub(crate) fn is_read(&self) -> bool {
        self.snapshot.is_read
    }

    pub(crate) fn is_starred(&self) -> bool {
        self.snapshot.is_starred
    }

    pub(super) fn target(&self, target: ReaderTarget) -> Option<i64> {
        target.entry_id(&self.snapshot.navigation_state)
    }

    pub(crate) fn has_previous_entry_target(&self) -> bool {
        self.target(ReaderTarget::PreviousUnread).is_some()
    }

    pub(crate) fn has_next_entry_target(&self) -> bool {
        self.target(ReaderTarget::NextUnread).is_some()
    }

    pub(crate) fn read_toggle_icon(&self) -> &'static str {
        if self.is_read() { "○" } else { "✓" }
    }

    pub(crate) fn read_toggle_text(&self) -> &'static str {
        if self.is_read() { "未读" } else { "已读" }
    }

    pub(crate) fn read_state(&self) -> &'static str {
        if self.is_read() { "read" } else { "unread" }
    }

    pub(crate) fn starred_toggle_icon(&self) -> &'static str {
        if self.is_starred() { "★" } else { "☆" }
    }

    pub(crate) fn starred_state(&self) -> &'static str {
        if self.is_starred() { "starred" } else { "unstarred" }
    }

    pub(crate) fn previous_entry_state(&self) -> &'static str {
        if self.has_previous_entry_target() { "available" } else { "unavailable" }
    }

    pub(crate) fn next_entry_state(&self) -> &'static str {
        if self.has_next_entry_target() { "available" } else { "unavailable" }
    }

    pub(crate) fn body_state(&self) -> &'static str {
        if self.body_html().is_some() { "html" } else { "text" }
    }
}

pub(crate) fn present_status(state: &ReaderPageState) -> ReaderStatus<'_> {
    reader_status(
        state.error.as_deref().map(|text| ReaderMessage { text, tone: state.error_tone }),
        ReaderMessage { text: &state.status, tone: &state.status_tone },
    )
}
