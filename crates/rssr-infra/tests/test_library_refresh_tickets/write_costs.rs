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

async fn commit(library: &Library, jobs: Vec<(RefreshRequest, RefreshCommit)>) {
    let commits = jobs.into_iter().map(|(request, response)| async move {
        let outcome = library.refresh.commit(&request, response).await.unwrap();
        assert!(!outcome.superseded);
        assert_eq!(outcome.inserted_count, 0);
    });
    join_all(commits).await;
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
                    // Leave SQLite auto-checkpointing enabled. File length
                    // measures WAL footprint, not cumulative disk traffic.
                    let busy: i64 = probe
                        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
                        .unwrap();
                    assert_eq!(busy, 0);
                    assert_eq!(wal.metadata().unwrap().len(), 0);
                    let refresh = commit(&library, jobs);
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
