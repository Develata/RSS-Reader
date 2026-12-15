//! Reader actions shared by keyboard and button input.
use super::EntryNavigation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderFlag {
    Read,
    Starred,
}

/// Feed neighbours and unread neighbours are independent, including at the ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderTarget {
    PreviousInFeed,
    NextInFeed,
    PreviousUnread,
    NextUnread,
}

impl ReaderTarget {
    pub fn entry_id(self, navigation: &EntryNavigation) -> Option<i64> {
        match self {
            Self::PreviousInFeed => navigation.previous_feed_entry_id,
            Self::NextInFeed => navigation.next_feed_entry_id,
            Self::PreviousUnread => navigation.previous_unread_entry_id,
            Self::NextUnread => navigation.next_unread_entry_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderAction {
    Navigate(ReaderTarget),
    Toggle(ReaderFlag),
}

impl ReaderAction {
    pub const fn captures_position(self) -> bool {
        matches!(self, Self::Navigate(_))
    }
}

/// Read state changes the visible text but not the toggle's accessible name.
/// The star label stays constant and the host exposes both pressed states.
pub struct ToolbarLabels {
    pub previous_title: &'static str,
    pub next_title: &'static str,
    pub read: &'static str,
    pub read_title: &'static str,
}

impl ToolbarLabels {
    pub const READ_NAME: &'static str = "已读";
    pub const STAR: &'static str = "收藏";

    pub fn new(read: bool, navigation: &EntryNavigation) -> Self {
        let unavailable = "此方向没有未读文章";
        Self {
            previous_title: if ReaderTarget::PreviousUnread.entry_id(navigation).is_some() {
                "上一篇未读文章（K 或 ←）"
            } else {
                unavailable
            },
            next_title: if ReaderTarget::NextUnread.entry_id(navigation).is_some() {
                "下一篇未读文章（J 或 →）"
            } else {
                unavailable
            },
            read: if read { Self::READ_NAME } else { "未读" },
            read_title: if read { "标为未读（M）" } else { "标为已读（M）" },
        }
    }
}

/// Logical key names. Hosts can use this same table to filter synchronous events.
pub const SHORTCUTS: [(&str, ReaderAction); 6] = [
    ("ArrowLeft", ReaderAction::Navigate(ReaderTarget::PreviousUnread)),
    ("k", ReaderAction::Navigate(ReaderTarget::PreviousUnread)),
    ("ArrowRight", ReaderAction::Navigate(ReaderTarget::NextUnread)),
    ("j", ReaderAction::Navigate(ReaderTarget::NextUnread)),
    ("m", ReaderAction::Toggle(ReaderFlag::Read)),
    ("f", ReaderAction::Toggle(ReaderFlag::Starred)),
];

/// Leave system combinations and IME composition untouched before decoding
/// renderer-owned key data. Hosts filter editing contexts, dialogs and repeats.
pub fn resolve_shortcut<'a>(
    modified: bool,
    composing: bool,
    key: impl FnOnce() -> &'a str,
) -> Option<ReaderAction> {
    if modified || composing {
        return None;
    }
    let key = key();
    SHORTCUTS.iter().find_map(|&(bound, action)| {
        (key == bound || (bound.len() == 1 && key.eq_ignore_ascii_case(bound))).then_some(action)
    })
}
