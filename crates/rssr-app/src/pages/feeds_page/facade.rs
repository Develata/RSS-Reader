use rssr_domain::FeedSummary;

use super::{
    session::FeedsPageSession,
    state::{ConfigImportState, FeedsPageState},
};

#[derive(Clone, PartialEq)]
pub(crate) struct FeedsPageFacade {
    session: FeedsPageSession,
    snapshot: FeedsPageState,
}

impl FeedsPageFacade {
    pub(crate) fn edit_feed(&self, id: i64) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::EditRequested(id));
    }
    pub(crate) fn edit_open(&self) -> bool {
        self.snapshot.edit.feed_id().is_some()
    }
    pub(crate) fn edit_details(&self) -> Option<&rssr_domain::FeedEditDetails> {
        self.snapshot.edit.details()
    }
    pub(crate) fn edit_busy(&self) -> bool {
        self.snapshot.edit.is_busy()
    }
    pub(crate) fn edit_saving(&self) -> bool {
        self.snapshot.edit.is_saving()
    }
    pub(crate) fn edit_error(&self) -> Option<&str> {
        self.snapshot.edit.error()
    }
    pub(crate) fn edit_close(&self) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::EditClosed);
    }
    pub(super) fn session(&self) -> FeedsPageSession {
        self.session
    }
    pub(crate) fn edit_title(&self, value: String) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::EditTitleChanged(value));
    }
    pub(crate) fn edit_url(&self, value: String) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::EditUrlChanged(value));
    }
    pub(crate) fn edit_save(&self) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::EditSaveRequested);
    }
    pub(crate) fn unread_count(&self) -> u64 {
        self.snapshot.unread_count
    }
    pub(crate) fn archived_count(&self) -> u64 {
        self.snapshot.archived_count
    }
    pub(crate) fn new(session: FeedsPageSession, snapshot: FeedsPageState) -> Self {
        Self { session, snapshot }
    }

    pub(super) fn feed_candidates(&self) -> &[rssr_application::FeedDiscoveryCandidate] {
        self.snapshot
            .feed_candidates
            .as_ref()
            .map(|(_, candidates)| candidates.as_slice())
            .unwrap_or(&[])
    }
    pub(super) fn select_feed_candidate(&self, index: usize) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::SelectFeedCandidate(index));
    }
    pub(super) fn cancel_feed_candidates(&self) {
        self.session.dispatch_intent(super::intent::FeedsPageIntent::CancelFeedCandidates);
    }
    pub(crate) fn feed_url(&self) -> &str {
        &self.snapshot.feed_url
    }

    pub(crate) fn is_adding_feed(&self) -> bool {
        self.snapshot.adding_feed_url.is_some()
    }

    pub(crate) fn is_refreshing(&self) -> bool {
        self.session.is_refreshing()
    }

    pub(crate) fn set_feed_url(&self, value: String) {
        self.session.set_feed_url(value);
    }

    pub(crate) fn config_text(&self) -> &str {
        &self.snapshot.config_text
    }

    pub(crate) fn set_config_text(&self, value: String) {
        self.session.set_config_text(value);
    }

    pub(crate) fn opml_text(&self) -> &str {
        &self.snapshot.opml_text
    }

    pub(crate) fn set_opml_text(&self, value: String) {
        self.session.set_opml_text(value);
    }

    pub(crate) fn is_confirming_config_import(&self) -> bool {
        self.snapshot.config_import == ConfigImportState::Confirming
    }

    pub(crate) fn is_config_importing(&self) -> bool {
        self.snapshot.config_import == ConfigImportState::Importing
    }

    pub(crate) fn config_import_button_variant(&self) -> &'static str {
        if self.is_confirming_config_import() { "danger" } else { "secondary" }
    }

    pub(crate) fn config_import_button_label(&self) -> &'static str {
        match self.snapshot.config_import {
            ConfigImportState::Idle => "导入配置",
            ConfigImportState::Confirming => "确认覆盖导入",
            ConfigImportState::Importing => "正在导入…",
        }
    }

    pub(crate) fn config_import_state(&self) -> &'static str {
        match self.snapshot.config_import {
            ConfigImportState::Idle => "idle",
            ConfigImportState::Confirming => "confirm",
            ConfigImportState::Importing => "pending",
        }
    }

    pub(crate) fn is_delete_pending_for(&self, feed_id: i64) -> bool {
        self.session.is_delete_pending_for(feed_id)
    }

    pub(crate) fn is_removing_feed(&self, feed_id: i64) -> bool {
        self.snapshot.removing_feed == Some(feed_id)
    }

    pub(crate) fn is_delete_busy(&self) -> bool {
        self.snapshot.removing_feed.is_some()
    }

    pub(crate) fn empty_feeds_message(&self) -> &'static str {
        "还没有订阅，先添加一个 feed URL。"
    }

    pub(crate) fn feeds_list_state(&self) -> &'static str {
        if self.feeds().is_empty() { "empty" } else { "populated" }
    }

    pub(crate) fn remove_feed_button_variant(&self, feed_id: i64) -> &'static str {
        if self.is_delete_pending_for(feed_id) || self.is_removing_feed(feed_id) {
            "danger"
        } else {
            "danger-outline"
        }
    }

    pub(crate) fn remove_feed_button_label(&self, feed_id: i64) -> &'static str {
        if self.is_removing_feed(feed_id) {
            "正在删除…"
        } else if self.is_delete_pending_for(feed_id) {
            "确认删除"
        } else {
            "删除订阅"
        }
    }

    pub(crate) fn remove_feed_state(&self, feed_id: i64) -> &'static str {
        if self.is_removing_feed(feed_id) {
            "busy"
        } else if self.is_delete_pending_for(feed_id) {
            "confirm"
        } else {
            "idle"
        }
    }

    pub(crate) fn feeds(&self) -> &[FeedSummary] {
        &self.snapshot.feeds
    }

    pub(crate) fn total_feed_count(&self) -> u64 {
        self.snapshot.feed_count
    }

    pub(crate) fn total_entry_count(&self) -> u64 {
        self.snapshot.entry_count
    }

    pub(crate) fn status_message(&self) -> &str {
        &self.snapshot.status
    }

    pub(crate) fn status_tone(&self) -> &str {
        &self.snapshot.status_tone
    }

    pub(crate) fn add_feed(&self) {
        self.session.add_feed();
    }

    pub(crate) fn refresh_all(&self) {
        self.session.refresh_all();
    }

    pub(crate) fn export_config(&self) {
        self.session.export_config();
    }

    pub(crate) fn import_config(&self) {
        self.session.import_config();
    }

    pub(crate) fn export_opml(&self) {
        self.session.export_opml();
    }

    pub(crate) fn import_opml(&self) {
        self.session.import_opml();
    }

    pub(crate) fn refresh_feed(&self, feed_id: i64, feed_title: String) {
        self.session.refresh_feed(feed_id, feed_title);
    }

    pub(crate) fn remove_feed(&self, feed_id: i64, feed_title: String) {
        self.session.remove_feed(feed_id, feed_title);
    }

    pub(crate) fn cancel_remove_feed(&self, feed_id: i64) {
        self.session.cancel_remove_feed(feed_id);
    }
}
