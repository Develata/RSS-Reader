use super::entry_flags::{Flag, flag_message, flag_tone};
use super::{LocalTime, Opened, call};
use crate::commands::{
    ReaderCommand, ReaderPageIntent, ReaderPageLoadedContent, UiFailure, UiIntent,
};
use crate::reader::{ReaderBody, ReaderMetadata, select_reader_body};
use rssr_application::EntryFlagOutcome;

pub(super) async fn execute(
    backend: Opened<'_>,
    command: ReaderCommand,
    local_time: LocalTime,
) -> Vec<UiIntent> {
    let feeds = match &command {
        ReaderCommand::LoadEntryInFeeds { feed_ids, .. }
        | ReaderCommand::RereadEntryInFeeds { feed_ids, .. } => Some(feed_ids.as_ref()),
        _ => None,
    };
    match command {
        ReaderCommand::LoadEntry { entry_id }
        | ReaderCommand::LoadEntryInFeeds { entry_id, .. } => {
            // BeginLoading 由 session 在发起加载前同步派发，这里只产出结果。
            let mut intents = Vec::new();
            match call(backend, |b| b.load_reader_entry_scoped(entry_id, feeds)).await {
                Ok(snapshot) => {
                    let Some(entry) = snapshot.entry else {
                        intents.push(UiIntent::ReaderPage(ReaderPageIntent::SetError {
                            entry_id,
                            error: Some("文章不存在".to_string()),
                        }));
                        return intents;
                    };

                    let (body_html, body_text) = match select_reader_body(
                        entry.content_html,
                        entry.content_text,
                        entry.summary,
                        entry.url.as_ref(),
                    ) {
                        ReaderBody::Html(html) => (Some(html), String::new()),
                        ReaderBody::Text(text) => (None, text),
                    };

                    let metadata = ReaderMetadata::loaded(
                        entry.title,
                        snapshot.feed_title,
                        entry.author,
                        entry.url,
                        entry
                            .published_at
                            .map(local_time)
                            .and_then(crate::datetime::format_timestamp),
                    );
                    let content = ReaderPageLoadedContent {
                        title: metadata.title,
                        body_text,
                        body_html,
                        source: metadata.source,
                        author: metadata.author,
                        original_url: metadata.original_url,
                        published_at: metadata.published_at,
                        is_read: entry.is_read,
                        is_starred: entry.is_starred,
                        navigation_state: snapshot.navigation,
                    };
                    intents.push(UiIntent::ReaderPage(ReaderPageIntent::ApplyLoadedContent {
                        entry_id,
                        content,
                    }));
                }
                Err(error) => intents.push(UiIntent::ReaderPage(ReaderPageIntent::LoadFailed {
                    entry_id,
                    failure: UiFailure::new("读取文章", error),
                })),
            }
            intents
        }
        ReaderCommand::RereadEntry { entry_id }
        | ReaderCommand::RereadEntryInFeeds { entry_id, .. } => {
            match call(backend, |b| b.load_reader_entry_scoped(entry_id, feeds)).await {
                Ok(snapshot) => reader_intents(vec![match snapshot.entry {
                    Some(entry) => ReaderPageIntent::ApplyReread {
                        entry_id,
                        is_read: entry.is_read,
                        is_starred: entry.is_starred,
                        navigation_state: snapshot.navigation,
                    },
                    None => ReaderPageIntent::RereadMissing { entry_id },
                }]),
                Err(error) => reader_intents(vec![ReaderPageIntent::RereadFailed {
                    entry_id,
                    failure: UiFailure::new("重新读取文章", error),
                }]),
            }
        }
        ReaderCommand::LocalizeEntryAssets { entry_id } => {
            match call(backend, |b| b.localize_entry_assets(entry_id)).await {
                // 缓存写回供下次打开使用。即使仍在同一篇，也不替换正在阅读的 HTML：
                // 这会销毁原生选区、图片焦点及当前滚动位置。
                Ok(_) => Vec::new(),
                // Not shown on the page; what it asks of the app (sign in again, reload) still
                // applies (C4b item 1).
                Err(error) => {
                    vec![UiIntent::Unshown(UiFailure::new("本地化文章图片", error))]
                }
            }
        }
        ReaderCommand::SetRead { entry_id, read, via_shortcut } => {
            let result = call(backend, |b| b.set_entry_read(entry_id, read)).await;
            reader_flag_intents(Flag::Read, entry_id, via_shortcut, result)
        }
        ReaderCommand::SetStarred { entry_id, starred, via_shortcut } => {
            let result = call(backend, |b| b.set_entry_starred(entry_id, starred)).await;
            reader_flag_intents(Flag::Starred, entry_id, via_shortcut, result)
        }
    }
}

fn reader_intents(intents: Vec<ReaderPageIntent>) -> Vec<UiIntent> {
    intents.into_iter().map(UiIntent::ReaderPage).collect()
}

/// The status and, when the entry still exists, the flag patch for the reader. A change made
/// with a shortcut says so.
fn reader_flag_intents(
    flag: Flag,
    entry_id: i64,
    via_shortcut: bool,
    result: rssr_api::Result<EntryFlagOutcome>,
) -> Vec<UiIntent> {
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(error) => return vec![UiIntent::Failed(UiFailure::new(flag.action(), error))],
    };
    let message = match (via_shortcut, flag, outcome) {
        (true, Flag::Read, EntryFlagOutcome::Set { value, changed: true }) => {
            format!("已通过快捷键标记为{}。", if value { "已读" } else { "未读" })
        }
        (true, Flag::Starred, EntryFlagOutcome::Set { value, changed: true }) => if value {
            "已通过快捷键收藏文章。"
        } else {
            "已通过快捷键取消收藏。"
        }
        .to_string(),
        _ => flag_message(flag, "当前文章", outcome),
    };
    let tone = flag_tone(outcome).to_string();
    let mut intents = vec![ReaderPageIntent::SetStatus { message, tone }];
    if let EntryFlagOutcome::Set { value, .. } = outcome {
        intents.push(ReaderPageIntent::PatchEntryFlags {
            entry_id,
            is_read: (flag == Flag::Read).then_some(value),
            is_starred: (flag == Flag::Starred).then_some(value),
        });
    }
    reader_intents(intents)
}
