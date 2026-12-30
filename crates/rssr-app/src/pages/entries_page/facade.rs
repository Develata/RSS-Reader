use rssr_domain::EntriesWorkspacePatch;
use rssr_presentation::article_list::labels;
use rssr_presentation::article_list::reader_directory::ReaderListing;
use rssr_presentation::{article_list::FilterAction, article_writes::EntryWriteAvailability};
use std::sync::Arc;

use crate::ui::AppShellState;
use rssr_domain::{EntrySummary, FeedSummary, ReadFilter, StarredFilter};

use super::{
    groups::{EntryCardRef, EntryGroupNavItem, EntryMonthGroup, EntrySourceGroup},
    intent::EntriesPageIntent,
    presenter::EntriesPagePresenter,
    session::EntriesPageSession,
    state::{EntriesPageState, EntryGroupingMode},
};

// snapshot/presenter 以 Arc 持有：facade 克隆必须保持 O(1)，防止再次出现
// 按卡片深拷贝全量文章列表导致的内存放大。
#[derive(Clone)]
pub(crate) struct EntriesPageFacade {
    ui: AppShellState,
    session: EntriesPageSession,
    snapshot: Arc<EntriesPageState>,
    reader_sources: Option<crate::router::ReaderSources>,
    presenter: Arc<EntriesPagePresenter>,
    sources: Arc<Vec<FeedSummary>>,
    selected_urls: Arc<Vec<String>>,
}

impl EntriesPageFacade {
    pub(super) fn selection_mode(&self) -> bool {
        self.snapshot.selection.in_mode()
    }

    pub(crate) fn selected_count(&self) -> usize {
        self.snapshot.selection.ids().len()
    }
    pub(crate) fn is_selected(&self, id: i64) -> bool {
        self.snapshot.selection.ids().contains(&id)
    }
    pub(crate) fn page_selection_state(&self) -> &'static str {
        self.snapshot.selection.state(self.snapshot.current_page_entries().len()).aria_checked()
    }
    pub(crate) fn position_key(&self) -> String {
        self.snapshot.position_key(self.session.feed_id(), Some(&self.ui.entry_search()))
    }

    pub(crate) fn positions_ready(&self) -> bool {
        self.snapshot.entries_loaded
            && self.snapshot.current_page == self.presenter.directory_page.current_page
    }

    pub(crate) fn bulk_busy(&self) -> bool {
        self.snapshot.writes.batch_busy()
    }
    pub(super) fn entry_write_availability(&self, id: i64) -> EntryWriteAvailability {
        self.snapshot.writes.availability(id)
    }
    pub(super) fn can_apply_selection(&self) -> bool {
        self.snapshot.writes.can_start_batch(self.snapshot.selection.ids())
    }
    /// presenter 由调用方通过 `use_memo` 缓存后传入：它是 state 的纯函数，没必要每次重绘
    /// 都重建一遍分组树。
    pub(crate) fn new(
        ui: AppShellState,
        session: EntriesPageSession,
        snapshot: Arc<EntriesPageState>,
        presenter: Arc<EntriesPagePresenter>,
        sources: Arc<Vec<FeedSummary>>,
        selected_urls: Arc<Vec<String>>,
    ) -> Self {
        let reader_sources = snapshot.reader_listing().and_then(|listing| {
            listing.sources().map(|ids| crate::router::ReaderSources(Arc::from(ids)))
        });
        Self { ui, session, snapshot, presenter, reader_sources, sources, selected_urls }
    }

    pub(super) fn reader_link(&self, id: i64) -> (crate::router::AppRoute, Option<ReaderListing>) {
        (
            crate::router::AppRoute::reader(id, self.reader_sources.clone()),
            self.snapshot.reader_listing(),
        )
    }

    pub(crate) fn clear_filters(&self) {
        self.apply_filter(FilterAction::Clear);
    }

    fn apply_filter(&self, action: FilterAction) {
        let edit = action.edit();
        if let Some(search) = edit.search_title {
            self.ui.set_entry_search(search);
        }
        self.session.dispatch(EntriesPageIntent::EditWorkspace(edit.workspace));
    }

    pub(crate) fn grouping_mode(&self) -> EntryGroupingMode {
        self.snapshot.browsing.grouping_mode
    }

    pub(crate) fn show_archived(&self) -> bool {
        self.snapshot.browsing.show_archived
    }

    pub(crate) fn read_filter(&self) -> ReadFilter {
        self.snapshot.browsing.read_filter
    }

    pub(crate) fn starred_filter(&self) -> StarredFilter {
        self.snapshot.browsing.starred_filter
    }

    pub(super) fn selected_feed_urls(&self) -> Arc<Vec<String>> {
        self.selected_urls.clone()
    }

    pub(crate) fn status_message(&self) -> &str {
        &self.snapshot.status
    }

    pub(crate) fn status_tone(&self) -> &str {
        &self.snapshot.status_tone
    }

    pub(crate) fn entries_is_empty(&self) -> bool {
        self.snapshot.entries.is_empty()
    }

    pub(crate) fn entries_loaded(&self) -> bool {
        self.snapshot.entries_loaded
    }

    pub(crate) fn visible_entries_is_empty(&self) -> bool {
        self.presenter.visible_entries_len == 0
    }

    pub(crate) fn visible_entries_len(&self) -> usize {
        self.presenter.visible_entries_len
    }

    /// 按分组树里的引用解析条目。卡片的 `title` / `is_read` / `is_starred` 一律走这里
    /// 从最新 snapshot 取，因此分组树不必为标记切换重建。
    ///
    /// 正常情况下 `card.index` 直接命中：投影相等（presenter memo 因此复用旧树）就意味着
    /// 条目数量与每个下标处的条目都没变，见 `GroupingEntries` 的 `PartialEq`。
    ///
    /// 但下标只是**快路径**，`card.id` 才是判据。分组树取自 memo 缓存，而它要跟上一次状态写入
    /// 需要两跳，两跳的保证强度不同（已核对 dioxus 0.7.9 源码）：
    ///
    /// 1. **状态信号 → 投影 memo**：靠调度器次序。写入只把投影 memo 的 `dirty` 置真并唤醒它的
    ///    重算任务，`dirty` 不会自己传到 presenter memo 上。`dioxus-core/src/scheduler.rs:203-222`
    ///    在脏 scope 与脏 task 的 `ScopeOrder` 相等时让 `Work::PollTask` 胜出，因此投影 memo
    ///    先重算、写回自己的信号，presenter memo 才被标脏。**这一跳依赖调度器内部次序。**
    /// 2. **投影 memo → presenter memo**：无条件成立。`dioxus-signals/src/memo.rs:166-196`
    ///    在读取时 `swap` 掉 `dirty` 并就地同步重算，所以第 1 跳标脏后，这里读到的一定是新值。
    ///    注意反过来不成立：**没被标脏的 memo 直接返回缓存值，不会去看上游**（同处 else 分支），
    ///    所以第 2 跳救不了第 1 跳。
    ///
    /// 于是第 1 跳一旦在某个路径上不成立，只按下标解析就会把**另一篇文章**渲染到这个位置上
    /// （连 `key` 也会跟着错）。校验 id 之后，最坏情况退化成「这张卡片这一帧没渲染」，
    /// 下一帧投影追上后自然恢复。这就是这里不省这次整数比较的原因。
    pub(crate) fn entry_at(&self, card: EntryCardRef) -> Option<Arc<EntrySummary>> {
        card.resolve(&self.snapshot.entries).cloned()
    }

    pub(crate) fn session(&self) -> EntriesPageSession {
        self.session
    }

    pub(crate) fn archived_entry_count(&self) -> usize {
        self.presenter.archived_count
    }

    pub(crate) fn current_page(&self) -> u32 {
        self.presenter.directory_page.current_page
    }

    pub(crate) fn total_pages(&self) -> u32 {
        self.presenter.total_pages
    }

    pub(crate) fn page_start(&self) -> usize {
        self.presenter.directory_page.page_start
    }

    pub(crate) fn page_end(&self) -> usize {
        self.presenter.directory_page.page_end
    }

    pub(crate) fn can_go_previous_page(&self) -> bool {
        self.current_page() > 1
    }

    pub(crate) fn can_go_next_page(&self) -> bool {
        self.current_page() < self.total_pages()
    }

    pub(super) fn directory_model(&self) -> super::directory::DirectoryModel {
        super::directory::DirectoryModel::new(
            Arc::clone(&self.presenter.directory_page),
            Arc::clone(&self.snapshot.entries),
        )
    }

    pub(crate) fn entries_truncated(&self) -> bool {
        self.presenter.truncated
    }
    pub(crate) fn truncated_entries_message(&self) -> String {
        labels::truncated_message(rssr_application::MAX_LISTED_ENTRIES)
    }

    pub(super) fn source_filter_options(&self) -> Arc<Vec<FeedSummary>> {
        self.sources.clone()
    }

    pub(crate) fn group_nav_items(&self) -> &[EntryGroupNavItem] {
        &self.presenter.directory_page.directory.nav_items
    }

    pub(crate) fn time_grouped_entries(&self) -> &[EntryMonthGroup] {
        &self.presenter.time_grouped_entries
    }

    pub(crate) fn source_grouped_entries(&self) -> &[EntrySourceGroup] {
        &self.presenter.source_grouped_entries
    }

    pub(crate) fn set_grouping_mode(&self, mode: EntryGroupingMode) {
        self.session.dispatch(EntriesPageIntent::EditWorkspace(EntriesWorkspacePatch {
            grouping_mode: Some(mode),
            ..Default::default()
        }));
    }

    pub(crate) fn set_show_archived(&self, value: bool) {
        self.session.dispatch(EntriesPageIntent::EditWorkspace(EntriesWorkspacePatch {
            show_archived: Some(value),
            ..Default::default()
        }));
    }

    pub(crate) fn toggle_read_filter(&self, option: ReadFilter) {
        self.apply_filter(FilterAction::ToggleRead { displayed: self.read_filter(), option });
    }

    pub(crate) fn toggle_starred_filter(&self, option: StarredFilter) {
        self.apply_filter(FilterAction::ToggleStarred { displayed: self.starred_filter(), option });
    }

    pub(crate) fn set_selected_feed_urls(&self, value: Vec<String>) {
        self.session.dispatch(EntriesPageIntent::EditWorkspace(EntriesWorkspacePatch {
            selected_feed_urls: Some(value),
            ..Default::default()
        }));
    }

    pub(crate) fn go_to_previous_page(&self) {
        self.session.dispatch(EntriesPageIntent::GoToPreviousPage);
        super::browser_interactions::scroll_to_page_start();
    }

    pub(crate) fn go_to_next_page(&self) {
        self.session.dispatch(EntriesPageIntent::GoToNextPage);
        super::browser_interactions::scroll_to_page_start();
    }
}
