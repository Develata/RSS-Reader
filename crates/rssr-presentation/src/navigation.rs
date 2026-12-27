//! Navigation decisions shared by hosts. Paths, history, focus and device
//! storage stay with the caller.
pub mod back;
pub mod panels;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    Startup,
    Entries,
    Feeds,
    FeedEntries { feed_id: i64 },
    Reader { entry_id: i64 },
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavCommand {
    Home,
    SubmitSearch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    Push(Destination),
    ManualRefresh,
}

impl Destination {
    pub fn is_reader(self) -> bool {
        matches!(self, Self::Reader { .. })
    }

    /// Replace the startup page. The application has already checked whether
    /// the last feed exists. Keep failures for the shell after the replacement.
    pub fn startup<E>(resolved_feed: Result<Option<i64>, E>) -> (Self, Option<E>) {
        match resolved_feed {
            Ok(Some(feed_id)) => (Self::FeedEntries { feed_id }, None),
            Ok(None) => (Self::Entries, None),
            Err(error) => (Self::Entries, Some(error)),
        }
    }

    pub fn action(self, command: NavCommand) -> NavAction {
        match (self, command) {
            (Self::Entries, NavCommand::Home) => NavAction::ManualRefresh,
            _ => NavAction::Push(Self::Entries),
        }
    }

    pub fn home_label(self) -> &'static str {
        match self.action(NavCommand::Home) {
            NavAction::Push(_) => "Read / 首页",
            NavAction::ManualRefresh => "Read / 刷新全部订阅",
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum NavMode {
    #[default]
    Normal,
    Search,
    Collapsed,
}

impl NavMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Search => "search",
            Self::Collapsed => "collapsed",
        }
    }

    pub fn toggle_search(self) -> Self {
        match self {
            Self::Normal => Self::Search,
            Self::Search => Self::Normal,
            Self::Collapsed => Self::Collapsed,
        }
    }

    /// For Escape in the search field. Refocus the search button only on Some.
    pub fn escape(self, modified: bool, composing: bool) -> Option<Self> {
        (self == Self::Search && !modified && !composing).then_some(Self::Normal)
    }

    pub fn toggle_collapsed(self) -> Self {
        match self {
            Self::Normal | Self::Search => Self::Collapsed,
            Self::Collapsed => Self::Normal,
        }
    }
}

/// Stable accessible names and the titles that include refresh feedback.
/// When the home control is hidden, the expand control carries that feedback.
pub struct NavLabels {
    pub home: &'static str,
    pub home_title: String,
    pub toggle: &'static str,
    pub toggle_title: String,
}

impl NavLabels {
    pub fn new(destination: Destination, mode: NavMode, refresh: &str) -> Self {
        let home = destination.home_label();
        let collapsed = mode == NavMode::Collapsed;
        let toggle = if collapsed { "向右展开导航" } else { "向左收起导航" };
        let title = |name: &str, include: bool| {
            if include && !refresh.is_empty() {
                format!("{name}；{refresh}")
            } else {
                name.to_owned()
            }
        };
        Self { home, home_title: title(home, true), toggle, toggle_title: title(toggle, collapsed) }
    }
}

/// Restore synchronously before the first list query. The navigation mode is
/// session-only. An editor replacement must not be triggered by live typing.
#[derive(Default)]
pub struct EntrySearch {
    text: String,
    editor_revision: u64,
}

impl EntrySearch {
    pub fn restore(device_value: Option<String>) -> Self {
        Self { text: device_value.unwrap_or_default(), ..Self::default() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn editor_revision(&self) -> u64 {
        self.editor_revision
    }

    pub fn input(&mut self, text: String) {
        self.text = text;
    }

    /// A filter command replaces even an equal value in the live editor.
    pub fn replace(&mut self, text: String) {
        self.text = text;
        self.editor_revision = self.editor_revision.wrapping_add(1);
    }
}
