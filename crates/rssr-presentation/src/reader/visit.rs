//! Decisions for the current Reader visit. Hosts provide the active snapshot and perform effects.
use super::ReaderFlag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderLoad {
    OtherEntry,
    Loading,
    Failed,
    Loaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RereadPlan {
    Ignore,
    RecoverLoad,
    AfterLoad,
    ReadFlagsAndNeighbours,
}

impl ReaderLoad {
    pub fn title(self, metadata_title: &str) -> &str {
        if self == Self::Failed { "无法打开这篇文章" } else { metadata_title }
    }

    /// A different route is pending even when the previous article has an error.
    pub fn for_entry(requested: i64, current: i64, loaded: bool, has_error: bool) -> Self {
        if requested != current {
            Self::OtherEntry
        } else if has_error {
            Self::Failed
        } else if loaded {
            Self::Loaded
        } else {
            Self::Loading
        }
    }

    pub fn reread(self) -> RereadPlan {
        match self {
            Self::OtherEntry => RereadPlan::Ignore,
            Self::Loading => RereadPlan::AfterLoad,
            Self::Failed => RereadPlan::RecoverLoad,
            Self::Loaded => RereadPlan::ReadFlagsAndNeighbours,
        }
    }

    /// Both controls and shortcuts use the value shown for this particular
    /// flag. A pending write of the other flag does not block it.
    pub fn toggle_value(self, shown: bool, pending: bool) -> Option<bool> {
        (self == Self::Loaded && !pending).then_some(!shown)
    }

    /// A read-only recovery sets `requested` before delivering its content.
    pub fn should_localize(self, has_html: bool, requested: bool) -> bool {
        self == Self::Loaded && has_html && !requested
    }
}

/// Unique within a mounted reader. Reopening the same entry starts a new visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderVisit {
    pub entry_id: i64,
    pub generation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagWriteDelivery {
    FinishVisit(ReaderFlag),
    NotifyShellAndReread,
}

impl ReaderVisit {
    /// Only the issuing visit can release the pending flag. None means unmounted.
    pub fn flag_write_delivery(self, current: Option<Self>, flag: ReaderFlag) -> FlagWriteDelivery {
        if current == Some(self) {
            FlagWriteDelivery::FinishVisit(flag)
        } else {
            FlagWriteDelivery::NotifyShellAndReread
        }
    }

    /// A newer refresh or an applied flag write retires an earlier read-only
    /// refresh, but does not invalidate other operations from this visit.
    pub fn accepts(self, issued: Self, issued_reread: Option<u64>, current_reread: u64) -> bool {
        self == issued && issued_reread.is_none_or(|generation| generation == current_reread)
    }
}
