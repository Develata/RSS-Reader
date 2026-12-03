//! Subscription request lifetimes, snapshot generations and refresh feedback.
//! The host owns task scopes, the workspace lock and the feedback timer.
use std::time::Duration;

use super::intent::FeedsPageIntent;
use crate::ui::{FeedsCommand, ShellCommand, UiCommand};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FeedsRequestPlan {
    ManualRefresh,
    Snapshot { generation: u64 },
    PageTask,
    AppTask,
    SingleRefresh,
    OrderedWorkspaceWrite,
}

impl FeedsRequestPlan {
    pub(super) fn for_command(command: &UiCommand, current_generation: u64) -> Self {
        match command {
            UiCommand::Shell(ShellCommand::ManualRefresh) => Self::ManualRefresh,
            UiCommand::Feeds(command) => match command {
                FeedsCommand::LoadSnapshot => {
                    Self::Snapshot { generation: current_generation.wrapping_add(1) }
                }
                FeedsCommand::RefreshFeed { .. } => Self::SingleRefresh,
                FeedsCommand::AddFeed { .. } | FeedsCommand::ImportConfig { .. } => Self::AppTask,
                FeedsCommand::SaveEdit { .. } => Self::OrderedWorkspaceWrite,
                FeedsCommand::LoadEdit { .. }
                | FeedsCommand::RemoveFeed { .. }
                | FeedsCommand::ExportConfig
                | FeedsCommand::ExportOpml
                | FeedsCommand::ImportOpml { .. } => Self::PageTask,
            },
            _ => Self::PageTask,
        }
    }

    pub(super) fn outlives_page(self) -> bool {
        match self {
            Self::ManualRefresh
            | Self::AppTask
            | Self::SingleRefresh
            | Self::OrderedWorkspaceWrite => true,
            Self::Snapshot { .. } | Self::PageTask => false,
        }
    }

    pub(super) fn query_generation(self) -> Option<u64> {
        match self {
            Self::Snapshot { generation } => Some(generation),
            _ => None,
        }
    }

    /// An app task can finish after the signal holding the page's generation has been dropped.
    pub(super) fn accepts(self, current_generation: impl FnOnce() -> u64) -> bool {
        self.query_generation().is_none_or(|generation| generation == current_generation())
    }
}

pub(super) struct RefreshFeedback {
    pub delay: Duration,
    pub clear: FeedsPageIntent,
}

impl RefreshFeedback {
    /// Capture after the entire accepted result batch has been dispatched. A
    /// newer status may replace this message while the adapter is waiting.
    pub(super) fn capture(revision: u64, message: &str, tone: &str) -> Self {
        Self {
            delay: Duration::from_secs(
                if tone == "error" || tone == crate::ui::failure::TONE_UNKNOWN { 6 } else { 3 },
            ),
            clear: FeedsPageIntent::ClearRefreshStatus { revision, message: message.to_owned() },
        }
    }
}

pub(super) fn refresh_status_matches(
    captured_revision: u64,
    captured_message: &str,
    current_revision: u64,
    current_message: &str,
) -> bool {
    captured_revision == current_revision && captured_message == current_message
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::SettingsCommand;

    #[test]
    fn subscription_commands_select_their_scope_and_ordering() {
        use FeedsRequestPlan::{AppTask, OrderedWorkspaceWrite, PageTask, SingleRefresh};

        let cases = [
            (
                FeedsCommand::AddFeed { raw_url: "feed".into(), token: 1, fallback_site_url: None },
                AppTask,
                true,
            ),
            (
                FeedsCommand::RefreshFeed { feed_id: 1, feed_title: "feed".into() },
                SingleRefresh,
                true,
            ),
            (FeedsCommand::LoadEdit { feed_id: 1, generation: 4 }, PageTask, false),
            (
                FeedsCommand::SaveEdit {
                    generation: 4,
                    edit: rssr_domain::FeedEditRequest {
                        feed_id: 1,
                        url: "feed".into(),
                        custom_title: None,
                    },
                },
                OrderedWorkspaceWrite,
                true,
            ),
            (FeedsCommand::RemoveFeed { feed_id: 1, feed_title: "feed".into() }, PageTask, false),
            (FeedsCommand::ExportConfig, PageTask, false),
            (
                FeedsCommand::ImportConfig {
                    raw: "config".into(),
                    expected: rssr_domain::ConfigFingerprint::compute(
                        vec![],
                        &rssr_domain::UserSettings::default(),
                    ),
                },
                AppTask,
                true,
            ),
            (FeedsCommand::ExportOpml, PageTask, false),
            (FeedsCommand::ImportOpml { raw: "opml".into() }, PageTask, false),
        ];
        for (command, expected, outlives_page) in cases {
            let command = UiCommand::Feeds(command);
            let plan = FeedsRequestPlan::for_command(&command, 7);
            assert_eq!(plan, expected, "{command:?}");
            assert_eq!(plan.outlives_page(), outlives_page, "{command:?}");
            assert_eq!(plan.query_generation(), None);
            assert!(
                plan.accepts(|| panic!("only snapshots read the originating page's generation"))
            );
        }
        assert_eq!(
            FeedsRequestPlan::for_command(&UiCommand::Settings(SettingsCommand::Load), 7),
            PageTask
        );
    }

    #[test]
    fn only_snapshots_depend_on_the_current_page_generation() {
        let snapshot =
            FeedsRequestPlan::for_command(&UiCommand::Feeds(FeedsCommand::LoadSnapshot), 7);
        assert!(!snapshot.outlives_page());
        assert_eq!(snapshot.query_generation(), Some(8));
        assert!(!snapshot.accepts(|| 7));
        assert!(snapshot.accepts(|| 8));
        assert!(!snapshot.accepts(|| 9));
    }

    #[test]
    fn snapshot_generation_keeps_wrapping_semantics() {
        let plan =
            FeedsRequestPlan::for_command(&UiCommand::Feeds(FeedsCommand::LoadSnapshot), u64::MAX);
        assert_eq!(plan.query_generation(), Some(0));
        assert!(plan.accepts(|| 0));
        assert!(!plan.accepts(|| u64::MAX));
    }

    #[test]
    fn refresh_all_uses_the_shell_manual_refresh_entry() {
        let manual =
            FeedsRequestPlan::for_command(&UiCommand::Shell(ShellCommand::ManualRefresh), 5);
        assert_eq!(manual, FeedsRequestPlan::ManualRefresh);
        assert!(manual.outlives_page());
        assert_eq!(manual.query_generation(), None);
    }

    #[test]
    fn feedback_duration_preserves_error_and_unknown_tones() {
        for (tone, seconds) in [
            ("error", 6),
            (crate::ui::failure::TONE_UNKNOWN, 6),
            ("info", 3),
            ("success", 3),
            ("Error", 3),
            ("", 3),
        ] {
            assert_eq!(
                RefreshFeedback::capture(1, "status", tone).delay,
                Duration::from_secs(seconds)
            );
        }
    }

    #[test]
    fn feedback_captures_its_message_and_revision_including_empty_messages() {
        for initial in ["saved", ""] {
            let mut current = initial.to_string();
            let feedback = RefreshFeedback::capture(u64::MAX, &current, "info");
            current.push_str("newer status");
            let FeedsPageIntent::ClearRefreshStatus { revision, message } = feedback.clear else {
                panic!("expected delayed clear")
            };
            assert_eq!(revision, u64::MAX);
            assert_eq!(message, initial);
            assert_ne!(message, current);
        }
    }

    #[test]
    fn clearing_requires_both_revision_and_message_identity() {
        assert!(refresh_status_matches(7, "same", 7, "same"));
        assert!(!refresh_status_matches(7, "same", 8, "same"));
        assert!(!refresh_status_matches(7, "old", 7, "new"));
        assert!(!refresh_status_matches(u64::MAX, "same", 0, "same"));
        assert!(refresh_status_matches(0, "", 0, ""));
    }
}
