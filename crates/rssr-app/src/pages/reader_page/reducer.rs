use rssr_presentation::reader::ReaderMetadata;

use super::{intent::ReaderPageIntent, state::ReaderPageState};

pub(crate) fn reduce_reader_page_intent(state: &mut ReaderPageState, intent: ReaderPageIntent) {
    match intent {
        ReaderPageIntent::BeginLoading { entry_id } => state.begin_loading(entry_id),
        ReaderPageIntent::ApplyLoadedContent { entry_id, content } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.metadata = ReaderMetadata {
                title: content.title,
                source: content.source,
                author: content.author,
                original_url: content.original_url,
                published_at: content.published_at,
            };
            state.content_loaded = true;
            state.body_text = content.body_text.into();
            state.body_html = content.body_html.map(Into::into);
            state.navigation_state = content.navigation_state;
            state.is_read = content.is_read;
            state.is_starred = content.is_starred;
            state.error = None;
            state.clear_reread_status();
        }
        ReaderPageIntent::SetAssetLocalizationRequested => {
            state.asset_localization_requested = true;
        }
        ReaderPageIntent::SetStatus { message, tone } => {
            state.status = message;
            state.status_tone = tone;
            state.status_from_reread = false;
        }
        ReaderPageIntent::SetError { entry_id, error } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.error = error;
            state.error_tone = "error";
        }
        ReaderPageIntent::LoadFailed { entry_id, failure } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.error = Some(failure.message());
            state.error_tone = failure.tone();
        }
        ReaderPageIntent::Failed(failure) => {
            state.status = failure.message();
            state.status_tone = failure.tone().to_string();
            state.status_from_reread = false;
        }
        ReaderPageIntent::RereadFailed { entry_id, failure } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.status = failure.message();
            state.status_tone = failure.tone().to_string();
            state.status_from_reread = true;
        }
        ReaderPageIntent::FlagWriteStarted(flag) => state.set_flag_write_pending(flag, true),
        ReaderPageIntent::FlagWriteFinished(flag) => state.set_flag_write_pending(flag, false),
        ReaderPageIntent::PatchEntryFlags { entry_id, is_read, is_starred } => {
            // 与 ApplyLoadedContent / SetError 同样的归属校验：快速翻页时先发出的切换请求
            // 可能在换文章之后才落地，那时这条结果属于上一篇，必须丢弃。
            if entry_id != state.current_entry_id {
                return;
            }
            state.directory_changes.applied(is_read, is_starred);
            if let Some(is_read) = is_read {
                state.is_read = is_read;
            }
            if let Some(is_starred) = is_starred {
                state.is_starred = is_starred;
            }
            state.reread_generation = state.reread_generation.wrapping_add(1);
        }
        ReaderPageIntent::ApplyReread { entry_id, is_read, is_starred, navigation_state } => {
            if entry_id != state.current_entry_id || !state.content_loaded {
                return;
            }
            state.is_read = is_read;
            state.is_starred = is_starred;
            state.navigation_state = navigation_state;
            state.clear_reread_status();
        }
        ReaderPageIntent::RereadWanted(wanted) => state.reread_wanted = wanted,
        ReaderPageIntent::RereadIssued => {
            state.reread_generation = state.reread_generation.wrapping_add(1);
        }
        ReaderPageIntent::RereadMissing { entry_id } => {
            if entry_id != state.current_entry_id {
                return;
            }
            state.status =
                "这篇文章已不在资料库中（可能已被清理或订阅已删除），正文仍可阅读。".into();
            state.status_tone = "error".into();
            state.status_from_reread = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ReaderPageIntent, ReaderPageState, reduce_reader_page_intent};
    use crate::pages::reader_page::state::ReaderPageLoadedContent;

    #[test]
    fn reread_recovery_clears_only_read_feedback_and_preserves_the_body() {
        use crate::ui::failure::UiFailure;
        for failure in [
            ReaderPageIntent::RereadFailed {
                entry_id: 7,
                failure: UiFailure::new(
                    "重新读取文章",
                    rssr_api::BackendError::new(rssr_api::ErrorCode::Unavailable, "offline"),
                ),
            },
            ReaderPageIntent::RereadMissing { entry_id: 7 },
        ] {
            let mut state = ReaderPageState::new();
            reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
            reduce_reader_page_intent(
                &mut state,
                ReaderPageIntent::ApplyLoadedContent {
                    entry_id: 7,
                    content: loaded_content("Story"),
                },
            );
            let body = state.body_text.clone();
            let generation = state.load_generation;
            reduce_reader_page_intent(&mut state, failure);
            assert!(!state.status.is_empty());
            assert_eq!(state.status_tone, "error");
            reduce_reader_page_intent(
                &mut state,
                ReaderPageIntent::ApplyReread {
                    entry_id: 7,
                    is_read: true,
                    is_starred: true,
                    navigation_state: Default::default(),
                },
            );
            assert!(state.status.is_empty());
            assert_eq!(state.status_tone, "info");
            assert!(state.is_read && state.is_starred);
            assert_eq!(state.load_generation, generation);
            assert!(std::sync::Arc::ptr_eq(&body, &state.body_text));
        }
    }

    #[test]
    fn reread_recovery_does_not_clear_a_later_write_outcome() {
        use crate::ui::failure::UiFailure;
        let failure = |code| {
            ReaderPageIntent::Failed(UiFailure::new(
                "更改收藏状态",
                rssr_api::BackendError::new(code, "write outcome"),
            ))
        };
        for outcome in [
            failure(rssr_api::ErrorCode::Unavailable),
            failure(rssr_api::ErrorCode::OutcomeUnknown),
            ReaderPageIntent::SetStatus { message: "saved".into(), tone: "info".into() },
        ] {
            let mut state = ReaderPageState::new();
            reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
            reduce_reader_page_intent(
                &mut state,
                ReaderPageIntent::ApplyLoadedContent {
                    entry_id: 7,
                    content: loaded_content("Story"),
                },
            );
            reduce_reader_page_intent(&mut state, ReaderPageIntent::RereadMissing { entry_id: 7 });
            reduce_reader_page_intent(&mut state, outcome);
            let before = (state.status.clone(), state.status_tone.clone());
            reduce_reader_page_intent(
                &mut state,
                ReaderPageIntent::ApplyReread {
                    entry_id: 7,
                    is_read: true,
                    is_starred: true,
                    navigation_state: Default::default(),
                },
            );
            assert_eq!((state.status, state.status_tone), before);
        }
    }

    #[test]
    fn flag_write_gates_are_independent_and_preserve_the_loaded_body() {
        use super::super::state::ReaderFlag::{Read, Starred};
        let mut state = ReaderPageState::new();
        assert!(!state.can_write_flag(7, Read));
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 7, content: loaded_content("Story") },
        );
        let body = state.body_text.clone();
        let generation = state.load_generation;
        for flag in [Read, Starred] {
            assert!(state.can_write_flag(7, flag));
            assert!(!state.can_write_flag(8, flag));
        }
        reduce_reader_page_intent(&mut state, ReaderPageIntent::FlagWriteStarted(Read));
        assert!(!state.can_write_flag(7, Read));
        assert!(state.can_write_flag(7, Starred));
        reduce_reader_page_intent(&mut state, ReaderPageIntent::FlagWriteStarted(Starred));
        reduce_reader_page_intent(&mut state, ReaderPageIntent::FlagWriteFinished(Read));
        assert!(state.can_write_flag(7, Read));
        assert!(!state.can_write_flag(7, Starred));
        reduce_reader_page_intent(&mut state, ReaderPageIntent::FlagWriteFinished(Starred));
        assert!(state.can_write_flag(7, Starred));
        assert!(std::sync::Arc::ptr_eq(&body, &state.body_text));
        assert_eq!(state.load_generation, generation);

        reduce_reader_page_intent(&mut state, ReaderPageIntent::FlagWriteStarted(Read));
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 8 });
        assert!(!state.flag_write_pending(Read));
        assert!(!state.flag_write_pending(Starred));
        assert!(!state.can_write_flag(8, Read));
    }

    fn loaded_content(title: &str) -> ReaderPageLoadedContent {
        ReaderPageLoadedContent {
            title: title.to_string(),
            body_text: format!("{title} body"),
            body_html: None,
            source: "https://example.com/post".to_string(),
            author: None,
            original_url: None,
            published_at: "2026-07-26 10:00 UTC".to_string(),
            navigation_state: Default::default(),
            is_read: false,
            is_starred: false,
        }
    }

    #[test]
    fn discards_load_result_that_belongs_to_a_previous_entry() {
        let mut state = ReaderPageState::new();

        // 已经翻到第 2 篇。
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 2 });
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 2, content: loaded_content("Second") },
        );
        assert_eq!(state.metadata.title, "Second");

        // 第 1 篇的慢查询迟到落地：必须被丢弃，否则正文会和「标已读」写入的文章不一致。
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 1, content: loaded_content("First") },
        );
        assert_eq!(state.metadata.title, "Second");

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::SetError { entry_id: 1, error: Some("stale".to_string()) },
        );
        assert_eq!(state.error, None);
    }

    #[test]
    fn reloading_the_same_entry_keeps_the_status_message() {
        let mut state = ReaderPageState::new();
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::SetStatus {
                message: "已将当前文章标记为已读。".to_string(),
                tone: "info".to_string(),
            },
        );

        // 切换已读会触发同一篇文章的重载；提示不应该被这次重载抹掉。
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
        assert_eq!(state.status, "已将当前文章标记为已读。");

        // 换到另一篇时才清空。
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 8 });
        assert!(state.status.is_empty());
    }

    /// 本轮改动要拿到的东西：切换已读/收藏只动两个布尔字段，正文、标题、来源、发布时间与
    /// 导航状态都必须原样保留。此前这条路径走 `BumpReload`，`begin_loading` 会把它们全清空，
    /// 用户每点一次「标已读」，正在读的文章就整篇闪一下。
    #[test]
    fn patch_entry_flags_keeps_the_article_on_screen() {
        let mut state = ReaderPageState::new();
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 7, content: loaded_content("Story") },
        );
        let before = state.clone();

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::PatchEntryFlags {
                entry_id: 7,
                is_read: Some(true),
                is_starred: None,
            },
        );

        assert!(state.is_read, "已读标记应当被写入");
        assert!(!state.is_starred, "未指定的标记不应被改动");
        assert_eq!(state.metadata, before.metadata);
        assert_eq!(state.body_text, before.body_text);
        assert_eq!(state.body_html, before.body_html);
        assert_eq!(state.navigation_state, before.navigation_state);
        assert_eq!(state.load_generation, before.load_generation, "不应触发整页重载");
        assert_eq!(
            state.asset_localization_requested, before.asset_localization_requested,
            "不应把正文图片本地化重新排一遍"
        );

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::PatchEntryFlags {
                entry_id: 7,
                is_read: None,
                is_starred: Some(true),
            },
        );
        assert!(state.is_read, "只改收藏时已读标记应当保持");
        assert!(state.is_starred);
    }

    /// 与正文加载结果同样的归属校验：翻页后迟到的切换结果属于上一篇，必须丢弃。
    #[test]
    fn patch_entry_flags_from_a_previous_entry_is_discarded() {
        let mut state = ReaderPageState::new();
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 2 });
        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 2, content: loaded_content("Second") },
        );

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::PatchEntryFlags {
                entry_id: 1,
                is_read: Some(true),
                is_starred: Some(true),
            },
        );

        assert!(!state.is_read, "上一篇的切换结果不应改到当前这篇");
        assert!(!state.is_starred);
    }

    #[test]
    fn marks_asset_localization_request_and_resets_on_reload() {
        let mut state = ReaderPageState::new();

        reduce_reader_page_intent(&mut state, ReaderPageIntent::SetAssetLocalizationRequested);
        assert!(state.asset_localization_requested);

        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 1 });
        assert!(!state.asset_localization_requested);
    }

    /// 加载中与加载失败时，屏幕上的已读/收藏不是存储里的值，不能据此切换：加载中按下的
    /// 切换会被迟到的加载结果盖掉，界面显示与库里不一致。
    #[test]
    fn flags_are_known_only_once_the_entry_has_loaded() {
        let mut state = ReaderPageState::new();
        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 7 });
        assert!(!state.ready(7), "加载中");

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::ApplyLoadedContent { entry_id: 7, content: loaded_content("Story") },
        );
        assert!(state.ready(7));
        assert!(!state.ready(8), "另一篇文章的标记不是这些");

        reduce_reader_page_intent(
            &mut state,
            ReaderPageIntent::SetError { entry_id: 7, error: Some("读取失败".to_string()) },
        );
        assert!(!state.ready(7), "加载失败");

        reduce_reader_page_intent(&mut state, ReaderPageIntent::BeginLoading { entry_id: 8 });
        assert!(!state.ready(8), "换文章后重新加载中");
    }
}
