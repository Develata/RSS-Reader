//! Reader and background image localization. Reads end before network
//! work starts. Both writers compare generation, source hash and exact HTML.
use std::sync::Arc;

use rssr_domain::Result as DomainResult;
use rusqlite::{Connection, OptionalExtension, params};

use super::LibraryEntries;
use crate::store::{codec::now, error::StoreResult, feeds};

/// A localized body to write back over the body it was derived from.
///
/// `expected_content_hash` is the source hash the derivation started from, compared with `IS`
/// (rows from old versions may hold NULL). `base_html` is the stored body the derivation read:
/// the write happens only while the store still holds exactly it, so of two localizations of the
/// same source (background and reader) the slower one cannot overwrite the first.
#[derive(Debug, Clone)]
pub struct LocalizedBody {
    pub dedup_key: String,
    pub expected_content_hash: Option<String>,
    pub base_html: Arc<str>,
    pub localized_html: String,
}

/// Stored bytes and the original source hash, including legacy NULL hashes.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct LocalizationSource {
    pub html: String,
    pub content_hash: Option<String>,
}

/// Reader work starts with an entry ID, so its source and ownership must
/// come from the same snapshot. Neither the fallback text nor flags are needed.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct ReaderLocalization {
    pub feed_id: i64,
    pub generation: i64,
    pub dedup_key: String,
    pub url: Option<url::Url>,
    pub source: LocalizationSource,
}

fn entry_id_for(conn: &Connection, feed_id: i64, dedup_key: &str) -> StoreResult<Option<i64>> {
    Ok(conn
        .prepare_cached("SELECT id FROM entries WHERE feed_id = ?1 AND dedup_key = ?2")?
        .query_row(params![feed_id, dedup_key], |row| row.get(0))
        .optional()?)
}

fn update_localized_body(
    conn: &Connection,
    feed_id: i64,
    generation: i64,
    body: &LocalizedBody,
    now: &str,
) -> StoreResult<bool> {
    if feeds::active_generation(conn, feed_id)? != Some(generation) {
        return Ok(false);
    }
    let Some(entry_id) = entry_id_for(conn, feed_id, &body.dedup_key)? else {
        return Ok(false);
    };
    let changed = conn
        .prepare_cached(
            "UPDATE entry_contents SET content_html = ?2, updated_at = ?3
             WHERE entry_id = ?1 AND content_hash IS ?4 AND content_html = ?5",
        )?
        .execute(params![
            entry_id,
            body.localized_html,
            now,
            body.expected_content_hash,
            &*body.base_html
        ])?;
    if changed == 0 {
        return Ok(false);
    }
    conn.prepare_cached("UPDATE entries SET has_content = 1 WHERE id = ?1")?.execute([entry_id])?;
    Ok(true)
}

/// Reading a trailing column can traverse overflow pages for the text
/// fallback. Only fetch the hash for matching bodies, in the same snapshot.
/// The host supplies a byte filter. HTML parsing runs outside the transaction.
#[cfg(not(target_arch = "wasm32"))]
fn matching_source(
    conn: &Connection,
    entry_id: i64,
    html: rusqlite::types::ValueRef<'_>,
    matches: fn(&str) -> bool,
) -> StoreResult<Option<LocalizationSource>> {
    let html = html.as_str().map_err(rusqlite::Error::from)?;
    if !matches(html) {
        return Ok(None);
    }
    let content_hash = conn
        .prepare_cached("SELECT content_hash FROM entry_contents WHERE entry_id = ?1")?
        .query_row([entry_id], |row| row.get(0))?;
    Ok(Some(LocalizationSource { html: html.to_owned(), content_hash }))
}

/// Body localization, reached from the GUI's image localization worker.
impl LibraryEntries {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn reader_localization(
        &self,
        entry_id: i64,
        matches: fn(&str) -> bool,
    ) -> DomainResult<Option<ReaderLocalization>> {
        const READ: &str = "SELECT e.feed_id, f.generation, e.dedup_key, e.url, c.content_html
             FROM entries e
             JOIN feeds f ON f.id = e.feed_id
             JOIN entry_contents c ON c.entry_id = e.id
             WHERE e.id = ?1 AND f.is_deleted = 0 AND c.content_html IS NOT NULL";
        Ok(self
            .store
            .read(move |conn| {
                let mut stmt = conn.prepare_cached(READ)?;
                let mut rows = stmt.query([entry_id])?;
                let Some(row) = rows.next()? else { return Ok(None) };
                let Some(source) = matching_source(conn, entry_id, row.get_ref(4)?, matches)?
                else {
                    return Ok(None);
                };
                Ok(Some(ReaderLocalization {
                    feed_id: row.get(0)?,
                    generation: row.get(1)?,
                    dedup_key: row.get(2)?,
                    url: crate::store::codec::parse_optional_url(row.get(3)?)?,
                    source,
                }))
            })
            .await?)
    }

    /// Read one active-generation body within the caller's byte budget. A
    /// candidate digest is checked by the host before doing network work; this
    /// read does not claim that the stored HTML is still the source version.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn body_for_localization(
        &self,
        feed_id: i64,
        generation: i64,
        dedup_key: String,
        max_html_bytes: usize,
        matches: fn(&str) -> bool,
    ) -> DomainResult<Option<LocalizationSource>> {
        const READ: &str = "SELECT c.entry_id, c.content_html
             FROM entries e
             JOIN feeds f ON f.id = e.feed_id
             JOIN entry_contents c ON c.entry_id = e.id
             WHERE e.feed_id = ?1 AND e.dedup_key = ?2
               AND f.generation = ?3 AND f.is_deleted = 0
               AND length(CAST(c.content_html AS BLOB)) <= ?4";
        Ok(self
            .store
            .read(move |conn| {
                let mut stmt = conn.prepare_cached(READ)?;
                let mut rows =
                    stmt.query(params![feed_id, dedup_key, generation, max_html_bytes as i64])?;
                let Some(row) = rows.next()? else { return Ok(None) };
                matching_source(conn, row.get(0)?, row.get_ref(1)?, matches)
            })
            .await?)
    }

    /// The subscription and generation of an entry whose subscription is active.
    pub async fn active_entry_generation(&self, entry_id: i64) -> DomainResult<Option<(i64, i64)>> {
        Ok(self
            .store
            .read(move |conn| {
                Ok(conn
                    .prepare_cached(
                        "SELECT entries.feed_id, feeds.generation
                         FROM entries JOIN feeds ON feeds.id = entries.feed_id
                         WHERE entries.id = ?1 AND feeds.is_deleted = 0",
                    )?
                    .query_row([entry_id], |row| Ok((row.get(0)?, row.get(1)?)))
                    .optional()?)
            })
            .await?)
    }

    /// Whether the stored body is already derived from this source: same source hash, other
    /// HTML. A derived body is written only when at least one image was localized, so the
    /// background localizer skips such entries instead of downloading the images again (C1).
    pub async fn has_derived_body(
        &self,
        feed_id: i64,
        dedup_key: String,
        source_hash: String,
        source_html: Arc<str>,
    ) -> DomainResult<bool> {
        Ok(self
            .store
            .read(move |conn| {
                Ok(conn
                    .prepare_cached(
                        "SELECT EXISTS(
                             SELECT 1 FROM entries
                             JOIN entry_contents ON entry_contents.entry_id = entries.id
                             WHERE entries.feed_id = ?1 AND entries.dedup_key = ?2
                               AND entry_contents.content_hash = ?3
                               AND entry_contents.content_html <> ?4)",
                    )?
                    .query_row(params![feed_id, dedup_key, source_hash, &*source_html], |row| {
                        row.get(0)
                    })?)
            })
            .await?)
    }

    /// Writes `body` if the subscription is still in `generation` and the stored body is still
    /// the one it was derived from; returns whether it was written.
    pub async fn update_localized_body(
        &self,
        feed_id: i64,
        generation: i64,
        body: LocalizedBody,
    ) -> DomainResult<bool> {
        Ok(self
            .store
            .write(move |tx| update_localized_body(tx, feed_id, generation, &body, &now()))
            .await?)
    }
}
