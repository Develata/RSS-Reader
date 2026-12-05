use std::{collections::BTreeSet, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Empty,
    Partial,
    All,
}

impl Selection {
    pub fn aria_checked(self) -> &'static str {
        match self {
            Self::Empty => "false",
            Self::Partial => "mixed",
            Self::All => "true",
        }
    }
}

/// A scope change clears selection even when the list is already on page one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageChange {
    Stay,
    NewScope,
    To(u32),
    Next,
    Previous,
}

impl PageChange {
    pub fn page(self, current: u32, total: u32) -> u32 {
        use crate::pagination::{FIRST_PAGE_NUMBER, clamp_page};
        match self {
            Self::Stay => current,
            Self::NewScope => FIRST_PAGE_NUMBER,
            Self::To(page) => clamp_page(page, total),
            Self::Next => clamp_page(current.saturating_add(1), total),
            Self::Previous => current.saturating_sub(1).max(FIRST_PAGE_NUMBER),
        }
    }
}

/// Selected IDs belong to one page. Cloned snapshots share their immutable IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageSelection(Arc<BTreeSet<i64>>);

impl PageSelection {
    pub fn ids(&self) -> &BTreeSet<i64> {
        &self.0
    }

    pub fn state(&self, visible_count: usize) -> Selection {
        if self.0.is_empty() {
            Selection::Empty
        } else if self.0.len() == visible_count {
            Selection::All
        } else {
            Selection::Partial
        }
    }

    pub fn toggle(&mut self, id: i64, mut visible: impl Iterator<Item = i64>, busy: bool) {
        if !busy && visible.any(|candidate| candidate == id) {
            let ids = Arc::make_mut(&mut self.0);
            if !ids.remove(&id) {
                ids.insert(id);
            }
        }
    }

    pub fn toggle_all(&mut self, visible: impl Iterator<Item = i64>, busy: bool) {
        if !busy {
            let ids: BTreeSet<_> = visible.collect();
            if ids == *self.0 {
                self.clear();
            } else {
                self.0 = Arc::new(ids);
            }
        }
    }

    /// Called after the page number and rows have settled, also on a same-page reload.
    pub fn reconcile(
        &mut self,
        previous_page: u32,
        page: u32,
        change: PageChange,
        visible: impl Iterator<Item = i64> + Clone,
    ) {
        if self.0.is_empty() {
            return;
        }
        if change == PageChange::NewScope || previous_page != page {
            self.clear();
        } else {
            let on_page = |id: &i64| visible.clone().any(|candidate| candidate == *id);
            if !self.0.iter().all(on_page) {
                Arc::make_mut(&mut self.0).retain(on_page);
            }
        }
    }

    pub fn remove_applied(&mut self, ids: impl IntoIterator<Item = i64>) {
        let selected = Arc::make_mut(&mut self.0);
        for id in ids {
            selected.remove(&id);
        }
    }

    pub fn clear(&mut self) {
        Arc::make_mut(&mut self.0).clear();
    }
}
