//! Route accepted writes using the lifetime of the exact list that issued them.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListWrite {
    Article,
    BrowsingPreferences { queue_drained: bool },
    RememberOpenedFeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetachedFeedback {
    OperationNotices,
    FailureOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptDestination {
    OriginPage,
    Application { feedback: DetachedFeedback, reread: bool },
}

impl ListWrite {
    /// The host checks the original page handle, even when the same route is open again.
    pub fn destination(self, origin_is_mounted: bool) -> ReceiptDestination {
        if origin_is_mounted {
            return ReceiptDestination::OriginPage;
        }
        let (feedback, reread) = match self {
            Self::Article => (DetachedFeedback::OperationNotices, true),
            Self::BrowsingPreferences { queue_drained } => {
                (DetachedFeedback::FailureOnly, queue_drained)
            }
            Self::RememberOpenedFeed => (DetachedFeedback::OperationNotices, false),
        };
        ReceiptDestination::Application { feedback, reread }
    }
}
