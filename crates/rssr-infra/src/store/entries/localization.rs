//! Reader and background image localization. Reads end before network
//! work starts. Workers return the complete snapshot when publishing a result.
use std::sync::Arc;

use rssr_domain::Result as DomainResult;
use rusqlite::{Connection, OptionalExtension, params};

use super::LibraryEntries;
use crate::store::{codec::now, error::StoreResult};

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

/// Kept by just one worker until the network operation ends. A refresh can
/// move the article without supplying a body, leaving the source hash intact.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct LocalizationSource {
    entry_id: i64,
    pub feed_id: i64,
    generation: i64,
    dedup_key: String,
    pub url: Option<url::Url>,
    pub html: String,
    pub content_hash: Option<String>,
}

fn active_target(
    conn: &Connection,
    feed_id: i64,
    generation: i64,
    dedup_key: &str,
) -> StoreResult<Option<(i64, Option<String>)>> {
    Ok(conn
        .prepare_cached(
            "SELECT e.id, e.url FROM entries e JOIN feeds f ON f.id = e.feed_id
             WHERE e.feed_id = ?1 AND f.generation = ?2 AND e.dedup_key = ?3 AND f.is_deleted = 0",
        )?
        .query_row(params![feed_id, generation, dedup_key], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?)
}

// Both callers verify their target inside this write transaction.
fn write_derivative(
    conn: &Connection,
    entry_id: i64,
    expected_hash: Option<&str>,
    base_html: &str,
    localized_html: &str,
) -> StoreResult<bool> {
    let changed = conn
        .prepare_cached(
            "UPDATE entry_contents SET content_html = ?2, updated_at = ?3
             WHERE entry_id = ?1 AND content_hash IS ?4 AND content_html = ?5",
        )?
        .execute(params![entry_id, localized_html, now(), expected_hash, base_html])?;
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
    sql: &str,
    bindings: impl rusqlite::Params,
    matches: fn(&str) -> bool,
) -> StoreResult<Option<LocalizationSource>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = stmt.query(bindings)?;
    let Some(row) = rows.next()? else { return Ok(None) };
    let html = row.get_ref(5)?.as_str().map_err(rusqlite::Error::from)?;
    if !matches(html) {
        return Ok(None);
    }
    let entry_id: i64 = row.get(0)?;
    let content_hash = conn
        .prepare_cached("SELECT content_hash FROM entry_contents WHERE entry_id = ?1")?
        .query_row([entry_id], |row| row.get(0))?;
    Ok(Some(LocalizationSource {
        entry_id,
        feed_id: row.get(1)?,
        generation: row.get(2)?,
        dedup_key: row.get(3)?,
        url: crate::store::codec::parse_optional_url(row.get(4)?)?,
        html: html.to_owned(),
        content_hash,
    }))
}

/// Body localization, reached from the GUI's image localization worker.
impl LibraryEntries {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn reader_localization(
        &self,
        entry_id: i64,
        matches: fn(&str) -> bool,
    ) -> DomainResult<Option<LocalizationSource>> {
        const READ: &str =
            "SELECT e.id, e.feed_id, f.generation, e.dedup_key, e.url, c.content_html
             FROM entries e
             JOIN feeds f ON f.id = e.feed_id
             JOIN entry_contents c ON c.entry_id = e.id
             WHERE e.id = ?1 AND f.is_deleted = 0 AND c.content_html IS NOT NULL";
        Ok(self.store.read(move |conn| matching_source(conn, READ, [entry_id], matches)).await?)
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
        const READ: &str =
            "SELECT e.id, e.feed_id, f.generation, e.dedup_key, e.url, c.content_html
             FROM entries e
             JOIN feeds f ON f.id = e.feed_id
             JOIN entry_contents c ON c.entry_id = e.id
             WHERE e.feed_id = ?1 AND e.dedup_key = ?2
               AND f.generation = ?3 AND f.is_deleted = 0
               AND length(CAST(c.content_html AS BLOB)) <= ?4";
        Ok(self
            .store
            .read(move |conn| {
                matching_source(
                    conn,
                    READ,
                    params![feed_id, dedup_key, generation, max_html_bytes as i64],
                    matches,
                )
            })
            .await?)
    }

    /// Take the original input back by value so the worker cannot accidentally
    /// supply the current URL or re-read the HTML after fetching images.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) async fn save_localization(
        &self,
        source: LocalizationSource,
        localized_html: String,
    ) -> DomainResult<bool> {
        Ok(self
            .store
            .write(move |tx| {
                let Some((id, url)) =
                    active_target(tx, source.feed_id, source.generation, &source.dedup_key)?
                else {
                    return Ok(false);
                };
                if id != source.entry_id
                    || url.as_deref() != source.url.as_ref().map(url::Url::as_str)
                {
                    return Ok(false);
                }
                write_derivative(
                    tx,
                    id,
                    source.content_hash.as_deref(),
                    &source.html,
                    &localized_html,
                )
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
    /// This low-level API has no base URL. Image workers use the full snapshot instead.
    pub async fn update_localized_body(
        &self,
        feed_id: i64,
        generation: i64,
        body: LocalizedBody,
    ) -> DomainResult<bool> {
        Ok(self
            .store
            .write(move |tx| {
                let Some((id, _)) = active_target(tx, feed_id, generation, &body.dedup_key)? else {
                    return Ok(false);
                };
                write_derivative(
                    tx,
                    id,
                    body.expected_content_hash.as_deref(),
                    &body.base_html,
                    &body.localized_html,
                )
            })
            .await?)
    }
}
