//! A reader can opt into a read-only directory. Carry only the query that
//! produced the link, never the list's article data, preferences or selection.
use super::ListContext;
use rssr_domain::{EntriesWorkspaceState, EntryGroupingPreference, EntryQuery, UserSettings};
use std::sync::Arc;
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderListing {
    query: Arc<EntryQuery>,
    pub grouping: EntryGroupingPreference,
    pub page_size: usize,
    from_list: bool,
}

impl ReaderListing {
    /// Use the accepted query, but the grouping and page size actually used
    /// for these cards. Switching groups does not require another list read.
    pub fn from_list(
        query: Arc<EntryQuery>,
        grouping: EntryGroupingPreference,
        page_size: usize,
    ) -> Self {
        Self { query, grouping, page_size: page_size.max(1), from_list: true }
    }

    /// Cold routes have no list draft or past title filter. Only the URL
    /// constrains sources. In particular, never flatten Some([]) into None.
    pub fn from_route(
        sources: Option<&[i64]>,
        settings: &UserSettings,
        now: OffsetDateTime,
    ) -> Self {
        let workspace = EntriesWorkspaceState::default();
        let context = ListContext {
            workspace: &workspace,
            feed_id: None,
            page_size: settings.entries_page_size,
            archive_after_months: settings.archive_after_months,
        };
        let mut query = context.query(&[], None, now);
        query.feed_ids = sources.map(<[_]>::to_vec);
        Self {
            query: Arc::new(query),
            grouping: workspace.grouping_mode,
            page_size: context.page_size.max(1) as usize,
            from_list: false,
        }
    }

    pub fn query(&self) -> &EntryQuery {
        &self.query
    }

    pub fn sources(&self) -> Option<&[i64]> {
        self.query.feed_id.as_ref().map(std::slice::from_ref).or(self.query.feed_ids.as_deref())
    }

    pub fn is_empty_scope(&self) -> bool {
        self.sources() == Some(&[])
    }

    pub fn scope_label(&self) -> &'static str {
        if self.from_list {
            "沿用进入阅读时的列表筛选"
        } else {
            match self.sources() {
                None => "按阅读链接重建 · 全部来源 · 默认筛选",
                Some([]) => "按阅读链接重建 · 无来源",
                Some([_]) => "按阅读链接重建 · 单个来源 · 默认筛选",
                Some(_) => "按阅读链接重建 · 指定来源 · 默认筛选",
            }
        }
    }
}

/// One outgoing link activation. Taking it consumes even a mismatch, so that
/// history, a new tab and another article cannot inherit a stale filter.
#[derive(Default)]
pub struct ReaderHandoff(Option<(i64, ReaderListing)>);

impl ReaderHandoff {
    pub fn stage(&mut self, entry_id: i64, listing: ReaderListing) {
        self.0 = Some((entry_id, listing));
    }

    pub fn take(&mut self, entry_id: i64, sources: Option<&[i64]>) -> Option<ReaderListing> {
        let (target, listing) = self.0.take()?;
        (target == entry_id && listing.sources() == sources).then_some(listing)
    }
}

/// The allocation is the identity of one read. A request belongs to this
/// mounted owner even when two visits have equal query values and revisions.
#[derive(Clone, Debug)]
pub struct DirectoryRead(Arc<ReadIdentity>);

#[derive(Debug)]
struct ReadIdentity {
    query: Arc<EntryQuery>,
    revision: u64,
}

#[derive(Default)]
pub struct DirectoryReads(Option<DirectoryRead>);

impl DirectoryReads {
    /// The active article and its page are projection inputs, not query keys.
    pub fn begin(&mut self, listing: &ReaderListing, revision: u64) -> Option<DirectoryRead> {
        if listing.is_empty_scope() {
            self.0 = None;
            return None;
        }
        if self.0.as_ref().is_some_and(|current| current.matches(listing, revision)) {
            return None;
        }
        let request =
            DirectoryRead(Arc::new(ReadIdentity { query: listing.query.clone(), revision }));
        self.0 = Some(request.clone());
        Some(request)
    }

    pub fn accepts(&self, request: &DirectoryRead, current_revision: u64) -> bool {
        self.0.as_ref().is_some_and(|active| {
            Arc::ptr_eq(&active.0, &request.0) && request.0.revision == current_revision
        })
    }
}

impl DirectoryRead {
    pub fn matches(&self, listing: &ReaderListing, revision: u64) -> bool {
        self.0.query == listing.query && self.0.revision == revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_domain::{ArchiveFilter, EntryGroupingPreference::*, ReadFilter, StarredFilter};

    #[test]
    fn accept_only_the_activated_article_and_scope_once() {
        let original = EntryQuery {
            feed_ids: Some(vec![1, 3]),
            search_title: Some(" 树 ".into()),
            archive_filter: ArchiveFilter::ExcludeManual,
            read_filter: ReadFilter::UnreadOnly,
            starred_filter: StarredFilter::StarredOnly,
            ..Default::default()
        };
        let listing = ReaderListing::from_list(Arc::new(original.clone()), Source, 8);
        let mut handoff = ReaderHandoff::default();
        handoff.stage(72, listing.clone());
        let received = handoff.take(72, Some(&[1, 3])).unwrap();
        assert_eq!(received.query(), &original);
        assert_eq!((received.grouping, received.page_size), (Source, 8));
        assert!(handoff.take(72, Some(&[1, 3])).is_none());
        for (id, scope) in [(71, Some(&[1, 3][..])), (72, None), (72, Some(&[])), (72, Some(&[1]))]
        {
            handoff.stage(72, listing.clone());
            assert!(handoff.take(id, scope).is_none());
            assert!(handoff.take(72, Some(&[1, 3])).is_none());
        }
        let single = ReaderListing::from_list(
            Arc::new(EntryQuery { feed_id: Some(2), ..Default::default() }),
            Time,
            0,
        );
        assert_eq!(single.sources(), Some(&[2][..]));
        assert_eq!(single.page_size, 1);
    }

    #[test]
    fn cold_routes_keep_the_source_upper_bound_and_current_archive_policy() {
        let now = OffsetDateTime::UNIX_EPOCH;
        let settings =
            UserSettings { entries_page_size: 7, archive_after_months: 3, ..Default::default() };
        for scope in [None, Some(&[1][..]), Some(&[3, 1]), Some(&[])] {
            let listing = ReaderListing::from_route(scope, &settings, now);
            assert_eq!(listing.sources(), scope);
            assert_eq!(listing.is_empty_scope(), scope == Some(&[]));
            assert!(listing.scope_label().contains("按阅读链接重建"));
            assert_eq!(listing.grouping, Time);
            assert_eq!(listing.page_size, 7);
            assert_eq!(listing.query().read_filter, ReadFilter::All);
            assert_eq!(listing.query().starred_filter, StarredFilter::All);
            assert_eq!(listing.query().search_title, None);
            assert_eq!(listing.query().archive_filter, ArchiveFilter::exclude_archived(now, 3));
        }
    }

    #[test]
    fn coalesce_per_owner_but_reject_other_visits_aba_and_stale_revisions() {
        let scope = |ids| {
            ReaderListing::from_list(
                Arc::new(EntryQuery { feed_ids: Some(ids), ..Default::default() }),
                Source,
                8,
            )
        };
        let (a, b) = (scope(vec![1]), scope(vec![2]));
        let mut reads = DirectoryReads::default();
        let first = reads.begin(&a, 1).unwrap();
        assert!(reads.begin(&a, 1).is_none());
        assert!(!reads.accepts(&first, 2));
        let other = reads.begin(&b, 1).unwrap();
        let current = reads.begin(&a, 1).unwrap();
        assert!(!reads.accepts(&first, 1));
        assert!(!reads.accepts(&other, 1));
        assert!(reads.accepts(&current, 1));
        let mut reopened = DirectoryReads::default();
        let same = reopened.begin(&a, 1).unwrap();
        assert!(!reopened.accepts(&current, 1));
        assert!(!reads.accepts(&same, 1));
        let changed = reads.begin(&a, 2).unwrap();
        assert!(!reads.accepts(&current, 1));
        assert!(reads.accepts(&changed, 2));
        assert!(reads.begin(&scope(vec![]), 2).is_none());
        assert!(!reads.accepts(&changed, 2));
    }
}
