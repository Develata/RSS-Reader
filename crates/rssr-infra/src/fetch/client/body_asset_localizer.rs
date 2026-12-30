use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::{header, redirect};
use std::borrow::Cow;
use std::time::Duration;
use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::Semaphore;
use url::Url;

use crate::html::LocalizableImageDocument;
use crate::outbound::OutboundPolicy;

#[derive(Debug, Clone)]
pub struct BodyAssetLocalizer {
    inner: reqwest::Client,
    policy: OutboundPolicy,
    image_request_slots: Arc<Semaphore>,
    budget: LocalizationBudget,
}

#[derive(Debug, Clone, Copy)]
struct LocalizationBudget {
    profile: &'static str,
    image_request_timeout: Duration,
    max_image_bytes: usize,
    max_total_image_bytes: usize,
    max_html_bytes: usize,
    max_images_per_entry: usize,
    max_concurrent_image_requests: usize,
}

/// [`BodyAssetLocalizer::localize_html_images_reporting`] 的结果。
#[derive(Debug)]
pub struct LocalizedHtml {
    pub html: String,
    /// 是否至少发起过一次图片请求（不论成败）。
    pub requested_images: bool,
    /// 换成本地副本的图片数；为 0 时 `html` 只是规范化后的原文，阅读页显示时本来就会做同样
    /// 的规范化，不值得写回。
    pub localized_images: usize,
}

/// A successful download can still fail the output budget. Only an admitted
/// rewrite may replace the stored body. The display API also returns unchanged
/// HTML, while storage callers can discard it without cloning the source.
pub(crate) enum ImageAttempt<'a> {
    Unchanged { html: Cow<'a, str>, requested: bool },
    Rewritten { html: String, count: usize },
}

impl ImageAttempt<'_> {
    pub(crate) fn requested_images(&self) -> bool {
        !matches!(self, Self::Unchanged { requested: false, .. })
    }

    pub(crate) fn into_update(self) -> Option<String> {
        match self {
            Self::Rewritten { html, .. } => Some(html),
            Self::Unchanged { .. } => None,
        }
    }

    fn into_report(self) -> LocalizedHtml {
        let requested_images = self.requested_images();
        let (html, localized_images) = match self {
            Self::Unchanged { html, .. } => (html.into_owned(), 0),
            Self::Rewritten { html, count } => (html, count),
        };
        LocalizedHtml { html, requested_images, localized_images }
    }
}

#[derive(Debug)]
enum FetchImageError {
    Timeout,
    Request(String),
    HttpStatus(u16),
    NonImageContentType(Option<String>),
    TooLarge { byte_len: usize, max_bytes: usize },
    Read(String),
}

impl BodyAssetLocalizer {
    const IMAGE_USER_AGENT: &'static str =
        "Mozilla/5.0 (compatible; RSS-Reader image localizer; +https://github.com)";
    const BACKGROUND_BUDGET: LocalizationBudget = LocalizationBudget {
        profile: "background",
        image_request_timeout: Duration::from_secs(8),
        max_image_bytes: 3 * 1024 * 1024,
        max_total_image_bytes: 6 * 1024 * 1024,
        max_html_bytes: 768 * 1024,
        max_images_per_entry: 16,
        max_concurrent_image_requests: 2,
    };
    const READER_BUDGET: LocalizationBudget = LocalizationBudget {
        profile: "reader_on_demand",
        image_request_timeout: Duration::from_secs(10),
        max_image_bytes: 6 * 1024 * 1024,
        max_total_image_bytes: 18 * 1024 * 1024,
        max_html_bytes: 1536 * 1024,
        max_images_per_entry: 24,
        max_concurrent_image_requests: 2,
    };

    pub fn new() -> Self {
        Self::with_budget(Self::BACKGROUND_BUDGET, OutboundPolicy::Unrestricted)
            .expect("build image client with safe redirect policy")
    }

    pub fn for_reader_entry() -> Self {
        Self::with_budget(Self::READER_BUDGET, OutboundPolicy::Unrestricted)
            .expect("build image client with safe redirect policy")
    }

    /// Background localization under `policy`.
    pub fn background(policy: OutboundPolicy) -> anyhow::Result<Self> {
        Self::with_budget(Self::BACKGROUND_BUDGET, policy)
    }

    /// Reader-page localization under `policy`.
    pub fn reader(policy: OutboundPolicy) -> anyhow::Result<Self> {
        Self::with_budget(Self::READER_BUDGET, policy)
    }

    fn with_budget(budget: LocalizationBudget, policy: OutboundPolicy) -> anyhow::Result<Self> {
        let inner = policy
            .client_builder()
            .connect_timeout(Duration::from_secs(3))
            // reqwest otherwise replaces our Referer with the previous image URL,
            // including its query, on every redirect.
            .referer(false)
            .redirect(policy.redirect(|attempt| {
                if !attempt
                    .previous()
                    .last()
                    .is_some_and(|previous| image_redirect_allowed(previous, attempt.url()))
                {
                    return attempt.error("unsafe image redirect");
                }
                redirect::Policy::limited(10).redirect(attempt)
            }))
            .build()
            .context("创建正文图片客户端失败")?;
        Ok(Self {
            inner,
            policy,
            image_request_slots: Arc::new(Semaphore::new(budget.max_concurrent_image_requests)),
            budget,
        })
    }

    pub fn max_images_per_entry(&self) -> usize {
        self.budget.max_images_per_entry
    }

    pub fn image_request_timeout(&self) -> Duration {
        self.budget.image_request_timeout
    }

    /// Avoid loading a body the background localizer would immediately refuse.
    pub(crate) fn max_html_bytes(&self) -> usize {
        self.budget.max_html_bytes
    }

    pub async fn localize_html_images(
        &self,
        html: &str,
        base_url: Option<&Url>,
    ) -> anyhow::Result<String> {
        Ok(self.localize_html_images_reporting(html, base_url).await.html)
    }

    /// 同 [`Self::localize_html_images`]，另外报告是否为这篇正文发起过图片请求：无图、正文超出
    /// 预算或图片地址都无法解析时不发请求，结果却与“图片全部失败”一样是原文，调用方据此区分
    /// （后台本地化只为发过请求的文章计尝试次数，审计 C2）。
    pub async fn localize_html_images_reporting(
        &self,
        html: &str,
        base_url: Option<&Url>,
    ) -> LocalizedHtml {
        self.try_localize(html, base_url).await.into_report()
    }

    pub(crate) async fn try_localize<'a>(
        &self,
        html: &'a str,
        base_url: Option<&Url>,
    ) -> ImageAttempt<'a> {
        let (normalized_html, document) = LocalizableImageDocument::prepare(
            html,
            base_url,
            self.budget.max_html_bytes,
            self.budget.max_images_per_entry,
        );
        let Some(document) = self.plan_requests(document, normalized_html.len(), base_url) else {
            return ImageAttempt::Unchanged { html: normalized_html, requested: false };
        };
        let localized = self.localize_sources(&document, base_url).await;
        match document.rewrite_html(&normalized_html, &localized) {
            Some(html) => ImageAttempt::Rewritten { html, count: localized.len() },
            None => ImageAttempt::Unchanged { html: normalized_html, requested: true },
        }
    }

    async fn fetch_image_as_data_url(
        &self,
        url: &Url,
        referer: Option<&Url>,
        max_bytes: usize,
    ) -> Result<(String, usize), FetchImageError> {
        self.policy
            .check_url(url)
            .map_err(|refused| FetchImageError::Request(refused.to_string()))?;
        let mut request = self
            .inner
            .get(url.clone())
            .header(header::USER_AGENT, Self::IMAGE_USER_AGENT)
            .header(
                header::ACCEPT,
                "image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8",
            )
            .timeout(self.budget.image_request_timeout);
        if let Some(referer) = referer.and_then(|article| image_referer(article, url)) {
            request = request.header(header::REFERER, referer);
        }

        let _permit = self
            .image_request_slots
            .clone()
            .acquire_owned()
            .await
            .context("等待正文图片抓取节流槽位失败")
            .map_err(|error| FetchImageError::Request(error.to_string()))?;

        let response = request.send().await.map_err(|error| {
            if error.is_timeout() {
                FetchImageError::Timeout
            } else {
                FetchImageError::Request(error.without_url().to_string())
            }
        })?;

        if !response.status().is_success() {
            return Err(FetchImageError::HttpStatus(response.status().as_u16()));
        }

        let raw_content_type =
            response.headers().get(header::CONTENT_TYPE).and_then(|value| value.to_str().ok());
        let content_type = raw_content_type.and_then(crate::html::normalize_image_content_type);
        let Some(content_type) = content_type else {
            return Err(FetchImageError::NonImageContentType(
                raw_content_type.map(ToOwned::to_owned),
            ));
        };

        let bytes = read_image_bytes_with_limit(response, max_bytes).await?;
        let byte_len = bytes.len();
        // The bounded image is large enough that a temporary base64 String
        // would nearly double the live payload during this conversion.
        let encoded_len = byte_len.div_ceil(3) * 4;
        let mut data_url =
            String::with_capacity("data:;base64,".len() + content_type.len() + encoded_len);
        data_url.push_str("data:");
        data_url.push_str(&content_type);
        data_url.push_str(";base64,");
        BASE64.encode_string(bytes, &mut data_url);
        Ok((data_url, byte_len))
    }

    fn plan_requests(
        &self,
        document: Option<LocalizableImageDocument>,
        html_len: usize,
        base_url: Option<&Url>,
    ) -> Option<LocalizableImageDocument> {
        let Some(document) = document else {
            tracing::warn!(
                profile = self.budget.profile,
                reason = "html_too_large",
                html_len,
                max_html_bytes = self.budget.max_html_bytes,
                entry_url = ?base_url.map(crate::outbound::redacted),
                "正文 HTML 超过图片本地化预算，跳过当前文章"
            );
            return None;
        };
        if !document.has_image_markup() {
            return None;
        }

        if document.unsupported_slot_count() > 0 {
            tracing::debug!(
                profile = self.budget.profile,
                reason = "unsupported_pattern",
                unsupported_slot_count = document.unsupported_slot_count(),
                entry_url = ?base_url.map(crate::outbound::redacted),
                "正文中存在未命中的图片模式，保留原始地址"
            );
        }
        if document.unresolved_slot_count() > 0 {
            tracing::debug!(
                profile = self.budget.profile,
                reason = "resolve_failed",
                unresolved_slot_count = document.unresolved_slot_count(),
                entry_url = ?base_url.map(crate::outbound::redacted),
                "正文图片地址无法基于当前上下文解析"
            );
        }

        if document.slots().is_empty() {
            return None;
        }

        Some(document)
    }

    async fn localize_sources(
        &self,
        document: &LocalizableImageDocument,
        base_url: Option<&Url>,
    ) -> BTreeMap<usize, String> {
        let mut localized = BTreeMap::new();
        let mut total_localized_bytes = 0_usize;

        for (slot_index, slot) in document.slots().iter().enumerate() {
            match self
                .fetch_image_as_data_url(slot.resolved_url(), base_url, self.budget.max_image_bytes)
                .await
            {
                Ok((data_url, byte_len)) => {
                    if total_localized_bytes + byte_len > self.budget.max_total_image_bytes {
                        tracing::warn!(
                            profile = self.budget.profile,
                            reason = "too_large_total",
                            asset_url = %crate::outbound::redacted(slot.resolved_url()),
                            byte_len,
                            total_localized_bytes,
                            max_total_image_bytes = self.budget.max_total_image_bytes,
                            "正文图片累计体积过大，跳过剩余本地化"
                        );
                        break;
                    }
                    localized.insert(slot_index, data_url);
                    total_localized_bytes += byte_len;
                }
                Err(FetchImageError::Timeout) => {
                    tracing::warn!(
                        profile = self.budget.profile,
                        reason = "timeout",
                        asset_url = %crate::outbound::redacted(slot.resolved_url()),
                        timeout_secs = self.budget.image_request_timeout.as_secs(),
                        "正文图片抓取超时，保留远端地址"
                    );
                }
                Err(FetchImageError::HttpStatus(status)) => {
                    tracing::warn!(
                        profile = self.budget.profile,
                        reason = "http_status",
                        asset_url = %crate::outbound::redacted(slot.resolved_url()),
                        status,
                        "正文图片返回非成功状态，保留远端地址"
                    );
                }
                Err(FetchImageError::NonImageContentType(content_type)) => {
                    tracing::warn!(
                        profile = self.budget.profile,
                        reason = "non_image_content_type",
                        asset_url = %crate::outbound::redacted(slot.resolved_url()),
                        content_type = content_type.as_deref().unwrap_or("<missing>"),
                        "正文图片地址返回了非图片内容，保留远端地址"
                    );
                }
                Err(FetchImageError::TooLarge { byte_len, max_bytes }) => {
                    tracing::warn!(
                        profile = self.budget.profile,
                        reason = "too_large",
                        asset_url = %crate::outbound::redacted(slot.resolved_url()),
                        byte_len,
                        max_bytes,
                        "正文图片体积超过单图预算，保留远端地址"
                    );
                }
                Err(FetchImageError::Request(error)) | Err(FetchImageError::Read(error)) => {
                    tracing::warn!(
                        profile = self.budget.profile,
                        reason = "request_failed",
                        asset_url = %crate::outbound::redacted(slot.resolved_url()),
                        error = %error,
                        "正文图片本地化失败，保留远端地址"
                    );
                }
            }
        }

        localized
    }
}

impl Default for BodyAssetLocalizer {
    fn default() -> Self {
        Self::new()
    }
}

fn image_referer(article: &Url, image: &Url) -> Option<String> {
    if !matches!(article.scheme(), "http" | "https")
        || !matches!(image.scheme(), "http" | "https")
        || (article.scheme() == "https" && image.scheme() == "http")
    {
        return None;
    }
    Some(format!("{}/", article.origin().ascii_serialization()))
}

fn image_redirect_allowed(previous: &Url, target: &Url) -> bool {
    matches!(target.scheme(), "http" | "https")
        && target.username().is_empty()
        && target.password().is_none()
        && !(previous.scheme() == "https" && target.scheme() == "http")
}

/// 边下边累计并在超限时立刻放弃。此前是先 `response.bytes()` 把整张图读完再比大小，
/// 一个恶意或损坏的图片地址（正文 HTML 完全由远端控制）就能让进程按响应体大小吃内存。
/// `Content-Length` 只是快速路径，真正的上限由累计检查保证。
async fn read_image_bytes_with_limit(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, FetchImageError> {
    if let Some(content_length) = response.content_length()
        && content_length > max_bytes as u64
    {
        return Err(FetchImageError::TooLarge { byte_len: content_length as usize, max_bytes });
    }

    let mut buffered = Vec::new();
    loop {
        let chunk = response.chunk().await.map_err(|error| {
            if error.is_timeout() {
                FetchImageError::Timeout
            } else {
                FetchImageError::Read(error.without_url().to_string())
            }
        })?;
        let Some(chunk) = chunk else {
            break;
        };
        if buffered.len() + chunk.len() > max_bytes {
            return Err(FetchImageError::TooLarge {
                byte_len: buffered.len() + chunk.len(),
                max_bytes,
            });
        }
        buffered.extend_from_slice(&chunk);
    }

    Ok(buffered)
}

#[cfg(test)]
mod tests {
    use crate::html::{self, LocalizableImageDocument};

    use super::{BodyAssetLocalizer, image_redirect_allowed, image_referer};
    use url::Url;

    #[test]
    fn image_referer_serializes_only_http_origins() {
        for (article, image, expected) in [
            (
                "https://user:p%40ss@EXAMPLE.test:443/private%2Fpath?secret=value#fragment",
                "https://cdn.test/i",
                Some("https://example.test/"),
            ),
            (
                "http://[2001:db8::1]:80/a?q=secret",
                "https://cdn.test/i",
                Some("http://[2001:db8::1]/"),
            ),
            (
                "https://[2001:db8::1]:8443/a",
                "https://cdn.test/i",
                Some("https://[2001:db8::1]:8443/"),
            ),
            ("https://example.test/a", "http://cdn.test/i", None),
            ("data:text/plain,secret", "https://cdn.test/i", None),
            ("file:///secret", "https://cdn.test/i", None),
        ] {
            assert_eq!(
                image_referer(&Url::parse(article).unwrap(), &Url::parse(image).unwrap())
                    .as_deref(),
                expected
            );
        }
    }

    #[test]
    fn image_redirect_rejects_downgrade_and_userinfo_at_any_hop() {
        for (previous, target, allowed) in [
            ("http://example.test/i", "https://cdn.test/i?signature=secret", true),
            ("https://example.test/i", "https://cdn.test/i", true),
            ("https://cdn.test/second", "http://example.test/final", false),
            ("http://example.test/i", "http://[::1]:8080/i", true),
            ("https://example.test/i", "https://user:fake@cdn.test/i", false),
            ("https://example.test/i", "https://:fake@cdn.test/i", false),
            ("https://example.test/i", "file:///image.png", false),
        ] {
            assert_eq!(
                image_redirect_allowed(
                    &Url::parse(previous).unwrap(),
                    &Url::parse(target).unwrap()
                ),
                allowed
            );
        }
    }

    #[test]
    fn body_asset_localizer_default_matches_new() {
        assert_eq!(
            BodyAssetLocalizer::default().image_request_slots.available_permits(),
            BodyAssetLocalizer::new().image_request_slots.available_permits()
        );
    }

    #[test]
    fn reader_localizer_has_wider_budget_than_background() {
        let background = BodyAssetLocalizer::new();
        let reader = BodyAssetLocalizer::for_reader_entry();

        assert!(reader.max_images_per_entry() > background.max_images_per_entry());
        assert!(reader.image_request_timeout() >= background.image_request_timeout());
    }

    #[test]
    fn normalize_image_content_type_delegates_to_html_module() {
        assert_eq!(
            html::normalize_image_content_type("image/png; charset=binary").as_deref(),
            Some("image/png")
        );
        assert_eq!(html::normalize_image_content_type("text/html"), None);
    }

    #[test]
    fn build_localization_plan_detects_responsive_images() {
        let localizer = BodyAssetLocalizer::for_reader_entry();
        let document = LocalizableImageDocument::parse(
            r#"<picture><source srcset="https://cdn.example.com/pic.avif 1x, https://cdn.example.com/pic@2x.avif 2x"><img src="https://cdn.example.com/pic.jpg"></picture>"#,
            None,
            localizer.max_images_per_entry(),
        );

        assert_eq!(document.slots().len(), 1);
    }

    #[tokio::test]
    async fn localize_html_images_falls_back_to_live_remote_sources_when_html_is_too_large() {
        let localizer = BodyAssetLocalizer::for_reader_entry();
        let article = Url::parse("https://blogs.nvidia.com/blog/example-post/").expect("article");
        let padding = "x".repeat(1_600_000);
        let html = format!(
            r#"<base href="https://blogs.nvidia.com/wp-content/uploads/2026/04/"><div>{padding}</div><img src="/blank.gif" data-src="Filmora-1680x945.png" data-srcset="Filmora-1680x945.png 1680w, Filmora.png 1920w">"#
        );

        let rewritten = localizer
            .localize_html_images(&html, Some(&article))
            .await
            .expect("normalize large html");

        assert!(rewritten.contains(
            r#"src="https://blogs.nvidia.com/wp-content/uploads/2026/04/Filmora-1680x945.png""#
        ));
        assert!(!rewritten.contains("Filmora.png 1920w"));
        assert!(!rewritten.contains("srcset="));
        assert!(!rewritten.contains(r#"src="/blank.gif""#));
        assert!(!rewritten.contains("data-srcset"));
        assert!(!rewritten.contains(r#"loading="lazy""#));
    }
}
