//! Map existing host commands onto the shared subscription request policy.
use rssr_presentation::subscriptions::Request;

use crate::ui::{FeedsCommand, ShellCommand, UiCommand};

pub(super) fn for_command(command: &UiCommand, current_generation: u64) -> Request {
    match command {
        UiCommand::Shell(ShellCommand::ManualRefresh) => Request::ManualRefresh,
        UiCommand::Feeds(command) => match command {
            FeedsCommand::LoadSnapshot => Request::next_snapshot(current_generation),
            FeedsCommand::RefreshFeed { .. } => Request::SingleRefresh,
            FeedsCommand::AddFeed { token, .. } => Request::Add { token: *token },
            FeedsCommand::ImportConfig { .. } => Request::ImportConfig,
            FeedsCommand::SaveEdit { .. } => Request::SaveEdit,
            FeedsCommand::LoadEdit { .. } => Request::LoadEdit,
            FeedsCommand::RemoveFeed { .. }
            | FeedsCommand::ExportConfig
            | FeedsCommand::ExportOpml
            | FeedsCommand::ImportOpml { .. } => Request::PageTask,
        },
        _ => Request::PageTask,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::SettingsCommand;

    #[test]
    fn subscription_commands_select_their_scope_and_ordering() {
        use Request::{Add, ImportConfig, LoadEdit, PageTask, SaveEdit, SingleRefresh};

        let cases = [
            (
                FeedsCommand::AddFeed { raw_url: "feed".into(), token: 1, fallback_site_url: None },
                Add { token: 1 },
                true,
            ),
            (
                FeedsCommand::RefreshFeed { feed_id: 1, feed_title: "feed".into() },
                SingleRefresh,
                true,
            ),
            (FeedsCommand::LoadEdit { feed_id: 1, generation: 4 }, LoadEdit, false),
            (
                FeedsCommand::SaveEdit {
                    generation: 4,
                    edit: rssr_domain::FeedEditRequest {
                        feed_id: 1,
                        url: "feed".into(),
                        custom_title: None,
                    },
                },
                SaveEdit,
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
                ImportConfig,
                true,
            ),
            (FeedsCommand::ExportOpml, PageTask, false),
            (FeedsCommand::ImportOpml { raw: "opml".into() }, PageTask, false),
        ];
        for (command, expected, outlives_page) in cases {
            let command = UiCommand::Feeds(command);
            let plan = for_command(&command, 7);
            assert_eq!(plan, expected, "{command:?}");
            assert_eq!(plan.outlives_page(), outlives_page, "{command:?}");
            assert_eq!(plan.requires_workspace_order(), plan == SaveEdit);
        }
        assert_eq!(for_command(&UiCommand::Settings(SettingsCommand::Load), 7), PageTask);
    }

    #[test]
    fn only_snapshots_depend_on_the_current_page_generation() {
        let snapshot = for_command(&UiCommand::Feeds(FeedsCommand::LoadSnapshot), 7);
        assert!(!snapshot.outlives_page());
        assert_eq!(snapshot, Request::Snapshot { generation: 8 });
    }

    #[test]
    fn snapshot_generation_keeps_wrapping_semantics() {
        let plan = for_command(&UiCommand::Feeds(FeedsCommand::LoadSnapshot), u64::MAX);
        assert_eq!(plan, Request::Snapshot { generation: 0 });
    }

    #[test]
    fn refresh_all_uses_the_shell_manual_refresh_entry() {
        let manual = for_command(&UiCommand::Shell(ShellCommand::ManualRefresh), 5);
        assert_eq!(manual, Request::ManualRefresh);
        assert!(manual.outlives_page());
    }
}
