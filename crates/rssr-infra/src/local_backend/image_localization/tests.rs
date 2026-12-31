use std::sync::{Arc, Mutex};
use std::time::Duration;

use rssr_application::{
    FeedRefreshUpdate, ParsedEntryData, ParsedFeedUpdate, RefreshCommit,
    RefreshLocalizationCandidate, RefreshStorePort,
};
use rssr_domain::{FeedRepository, NewFeedSubscription};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;
use url::Url;

use super::{BodyAssetLocalizer, ImageLocalizationWorker};
use crate::store::{
    LibraryEntries, LibraryFeeds, LibraryRefreshStore, LibraryStore, LocalizedBody,
};

struct Library {
    store: LibraryStore,
    entries: Arc<LibraryEntries>,
    feed_id: i64,
}

impl Library {
    async fn new() -> Self {
        let store = LibraryStore::open_in_memory().await.unwrap();
        let feed = LibraryFeeds::new(store.clone())
            .upsert_subscription(&NewFeedSubscription {
                site_url: None,
                url: Url::parse("https://example.com/feed.xml").unwrap(),
                title: Some("Example".into()),
                source_title: None,
                folder: None,
            })
            .await
            .unwrap();
        Self { entries: Arc::new(LibraryEntries::new(store.clone())), store, feed_id: feed.id }
    }

    async fn commit(&self, entries: Vec<ParsedEntryData>) -> Vec<RefreshLocalizationCandidate> {
        let refresh = LibraryRefreshStore::new(self.store.clone());
        let target = refresh.begin_refresh(self.feed_id, None).await.unwrap().unwrap();
        let candidates = entries
            .iter()
            .filter_map(|entry| {
                RefreshLocalizationCandidate::from_entry(entry, target.candidate.generation)
            })
            .collect();
        refresh
            .commit(
                &target,
                RefreshCommit::Updated {
                    update: FeedRefreshUpdate {
                        metadata: Default::default(),
                        feed: ParsedFeedUpdate {
                            title: None,
                            site_url: None,
                            description: None,
                            entries,
                        },
                    },
                },
            )
            .await
            .unwrap();
        candidates
    }

    fn worker(&self) -> ImageLocalizationWorker {
        ImageLocalizationWorker::new(
            self.entries.clone(),
            BodyAssetLocalizer::new(),
            BodyAssetLocalizer::for_reader_entry(),
        )
    }

    async fn html(&self, id: i64) -> String {
        self.entries.get_entry(id).await.unwrap().unwrap().content_html.unwrap()
    }
}

fn entry(index: usize, url: &Url, html: &str) -> ParsedEntryData {
    ParsedEntryData {
        external_id: format!("entry-{index}"),
        dedup_key: format!("entry-{index}"),
        url: Some(url.clone()),
        title: format!("Entry {index}"),
        author: None,
        summary: None,
        content_html: Some(html.to_owned()),
        content_text: None,
        published_at: None,
        updated_at_source: None,
    }
}

struct ImageServer {
    url: Url,
    requests: Arc<Mutex<Vec<String>>>,
    requested: Arc<Notify>,
    release_slow: Arc<Notify>,
    task: tokio::task::JoinHandle<()>,
}

impl ImageServer {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url =
            Url::parse(&format!("http://{}/article", listener.local_addr().unwrap())).unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let requested = Arc::new(Notify::new());
        let release_slow = Arc::new(Notify::new());
        let task = tokio::spawn({
            let requests = Arc::clone(&requests);
            let requested = Arc::clone(&requested);
            let release_slow = Arc::clone(&release_slow);
            async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut buffer = [0; 4096];
                    let length = stream.read(&mut buffer).await.unwrap();
                    let request = String::from_utf8_lossy(&buffer[..length]);
                    let path = request.split_whitespace().nth(1).unwrap_or_default().to_owned();
                    requests.lock().unwrap().push(path.clone());
                    requested.notify_one();
                    if path == "/slow.png" {
                        release_slow.notified().await;
                    }
                    if path == "/big.png" {
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: image/png\r\nContent-Length: 65536\r\n\r\n").await;
                        let _ = stream.write_all(&vec![1; 65536]).await;
                        continue;
                    }
                    let response = if matches!(
                        path.as_str(),
                        "/success.png" | "/image-5.png" | "/slow.png"
                    ) {
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: image/png\r\nContent-Length: 4\r\n\r\n1234"
                    } else {
                        "HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
                    };
                    let _ = stream.write_all(response.as_bytes()).await;
                }
            }
        });
        Self { url, requests, requested, release_slow, task }
    }

    async fn wait_for_request(&self) {
        tokio::time::timeout(Duration::from_secs(5), self.requested.notified()).await.unwrap();
    }
}

impl Drop for ImageServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[tokio::test]
async fn oversized_picture_is_an_attempt_not_a_stored_derivative() {
    // Every source in one picture is a rewrite target for the same download.
    // This exceeds the HTML expansion limit, never the image download limit.
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let html =
        format!("<picture>{}<img src=/big.png></picture>", "<source srcset=/big.png>".repeat(20));
    let candidates = library.commit(vec![entry(0, &server.url, &html)]).await;
    let worker = library.worker();
    let changed = worker.localize_entry_on_demand(1).await.unwrap();
    let after_reader = library.html(1).await;
    worker.spawn(library.feed_id, candidates).unwrap().await.unwrap();
    let after_background = library.html(1).await;
    let requests = server.requests.lock().unwrap().clone();
    library.store.close().await.unwrap();
    assert_eq!(
        (changed, after_reader == html, after_background == html, requests.len()),
        (false, true, true, 2),
        "both attempts must keep the exact source eligible for retry"
    );
    assert!(requests.iter().all(|path| path == "/big.png"));
    let report =
        BodyAssetLocalizer::new().localize_html_images_reporting(&html, Some(&server.url)).await;
    assert!(report.requested_images);
    assert_eq!(report.localized_images, 0);
    assert_eq!(report.html, crate::html::normalize_html_for_live_display(&html, Some(&server.url)));
    assert_ne!(report.html, html, "the display fallback would change the stored bytes");
}

#[tokio::test]
async fn no_image_localization_skips_fallback_text_and_the_trailing_hash() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let library = Library::new().await;
    let mut source = entry(
        0,
        &Url::parse("https://example.com/a").unwrap(),
        "<p>img source</p><img src='data:image/png;base64,AA=='>",
    );
    source.content_text = Some("unrelated".repeat(4096));
    let candidates = library.commit(vec![source]).await;
    let queries = Arc::new(AtomicUsize::new(0));
    let count = queries.clone();
    // This private library uses one connection. Count fresh SELECTs and
    // reject reads that materialize fields unrelated to image localization.
    library
        .store
        .read(move |conn| {
            conn.authorizer(Some(move |context: AuthContext<'_>| match context.action {
                AuthAction::Select => {
                    count.fetch_add(1, Ordering::Relaxed);
                    Authorization::Allow
                }
                AuthAction::Read {
                    table_name: "entries",
                    column_name: "id" | "feed_id" | "dedup_key" | "url",
                }
                | AuthAction::Read {
                    table_name: "entry_contents",
                    column_name: "entry_id" | "content_html",
                }
                | AuthAction::Read {
                    table_name: "feeds",
                    column_name: "id" | "generation" | "is_deleted",
                } => Authorization::Allow,
                AuthAction::Read { .. } => Authorization::Deny,
                _ => Authorization::Allow,
            }))?;
            Ok(())
        })
        .await
        .unwrap();
    assert!(!library.worker().localize_entry_on_demand(1).await.unwrap());
    assert_eq!(queries.load(Ordering::Relaxed), 1);
    let background = library
        .entries
        .body_for_localization(
            library.feed_id,
            candidates[0].generation,
            candidates[0].dedup_key.clone(),
            1024,
            super::LocalizableImageDocument::may_request_images,
        )
        .await
        .unwrap();
    assert!(background.is_none());
    assert_eq!(queries.load(Ordering::Relaxed), 2);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn reader_checks_mixed_case_images_and_source_only_pictures() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let cases = [
        "正文< iMg src=/success.png>",
        "<picture><SoUrCe srcset='/success.png 1x'></picture>",
        "<p>img source</p>",
    ];
    library
        .commit(cases.iter().enumerate().map(|(i, html)| entry(i, &server.url, html)).collect())
        .await;
    let worker = library.worker();
    for (id, copies) in [(1, 1), (2, 2)] {
        assert!(worker.localize_entry_on_demand(id).await.unwrap());
        // The server sends exactly b"1234". The source has both src and srcset.
        assert_eq!(
            library.html(id).await.matches(r#""data:image/png;base64,MTIzNA==""#).count(),
            copies
        );
    }
    assert!(!worker.localize_entry_on_demand(3).await.unwrap());
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn reader_localization_does_not_write_through_a_reactivated_subscription() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let html = "<img src=/slow.png>";
    let original = library.commit(vec![entry(0, &server.url, html)]).await;
    let worker = library.worker();
    let task = tokio::spawn(async move { worker.localize_entry_on_demand(1).await });
    server.wait_for_request().await;
    let feeds = LibraryFeeds::new(library.store.clone());
    feeds.set_deleted(library.feed_id, true).await.unwrap();
    assert!(!library.worker().localize_entry_on_demand(1).await.unwrap());
    feeds.set_deleted(library.feed_id, false).await.unwrap();
    let fresh = library.commit(vec![entry(0, &server.url, html)]).await;
    assert_ne!(original[0].generation, fresh[0].generation);
    server.release_slow.notify_one();
    assert!(!task.await.unwrap().unwrap());
    assert_eq!(library.html(1).await, html);
    assert_eq!(server.requests.lock().unwrap().len(), 1);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn localize_entry_on_demand_rewrites_current_entry_html() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    library.commit(vec![entry(0, &server.url, "<img src=/success.png>")]).await;
    assert!(library.worker().localize_entry_on_demand(1).await.unwrap());
    assert!(library.html(1).await.contains("data:image/png;base64,"));
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn reader_skips_missing_html_and_preserves_a_legacy_null_source_hash() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let mut plain = entry(0, &server.url, "");
    plain.content_html = None;
    plain.content_text = Some("<img src=/not-an-html-field.png>".into());
    library.commit(vec![plain, entry(1, &server.url, "<img src=/success.png>")]).await;
    library
        .store
        .write(|tx| {
            tx.execute("UPDATE entry_contents SET content_hash = NULL WHERE entry_id = 2", [])?;
            Ok(())
        })
        .await
        .unwrap();
    let worker = library.worker();
    assert!(!worker.localize_entry_on_demand(999).await.unwrap());
    assert!(!worker.localize_entry_on_demand(1).await.unwrap());
    assert!(worker.localize_entry_on_demand(2).await.unwrap());
    let stored = library.entries.get_entry(2).await.unwrap().unwrap();
    assert_eq!(stored.content_hash, None);
    assert!(stored.content_html.unwrap().contains("data:image/png;base64,"));
    assert_eq!(*server.requests.lock().unwrap(), ["/success.png"]);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn failed_first_articles_do_not_starve_later_images() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let entries = (0..13)
        .map(|index| {
            let html = if index < 5 {
                "<p>text only</p>".into()
            } else {
                format!("<img src=/image-{}.png>", index - 5)
            };
            entry(index, &server.url, &html)
        })
        .collect();
    let candidates = library.commit(entries).await;
    let worker = library.worker();
    worker.spawn(library.feed_id, candidates.clone()).unwrap().await.unwrap();
    assert_eq!(server.requests.lock().unwrap().len(), 5, "text-only bodies cost no attempts");
    assert!(!server.requests.lock().unwrap().iter().any(|path| path == "/image-5.png"));
    worker.spawn(library.feed_id, candidates.clone()).unwrap().await.unwrap();
    assert_eq!(
        server.requests.lock().unwrap().len(),
        10,
        "each round keeps its five-attempt limit"
    );
    assert!(library.html(11).await.contains("data:image/png;base64,"));
    worker.spawn(library.feed_id, candidates).unwrap().await.unwrap();
    assert_eq!(
        server.requests.lock().unwrap().iter().filter(|path| *path == "/image-5.png").count(),
        1,
        "an already localized body is skipped across subsequent rounds"
    );
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn failed_background_localization_leaves_the_source_for_retry() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let html = "<p><img src=/forbidden.png></p>";
    let candidates = library.commit(vec![entry(0, &server.url, html)]).await;
    let worker = library.worker();
    for _ in 0..2 {
        worker.spawn(library.feed_id, candidates.clone()).unwrap().await.unwrap();
        assert_eq!(library.html(1).await, html);
    }
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn queued_work_reads_current_body_and_checks_url_only_changes() {
    let server = ImageServer::start().await;
    for change_url_only in [false, true] {
        let library = Library::new().await;
        let original = entry(0, &server.url, "<img src=/success.png>");
        let candidates = library.commit(vec![original.clone()]).await;
        let worker = library.worker();
        let slots = worker.background.slots.acquire_many(2).await.unwrap();
        let task = worker.spawn(library.feed_id, candidates).unwrap();
        let mut replacement = original;
        if change_url_only {
            replacement.url = Some(server.url.join("/new-base/article").unwrap());
        } else {
            replacement.content_html = Some("<p>new source</p>".into());
        }
        let expected = replacement.content_html.clone().unwrap();
        library.commit(vec![replacement]).await;
        drop(slots);
        task.await.unwrap();
        assert_eq!(library.html(1).await, expected);
        assert!(server.requests.lock().unwrap().is_empty(), "stale source never starts a request");
        library.store.close().await.unwrap();
    }
}

#[tokio::test]
async fn source_changed_during_request_cannot_be_overwritten() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let candidates = library.commit(vec![entry(0, &server.url, "<img src=/slow.png>")]).await;
    let task = library.worker().spawn(library.feed_id, candidates).unwrap();
    server.wait_for_request().await;
    library.commit(vec![entry(0, &server.url, "<p>new source</p>")]).await;
    server.release_slow.notify_one();
    task.await.unwrap();
    assert_eq!(library.html(1).await, "<p>new source</p>");
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn reactivated_subscription_rejects_old_generation_even_with_identical_source() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let html = "<img src=/slow.png>";
    let candidates = library.commit(vec![entry(0, &server.url, html)]).await;
    let generation = candidates[0].generation;
    let task = library.worker().spawn(library.feed_id, candidates).unwrap();
    server.wait_for_request().await;
    let feeds = LibraryFeeds::new(library.store.clone());
    feeds.set_deleted(library.feed_id, true).await.unwrap();
    feeds.set_deleted(library.feed_id, false).await.unwrap();
    let replacement = library.commit(vec![entry(0, &server.url, html)]).await;
    assert_ne!(replacement[0].generation, generation);
    server.release_slow.notify_one();
    task.await.unwrap();
    assert_eq!(library.html(1).await, html);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn reader_derivative_wins_over_slower_background_request() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let html = "<img src=/slow.png>";
    let candidates = library.commit(vec![entry(0, &server.url, html)]).await;
    let candidate = candidates[0].clone();
    let task = library.worker().spawn(library.feed_id, candidates).unwrap();
    server.wait_for_request().await;
    let reader_html = "<p>reader-localized version</p>";
    assert!(
        library
            .entries
            .update_localized_body(
                library.feed_id,
                candidate.generation,
                LocalizedBody {
                    dedup_key: candidate.dedup_key,
                    expected_content_hash: Some(candidate.source_content_hash),
                    base_html: Arc::from(html),
                    localized_html: reader_html.into(),
                }
            )
            .await
            .unwrap()
    );
    server.release_slow.notify_one();
    task.await.unwrap();
    assert_eq!(library.html(1).await, reader_html);
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn cancelled_round_releases_admission_and_keeps_progress() {
    let server = ImageServer::start().await;
    let library = Library::new().await;
    let candidates = library
        .commit(vec![
            entry(0, &server.url, "<img src=/slow.png>"),
            entry(1, &server.url, "<img src=/success.png>"),
        ])
        .await;
    let worker = library.worker();
    let task = worker.spawn(library.feed_id, candidates.clone()).unwrap();
    server.wait_for_request().await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    server.release_slow.notify_one();
    // Both candidates are offered again; the second article must be first.
    let next = worker.spawn(library.feed_id, candidates).unwrap();
    // A wraparound may eventually retry the slow first image; release that too.
    server.release_slow.notify_one();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if server.requests.lock().unwrap().len() >= 3 {
                break;
            }
            server.requested.notified().await;
        }
    })
    .await
    .unwrap();
    server.release_slow.notify_one();
    next.await.unwrap();
    assert_eq!(server.requests.lock().unwrap()[1], "/success.png");
    assert!(library.html(2).await.contains("data:image/png;base64,"));
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn localization_read_obeys_utf8_byte_budget_and_generation() {
    let library = Library::new().await;
    let html = "<p>正文</p>";
    let candidates =
        library.commit(vec![entry(0, &Url::parse("https://example.com/").unwrap(), html)]).await;
    let candidate = &candidates[0];
    assert!(
        library
            .entries
            .body_for_localization(
                library.feed_id,
                candidate.generation,
                candidate.dedup_key.clone(),
                html.len(),
                |_| true,
            )
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        library
            .entries
            .body_for_localization(
                library.feed_id,
                candidate.generation,
                candidate.dedup_key.clone(),
                html.len() - 1,
                |_| true,
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        library
            .entries
            .body_for_localization(
                library.feed_id,
                candidate.generation + 1,
                candidate.dedup_key.clone(),
                html.len(),
                |_| true,
            )
            .await
            .unwrap()
            .is_none()
    );
    library.store.close().await.unwrap();
}

#[tokio::test]
async fn a_queued_relative_image_uses_only_the_base_it_was_given() {
    // Both responses omit the body. An omitted link keeps the original URL,
    // whereas a changed link moves the same relative image to another path.
    for moved in [false, true] {
        let server = ImageServer::start().await;
        let library = Library::new().await;
        let html = "<img src=success.png>";
        let mut article = entry(0, &server.url, html);
        let candidates = library.commit(vec![article.clone()]).await;
        let worker = library.worker();
        let slots = worker.background.slots.acquire_many(2).await.unwrap();
        let task = worker.spawn(library.feed_id, candidates).unwrap();

        article.content_html = None;
        article.url = moved.then(|| server.url.join("/new-base/article").unwrap());
        assert!(library.commit(vec![article]).await.is_empty());
        drop(slots);
        task.await.unwrap();
        let stored = library.html(1).await;
        let requests = server.requests.lock().unwrap().clone();
        library.store.close().await.unwrap();
        if moved {
            assert!(requests.is_empty(), "never fetch the obsolete base");
            assert_eq!(stored, html);
        } else {
            assert_eq!(requests, ["/success.png"]);
            assert!(stored.contains("data:image/png;base64,"));
        }
    }
}

#[tokio::test]
async fn moving_an_article_without_a_new_body_rejects_both_in_flight_writers() {
    for reader in [false, true] {
        let server = ImageServer::start().await;
        let library = Library::new().await;
        let html = "<img src=slow.png>";
        let mut article = entry(0, &server.url, html);
        let candidates = library.commit(vec![article.clone()]).await;
        let worker = library.worker();
        let task = if reader {
            tokio::spawn(async move {
                assert!(!worker.localize_entry_on_demand(1).await.unwrap());
            })
        } else {
            worker.spawn(library.feed_id, candidates).unwrap()
        };
        server.wait_for_request().await;
        article.url = Some(server.url.join("/new-base/article").unwrap());
        article.content_html = None;
        assert!(library.commit(vec![article]).await.is_empty());
        server.release_slow.notify_one();
        task.await.unwrap();
        assert_eq!(library.html(1).await, html);
        // A later visit must consult the new base. The fixture answers that URL with a miss.
        assert!(!library.worker().localize_entry_on_demand(1).await.unwrap());
        let requests = server.requests.lock().unwrap().clone();
        library.store.close().await.unwrap();
        assert_eq!(requests, ["/slow.png", "/new-base/slow.png"]);
    }
}

#[tokio::test]
async fn identical_body_and_key_do_not_authorize_a_replacement_row() {
    let library = Library::new().await;
    let html = "<img src=slow.png>";
    let article = entry(0, &Url::parse("https://example.com/article").unwrap(), html);
    let first = library.commit(vec![article.clone()]).await;
    let source = library.entries.reader_localization(1, |_| true).await.unwrap().unwrap();
    library
        .store
        .write(|tx| {
            tx.execute("DELETE FROM entries WHERE id = 1", [])?;
            Ok(())
        })
        .await
        .unwrap();
    let second = library.commit(vec![article]).await;
    assert_eq!(first, second);
    assert!(!library.entries.save_localization(source, "stale".into()).await.unwrap());
    assert_eq!(library.html(2).await, html);
    library.store.close().await.unwrap();
}
