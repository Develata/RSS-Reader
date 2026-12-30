pub(crate) use rssr_domain::EntryGroupingPreference as EntryGroupingMode;
use rssr_domain::{
    EntriesWorkspacePatch, EntriesWorkspaceState, EntryQuery, EntrySummary, FeedSummary,
    UserSettings,
};
use rssr_presentation::article_list::reader_directory::ReaderListing;
use rssr_presentation::{
    article_list::{ListContext, PageSelection, QueryClockTrigger, QueryRevisions},
    article_writes::ArticleWrites,
    browsing_preferences::PreferenceEdits,
    pagination::{FIRST_PAGE_NUMBER, page_range},
};
use std::{ops::Range, sync::Arc};

pub(crate) use rssr_presentation::article_list::PreferencesLoadState;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntriesPageState {
    pub(crate) selection: PageSelection,
    pub(crate) writes: ArticleWrites,
    pub(crate) reload_revision: u64,
    pub(crate) flags_revision: u64,
    pub(crate) bulk_notice: Option<String>,

    /// Snapshots and presenter inputs share the immutable collection. Flag changes copy
    /// its pointer vector only when necessary, then clone only the changed EntrySummary.
    pub(crate) entries: Arc<Vec<Arc<EntrySummary>>>,
    /// Query of the accepted rows, independent of the next filter or feed refresh.
    pub(super) listed_query: Option<Arc<EntryQuery>>,
    /// 被归档筛选排除掉的条目数，由存储层 COUNT 得出。
    pub(crate) archived_count: usize,
    /// 匹配的文章多于列表返回的（`MAX_LISTED_ENTRIES`）。
    pub(crate) entries_truncated: bool,
    pub(crate) feeds: Arc<Vec<FeedSummary>>,
    // A render may still hold either version while a save returns. Copy only on edit.
    pub(crate) browsing: Arc<EntriesWorkspaceState>,
    pub(crate) preference_edits: Arc<PreferenceEdits>,
    pub(crate) archive_after_months: u32,
    pub(crate) entries_page_size: u32,
    pub(crate) current_page: u32,
    pub(crate) entries_loaded: bool,
    pub(crate) status: String,
    pub(crate) status_tone: String,
    pub(crate) preferences_load: PreferencesLoadState,
    /// 是否有列表查询在途（最新一代尚未落地）。
    pub(crate) query_in_flight: bool,
    /// 在途查询被写入作废时递增，页面据此重新发出列表查询（审计 A3）。
    pub(crate) requery_revision: u64,
    /// The status is a write's failure or unknown outcome: a list read does not replace it
    /// (C4b item 2: what is read again only updates what is shown).
    pub(crate) status_kept: bool,
    /// A read of the preferences and subscriptions (the start's or a re-read) is on its way.
    pub(crate) bootstrap_in_flight: bool,
}

impl EntriesPageState {
    pub(crate) fn new() -> Self {
        let settings = UserSettings::default();
        Self {
            selection: PageSelection::default(),
            writes: ArticleWrites::default(),
            reload_revision: 0,
            flags_revision: 0,
            bulk_notice: None,
            entries: Arc::default(),
            archived_count: 0,
            entries_truncated: false,
            feeds: Arc::default(),
            browsing: Default::default(),
            preference_edits: Default::default(),
            archive_after_months: settings.archive_after_months,
            entries_page_size: settings.entries_page_size.max(1),
            current_page: FIRST_PAGE_NUMBER,
            entries_loaded: false,
            listed_query: None,
            status: "正在加载文章列表…".to_string(),
            status_tone: "info".to_string(),
            preferences_load: PreferencesLoadState::Pending,
            query_in_flight: false,
            requery_revision: 0,
            status_kept: false,
            bootstrap_in_flight: false,
        }
    }

    pub(super) fn initialize_workspace(&mut self, workspace: EntriesWorkspaceState) {
        let mut edits = PreferenceEdits::default();
        self.browsing = Arc::new(edits.initialize(workspace));
        self.preference_edits = Arc::new(edits);
    }

    pub(super) fn accept_workspace(&mut self, workspace: EntriesWorkspaceState) {
        self.browsing = Arc::new(Arc::make_mut(&mut self.preference_edits).accept(workspace));
    }

    pub(super) fn edit_workspace(&mut self, patch: EntriesWorkspacePatch) {
        Arc::make_mut(&mut self.preference_edits).edit(Arc::make_mut(&mut self.browsing), patch);
    }

    #[cfg(test)]
    pub(super) fn browsing_mut(&mut self) -> &mut EntriesWorkspaceState {
        Arc::make_mut(&mut self.browsing)
    }

    pub(super) fn query_revisions(&self) -> QueryRevisions {
        QueryRevisions { flags: self.flags_revision, reload: self.reload_revision }
    }

    pub(super) fn list_input(&self, feed_id: Option<i64>) -> ListInput {
        ListInput {
            browsing: self.browsing.clone(),
            feed_id,
            archive_after_months: self.archive_after_months,
            page_size: self.entries_page_size,
            reload_revision: self.reload_revision,
        }
    }

    pub(super) fn reader_listing(&self) -> Option<ReaderListing> {
        self.listed_query.as_ref().map(|query| {
            ReaderListing::from_list(
                Arc::clone(query),
                self.browsing.grouping_mode,
                self.page_size(),
            )
        })
    }

    pub(crate) fn page_size(&self) -> usize {
        self.entries_page_size.max(1) as usize
    }

    pub(super) fn current_page_range(&self) -> Range<usize> {
        page_range(self.current_page, self.page_size(), self.entries.len())
    }

    pub(crate) fn current_page_entries(&self) -> &[Arc<EntrySummary>] {
        &self.entries[self.current_page_range()]
    }

    pub(crate) fn position_key(&self, feed_id: Option<i64>, search: Option<&str>) -> String {
        self.list_input(feed_id).context().position_key(search)
    }
}

/// Only dependencies of the shared list rules. A status, flag or page
/// change should never copy the selected URLs or recompute the source IDs.
#[derive(Clone, PartialEq)]
pub(super) struct ListInput {
    pub(super) browsing: Arc<EntriesWorkspaceState>,
    feed_id: Option<i64>,
    archive_after_months: u32,
    page_size: u32,
    reload_revision: u64,
}

impl ListInput {
    pub(super) fn context(&self) -> ListContext<'_> {
        ListContext {
            workspace: &self.browsing,
            feed_id: self.feed_id,
            archive_after_months: self.archive_after_months,
            page_size: self.page_size,
        }
    }

    pub(super) fn entry_query(
        &self,
        feeds: &[FeedSummary],
        title: Option<String>,
        now: time::OffsetDateTime,
    ) -> EntryQuery {
        self.context().query(feeds, title, now)
    }

    pub(super) fn query_clock_trigger(
        &self,
        title: Option<String>,
        library_revision: u64,
    ) -> QueryClockTrigger {
        self.context().clock_trigger(title, library_revision, self.reload_revision)
    }
}

#[cfg(test)]
mod tests {
    use super::EntriesPageState;
    use rssr_domain::{ReadFilter, StarredFilter};

    /// 查询条件变化时重新采样归档时钟；状态提示、查询结果等普通变化不采样（审计 A4）。
    #[test]
    fn archive_clock_resamples_on_query_changes_only() {
        let state = EntriesPageState::new();
        let base = state.list_input(None).query_clock_trigger(None, 0);

        let mut unrelated = state.clone();
        unrelated.status = "共 3 篇文章。".into();
        unrelated.entries_loaded = true;
        unrelated.current_page = 2;
        unrelated.selection.toggle(1, [1].into_iter(), false);
        assert_eq!(unrelated.list_input(None).query_clock_trigger(None, 0), base);

        let mut changed = Vec::new();
        for edit in [
            (|s: &mut EntriesPageState| s.browsing_mut().read_filter = ReadFilter::UnreadOnly)
                as fn(&mut EntriesPageState),
            |s| s.browsing_mut().starred_filter = StarredFilter::StarredOnly,
            |s| s.browsing_mut().show_archived = !s.browsing.show_archived,
            |s| s.browsing_mut().selected_feed_urls = vec!["https://example.com/feed.xml".into()],
            |s| s.archive_after_months += 1,
            |s| s.reload_revision += 1,
        ] {
            let mut edited = state.clone();
            edit(&mut edited);
            changed.push(edited.list_input(None).query_clock_trigger(None, 0));
        }
        changed.push(state.list_input(Some(1)).query_clock_trigger(None, 0));
        changed.push(state.list_input(None).query_clock_trigger(Some("中文".into()), 0));
        changed.push(state.list_input(None).query_clock_trigger(None, 1));
        for trigger in changed {
            assert_ne!(trigger, base);
        }
    }

    /// No chosen sources means every subscription; chosen sources that are all gone match
    /// nothing, so a bulk mark-read cannot widen to every subscription (B2-D6).
    #[test]
    fn chosen_sources_that_are_gone_match_nothing() {
        let now = time::OffsetDateTime::UNIX_EPOCH;
        let mut state = EntriesPageState::new();
        assert_eq!(state.list_input(None).entry_query(&state.feeds, None, now).feed_ids, None);

        state.feeds = std::sync::Arc::new(vec![rssr_domain::FeedSummary {
            revision: rssr_domain::FeedRevision("fixture".into()),
            id: 7,
            title: "Kept".into(),
            url: "https://example.com/kept.xml".into(),
            unread_count: 0,
            entry_count: 0,
            last_fetched_at: None,
            last_success_at: None,
            fetch_error: None,
        }]);
        state.browsing_mut().selected_feed_urls = vec!["https://example.com/kept.xml".into()];
        assert_eq!(
            state.list_input(None).entry_query(&state.feeds, None, now).feed_ids,
            Some(vec![7])
        );
        state.browsing_mut().selected_feed_urls = vec!["https://example.com/gone.xml".into()];
        assert_eq!(
            state.list_input(None).entry_query(&state.feeds, None, now).feed_ids,
            Some(Vec::new())
        );
        assert_eq!(
            state.list_input(Some(7)).entry_query(&state.feeds, None, now).feed_ids,
            None,
            "a feed page ignores them"
        );
    }
}
