//! Article writes inside an already admitted refresh transaction. Neither
//! feed validators nor ticket ordering belong to this layer.
use rssr_application::ParsedEntryData;
use rusqlite::{Connection, OptionalExtension, Params, params};
use url::Url;

use crate::feed_normalization::hash_content;
use crate::store::{codec::format_optional_time, error::StoreResult};

pub(super) fn publish(
    conn: &Connection,
    feed_id: i64,
    entries: &[ParsedEntryData],
    now: &str,
) -> StoreResult<u64> {
    let mut inserted = 0;
    for entry in entries {
        inserted += u64::from(upsert_entry(conn, feed_id, entry, now)?);
    }
    Ok(inserted)
}

// The previous lookup and this write share a transaction. Never acknowledge a
// missing write, even if SQLite completed the statement without an error.
fn write_one(conn: &Connection, sql: &str, params: impl Params) -> StoreResult<()> {
    let count = conn.prepare_cached(sql)?.execute(params)?;
    if count != 1 {
        return Err(rusqlite::Error::StatementChangedRows(count).into());
    }
    Ok(())
}

/// Versions before the GUID provenance fix stored legitimate 32/40/64-hex source GUIDs with both
/// identity columns replaced by the entry URL. Promote exactly that legacy row to the GUID
/// identity; never guess across older link changes.
fn promote_legacy_hex_guid_identity(
    conn: &Connection,
    feed_id: i64,
    entry: &ParsedEntryData,
    now: &str,
) -> StoreResult<()> {
    let Some(url) = entry.url.as_ref().map(Url::as_str) else { return Ok(()) };
    if entry.external_id != entry.dedup_key
        || entry.dedup_key == url
        || !matches!(entry.dedup_key.len(), 32 | 40 | 64)
        || !entry.dedup_key.chars().all(|ch| ch.is_ascii_hexdigit())
    {
        return Ok(());
    }
    let current_identity_exists: bool = conn
        .prepare_cached(
            "SELECT EXISTS(SELECT 1 FROM entries
                           WHERE feed_id = ?1 AND (external_id = ?2 OR dedup_key = ?2))",
        )?
        .query_row(params![feed_id, entry.dedup_key], |row| row.get(0))?;
    if current_identity_exists {
        return Ok(());
    }
    conn.prepare_cached(
        "UPDATE entries SET external_id = ?2, dedup_key = ?2, updated_at = ?4
         WHERE id = (SELECT id FROM entries
                     WHERE feed_id = ?1 AND external_id = ?3 AND dedup_key = ?3 AND url = ?3
                     LIMIT 1)",
    )?
    .execute(params![feed_id, entry.dedup_key, url, now])?;
    Ok(())
}

/// Returns true only for an insertion. The lookup sees earlier writes in this transaction,
/// including a legacy identity promotion and any repeated keys in the same response.
fn upsert_entry(
    conn: &Connection,
    feed_id: i64,
    entry: &ParsedEntryData,
    now: &str,
) -> StoreResult<bool> {
    promote_legacy_hex_guid_identity(conn, feed_id, entry, now)?;
    let has_body = entry.content_html.is_some() || entry.content_text.is_some();
    let bindings = params![
        feed_id,
        entry.external_id,
        entry.dedup_key,
        entry.url.as_ref().map(Url::as_str),
        entry.title,
        rssr_domain::fold_for_search(&entry.title),
        entry.author,
        entry.summary,
        format_optional_time(entry.published_at.map(rssr_domain::stored_published_at))?,
        format_optional_time(entry.updated_at_source)?,
        now,
        has_body,
    ];
    // Match the effective UPDATE values with the same bindings (?11 is only the write time).
    // Omitted URL and dates retain their values. Missing author and summary clear theirs.
    let existing: Option<(i64, bool)> = conn
        .prepare_cached(
            "SELECT id, external_id = ?2
                    AND url IS COALESCE(?4, url) AND title = ?5 AND title_search = ?6
                    AND author IS ?7 AND summary IS ?8
                    AND published_at IS COALESCE(?9, published_at)
                    AND updated_at_source IS COALESCE(?10, updated_at_source)
                    AND has_content = MAX(has_content, ?12)
             FROM entries WHERE feed_id = ?1 AND dedup_key = ?3",
        )?
        .query_row(bindings, |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let entry_id = match existing {
        Some((id, true)) => id,
        Some((id, false)) => {
            write_one(
                conn,
                "UPDATE entries SET
                     external_id = ?2, url = COALESCE(?4, url), title = ?5, title_search = ?6,
                     author = ?7, summary = ?8, published_at = COALESCE(?9, published_at),
                     updated_at_source = COALESCE(?10, updated_at_source),
                     has_content = MAX(has_content, ?12), updated_at = ?11
                 WHERE feed_id = ?1 AND dedup_key = ?3",
                bindings,
            )?;
            id
        }
        None => conn
            .prepare_cached(
                "INSERT INTO entries (
                     feed_id, external_id, dedup_key, url, title, title_search, author, summary,
                     published_at, updated_at_source, first_seen_at, has_content, created_at,
                     updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?11, ?11)",
            )?
            .insert(bindings)?,
    };
    if has_body {
        let body_changed = upsert_body(conn, entry_id, entry, now)?;
        if body_changed && matches!(existing, Some((_, true))) {
            // A body-only change still advances the article clock without reindexing the title.
            write_one(
                conn,
                "UPDATE entries SET updated_at = ?2 WHERE id = ?1",
                params![entry_id, now],
            )?;
        }
    }
    Ok(existing.is_none())
}

/// The source hash survives local image rewrites. Return whether the source record changed.
fn upsert_body(
    conn: &Connection,
    entry_id: i64,
    entry: &ParsedEntryData,
    now: &str,
) -> StoreResult<bool> {
    let hash = hash_content(
        entry.content_html.as_deref(),
        entry.content_text.as_deref(),
        Some(&entry.title),
        entry.url.as_ref().map(Url::as_str),
    );
    // Check identity before binding the potentially large HTML and text parameters.
    let matches: Option<bool> = conn
        .prepare_cached("SELECT content_hash IS ?2 FROM entry_contents WHERE entry_id = ?1")?
        .query_row(params![entry_id, hash], |row| row.get(0))
        .optional()?;
    let sql = match matches {
        Some(true) => return Ok(false),
        Some(false) => {
            "UPDATE entry_contents SET content_html = COALESCE(?2, content_html),
                 content_text = COALESCE(?3, content_text), content_hash = ?4, updated_at = ?5
             WHERE entry_id = ?1"
        }
        None => {
            "INSERT INTO entry_contents (entry_id, content_html, content_text, content_hash,
                                         updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)"
        }
    };
    write_one(conn, sql, params![entry_id, entry.content_html, entry.content_text, hash, now])?;
    Ok(true)
}
