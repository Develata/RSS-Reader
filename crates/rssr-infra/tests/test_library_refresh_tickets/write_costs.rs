//! File-backed measurements only. Never interpret machine timings as CI thresholds.
use std::time::Instant;

use futures_util::future::join_all;
use rssr_application::{ParsedEntryData, RefreshCommit, RefreshRequest, RefreshStorePort};
use rssr_domain::EntryIndexRepository;
use rssr_infra::store::LibraryStore;
use rusqlite::{Connection, OpenFlags};

use super::TempDir;
use super::library::{Library, entry, updated};

const REFRESH_ENTRIES: usize = 100;

fn articles(start: usize, end: usize, revision: usize) -> Vec<ParsedEntryData> {
    (start..end)
        .map(|i| ParsedEntryData {
            summary: Some("s".repeat(400)),
            content_html: Some(format!("<p>{revision:04} {}</p>", "x".repeat(512))),
            ..entry(&format!("article-{i}"))
        })
        .collect()
}

// Keep the response construction, ticket issuance and checkpoint out of the timer.
async fn prepare(
    library: &Library,
    feeds: &[i64],
    case: &str,
    revision: usize,
) -> Vec<(RefreshRequest, RefreshCommit)> {
    let mut jobs = Vec::new();
    if case == "idle" {
        return jobs;
    }
    for &feed in feeds {
        let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
        let response = if case == "304" {
            RefreshCommit::NotModified { metadata: Default::default() }
        } else {
            updated(articles(0, REFRESH_ENTRIES, revision))
        };
        jobs.push((request, response));
    }
    jobs
}

async fn commit(library: &Library, jobs: Vec<(RefreshRequest, RefreshCommit)>, inserted: u64) {
    let commits = jobs.into_iter().map(|(request, response)| async move {
        let outcome = library.refresh.commit(&request, response).await.unwrap();
        assert!(!outcome.superseded);
        assert_eq!(outcome.inserted_count, inserted);
    });
    join_all(commits).await;
}

fn reset_wal(probe: &Connection, wal: &std::path::Path) {
    // Leave SQLite auto-checkpointing enabled. File length
    // measures WAL footprint, not cumulative disk traffic.
    let busy: i64 =
        probe.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0)).unwrap();
    assert_eq!(busy, 0);
    assert_eq!(wal.metadata().unwrap().len(), 0);
}

/// Compare metadata-only, repeated and changed responses. Run each both alone
/// (WAL of the refresh commits) and with a user action on the same writer.
#[tokio::test]
#[ignore = "local storage measurement"]
async fn measure_refresh_writes() {
    let dir = TempDir::new("write-costs");
    let path = dir.0.join("library.sqlite3");
    let library = Library::over(LibraryStore::open(&path).await.unwrap());
    let mut feeds = Vec::new();
    for i in 0..200 {
        feeds.push(library.add_feed(&format!("https://example.com/{i}.xml")).await.id);
    }
    let probe = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    let wal = dir.0.join("library.sqlite3-wal");
    let mut revision = 0;
    let mut starred = false;
    println!("entries,trial,case,refresh_us,wal_file_bytes,star_us");
    for (start, end) in [(0, 250), (250, 1250)] {
        for &feed in &feeds {
            assert_eq!(library.seed(feed, articles(start, end, 0)).await, (end - start) as u64);
        }
        let size = library.scalar("SELECT count(*) FROM entries").await;
        assert_eq!(size, (end * feeds.len()) as i64);
        let id = library.scalar("SELECT min(id) FROM entries").await;
        let active = &feeds[..4];
        for trial in 1..=5 {
            for case in ["idle", "304", "same", "changed"] {
                for with_star in [false, true] {
                    if case == "idle" && !with_star {
                        continue;
                    }
                    if case == "changed" {
                        revision += 1;
                    }
                    let jobs = prepare(&library, active, case, revision).await;
                    reset_wal(&probe, &wal);
                    let refresh = commit(&library, jobs, 0);
                    if with_star {
                        // Poll the refreshes first. Report end-to-end action latency,
                        // not an inferred lock wait or a guaranteed contention event.
                        starred = !starred;
                        let action = async {
                            let start = Instant::now();
                            assert!(library.entries.set_starred(id, starred).await.unwrap());
                            start.elapsed().as_micros()
                        };
                        let (_, latency) = tokio::join!(biased; refresh, action);
                        println!("{size},{trial},{case},,,{latency}");
                    } else {
                        let start = Instant::now();
                        refresh.await;
                        let elapsed = start.elapsed().as_micros();
                        println!(
                            "{size},{trial},{case},{elapsed},{},",
                            wal.metadata().unwrap().len()
                        );
                    }
                }
            }
        }
        let bodies: i64 = probe
            .query_row(
                "SELECT count(*) FROM entry_contents WHERE content_html LIKE ?1",
                [format!("<p>{revision:04} %")],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(bodies, (active.len() * REFRESH_ENTRIES) as i64);
        assert_eq!(library.scalar("SELECT count(*) FROM entries").await, size);
        assert_eq!(
            library.scalar("SELECT count(*) FROM entries WHERE is_starred").await,
            i64::from(starred)
        );
    }
    drop(probe);
    library.store.close().await.unwrap();
}

/// Exercise lookup misses as well as hits. Each trial uses fresh keys for the inserts.
#[tokio::test]
#[ignore = "local storage measurement"]
async fn measure_refresh_mix() {
    let dir = TempDir::new("refresh-mix");
    let path = dir.0.join("library.sqlite3");
    let library = Library::over(LibraryStore::open(&path).await.unwrap());
    let mut feeds = Vec::new();
    for i in 0..200 {
        let feed = library.add_feed(&format!("https://example.com/{i}.xml")).await;
        assert_eq!(library.seed(feed.id, articles(0, 250, 0)).await, 250);
        feeds.push(feed.id);
    }
    let probe = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
    let wal = dir.0.join("library.sqlite3-wal");
    println!("trial,case,refresh_us,wal_file_bytes");
    for trial in 1..=7 {
        let start = 1000 + 105 * trial;
        let mut retitled = articles(150, 250, 0);
        for article in &mut retitled {
            article.title.push_str(&format!("-v{trial}"));
        }
        let mut mixed = articles(0, 90, 0);
        mixed.extend(articles(90, 95, trial));
        mixed.extend(articles(start, start + 5, 0));
        for (case, batch, inserted) in [
            ("new", articles(start + 5, start + 105, 0), 100),
            ("retitled", retitled, 0),
            ("mixed", mixed, 5),
        ] {
            let mut jobs = Vec::new();
            for &feed in &feeds[..4] {
                let request = library.refresh.begin_refresh(feed, None).await.unwrap().unwrap();
                jobs.push((request, updated(batch.clone())));
            }
            reset_wal(&probe, &wal);
            let clock = Instant::now();
            commit(&library, jobs, inserted).await;
            let elapsed = clock.elapsed().as_micros();
            println!("{trial},{case},{elapsed},{}", wal.metadata().unwrap().len());
        }
    }
    assert_eq!(library.scalar("SELECT count(*) FROM entries").await, 50_000 + 7 * 4 * 105);
    assert_eq!(library.scalar("SELECT count(*) FROM entries WHERE title LIKE '%-v7'").await, 400);
    assert_eq!(
        library
            .scalar("SELECT count(*) FROM entry_contents WHERE content_html LIKE '<p>0007 %'")
            .await,
        20
    );
    drop(probe);
    library.store.close().await.unwrap();
}

/// Hold the response fixed and vary the history of a *single* subscription.
/// Seeding and ticket issuance are outside the measured interval.
#[tokio::test]
#[ignore = "local storage measurement"]
async fn measure_refresh_history() {
    let dir = TempDir::new("refresh-history");
    let library = Library::over(LibraryStore::open(dir.0.join("library.sqlite3")).await.unwrap());
    let feed = library.add_feed("https://example.com/history.xml").await.id;
    assert_eq!(library.seed(feed, articles(0, 100, 0)).await, 100);
    println!("history,trial,returned,refresh_us");
    let mut size = 100;
    for history in [100, 50_000, 250_000] {
        while size < history {
            let end = (size + 5_000).min(history);
            library
                .exec(format!(
                    "WITH RECURSIVE series(n) AS (
                         VALUES({size}) UNION ALL SELECT n+1 FROM series WHERE n+1 < {end}
                     )
                     INSERT INTO entries(feed_id, external_id, dedup_key, title, title_search,
                                         first_seen_at, created_at, updated_at)
                     SELECT {feed}, 'old-'||n, 'old-'||n, 'old', 'old',
                            '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
                     FROM series"
                ))
                .await;
            size = end;
        }
        assert_eq!(library.scalar("SELECT COUNT(*) FROM entries").await, history);
        for trial in 1..=9 {
            for returned in [0, 1, 100] {
                let request = super::begin(&library, feed).await;
                let response = updated(articles(0, returned, 0));
                let clock = Instant::now();
                let result = library.refresh.commit(&request, response).await.unwrap();
                let elapsed = clock.elapsed().as_micros();
                assert!(!result.superseded);
                assert_eq!(result.inserted_count, 0);
                println!("{history},{trial},{returned},{elapsed}");
            }
        }
        assert_eq!(library.scalar("SELECT COUNT(*) FROM entries").await, history);
    }
    library.store.close().await.unwrap();
}

/// Transfer of large bodies after computing their source hash. Keep construction,
/// ticket issuance, the first insert and readback outside of the timed interval.
#[tokio::test]
#[ignore = "local storage measurement"]
async fn measure_refresh_payload() {
    let dir = TempDir::new("refresh-payload");
    let path = dir.0.join("library.sqlite3");
    let library = Library::over(LibraryStore::open(&path).await.unwrap());
    let feed = library.add_feed("https://example.com/payload.xml").await.id;
    println!("bytes,trial,case,refresh_us");
    for bytes in [512, 65_536, 4_194_304] {
        let article = |revision| ParsedEntryData {
            content_html: Some(format!("{revision:02}{}", "x".repeat(bytes - 2))),
            ..entry(&format!("payload-{bytes}"))
        };
        assert_eq!(library.seed(feed, vec![article(0)]).await, 1);
        for trial in 1..=9 {
            for (case, revision) in [("same", trial - 1), ("changed", trial)] {
                let request = super::begin(&library, feed).await;
                let response = updated(vec![article(revision)]);
                let start = Instant::now();
                let result = library.refresh.commit(&request, response).await.unwrap();
                let elapsed = start.elapsed().as_micros();
                assert!(!result.superseded);
                assert_eq!(result.inserted_count, 0);
                println!("{bytes},{trial},{case},{elapsed}");
            }
        }
        assert_eq!(
            library
                .scalar(
                    "SELECT count(*) FROM entry_contents WHERE substr(content_html, 1, 2) = '09'"
                )
                .await,
            library.scalar("SELECT count(*) FROM entries").await
        );
    }
    library.store.close().await.unwrap();
}
