//! Generations belong to one mounted list. Its rows and revisions stay with the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueryRevisions {
    pub flags: u64,
    pub reload: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PreferencesLoadState {
    #[default]
    Pending,
    Loaded,
    // Failed preferences may fall back for reading, but must never be saved over
    // the persisted values that could not be read. The failure's message and tone stay with
    // it (review C4B-A-R5-01).
    Unavailable {
        message: String,
        tone: &'static str,
    },
}

impl PreferencesLoadState {
    pub fn can_load_entries(&self) -> bool {
        !matches!(self, Self::Pending)
    }

    /// A recovered load can retire its own fallback message, but it must
    /// not erase other status messages on an ordinary refresh.
    pub fn confirm(&mut self, count: usize) -> Option<(String, &'static str)> {
        let recovered = matches!(self, Self::Unavailable { .. });
        *self = Self::Loaded;
        recovered.then(|| super::labels::loaded_status(count, None))
    }

    /// A normal list response does not acknowledge a write. A bulk
    /// confirmation has priority over the ordinary count and is used once.
    pub fn list_status(
        &self,
        count: usize,
        keep_status: bool,
        bulk: &mut Option<String>,
    ) -> Option<(String, &'static str)> {
        if keep_status {
            return None;
        }
        if let Some(text) = bulk.take() {
            return Some((text, "success"));
        }
        let fallback = match self {
            Self::Unavailable { message, tone } => Some((message.as_str(), *tone)),
            Self::Pending | Self::Loaded => None,
        };
        Some(super::labels::loaded_status(count, fallback))
    }

    pub fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded)
    }
}

/// A patch to a missing row may put it back into the result. A running
/// query may have seen the old flags. Only the latter also needs cancelling.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ReadAfterWrite {
    #[default]
    Keep,
    Requery,
    ReplaceQuery,
    RereadPreferences,
}

impl ReadAfterWrite {
    pub fn flags(query_pending: bool, listed: bool) -> Self {
        match (query_pending, listed) {
            (true, _) => Self::ReplaceQuery,
            (false, false) => Self::Requery,
            (false, true) => Self::Keep,
        }
    }

    /// An unknown save also supersedes an older read. Only confirmed
    /// changes to source addresses require a new URL-to-ID mapping.
    pub fn preferences(bootstrap_pending: bool, sources_changed: bool) -> Self {
        if bootstrap_pending || sources_changed { Self::RereadPreferences } else { Self::Keep }
    }
}

#[derive(Debug, Default)]
pub struct ListRequests {
    bootstrap_generation: u64,
    query_generation: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct BootstrapRequest {
    generation: u64,
    pub load_preferences: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct QueryRequest {
    generation: u64,
    revisions: QueryRevisions,
    return_page: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryCompletion {
    Discard,
    Reload,
    Accept { return_page: Option<u32> },
}

impl ListRequests {
    pub fn has_started(&self) -> bool {
        self.bootstrap_generation != 0
    }
    pub fn invalidate_query(&mut self) {
        self.query_generation = self.query_generation.wrapping_add(1);
    }

    pub fn begin_bootstrap(&mut self, preferences_loaded: bool) -> BootstrapRequest {
        self.bootstrap_generation = self.bootstrap_generation.wrapping_add(1);
        BootstrapRequest {
            generation: self.bootstrap_generation,
            load_preferences: !preferences_loaded,
        }
    }

    pub fn accepts_bootstrap(&self, request: BootstrapRequest) -> bool {
        request.generation == self.bootstrap_generation
    }

    pub fn begin_query(
        &mut self,
        can_load_entries: bool,
        revisions: QueryRevisions,
        return_page: Option<u32>,
    ) -> Option<QueryRequest> {
        if !can_load_entries {
            return None;
        }
        self.query_generation = self.query_generation.wrapping_add(1);
        Some(QueryRequest { generation: self.query_generation, revisions, return_page })
    }

    pub fn complete_query(
        &self,
        request: QueryRequest,
        revisions: QueryRevisions,
    ) -> QueryCompletion {
        // Check identity first: an obsolete query must not schedule another reload.
        if request.generation != self.query_generation {
            return QueryCompletion::Discard;
        }
        if request.revisions.flags != revisions.flags {
            // A completed write may have invalidated the storage snapshot. An
            // existing reload already covers it; otherwise ask the adapter to retry.
            return if request.revisions.reload == revisions.reload {
                QueryCompletion::Reload
            } else {
                QueryCompletion::Discard
            };
        }
        QueryCompletion::Accept { return_page: request.return_page }
    }
}
