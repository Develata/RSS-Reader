use rssr_infra::html::{looks_like_html_fragment, sanitize_reader_html};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReaderBody {
    /// HTML prepared for the reader by the shared sanitizer.
    Html(String),
    /// Render literally even when the value contains markup.
    Text(String),
}

/// Try explicit HTML, then HTML-like text and summary, through the same sanitizer.
/// A cleaned HTML summary wins over plain text. If all attempts fail, move the
/// original text or summary unchanged, including an explicitly empty field.
pub fn select_reader_body(
    content_html: Option<String>,
    content_text: Option<String>,
    summary: Option<String>,
    base_url: Option<&Url>,
) -> ReaderBody {
    if let Some(html) = content_html.as_deref().and_then(|raw| sanitize_reader_html(raw, base_url))
    {
        return ReaderBody::Html(html);
    }

    for candidate in [content_text.as_deref(), summary.as_deref()] {
        if let Some(html) = candidate
            .filter(|raw| looks_like_html_fragment(raw))
            .and_then(|raw| sanitize_reader_html(raw, base_url))
        {
            return ReaderBody::Html(html);
        }
    }

    ReaderBody::Text(content_text.or(summary).unwrap_or_else(|| "暂无正文".to_string()))
}
