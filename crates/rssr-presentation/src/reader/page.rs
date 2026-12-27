//! A visit's sole snapshot. The host keeps its lifetime and may borrow the
//! metadata and body directly. Snapshot clones share the same body storage.
use super::{ReaderFlag, ReaderLoad, ReaderMetadata, ReaderVisit};
use crate::article_list::reader_directory::ListingChanges;
use rssr_domain::EntryNavigation as ReaderNavigation;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderPageState {
    pub content_loaded: bool,
    /// 当前页面代表哪篇文章。异步加载结果回来时用它判断是否已经过期。
    pub current_entry_id: i64,
    pub metadata: ReaderMetadata,
    // 阅读器按引用呈现正文，标记和只读重读不替换这块内容。
    pub body_text: Arc<str>,
    pub body_html: Option<Arc<str>>,
    pub navigation_state: ReaderNavigation,
    pub is_read: bool,
    pub is_starred: bool,
    /// 每次加载递增：A → B → A 后，第一次 A 的结果也必须视为过期。
    pub load_generation: u64,
    read_write_pending: bool,
    starred_write_pending: bool,
    /// Bumped by every read-only refresh issued and every flag change the page applies: an
    /// earlier refresh's answer is dropped, since it may have read before the later one or before
    /// the write (C4b item 2; review C4B-B-01).
    pub reread_generation: u64,
    pub directory_changes: ListingChanges,
    /// A read-only refresh was asked for while the entry's load was on its way: it follows the
    /// load (review C4B-B-R3-03).
    pub reread_wanted: bool,
    pub asset_localization_requested: bool,
    pub status: String,
    pub status_tone: String,
    /// Only read feedback expires on a successful reread; write outcomes must remain visible.
    pub(crate) status_from_reread: bool,
    pub error: Option<String>,
    /// The tone `error` is shown with: a missing entry or a failure is an error, an unknown
    /// outcome is not (review C4B-A-R5-01).
    pub error_tone: &'static str,
}

impl ReaderPageState {
    pub fn visit(&self) -> ReaderVisit {
        ReaderVisit { entry_id: self.current_entry_id, generation: self.load_generation }
    }

    pub fn load(&self, entry_id: i64) -> ReaderLoad {
        ReaderLoad::for_entry(
            entry_id,
            self.current_entry_id,
            self.content_loaded,
            self.error.is_some(),
        )
    }

    pub fn load_state(&self, entry_id: i64) -> &'static str {
        match self.load(entry_id) {
            ReaderLoad::Loaded => "loaded",
            ReaderLoad::Failed => "error",
            ReaderLoad::Loading | ReaderLoad::OtherEntry => "pending",
        }
    }

    pub fn new() -> Self {
        Self {
            content_loaded: false,
            current_entry_id: 0,
            metadata: ReaderMetadata::loading(),
            body_text: Arc::from(""),
            body_html: None,
            navigation_state: ReaderNavigation::default(),
            is_read: false,
            is_starred: false,
            load_generation: 0,
            read_write_pending: false,
            starred_write_pending: false,
            reread_generation: 0,
            directory_changes: ListingChanges::default(),
            reread_wanted: false,
            asset_localization_requested: false,
            status: String::new(),
            status_tone: "info".to_string(),
            status_from_reread: false,
            error: None,
            error_tone: "error",
        }
    }

    pub fn ready(&self, entry_id: i64) -> bool {
        self.load(entry_id) == ReaderLoad::Loaded
    }

    pub fn flag_write_pending(&self, flag: ReaderFlag) -> bool {
        match flag {
            ReaderFlag::Read => self.read_write_pending,
            ReaderFlag::Starred => self.starred_write_pending,
        }
    }

    pub fn can_write_flag(&self, entry_id: i64, flag: ReaderFlag) -> bool {
        self.toggle_value(entry_id, flag).is_some()
    }

    pub fn toggle_value(&self, entry_id: i64, flag: ReaderFlag) -> Option<bool> {
        let shown = match flag {
            ReaderFlag::Read => self.is_read,
            ReaderFlag::Starred => self.is_starred,
        };
        self.load(entry_id).toggle_value(shown, self.flag_write_pending(flag))
    }

    pub(crate) fn set_flag_write_pending(&mut self, flag: ReaderFlag, pending: bool) {
        match flag {
            ReaderFlag::Read => self.read_write_pending = pending,
            ReaderFlag::Starred => self.starred_write_pending = pending,
        }
    }

    pub(crate) fn clear_reread_status(&mut self) {
        if self.status_from_reread {
            self.status.clear();
            self.status_tone = "info".to_string();
            self.status_from_reread = false;
        }
    }

    /// 开始加载 `entry_id`。
    ///
    /// 同一篇的显式重载保留提示，切换文章时清空提示。
    pub fn begin_loading(&mut self, entry_id: i64) {
        self.content_loaded = false;
        let switched_entry = self.current_entry_id != entry_id;
        self.current_entry_id = entry_id;
        self.load_generation = self.load_generation.wrapping_add(1);
        self.read_write_pending = false;
        self.starred_write_pending = false;
        if switched_entry {
            self.status.clear();
            self.status_tone = "info".to_string();
            self.status_from_reread = false;
        }
        self.metadata = ReaderMetadata::loading();
        self.body_text = Arc::from("");
        self.body_html = None;
        self.navigation_state = ReaderNavigation::default();
        self.is_read = false;
        self.is_starred = false;
        self.asset_localization_requested = false;
        self.error = None;
        // A new load reads everything a pending refresh would.
        self.reread_wanted = false;
    }
}

impl Default for ReaderPageState {
    fn default() -> Self {
        Self::new()
    }
}
