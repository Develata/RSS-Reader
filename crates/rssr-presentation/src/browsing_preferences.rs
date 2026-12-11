//! Queue explicit browsing choices and reconcile the library's transaction receipts.
use rssr_domain::{EntriesWorkspacePatch, EntriesWorkspaceState};

#[derive(Default)]
pub struct WorkspaceSaveQueue {
    saving: bool,
    waiting: Option<EntriesWorkspacePatch>,
}

impl WorkspaceSaveQueue {
    pub fn is_saving(&self) -> bool {
        self.saving
    }

    /// Only a returned patch starts a writer. The writer keeps the host's
    /// ordering guard until complete returns None, including after departure.
    pub fn submit(
        &mut self,
        patch: EntriesWorkspacePatch,
        preferences_loaded: bool,
    ) -> Option<EntriesWorkspacePatch> {
        if !preferences_loaded {
            return None;
        }
        if self.saving {
            self.waiting = Some(self.waiting.take().unwrap_or_default().followed_by(patch));
            None
        } else {
            self.saving = true;
            Some(patch)
        }
    }

    /// Success, failure and unknown outcomes all drain accepted choices in the
    /// same order. The patch just issued is never replayed.
    pub fn complete(&mut self) -> Option<EntriesWorkspacePatch> {
        let next = self.waiting.take();
        self.saving = next.is_some();
        next
    }
}

/// Tracks the last library snapshot and the explicit choices awaiting confirmation.
/// The host owns the single visible workspace used by its list projections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreferenceEdits {
    confirmed: Option<EntriesWorkspaceState>,
    local: EntriesWorkspacePatch,
}

impl PreferenceEdits {
    pub fn confirmed(&self) -> Option<&EntriesWorkspaceState> {
        self.confirmed.as_ref()
    }

    pub fn local(&self) -> &EntriesWorkspacePatch {
        &self.local
    }

    pub fn edit(&mut self, visible: &mut EntriesWorkspaceState, patch: EntriesWorkspacePatch) {
        self.local = std::mem::take(&mut self.local).followed_by(patch.clone());
        patch.apply_to(visible);
    }

    pub fn sources_changed(
        &self,
        visible: &EntriesWorkspaceState,
        saved: &EntriesWorkspaceState,
    ) -> bool {
        self.local.selected_feed_urls.is_none()
            && self.confirmed.as_ref().unwrap_or(visible).selected_feed_urls
                != saved.selected_feed_urls
    }

    pub fn forget_confirmation(&mut self) {
        self.confirmed = None;
    }

    /// A successful initial load supersedes fallback edits; a reread or save
    /// receipt instead overlays choices which have yet to reach storage.
    pub fn initialize(&mut self, stored: EntriesWorkspaceState) -> EntriesWorkspaceState {
        self.local = Default::default();
        self.accept(stored)
    }

    pub fn accept(&mut self, stored: EntriesWorkspaceState) -> EntriesWorkspaceState {
        fn acknowledge<T: PartialEq>(edit: &mut Option<T>, stored: &T) {
            if edit.as_ref() == Some(stored) {
                *edit = None;
            }
        }
        acknowledge(&mut self.local.grouping_mode, &stored.grouping_mode);
        acknowledge(&mut self.local.show_archived, &stored.show_archived);
        acknowledge(&mut self.local.read_filter, &stored.read_filter);
        acknowledge(&mut self.local.starred_filter, &stored.starred_filter);
        acknowledge(&mut self.local.selected_feed_urls, &stored.selected_feed_urls);
        let mut visible = stored.clone();
        self.local.clone().apply_to(&mut visible);
        self.confirmed = Some(stored);
        visible
    }
}
