use url::Url;

const UNKNOWN_TIME: &str = "未知发布时间";

/// Display fields from a single reader snapshot. The host formats the timestamp
/// in the device time zone and decides how to open an external link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderMetadata {
    pub title: String,
    pub source: String,
    pub author: Option<String>,
    pub original_url: Option<String>,
    pub published_at: String,
}

impl ReaderMetadata {
    /// Starting another visit clears all values from the previous article.
    pub fn loading() -> Self {
        Self {
            title: "正在加载…".into(),
            source: String::new(),
            author: None,
            original_url: None,
            published_at: UNKNOWN_TIME.into(),
        }
    }

    /// The reader service already falls back to the subscription URL for an
    /// untitled feed. Only an absent feed still needs a fallback here.
    /// Borrow the article URL for HTML preparation before moving it here.
    pub fn loaded(
        title: String,
        feed_title: Option<String>,
        author: Option<String>,
        url: Option<Url>,
        formatted_time: Option<String>,
    ) -> Self {
        Self {
            title,
            source: feed_title.unwrap_or_else(|| "未知来源".into()),
            author: author.filter(|name| !name.trim().is_empty()),
            original_url: url
                .filter(|url| matches!(url.scheme(), "http" | "https"))
                .map(String::from),
            published_at: formatted_time.unwrap_or_else(|| UNKNOWN_TIME.into()),
        }
    }
}
