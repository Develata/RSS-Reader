//! Synchronous rules for one mounted subscriptions page. Hosts keep the
//! originating page handle with each task, even when the same route reopens.
mod discovery;
mod edit;
pub mod exchange;
mod feedback;
pub mod labels;
mod refresh;

pub use discovery::{AddRequest, Discovery};
pub use edit::{FeedEditState, FeedEditSubmission};
pub use feedback::{FeedFeedback, FeedPrompt};
pub use refresh::{RefreshFeedback, RefreshState, RefreshSummary, RefreshTimes};
pub use rssr_domain::{ConfigFingerprint, FeedEditDetails, FeedEditRequest, FeedSummary};

/// Both the edit and per-feed refresh controls follow the confirmed removal.
/// Other rows remain usable. Pending confirmation alone does not block either.
pub fn row_available(feed_id: i64, removing: Option<i64>) -> bool {
    removing != Some(feed_id)
}

/// The host creates the task only after registering the corresponding
/// snapshot, add or editor request. Import/export and deletion stay distinct
/// because only configuration replacement must finish outside the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Snapshot {
        generation: u64,
    },
    Add {
        token: u64,
    },
    LoadEdit,
    SaveEdit,
    SingleRefresh,
    ManualRefresh,
    ImportConfig,
    /// Removal, export, OPML import and other page-local work.
    PageTask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Dispatch in order to the original page. The editor checks its own generation.
    Page,
    /// Apply global effects and publish the last notice, never the departed draft.
    Shell,
    Discard,
}

impl Request {
    pub fn next_snapshot(current: u64) -> Self {
        Self::Snapshot { generation: current.wrapping_add(1) }
    }

    /// App jobs survive departure and notify the library to reread on completion.
    /// Manual refresh goes directly to the host's existing shared refresh gate.
    pub fn outlives_page(self) -> bool {
        match self {
            Self::Add { .. }
            | Self::SaveEdit
            | Self::SingleRefresh
            | Self::ManualRefresh
            | Self::ImportConfig => true,
            Self::Snapshot { .. } | Self::LoadEdit | Self::PageTask => false,
        }
    }

    pub fn requires_workspace_order(self) -> bool {
        self == Self::SaveEdit
    }

    /// Decide once for the entire reply, including any untagged status items.
    /// Never consult a dropped page or compare counters from different mounts.
    pub fn delivery(
        self,
        origin_alive: bool,
        current_snapshot: impl FnOnce() -> u64,
        pending_add: impl FnOnce() -> Option<u64>,
    ) -> Delivery {
        if self == Self::ManualRefresh {
            return Delivery::Shell;
        }
        if !origin_alive {
            return if self.outlives_page() { Delivery::Shell } else { Delivery::Discard };
        }
        match self {
            Self::Snapshot { generation } if generation != current_snapshot() => Delivery::Discard,
            Self::Add { token } if Some(token) != pending_add() => Delivery::Discard,
            _ => Delivery::Page,
        }
    }
}
