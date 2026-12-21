//! A request belongs to one operation on one mounted page. A fresh Arc is
//! allocated only at dispatch. Pointer identity also separates two first reads
//! after a remount, without a process-wide sequence or a renderer handle.
use std::sync::Arc;

use rssr_domain::UserSettings;

#[derive(Clone, Debug, Default)]
pub(super) struct Identity(Arc<()>);

impl Identity {
    pub(super) fn matches(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug)]
pub struct LoadTicket {
    id: Identity,
    applied: u64,
}

#[derive(Clone, Debug)]
pub struct PullTicket(pub(super) Identity);

#[derive(Debug, PartialEq)]
pub struct LoadedSettings {
    settings: UserSettings,
    applied: u64,
}

#[derive(Debug, PartialEq)]
pub enum LoadProjection {
    Apply(UserSettings),
    ShowCurrent,
}

impl LoadedSettings {
    /// Resolve immediately before publishing, including after a failed write.
    pub fn resolve(self, current_applied: u64) -> LoadProjection {
        if self.applied == current_applied {
            LoadProjection::Apply(self.settings)
        } else {
            LoadProjection::ShowCurrent
        }
    }
}

#[derive(Default)]
pub(super) struct Requests {
    latest: Option<Identity>,
    held: Option<LoadedSettings>,
    writer: Option<Identity>,
}

impl Requests {
    pub(super) fn begin_load(&mut self, applied: u64) -> LoadTicket {
        self.held = None;
        let id = Identity::default();
        self.latest = Some(id.clone());
        LoadTicket { id, applied }
    }

    pub(super) fn accepts(&self, read: &LoadTicket) -> bool {
        self.latest.as_ref().is_some_and(|id| id.matches(&read.id))
    }

    pub(super) fn receive(
        &mut self,
        read: LoadTicket,
        settings: Option<UserSettings>,
    ) -> Option<LoadedSettings> {
        if !self.accepts(&read) {
            return None;
        }
        self.latest = None;
        let loaded = LoadedSettings { settings: settings?, applied: read.applied };
        if self.writer.is_some() {
            self.held = Some(loaded);
            None
        } else {
            Some(loaded)
        }
    }

    pub(super) fn begin_write(&mut self) -> Option<Identity> {
        if self.writer.is_some() {
            return None;
        }
        let id = Identity::default();
        self.writer = Some(id.clone());
        Some(id)
    }

    pub(super) fn owns(&self, id: &Identity) -> bool {
        self.writer.as_ref().is_some_and(|current| current.matches(id))
    }

    pub(super) fn settings_stored(&mut self) {
        self.latest = None;
        self.held = None;
    }

    pub(super) fn end_write(&mut self, id: Identity) -> Option<LoadedSettings> {
        if !self.owns(&id) {
            return None;
        }
        self.writer = None;
        self.held.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> UserSettings {
        UserSettings { entries_page_size: 80, ..Default::default() }
    }

    #[test]
    fn application_revision_selects_the_source_without_reapplying_newer_settings() {
        let loaded = LoadedSettings { settings: settings(), applied: 7 };
        assert_eq!(
            LoadedSettings { settings: settings(), applied: 7 }.resolve(7),
            LoadProjection::Apply(settings())
        );
        assert_eq!(loaded.resolve(8), LoadProjection::ShowCurrent);
    }

    #[test]
    fn a_new_read_retires_old_replies_and_held_results_even_if_it_fails() {
        let mut lifecycle = Requests::default();
        let old = lifecycle.begin_load(3);
        let writer = lifecycle.begin_write().unwrap();
        assert!(lifecycle.receive(old.clone(), Some(settings())).is_none());
        let latest = lifecycle.begin_load(3);
        assert!(!lifecycle.accepts(&old), "old statuses are stale as well");
        assert!(lifecycle.accepts(&latest));
        // The latest read fails: there is no replacement SettingsLoaded.
        assert!(lifecycle.end_write(writer).is_none(), "the old held result cannot revive");
        assert!(lifecycle.receive(old.clone(), Some(settings())).is_none());
    }

    #[test]
    fn a_successful_write_retires_reads_answered_before_or_after_its_receipt() {
        for answer_after_write in [false, true] {
            let mut lifecycle = Requests::default();
            let read = lifecycle.begin_load(4);
            let writer = lifecycle.begin_write().unwrap();
            if !answer_after_write {
                assert!(lifecycle.receive(read.clone(), Some(settings())).is_none());
            }
            lifecycle.settings_stored();
            assert!(lifecycle.end_write(writer).is_none());
            assert!(!lifecycle.accepts(&read));
            if answer_after_write {
                assert!(lifecycle.receive(read.clone(), Some(settings())).is_none());
            }
            let next = lifecycle.begin_load(5);
            assert_eq!(
                lifecycle.receive(next, Some(settings())),
                Some(LoadedSettings { settings: settings(), applied: 5 })
            );
        }
    }

    #[test]
    fn a_failed_write_releases_current_held_read_once_with_its_original_app_revision() {
        let mut lifecycle = Requests::default();
        let read = lifecycle.begin_load(7);
        let writer = lifecycle.begin_write().unwrap();
        assert!(lifecycle.receive(read.clone(), Some(settings())).is_none());
        assert!(lifecycle.begin_write().is_none(), "rejection must not discard the held result");
        assert_eq!(
            lifecycle.end_write(writer.clone()),
            Some(LoadedSettings { settings: settings(), applied: 7 })
        );
        assert!(lifecycle.end_write(writer).is_none());
        assert!(lifecycle.begin_write().is_some(), "the gate is reusable");
    }
}
