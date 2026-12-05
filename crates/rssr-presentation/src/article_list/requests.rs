//! Generations belong to one mounted list. Its rows and revisions stay with the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueryRevisions {
    pub flags: u64,
    pub reload: u64,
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
