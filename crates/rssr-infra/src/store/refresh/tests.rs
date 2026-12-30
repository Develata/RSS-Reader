use super::{FeedRefreshUpdate, begin_refresh, commit_update};
use crate::store::{connection, migrate};
use rssr_application::{ParsedEntryData, ParsedFeedUpdate};
use rusqlite::Connection;

#[test]
fn publishing_a_short_response_does_not_scan_the_subscription_history() {
    const NOW: &str = "2026-12-31T00:00:00Z";
    // Use an independent connection, never replace a worker's cancellation handler.
    let mut db = Connection::open_in_memory().unwrap();
    connection::configure(&db, connection::Role::Writer).unwrap();
    migrate::migrate(&mut db, NOW).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute_batch(&format!(
        "INSERT INTO feeds(id, url, created_at, updated_at)
         VALUES (1, 'https://example.org/rss', '{NOW}', '{NOW}');
         WITH RECURSIVE series(n) AS (
             VALUES(1) UNION ALL SELECT n+1 FROM series WHERE n < 4096
         )
         INSERT INTO entries(feed_id, external_id, dedup_key, title, title_search,
                             first_seen_at, created_at, updated_at)
         SELECT 1, 'e'||n, 'e'||n, 'entry', 'entry', '{NOW}', '{NOW}', '{NOW}'
         FROM series;"
    ))
    .unwrap();
    let update = FeedRefreshUpdate {
        metadata: Default::default(),
        feed: ParsedFeedUpdate {
            title: None,
            site_url: None,
            description: None,
            entries: vec![ParsedEntryData {
                external_id: "e17".into(),
                dedup_key: "e17".into(),
                url: None,
                title: "entry".into(),
                author: None,
                summary: None,
                content_html: None,
                content_text: None,
                published_at: None,
                updated_at_source: None,
            }],
        },
    };
    // One indexed hit takes far fewer than 4,096 VM instructions. Even a single
    // COUNT of this feed takes more, regardless of wall time or the disk cache.
    tx.progress_handler(4096, Some(|| true)).unwrap();
    let request = begin_refresh(&tx, 1, None).unwrap().unwrap();
    assert_eq!(commit_update(&tx, &request, &update, NOW).unwrap(), Some(0));
    tx.commit().unwrap();
}
