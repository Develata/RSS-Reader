use rssr_domain::UserSettings;

use super::intent::FeedsPageIntent;

/// Apply settings in receipt order and return the final notice for the app to display.
/// The page instance that owned the draft and any candidates has already been dropped.
pub(super) fn finish(
    intents: impl IntoIterator<Item = FeedsPageIntent>,
    mut apply_settings: impl FnMut(UserSettings),
) -> Option<(String, String)> {
    let mut notice = None;
    for intent in intents {
        match intent {
            FeedsPageIntent::SettingsReplaced(settings) => apply_settings(settings),
            FeedsPageIntent::SetStatus { message, tone } => notice = Some((message, tone)),
            FeedsPageIntent::Failed(failure)
            | FeedsPageIntent::EditSaved { result: Err(failure), .. } => {
                notice = Some((failure.message(), failure.tone().to_owned()));
            }
            FeedsPageIntent::EditSaved { result: Ok(()), .. } => {
                notice = Some(("来源已保存。".into(), "info".into()));
            }
            FeedsPageIntent::FeedCandidates { .. } => {
                notice = Some((
                    "添加订阅：网页上有多个订阅地址，请回到订阅页重新添加并选择。".into(),
                    "info".into(),
                ));
            }
            _ => {}
        }
    }
    notice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::failure::{self, UiFailure};
    use rssr_api::{BackendError, ErrorCode};
    use rssr_domain::ThemeMode;

    #[test]
    fn every_settings_receipt_is_applied_in_order_and_only_the_last_notice_is_reported() {
        use FeedsPageIntent::*;

        let mut applied = Vec::new();
        let notice = finish(
            [
                SettingsReplaced(UserSettings { theme: ThemeMode::Dark, ..Default::default() }),
                Failed(failure::plain("earlier")),
                SetStatus { message: "来自配置包".into(), tone: "success".into() },
                SettingsReplaced(UserSettings { theme: ThemeMode::Light, ..Default::default() }),
                PendingConfigImportSet(false),
                BumpReload,
            ],
            |settings| applied.push(settings.theme),
        );
        assert_eq!(applied, [ThemeMode::Dark, ThemeMode::Light]);
        assert_eq!(notice, Some(("来自配置包".into(), "success".into())));
    }

    #[test]
    fn success_failure_and_unknown_edit_receipts_keep_their_meaning() {
        let unknown =
            UiFailure::new("保存来源", BackendError::new(ErrorCode::OutcomeUnknown, "回执中断"));
        let error = failure::plain("冲突");
        for (intent, message, tone) in [
            (
                FeedsPageIntent::EditSaved { feed_id: 2, generation: 1, result: Ok(()) },
                "来源已保存。",
                "info",
            ),
            (
                FeedsPageIntent::EditSaved {
                    feed_id: 2,
                    generation: 1,
                    result: Err(error.clone()),
                },
                "测试失败：冲突",
                "error",
            ),
            (
                FeedsPageIntent::EditSaved {
                    feed_id: 2,
                    generation: 1,
                    result: Err(unknown.clone()),
                },
                "保存来源：回执中断",
                "unknown",
            ),
            (FeedsPageIntent::Failed(error), "测试失败：冲突", "error"),
            (FeedsPageIntent::Failed(unknown), "保存来源：回执中断", "unknown"),
        ] {
            assert_eq!(
                finish([intent], |_| panic!("no settings expected")),
                Some((message.into(), tone.into()))
            );
        }
    }

    #[test]
    fn completed_discovery_keeps_the_notice_to_choose_again() {
        let discovery = FeedsPageIntent::FeedCandidates {
            token: 1,
            page_url: "https://example.org/".parse().unwrap(),
            candidates: ["https://example.org/news.xml", "https://example.org/reviews.xml"]
                .map(|url| rssr_application::FeedDiscoveryCandidate {
                    url: url.parse().unwrap(),
                    title: None,
                })
                .into(),
        };
        let notice = finish(
            [discovery, FeedsPageIntent::AddFeedFinished { token: 1, saved: false }],
            |_| panic!("no settings expected"),
        );
        assert_eq!(
            notice,
            Some((
                "添加订阅：网页上有多个订阅地址，请回到订阅页重新添加并选择。".into(),
                "info".into()
            ))
        );
    }

    #[test]
    fn empty_and_page_only_results_leave_the_app_notice_alone() {
        assert_eq!(finish([], |_| panic!("no settings expected")), None);
        let page_only = [
            FeedsPageIntent::SnapshotLoaded(Err(failure::plain("过期快照"))),
            FeedsPageIntent::EditLoaded {
                feed_id: 3,
                generation: 1,
                result: Err(failure::plain("过期详情")),
            },
            FeedsPageIntent::AddFeedFinished { token: 1, saved: true },
            FeedsPageIntent::BumpReload,
        ];
        assert_eq!(finish(page_only, |_| panic!("no settings expected")), None);
    }
}
