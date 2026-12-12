use rssr_domain::EntryNavigation as ReaderNavigation;
use std::sync::Arc;

pub(crate) use rssr_presentation::reader::ReaderFlag;
use rssr_presentation::reader::{ReaderLoad, ReaderMetadata, ReaderVisit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReaderPageLoadedContent {
    pub(crate) title: String,
    pub(crate) body_text: String,
    pub(crate) body_html: Option<String>,
    pub(crate) source: String,
    pub(crate) author: Option<String>,
    pub(crate) original_url: Option<String>,
    pub(crate) published_at: String,
    pub(crate) navigation_state: ReaderNavigation,
    pub(crate) is_read: bool,
    pub(crate) is_starred: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReaderPageState {
    pub(crate) content_loaded: bool,
    /// 当前页面代表哪篇文章。异步加载结果回来时用它判断是否已经过期。
    pub(crate) current_entry_id: i64,
    pub(crate) metadata: ReaderMetadata,
    // 阅读器按引用呈现正文，标记和只读重读不替换这块内容。
    pub(crate) body_text: Arc<str>,
    pub(crate) body_html: Option<Arc<str>>,
    pub(crate) navigation_state: ReaderNavigation,
    pub(crate) is_read: bool,
    pub(crate) is_starred: bool,
    /// 每次加载递增：A → B → A 后，第一次 A 的结果也必须视为过期。
    pub(crate) load_generation: u64,
    pub(crate) read_write_pending: bool,
    pub(crate) starred_write_pending: bool,
    /// Bumped by every read-only refresh issued and every flag change the page applies: an
    /// earlier refresh's answer is dropped, since it may have read before the later one or before
    /// the write (C4b item 2; review C4B-B-01).
    pub(crate) reread_generation: u64,
    /// A read-only refresh was asked for while the entry's load was on its way: it follows the
    /// load (review C4B-B-R3-03).
    pub(crate) reread_wanted: bool,
    pub(crate) asset_localization_requested: bool,
    pub(crate) status: String,
    pub(crate) status_tone: String,
    /// Only read feedback expires on a successful reread; write outcomes must remain visible.
    pub(super) status_from_reread: bool,
    pub(crate) error: Option<String>,
    /// The tone `error` is shown with: a missing entry or a failure is an error, an unknown
    /// outcome is not (review C4B-A-R5-01).
    pub(crate) error_tone: &'static str,
}

impl ReaderPageState {
    pub(super) fn visit(&self) -> ReaderVisit {
        ReaderVisit { entry_id: self.current_entry_id, generation: self.load_generation }
    }

    pub(super) fn load(&self, entry_id: i64) -> ReaderLoad {
        ReaderLoad::for_entry(
            entry_id,
            self.current_entry_id,
            self.content_loaded,
            self.error.is_some(),
        )
    }

    pub(crate) fn load_state(&self, entry_id: i64) -> &'static str {
        match self.load(entry_id) {
            ReaderLoad::Loaded => "loaded",
            ReaderLoad::Failed => "error",
            ReaderLoad::Loading | ReaderLoad::OtherEntry => "pending",
        }
    }

    pub(crate) fn new() -> Self {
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
            reread_wanted: false,
            asset_localization_requested: false,
            status: String::new(),
            status_tone: "info".to_string(),
            status_from_reread: false,
            error: None,
            error_tone: "error",
        }
    }

    pub(crate) fn ready(&self, entry_id: i64) -> bool {
        self.load(entry_id) == ReaderLoad::Loaded
    }

    pub(crate) fn flag_write_pending(&self, flag: ReaderFlag) -> bool {
        match flag {
            ReaderFlag::Read => self.read_write_pending,
            ReaderFlag::Starred => self.starred_write_pending,
        }
    }

    pub(crate) fn can_write_flag(&self, entry_id: i64, flag: ReaderFlag) -> bool {
        self.toggle_value(entry_id, flag).is_some()
    }

    pub(super) fn toggle_value(&self, entry_id: i64, flag: ReaderFlag) -> Option<bool> {
        let shown = match flag {
            ReaderFlag::Read => self.is_read,
            ReaderFlag::Starred => self.is_starred,
        };
        self.load(entry_id).toggle_value(shown, self.flag_write_pending(flag))
    }

    pub(super) fn set_flag_write_pending(&mut self, flag: ReaderFlag, pending: bool) {
        match flag {
            ReaderFlag::Read => self.read_write_pending = pending,
            ReaderFlag::Starred => self.starred_write_pending = pending,
        }
    }

    pub(super) fn clear_reread_status(&mut self) {
        if self.status_from_reread {
            self.status.clear();
            self.status_tone = "info".to_string();
            self.status_from_reread = false;
        }
    }

    /// 开始加载 `entry_id`。
    ///
    /// 同一篇的显式重载保留提示，切换文章时清空提示。
    pub(crate) fn begin_loading(&mut self, entry_id: i64) {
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

#[cfg(test)]
mod tests {
    use super::ReaderPageState;

    #[test]
    fn starting_a_visit_also_clears_the_previous_article_header() {
        use rssr_presentation::reader::ReaderMetadata;
        let mut state = ReaderPageState::new();
        for id in [1, 1, 2] {
            state.metadata = ReaderMetadata {
                title: "Story".into(),
                source: "Feed".into(),
                author: Some("Author".into()),
                original_url: Some("https://example.invalid/story".into()),
                published_at: "2026-09-02 12:00 UTC".into(),
            };
            state.begin_loading(id);
            assert_eq!(state.metadata, ReaderMetadata::loading());
        }
    }

    #[test]
    fn load_state_tracks_current_content_and_clears_failure_on_retry() {
        let mut state = ReaderPageState::new();
        assert_eq!(state.load_state(1), "pending");
        state.begin_loading(1);
        assert_eq!(state.load_state(1), "pending");
        state.content_loaded = true;
        assert_eq!(state.load_state(1), "loaded");
        assert_eq!(state.load_state(2), "pending");

        state.error = Some("load failed".into());
        assert_eq!(state.load_state(1), "error");
        assert_eq!(state.load_state(2), "pending");
        state.begin_loading(1);
        assert_eq!(state.load_state(1), "pending");
        state.content_loaded = true;
        assert_eq!(state.load_state(1), "loaded");
    }
}
