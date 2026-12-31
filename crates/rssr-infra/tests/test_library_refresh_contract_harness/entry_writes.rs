//! Assert row-level effects on both SQLite hosts without relying on clock resolution or WAL size.
use super::{Library, metadata, sample_entry};
use rssr_application::{ParsedEntryData, RefreshCommit, RefreshFailure, RefreshStorePort};
use rssr_domain::{EntryContentRepository, EntryIndexRepository, FeedRepository};
use time::OffsetDateTime;

async fn seeded(entry: &ParsedEntryData) -> (Library, i64, i64) {
    let library = Library::memory().await;
    let feed = library.add_feed("https://example.com/feed.xml").await;
    assert_eq!(library.seed(feed.id, vec![entry.clone()]).await, 1);
    let id = library.scalar("SELECT id FROM entries").await;
    library.entries.set_read(id, true).await.unwrap();
    library.entries.set_starred(id, true).await.unwrap();
    library.exec("UPDATE entries SET updated_at = '2000-01-01T00:00:00Z'").await;
    (library, feed.id, id)
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn repeated_articles_publish_feed_state_without_rewriting_articles() {
    let mut item = sample_entry(1);
    item.updated_at_source = Some(OffsetDateTime::UNIX_EPOCH);
    let (library, feed, id) = seeded(&item).await;
    let original = library.entries.get_entry(id).await.unwrap();
    let failure = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
    library
        .refresh
        .commit(&failure, RefreshCommit::Failed { failure: RefreshFailure::fetch("offline", None) })
        .await
        .unwrap();
    library
        .exec(
            "UPDATE feeds SET last_success_at = '2000-01-01T00:00:00Z';
             CREATE TRIGGER reject_index BEFORE UPDATE ON entries
             BEGIN SELECT RAISE(ABORT, 'unexpected index rewrite'); END;
             CREATE TRIGGER reject_body_insert BEFORE INSERT ON entry_contents
             BEGIN SELECT RAISE(ABORT, 'unexpected body insert'); END;
             CREATE TRIGGER reject_body BEFORE UPDATE ON entry_contents
             BEGIN SELECT RAISE(ABORT, 'unexpected body rewrite'); END;",
        )
        .await;

    // Published times are stored to whole seconds. Missing link, times and body retain old values.
    let mut rounded = item.clone();
    rounded.published_at = rounded.published_at.map(|t| t + time::Duration::milliseconds(250));
    let partial = ParsedEntryData {
        url: None,
        published_at: None,
        updated_at_source: None,
        content_html: None,
        content_text: None,
        ..item.clone()
    };
    let mut response = super::library::updated(vec![item, rounded, partial]);
    let RefreshCommit::Updated { update } = &mut response else { unreachable!() };
    update.metadata = metadata("new-etag", "Thu, 02 Apr 2026 10:00:00 GMT");
    let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
    let outcome = library.refresh.commit(&request, response).await.unwrap();
    assert!(!outcome.superseded);
    assert_eq!(outcome.inserted_count, 0);
    let stored = library.feeds.get_feed(feed).await.unwrap().unwrap();
    assert_eq!(stored.etag.as_deref(), Some("new-etag"));
    assert!(stored.fetch_error.is_none());
    assert_eq!(stored.last_success_at, stored.last_fetched_at);
    assert!(stored.last_success_at.unwrap().year() > 2000);
    assert_eq!(library.scalar("SELECT refresh_published FROM feeds").await, 3);
    assert_eq!(library.scalar("SELECT seq FROM sqlite_sequence WHERE name='entries'").await, id);
    assert_eq!(library.entries.get_entry(id).await.unwrap(), original);
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn body_only_refresh_updates_the_article_clock_without_rewriting_index_fields() {
    let mut item = sample_entry(1);
    let (library, feed, id) = seeded(&item).await;
    let mut expected = library.entries.get_entry_record(id).await.unwrap().unwrap();
    library
        .exec(
            "CREATE TRIGGER reject_reindex BEFORE UPDATE OF title, title_search, published_at,
             external_id, url, author, summary, has_content, updated_at_source ON entries
             BEGIN SELECT RAISE(ABORT, 'unexpected reindex'); END;",
        )
        .await;
    item.content_html = Some("<p>changed</p>".into());
    assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
    let content = library.entries.get_content(id).await.unwrap().unwrap();
    assert_eq!(content.content_html, item.content_html);
    assert_ne!(content.updated_at, expected.updated_at);
    expected.updated_at = content.updated_at;
    assert_eq!(library.entries.get_entry_record(id).await.unwrap().unwrap(), expected);

    // A failure after writing the body rolls the entire publication back.
    library
        .exec(
            "CREATE TRIGGER reject_time BEFORE UPDATE OF updated_at ON entries
                      BEGIN SELECT RAISE(ABORT, 'clock failure'); END;",
        )
        .await;
    item.content_text = Some("another change".into());
    let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
    assert!(library.refresh.commit(&request, super::library::updated(vec![item])).await.is_err());
    assert_eq!(library.entries.get_content(id).await.unwrap().unwrap(), content);
    assert_eq!(library.scalar("SELECT refresh_published FROM feeds").await, 2);
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn index_changes_and_first_body_are_not_skipped() {
    let mut item = sample_entry(1);
    item.content_html = None;
    item.content_text = None;
    let (library, feed, id) = seeded(&item).await;
    assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
    assert_eq!(
        library.entries.get_entry_record(id).await.unwrap().unwrap().updated_at.year(),
        2000
    );

    // Updating an existing article cannot allocate an unrelated identity.
    library
        .exec(
            "CREATE TRIGGER reject_insert BEFORE INSERT ON entries
             BEGIN SELECT RAISE(ABORT, 'unexpected article insertion'); END;",
        )
        .await;
    item.content_text = Some("first".into());
    assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
    assert!(library.entries.get_entry_record(id).await.unwrap().unwrap().has_content);
    let body = library.entries.get_content(id).await.unwrap().unwrap();
    assert_eq!(body.content_text.as_deref(), Some("first"));

    item.author = None;
    assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
    assert!(library.entries.get_entry_record(id).await.unwrap().unwrap().author.is_none());
    item.summary = None;
    assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
    assert!(library.entries.get_entry_record(id).await.unwrap().unwrap().summary.is_none());
    library.exec("UPDATE entries SET title_search = 'stale'").await;
    assert_eq!(library.seed(feed, vec![item]).await, 0);
    assert_eq!(library.text("SELECT title_search FROM entries").await.as_deref(), Some("entry 1"));
    assert_eq!(library.entries.get_content(id).await.unwrap().unwrap(), body);
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn source_metadata_updates_only_rewrite_content_when_part_of_its_identity() {
    let mut item = sample_entry(1);
    let (library, feed, id) = seeded(&item).await;
    let body = library.entries.get_content(id).await.unwrap().unwrap();
    library
        .exec(
            "CREATE TRIGGER reject_body BEFORE UPDATE ON entry_contents
             BEGIN SELECT RAISE(ABORT, 'unexpected body rewrite'); END;",
        )
        .await;

    let changes: [fn(&mut ParsedEntryData); 3] = [
        |e| e.external_id = "corrected".into(),
        |e| e.published_at = Some(OffsetDateTime::UNIX_EPOCH),
        |e| e.updated_at_source = Some(OffsetDateTime::UNIX_EPOCH + time::Duration::hours(1)),
    ];
    for change in changes {
        change(&mut item);
        assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
        let row = library.entries.get_entry_record(id).await.unwrap().unwrap();
        assert_eq!(row.external_id, item.external_id);
        assert_eq!(row.published_at, item.published_at);
        assert_eq!(row.updated_at_source, item.updated_at_source);
    }
    assert_eq!(library.entries.get_content(id).await.unwrap().unwrap(), body);

    // URL and display title participate in the source hash even if the text is identical.
    library.exec("DROP TRIGGER reject_body").await;
    let changes: [fn(&mut ParsedEntryData); 2] = [
        |e| e.url = Some("https://example.com/corrected".parse().unwrap()),
        |e| e.title = "ENTRY 1".into(), // same search key, different display title
    ];
    let mut previous = body.content_hash;
    for change in changes {
        change(&mut item);
        assert_eq!(library.seed(feed, vec![item.clone()]).await, 0);
        let row = library.entries.get_entry_record(id).await.unwrap().unwrap();
        assert_eq!(row.url, item.url);
        assert_eq!(row.title, item.title);
        assert!(row.is_read && row.is_starred);
        let content = library.entries.get_content(id).await.unwrap().unwrap();
        assert_eq!(content.content_text, body.content_text);
        assert_eq!(content.content_html, body.content_html);
        assert_ne!(content.content_hash, previous);
        previous = content.content_hash;
    }
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn inserted_count_tracks_distinct_new_keys_in_publication_order() {
    let (library, feed, id) = seeded(&sample_entry(1)).await;
    let other = library.add_feed("https://example.com/other.xml").await;
    assert_eq!(library.seed(other.id, vec![sample_entry(2)]).await, 1);

    // The same key in a different feed is new. Later changes to it in this response are not.
    let mut revised = sample_entry(2);
    revised.title = "corrected".into();
    let mut existing = sample_entry(1);
    existing.summary = None;
    let response =
        vec![sample_entry(2), existing, sample_entry(3), revised.clone(), sample_entry(3), revised];
    assert_eq!(library.seed(feed, response.clone()).await, 2);
    assert_eq!(library.seed(feed, response).await, 0);
    let old = library.entries.get_entry_record(id).await.unwrap().unwrap();
    assert!(old.summary.is_none() && old.is_read && old.is_starred);
    assert_eq!(library.scalar("SELECT count(*) FROM entries WHERE title='corrected'").await, 1);
    assert_eq!(library.scalar("SELECT count(*) FROM entries").await, 4);

    // An external-ID collision on a different key must abort even earlier successful inserts.
    let mut conflict = sample_entry(4);
    conflict.external_id = sample_entry(1).external_id;
    let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
    let update = super::library::updated(vec![sample_entry(5), conflict]);
    assert!(library.refresh.commit(&request, update).await.is_err());
    assert_eq!(library.scalar("SELECT count(*) FROM entries").await, 4);
    assert_eq!(library.seed(feed, vec![sample_entry(5)]).await, 1);
}

#[cfg_attr(not(target_arch = "wasm32"), tokio::test)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
async fn a_silently_ignored_write_cannot_publish_the_batch() {
    for event in [
        "INSERT ON entries",
        "UPDATE OF title ON entries",
        "INSERT ON entry_contents",
        "UPDATE ON entry_contents",
    ] {
        let mut item = sample_entry(1);
        let (library, feed, id) = seeded(&item).await;
        let original = library.entries.get_entry(id).await.unwrap();
        library
            .exec(format!(
                "CREATE TRIGGER ignore_write BEFORE {event}
                 BEGIN SELECT RAISE(IGNORE); END;"
            ))
            .await;

        item.title = "would change the index and the source hash".into();
        let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
        let update = super::library::updated(vec![sample_entry(2), item]);
        assert!(library.refresh.commit(&request, update).await.is_err(), "{event}");
        assert_eq!(library.entries.get_entry(id).await.unwrap(), original);
        assert_eq!(library.scalar("SELECT count(*) FROM entries").await, 1);
        assert_eq!(library.scalar("SELECT count(*) FROM entry_contents").await, 1);
        assert_eq!(library.scalar("SELECT refresh_published FROM feeds").await, 1);
        assert_eq!(library.scalar("SELECT refresh_diagnosed FROM feeds").await, 2);
    }
}
