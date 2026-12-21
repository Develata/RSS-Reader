//! Application-scoped decisions. Hosts own the clock, tasks, storage and rendering.
//! A timeout is returned once to the host and fed back to the issuing state.
use std::{sync::Arc, time::Duration};

mod feedback;
pub mod recovery;
pub mod settings_read;

pub(crate) use feedback::feedback_delay;
pub use feedback::{JobNotice, JobNotices, ManualRefresh, ManualRefreshState, RefreshTicket};

/// A fresh identity separates even identical messages, independent channels
/// and newly created application instances. Timers never retain message text.
#[derive(Debug)]
pub struct Timeout {
    owner: Arc<()>,
    pub delay: Duration,
}

impl Timeout {
    fn new(owner: &Arc<()>, delay: Duration) -> Self {
        Self { owner: Arc::clone(owner), delay }
    }

    fn belongs_to(&self, current: &Option<Arc<()>>) -> bool {
        current.as_ref().is_some_and(|owner| Arc::ptr_eq(owner, &self.owner))
    }
}

pub const REREAD_WINDOW: Duration = Duration::from_millis(200);

/// Publish only changes of `revision` to pages. Queuing work is not a read.
#[derive(Default)]
pub struct LibraryRereads {
    revision: u64,
    pending: Option<Arc<()>>,
}

impl LibraryRereads {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The first trigger sets the deadline. Other triggers share its timer.
    pub fn request(&mut self) -> Option<Timeout> {
        if self.pending.is_some() {
            return None;
        }
        Some(Timeout::new(self.pending.insert(Arc::new(())), REREAD_WINDOW))
    }

    /// A completed job covers any requests already waiting, even on failure.
    pub fn now(&mut self) {
        self.pending = None;
        self.revision += 1;
    }

    pub fn elapsed(&mut self, timer: Timeout) {
        if timer.belongs_to(&self.pending) {
            self.now();
        }
    }
}
