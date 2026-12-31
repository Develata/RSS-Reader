#![cfg(any(not(target_arch = "wasm32"), feature = "memory-store"))]

//! The refresh contract, run against the v0.2 library store (ported from
//! `test_refresh_contract_harness.rs`).

#[cfg(target_arch = "wasm32")]
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

#[path = "test_library_refresh_contract_harness/entry_writes.rs"]
mod entry_writes;
#[path = "support/library.rs"]
mod library;

use std::sync::{Arc, Mutex};

use anyhow::Result;
use library::Library;
use rssr_application::{
    FeedRefreshSourceOutput, FeedRefreshSourcePort, FeedRefreshUpdate, ParsedEntryData,
    ParsedFeedUpdate, RefreshAllInput, RefreshFailure, RefreshHttpMetadata, RefreshRequest,
    RefreshService,
};
use rssr_domain::{EntryIndexRepository, EntryQuery, FeedRepository};
use time::OffsetDateTime;
use url::Url;

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_targets_include_only_active_normalized_feeds() {
    use rssr_application::RefreshStorePort;
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    let library = Library::memory().await;
    let active = library.add_feed("https://example.com:443/feed.xml#fragment").await;
    let mut named = library::subscription("https://example.com/z");
    named.title = Some("B".into());
    named.source_title = Some("A".into());
    let named = library.feeds.upsert_subscription(&named).await.unwrap();
    let mut by_source = library::subscription("https://example.com/y");
    by_source.source_title = Some("A".into());
    let by_source = library.feeds.upsert_subscription(&by_source).await.unwrap();
    let removed = library.add_feed("https://example.com/removed.xml").await;
    library.feeds.set_deleted(removed.id, true).await.unwrap();
    assert!(library.refresh.begin_refresh(removed.id, None).await.unwrap().is_none());
    assert!(library.refresh.begin_refresh(999, None).await.unwrap().is_none());

    // The private in-memory library has one connection. Limit candidate enumeration to
    // identity, active status and display order, even for subscriptions without cached articles.
    library
        .store
        .read(|conn| {
            conn.authorizer(Some(|context: AuthContext<'_>| match context.action {
                AuthAction::Read {
                    table_name: "feeds",
                    column_name:
                        "id" | "url" | "generation" | "is_deleted" | "custom_title" | "title",
                } => Authorization::Allow,
                AuthAction::Read { .. } => Authorization::Deny,
                _ => Authorization::Allow,
            }))?;
            Ok(())
        })
        .await
        .unwrap();
    let candidates = library.refresh.list_candidates().await.unwrap();
    assert_eq!(
        candidates.iter().map(|c| c.feed_id).collect::<Vec<_>>(),
        [by_source.id, named.id, active.id]
    );
    assert_eq!(candidates[2].url.as_str(), "https://example.com/feed.xml");
}

#[derive(Clone)]
struct ScriptedSource {
    outputs: Arc<Mutex<Vec<FeedRefreshSourceOutput>>>,
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl FeedRefreshSourcePort for ScriptedSource {
    async fn refresh(&self, _target: &RefreshRequest) -> Result<FeedRefreshSourceOutput> {
        let mut outputs = self.outputs.lock().expect("lock outputs");
        if outputs.is_empty() {
            anyhow::bail!("no scripted source output left");
        }
        Ok(outputs.remove(0))
    }
}

struct LibraryFixture {
    service: RefreshService,
    library: Library,
    feed_ids: Vec<i64>,
}

async fn build_library_fixture(
    feed_urls: &[&str],
    outputs: Vec<FeedRefreshSourceOutput>,
) -> LibraryFixture {
    let library = Library::memory().await;
    let source = Arc::new(ScriptedSource { outputs: Arc::new(Mutex::new(outputs)) });
    let service = RefreshService::new(source, Arc::new(library.refresh.clone()));

    let mut feed_ids = Vec::with_capacity(feed_urls.len());
    for raw in feed_urls {
        feed_ids.push(library.add_feed(raw).await.id);
    }

    LibraryFixture { service, library, feed_ids }
}

fn metadata(etag: &str, last_modified: &str) -> RefreshHttpMetadata {
    RefreshHttpMetadata {
        etag: Some(etag.to_string()),
        last_modified: Some(last_modified.to_string()),
    }
}

fn sample_entry(index: usize) -> ParsedEntryData {
    ParsedEntryData {
        external_id: format!("entry-{index}"),
        dedup_key: format!("entry-{index}"),
        url: Some(Url::parse(&format!("https://example.com/articles/{index}")).expect("valid url")),
        title: format!("Entry {index}"),
        author: Some("RSSR".to_string()),
        summary: Some(format!("Summary {index}")),
        content_html: Some(format!("<p>Summary {index}</p>")),
        content_text: Some(format!("Summary {index}")),
        published_at: Some(OffsetDateTime::UNIX_EPOCH + time::Duration::days(index as i64)),
        updated_at_source: None,
    }
}

fn updated_output(feed_title: &str, entries: Vec<ParsedEntryData>) -> FeedRefreshSourceOutput {
    FeedRefreshSourceOutput::Updated(FeedRefreshUpdate {
        metadata: metadata("etag-1", "Wed, 01 Apr 2026 10:00:00 GMT"),
        feed: ParsedFeedUpdate {
            title: Some(feed_title.to_string()),
            site_url: Some(Url::parse("https://example.com").expect("valid site url")),
            description: Some("Example description".to_string()),
            entries,
        },
    })
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_contract_persists_updated_feed_and_entries() {
    let fixture = build_library_fixture(
        &["https://example.com/feed.xml"],
        vec![updated_output("Example Feed", vec![sample_entry(1)])],
    )
    .await;

    let outcome = fixture.service.refresh_feed(fixture.feed_ids[0]).await.expect("refresh feed");

    assert!(matches!(
        outcome.result,
        rssr_application::RefreshFeedResult::Updated { entry_count: 1, .. }
    ));

    let stored_feed = fixture
        .library
        .feeds
        .get_feed(fixture.feed_ids[0])
        .await
        .expect("read feed")
        .expect("feed exists");
    assert_eq!(stored_feed.title.as_deref(), Some("Example Feed"));
    assert_eq!(stored_feed.description.as_deref(), Some("Example description"));
    assert_eq!(stored_feed.etag.as_deref(), Some("etag-1"));
    assert!(stored_feed.last_fetched_at.is_some());
    assert!(stored_feed.last_success_at.is_some());
    assert_eq!(stored_feed.fetch_error, None);

    let entries = fixture
        .library
        .entries
        .list_entries(&EntryQuery { feed_id: Some(fixture.feed_ids[0]), ..EntryQuery::default() })
        .await
        .expect("list entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].title, "Entry 1");
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_contract_records_not_modified_without_creating_entries() {
    let fixture = build_library_fixture(
        &["https://example.com/feed.xml"],
        vec![FeedRefreshSourceOutput::NotModified(metadata(
            "etag-2",
            "Thu, 02 Apr 2026 10:00:00 GMT",
        ))],
    )
    .await;

    let outcome = fixture.service.refresh_feed(fixture.feed_ids[0]).await.expect("refresh feed");

    assert!(matches!(outcome.result, rssr_application::RefreshFeedResult::NotModified));

    let stored_feed = fixture
        .library
        .feeds
        .get_feed(fixture.feed_ids[0])
        .await
        .expect("read feed")
        .expect("feed exists");
    assert_eq!(stored_feed.etag.as_deref(), Some("etag-2"));
    assert_eq!(stored_feed.last_modified.as_deref(), Some("Thu, 02 Apr 2026 10:00:00 GMT"));
    assert!(stored_feed.last_fetched_at.is_some());
    assert!(stored_feed.last_success_at.is_some());
    assert_eq!(stored_feed.fetch_error, None);

    let entries =
        fixture.library.entries.list_entries(&EntryQuery::default()).await.expect("list entries");
    assert!(entries.is_empty());
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_contract_records_failure_message_and_fetch_timestamp() {
    let fixture = build_library_fixture(
        &["https://example.com/feed.xml"],
        vec![FeedRefreshSourceOutput::Failed(RefreshFailure::fetch(
            "抓取订阅失败: network timeout",
            Some(metadata("etag-failed", "Fri, 03 Apr 2026 10:00:00 GMT")),
        ))],
    )
    .await;

    let outcome = fixture.service.refresh_feed(fixture.feed_ids[0]).await.expect("refresh feed");

    assert!(matches!(
        outcome.result,
        rssr_application::RefreshFeedResult::Failed { ref message, .. }
        if message == "抓取订阅失败: network timeout"
    ));

    let stored_feed = fixture
        .library
        .feeds
        .get_feed(fixture.feed_ids[0])
        .await
        .expect("read feed")
        .expect("feed exists");
    assert_eq!(stored_feed.etag.as_deref(), Some("etag-failed"));
    assert_eq!(stored_feed.last_modified.as_deref(), Some("Fri, 03 Apr 2026 10:00:00 GMT"));
    assert!(stored_feed.last_fetched_at.is_some());
    assert!(stored_feed.last_success_at.is_none());
    assert_eq!(stored_feed.fetch_error.as_deref(), Some("抓取订阅失败: network timeout"));

    // The subscriptions page shows a fetch diagnostic as recorded; a storage one or one without
    // a category (imported from v0.1.x) as a fixed text.
    let shown =
        || async { fixture.library.feeds.list_summaries().await.unwrap()[0].fetch_error.clone() };
    assert_eq!(shown().await.as_deref(), Some("抓取订阅失败: network timeout"));
    let id = fixture.feed_ids[0];
    let kind = "SELECT fetch_error_kind FROM feeds WHERE id = ";
    assert_eq!(fixture.library.text(format!("{kind}{id}")).await.as_deref(), Some("fetch"));
    fixture
        .library
        .exec(format!("UPDATE feeds SET fetch_error_kind = 'storage' WHERE id = {id}"))
        .await;
    assert_eq!(shown().await.as_deref(), Some("上次刷新时本地存储出错，请稍后重试"));
    fixture.library.exec(format!("UPDATE feeds SET fetch_error_kind = NULL WHERE id = {id}")).await;
    assert_eq!(shown().await.as_deref(), Some("上次刷新失败"));
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_contract_refresh_all_aggregates_outcomes_in_target_order() {
    let fixture = build_library_fixture(
        &["https://example.com/feed-1.xml", "https://example.com/feed-2.xml"],
        vec![
            updated_output("Feed One", vec![sample_entry(1), sample_entry(2)]),
            FeedRefreshSourceOutput::NotModified(metadata(
                "etag-2",
                "Thu, 02 Apr 2026 10:00:00 GMT",
            )),
        ],
    )
    .await;

    let outcome = fixture
        .service
        .refresh_all(RefreshAllInput { max_concurrency: 1 })
        .await
        .expect("refresh all");

    assert_eq!(outcome.feeds.len(), 2);
    assert_eq!(outcome.updated_count(), 1);
    assert_eq!(outcome.not_modified_count(), 1);
    assert!(!outcome.has_failures());
    assert_eq!(outcome.feeds[0].feed_id, fixture.feed_ids[0]);
    assert_eq!(outcome.feeds[1].feed_id, fixture.feed_ids[1]);

    let first_entries = fixture
        .library
        .entries
        .list_entries(&EntryQuery { feed_id: Some(fixture.feed_ids[0]), ..EntryQuery::default() })
        .await
        .expect("list first feed entries");
    assert_eq!(first_entries.len(), 2);

    let second_entries = fixture
        .library
        .entries
        .list_entries(&EntryQuery { feed_id: Some(fixture.feed_ids[1]), ..EntryQuery::default() })
        .await
        .expect("list second feed entries");
    assert!(second_entries.is_empty());
}

/// RFC 9110 §15.4.5：304 不要求重发 `Last-Modified`；200 会带 ETag 时 304 必须带 ETag，
/// 但仍有服务器省略，保留它属于兼容处理。丢掉某个校验器就失去相应的条件请求能力，
/// 全部丢失时下一轮刷新退化为无条件全量抓取。
#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn refresh_contract_not_modified_keeps_validators_the_server_did_not_resend() {
    let fixture = build_library_fixture(
        &["https://example.com/feed.xml"],
        vec![
            updated_output("Example Feed", vec![sample_entry(1)]),
            FeedRefreshSourceOutput::NotModified(RefreshHttpMetadata {
                etag: Some("etag-1".to_string()),
                last_modified: None,
            }),
            FeedRefreshSourceOutput::NotModified(RefreshHttpMetadata::default()),
        ],
    )
    .await;
    let feed_id = fixture.feed_ids[0];
    fixture.service.refresh_feed(feed_id).await.expect("initial refresh");

    for _ in 0..2 {
        let outcome = fixture.service.refresh_feed(feed_id).await.expect("conditional refresh");
        assert!(matches!(outcome.result, rssr_application::RefreshFeedResult::NotModified));
        let stored =
            fixture.library.feeds.get_feed(feed_id).await.expect("read feed").expect("feed exists");
        assert_eq!(stored.etag.as_deref(), Some("etag-1"));
        assert_eq!(stored.last_modified.as_deref(), Some("Wed, 01 Apr 2026 10:00:00 GMT"));
        assert_eq!(stored.fetch_error, None);
    }
}
