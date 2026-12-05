use serde::Serialize;

/// Where the host is displaying the list. A target in the original query takes
/// precedence even for a same-page jump. A different query is always Elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpPage {
    Origin,
    Target,
    Elsewhere,
}

/// Lifetime of one click while the host waits for approval and a committed target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JumpProgress {
    Waiting,
    Arrived,
    Cancelled,
}

impl JumpProgress {
    pub fn observe(self, page: JumpPage) -> Self {
        match (self, page) {
            (Self::Cancelled, _) | (_, JumpPage::Elsewhere) | (Self::Arrived, JumpPage::Origin) => {
                Self::Cancelled
            }
            (_, JumpPage::Target) => Self::Arrived,
            (Self::Waiting, JumpPage::Origin) => Self::Waiting,
        }
    }
}
