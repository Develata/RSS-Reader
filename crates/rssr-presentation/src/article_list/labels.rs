//! List text is derived from the current snapshot, never from the cached tree.
use crate::article_writes::EntryWriteAvailability;
use crate::datetime::format_date;
use rssr_domain::EntrySummary;

/// Button names describe the next action. The host exposes the current flags
/// separately as pressed states and supplies its own icons.
pub struct CardLabels {
    pub select: String,
    pub read: &'static str,
    pub star: &'static str,
    pub date: Option<String>,
    pub disabled: bool,
    pub busy: bool,
}

impl CardLabels {
    pub fn for_entry(entry: &EntrySummary, availability: EntryWriteAvailability) -> Self {
        Self {
            select: format!("选择文章：{}", entry.title),
            read: if entry.is_read { "标为未读" } else { "标为已读" },
            star: if entry.is_starred { "取消收藏" } else { "收藏文章" },
            date: format_date(entry.published_at),
            disabled: availability != EntryWriteAvailability::Ready,
            busy: availability == EntryWriteAvailability::Pending,
        }
    }
}

/// Renderers may split the existing caption without parsing translated text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountLabel {
    pub prefix: &'static str,
    pub value: usize,
    pub suffix: &'static str,
}

impl CountLabel {
    pub fn list(selected: usize, visible: usize) -> Self {
        if selected > 0 {
            Self::selected(selected)
        } else {
            Self { prefix: "", value: visible, suffix: " 篇" }
        }
    }

    pub fn selected(value: usize) -> Self {
        Self { prefix: "已选 ", value, suffix: "" }
    }

    pub fn sources(applied: usize) -> Option<Self> {
        (applied > 0).then_some(Self { suffix: " 个", ..Self::selected(applied) })
    }

    pub fn group(value: usize) -> Self {
        Self { prefix: "", value, suffix: " 篇文章" }
    }

    pub fn archived(value: usize) -> Self {
        Self {
            prefix: "当前已归档 ", value, suffix: " 篇文章，可打开“显示已归档文章”查看。"
        }
    }
}

impl std::fmt::Display for CountLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}{}", self.prefix, self.value, self.suffix)
    }
}

pub fn count_label(selected: usize, visible: usize) -> String {
    CountLabel::list(selected, visible).to_string()
}

/// The open source dialog shows zero explicitly, even when the list shows the page size.
pub fn selected_count_label(selected: usize) -> String {
    CountLabel::selected(selected).to_string()
}

/// The applied filters and the open dialog's draft have separate counts.
pub fn source_caption(applied: usize) -> String {
    CountLabel::sources(applied).map_or_else(|| "全部来源".to_owned(), |parts| parts.to_string())
}

pub fn source_filter_name(caption: &str) -> String {
    format!("筛选来源：{caption}")
}

pub fn unread_description(count: u64) -> String {
    format!("未读 {count} 篇")
}

pub fn page_summary(start: usize, end: usize, total: usize) -> String {
    format!("第 {start}-{end} 篇，共 {total} 篇")
}

pub fn truncated_message(limit: u32) -> String {
    format!("只显示最新的 {limit} 篇文章，请用筛选或搜索缩小范围。")
}

pub fn archived_message(count: usize) -> String {
    CountLabel::archived(count).to_string()
}

/// The host still announces ordinary list results once content is visible.
pub fn announcement_only(loaded: bool, tone: &str) -> bool {
    loaded && tone == "info"
}

pub fn loaded_status<'a>(count: usize, unavailable: Option<(&str, &'a str)>) -> (String, &'a str) {
    match unavailable {
        Some((message, tone)) => {
            (format!("{message}；文章偏好暂不保存，共 {count} 篇文章。"), tone)
        }
        None => (format!("共 {count} 篇文章。"), "info"),
    }
}
