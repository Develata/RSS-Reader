//! A read-only projection owned by an open reader panel. It never mounts the
//! list session or sends it intents. Dropping this scope drops its reads,
//! virtual rows and DOM bridge together.
use super::super::{
    clock::current_time_utc,
    directory::{DirectoryBridge, DirectoryRail, DirectoryState, use_directory_store},
};
use super::state::ReaderPageState;
use crate::{
    router::ReaderSources,
    theme::ThemeController,
    ui::{
        AppShellState, EntriesCommand, UiCommand, UiIntent, run_ui_command,
        use_reactive_side_effect,
    },
};
use dioxus::prelude::*;
use rssr_domain::EntrySummary;
use rssr_presentation::{
    article_list::{
        projection::EntriesDirectoryCache,
        reader_directory::{DirectoryRead, DirectoryReads, DirectoryRevision, ReaderListing},
    },
    commands::EntriesPageIntent,
};
use std::sync::Arc;

struct Rows {
    entries: Arc<Vec<Arc<EntrySummary>>>,
    truncated: bool,
}

struct Receipt {
    request: DirectoryRead,
    rows: Result<Rows, String>,
}

async fn load(listing: &ReaderListing) -> Result<Rows, String> {
    let command = EntriesCommand::LoadEntries { query: listing.query().clone() };
    let result = run_ui_command(UiCommand::Entries(command)).await;
    for intent in result.into_iter().filter_map(UiIntent::into_entries_page_intent) {
        match intent {
            EntriesPageIntent::SetEntries { entries, truncated, .. } => {
                return Ok(Rows {
                    entries: Arc::new(entries.into_iter().map(Arc::new).collect()),
                    truncated,
                });
            }
            EntriesPageIntent::ReadFailed(failure) => return Err(failure.message()),
            _ => {}
        }
    }
    Err("无法读取文章目录".into())
}

fn use_rows(
    listing: ReaderListing,
    revision: DirectoryRevision,
    reader: Signal<ReaderPageState>,
) -> Signal<Option<Receipt>> {
    let shell = use_context::<AppShellState>();
    let mut reads = use_hook(|| CopyValue::new(DirectoryReads::default()));
    let mut result = use_signal(|| None);
    use_reactive_side_effect((listing, revision), move |(listing, revision)| {
        let Some(request) = reads.write().begin(&listing, revision) else { return };
        result.set(None);
        spawn(async move {
            let rows = load(&listing).await;
            let current =
                reader.peek().directory_changes.revision(&listing, shell.library_revision());
            if reads.read().accepts(&request, current) {
                result.set(Some(Receipt { request, rows }));
            }
        });
    });
    result
}

#[component]
pub(super) fn ReaderDirectory(
    entry_id: i64,
    reader: Signal<ReaderPageState>,
    sources: Option<ReaderSources>,
    inherited: Option<ReaderListing>,
    modal: bool,
    on_close: EventHandler,
    on_read: EventHandler<i64>,
) -> Element {
    let library = use_context::<AppShellState>().library_revision();
    let changes = use_memo(move || reader.read().directory_changes);
    let theme = use_context::<ThemeController>();
    let now = use_hook(current_time_utc);
    let listing = inherited.unwrap_or_else(|| {
        ReaderListing::from_route(sources.as_ref().map(|ids| &*ids.0), &theme.settings.read(), now)
    });
    let revision = changes().revision(&listing, library);
    let rows = use_rows(listing.clone(), revision, reader);
    let mut cache = use_hook(|| CopyValue::new(EntriesDirectoryCache::default()));
    let state = use_signal(DirectoryState::default);
    use_directory_store(state, Some(on_read));
    let receipt = rows.read();
    let current = receipt
        .as_ref()
        .filter(|receipt| receipt.request.matches(&listing, revision))
        .map(|receipt| &receipt.rows);
    let model = current
        .and_then(|rows| rows.as_ref().ok())
        .map(|rows| cache.write().reader_model(&listing, &rows.entries, entry_id));
    let info = rsx! {
        p { "data-slot": "directory-scope", "{listing.scope_label()}" }
        if listing.is_empty_scope() || matches!(current, Some(Ok(rows)) if rows.entries.is_empty()) {
            p { "data-slot": "directory-status", "data-state": "empty", role: "status", "此范围内没有文章" }
        } else if let Some(Err(message)) = current {
            p { "data-slot": "directory-status", "data-state": "error", role: "alert", "{message}" }
        } else if current.is_none() {
            p { "data-slot": "directory-status", "data-state": "pending", role: "status", "正在读取目录…" }
        } else if matches!(current, Some(Ok(rows)) if rows.truncated) {
            p { "data-slot": "directory-status", "data-state": "truncated", role: "status", "仅显示列表返回的文章" }
        }
    };
    rsx! {
        DirectoryBridge { model: model.clone(), context_key: rssr_presentation::reading_position::reader_key(entry_id) }
        DirectoryRail { model, grouping_mode: listing.grouping, modal, on_close, info }
    }
}
