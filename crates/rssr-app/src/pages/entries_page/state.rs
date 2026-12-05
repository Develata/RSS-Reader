pub(crate) use rssr_domain::EntryGroupingPreference as EntryGroupingMode;
use rssr_domain::{EntriesWorkspaceState, EntryQuery, EntrySummary, FeedSummary, UserSettings};
use rssr_presentation::{
    article_list::{ListContext, PageSelection, QueryClockTrigger, QueryRevisions},
    pagination::{FIRST_PAGE_NUMBER, page_range},
};
use std::{collections::BTreeSet, ops::Range, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum PreferencesLoadState {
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
    pub(crate) fn can_load_entries(&self) -> bool {
        !matches!(self, Self::Pending)
    }

    pub(crate) fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EntriesPageState {
    pub(crate) selection: PageSelection,
    pub(crate) pending_entry_writes: Arc<BTreeSet<i64>>,
    pub(crate) bulk_busy: bool,
    pub(crate) bulk_writing: bool,
    pub(crate) bulk_generation: u64,
    pub(crate) reload_revision: u64,
    pub(crate) flags_revision: u64,
    pub(crate) bulk_notice: Option<String>,

    /// Snapshots and presenter inputs share the immutable collection. Flag changes copy
    /// its pointer vector only when necessary, then clone only the changed EntrySummary.
    pub(crate) entries: Arc<Vec<Arc<EntrySummary>>>,
    /// 被归档筛选排除掉的条目数，由存储层 COUNT 得出。
    pub(crate) archived_count: usize,
    /// 匹配的文章多于列表返回的（`MAX_LISTED_ENTRIES`）。
    pub(crate) entries_truncated: bool,
    pub(crate) feeds: Arc<Vec<FeedSummary>>,
    pub(crate) browsing: EntriesWorkspaceState,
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
    /// Last committed snapshot observed by a read or write. Unknown after a lost receipt.
    pub(crate) stored_workspace: Option<EntriesWorkspaceState>,
    /// The status is a write's failure or unknown outcome: a list read does not replace it
    /// (C4b item 2: what is read again only updates what is shown).
    pub(crate) status_kept: bool,
    /// A read of the preferences and subscriptions (the start's or a re-read) is on its way.
    pub(crate) bootstrap_in_flight: bool,
    /// A save of the browsing preferences is on its way: saves go one at a time.
    pub(crate) workspace_saving: bool,
    /// Explicit local choices not yet confirmed by a library snapshot.
    pub(crate) workspace_edits: rssr_domain::EntriesWorkspacePatch,
}

impl EntriesPageState {
    pub(crate) fn new() -> Self {
        let settings = UserSettings::default();
        let workspace = EntriesWorkspaceState::default();
        Self {
            selection: PageSelection::default(),
            pending_entry_writes: Arc::default(),
            bulk_busy: false,
            bulk_writing: false,
            bulk_generation: 0,
            reload_revision: 0,
            flags_revision: 0,
            bulk_notice: None,
            entries: Arc::default(),
            archived_count: 0,
            entries_truncated: false,
            feeds: Arc::default(),
            browsing: workspace,
            archive_after_months: settings.archive_after_months,
            entries_page_size: settings.entries_page_size.max(1),
            current_page: FIRST_PAGE_NUMBER,
            entries_loaded: false,
            status: "正在加载文章列表…".to_string(),
            status_tone: "info".to_string(),
            preferences_load: PreferencesLoadState::Pending,
            query_in_flight: false,
            requery_revision: 0,
            stored_workspace: None,
            status_kept: false,
            bootstrap_in_flight: false,
            workspace_saving: false,
            workspace_edits: Default::default(),
        }
    }

    pub(super) fn accept_workspace(&mut self, workspace: EntriesWorkspaceState) {
        let shown = super::preferences_policy::reconcile(&workspace, &mut self.workspace_edits);
        self.browsing = shown;
        self.stored_workspace = Some(workspace);
    }

    pub(super) fn query_revisions(&self) -> QueryRevisions {
        QueryRevisions { flags: self.flags_revision, reload: self.reload_revision }
    }

    pub(super) fn list_context(&self, feed_id: Option<i64>) -> ListContext<'_> {
        ListContext {
            workspace: &self.browsing,
            feed_id,
            archive_after_months: self.archive_after_months,
            page_size: self.entries_page_size,
        }
    }

    pub(crate) fn entry_query(
        &self,
        feed_id: Option<i64>,
        title: Option<String>,
        now: time::OffsetDateTime,
    ) -> EntryQuery {
        self.list_context(feed_id).query(&self.feeds, title, now)
    }

    pub(crate) fn query_clock_trigger(
        &self,
        feed_id: Option<i64>,
        title: Option<String>,
        library_revision: u64,
    ) -> QueryClockTrigger {
        self.list_context(feed_id).clock_trigger(title, library_revision, self.reload_revision)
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
        self.list_context(feed_id).position_key(search)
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
        let base = state.query_clock_trigger(None, None, 0);

        let mut unrelated = state.clone();
        unrelated.status = "共 3 篇文章。".into();
        unrelated.entries_loaded = true;
        unrelated.current_page = 2;
        unrelated.selection.toggle(1, [1].into_iter(), false);
        assert_eq!(unrelated.query_clock_trigger(None, None, 0), base);

        let mut changed = Vec::new();
        for edit in [
            (|s: &mut EntriesPageState| s.browsing.read_filter = ReadFilter::UnreadOnly)
                as fn(&mut EntriesPageState),
            |s| s.browsing.starred_filter = StarredFilter::StarredOnly,
            |s| s.browsing.show_archived = !s.browsing.show_archived,
            |s| s.browsing.selected_feed_urls = vec!["https://example.com/feed.xml".into()],
            |s| s.archive_after_months += 1,
            |s| s.reload_revision += 1,
        ] {
            let mut edited = state.clone();
            edit(&mut edited);
            changed.push(edited.query_clock_trigger(None, None, 0));
        }
        changed.push(state.query_clock_trigger(Some(1), None, 0));
        changed.push(state.query_clock_trigger(None, Some("中文".into()), 0));
        changed.push(state.query_clock_trigger(None, None, 1));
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
        assert_eq!(state.entry_query(None, None, now).feed_ids, None);

        state.feeds = std::sync::Arc::new(vec![rssr_domain::FeedSummary {
            id: 7,
            title: "Kept".into(),
            url: "https://example.com/kept.xml".into(),
            unread_count: 0,
            entry_count: 0,
            last_fetched_at: None,
            last_success_at: None,
            fetch_error: None,
        }]);
        state.browsing.selected_feed_urls = vec!["https://example.com/kept.xml".into()];
        assert_eq!(state.entry_query(None, None, now).feed_ids, Some(vec![7]));
        state.browsing.selected_feed_urls = vec!["https://example.com/gone.xml".into()];
        assert_eq!(state.entry_query(None, None, now).feed_ids, Some(Vec::new()));
        assert_eq!(
            state.entry_query(Some(7), None, now).feed_ids,
            None,
            "a feed page ignores them"
        );
    }
}
