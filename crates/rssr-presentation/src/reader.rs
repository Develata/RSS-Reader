//! Synchronous Reader presentation. Hosts own the visit, rendering and notifications.
//! Enable `reader-html` to select a body through the existing HTML pipeline.

mod actions;
mod controls;
mod image;
mod metadata;
#[cfg(feature = "command-types")]
mod page;
mod visit;
pub use actions::{
    ReaderAction, ReaderFlag, ReaderTarget, SHORTCUTS, ToolbarLabels, resolve_shortcut,
};
pub use controls::{Bars, ControlsEffect, ReadingControls};
pub use image::{ImageViewerState, ReaderImage};
pub use metadata::ReaderMetadata;
#[cfg(feature = "command-types")]
pub use page::ReaderPageState;
pub use rssr_domain::EntryNavigation;
pub use visit::{FlagWriteDelivery, ReaderLoad, ReaderVisit, RereadPlan};

#[cfg(feature = "reader-html")]
mod body;
#[cfg(feature = "reader-html")]
pub use body::{ReaderBody, select_reader_body};

/// Text and its existing style token travel together, including an unknown outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderMessage<'a> {
    pub text: &'a str,
    pub tone: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReaderStatus<'a> {
    pub message: ReaderMessage<'a>,
    /// A load error takes the place of the body and in-article navigation.
    pub show_content: bool,
}

impl<'a> ReaderStatus<'a> {
    /// A live region can stay mounted even when there is nothing to announce.
    pub fn announcement(self) -> Option<&'a str> {
        (!self.message.text.trim().is_empty()).then_some(self.message.text)
    }

    /// Ordinary results are only announced. Failures and uncertain outcomes
    /// also need an on-screen explanation.
    pub fn visible(self) -> bool {
        self.announcement().is_some()
            && (!self.show_content || matches!(self.message.tone, "error" | "unknown"))
    }
}

/// Prefer the load error, retaining its own tone. Other feedback, including a
/// failed reread, leaves the current article readable.
///
/// ```
/// use rssr_presentation::reader::{ReaderMessage, reader_status};
/// let saved = ReaderMessage { text: "已收藏当前文章。", tone: "info" };
/// let status = reader_status(None, saved);
/// assert_eq!(status.announcement(), Some(saved.text));
/// assert!(!status.visible());
/// assert!(status.show_content);
/// ```
pub fn reader_status<'a>(
    load_error: Option<ReaderMessage<'a>>,
    status: ReaderMessage<'a>,
) -> ReaderStatus<'a> {
    ReaderStatus { message: load_error.unwrap_or(status), show_content: load_error.is_none() }
}

#[cfg(test)]
mod tests {
    use super::{ReaderMessage, reader_status};

    #[test]
    fn ordinary_status_is_announced_and_only_failures_and_unknowns_are_also_visible() {
        for (tone, shown) in
            [("info", false), ("success", false), ("error", true), ("unknown", true)]
        {
            let input = ReaderMessage { text: " 消息 ", tone };
            let status = reader_status(None, input);
            assert_eq!(status.message, input);
            assert_eq!(status.announcement(), Some(input.text));
            assert_eq!(status.visible(), shown);
            assert!(status.show_content);
        }
    }

    #[test]
    fn load_error_wins_with_its_own_tone_and_suppresses_the_content() {
        let stale = ReaderMessage { text: "之前的操作", tone: "info" };
        for tone in ["error", "unknown"] {
            let error = ReaderMessage { text: "读取文章", tone };
            let status = reader_status(Some(error), stale);
            assert_eq!(status.message, error);
            assert_eq!(status.announcement(), Some(error.text));
            assert!(status.visible());
            assert!(!status.show_content);
        }
    }

    #[test]
    fn blank_messages_are_silent_even_when_a_load_error_hides_the_body() {
        let blank = ReaderMessage { text: " \n", tone: "unknown" };
        for error in [None, Some(blank)] {
            let status = reader_status(error, blank);
            assert_eq!(status.announcement(), None);
            assert!(!status.visible());
            assert_eq!(status.show_content, error.is_none());
        }
    }
}
