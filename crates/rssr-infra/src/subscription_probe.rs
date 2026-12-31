//! 添加订阅专用的有界抓取与解析；发现策略由 application 决定。
mod html;

use anyhow::{Context, Result, bail};
use reqwest::header;
use rssr_application::{
    FeedRefreshUpdate, RefreshHttpMetadata, SubscriptionProbeOutcome, SubscriptionProbePort,
};
use url::Url;

use crate::feed_body::{FeedRead, FeedText, check_size};
use crate::remote_failure::{invalid, network};

const MAX_DISCOVERY_PAGE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SUBSCRIPTION_BYTES: usize = crate::feed_body::MAX_FEED_RESPONSE_BYTES;

#[derive(Clone)]
pub struct HttpSubscriptionProbe {
    client: reqwest::Client,
    #[cfg(not(target_arch = "wasm32"))]
    policy: crate::outbound::OutboundPolicy,
}

impl HttpSubscriptionProbe {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            #[cfg(not(target_arch = "wasm32"))]
            policy: crate::outbound::OutboundPolicy::Unrestricted,
        }
    }

    /// 原生端探测与订阅刷新共用同一套客户端配置（User-Agent、连接与总时限）。
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_feed_client() -> Self {
        Self::new(
            crate::fetch::client::feed_client_builder(
                &crate::outbound::OutboundPolicy::Unrestricted,
            )
            .build()
            .unwrap_or_else(|_| reqwest::Client::new()),
        )
    }

    /// The feed client configuration under `policy`; a client that cannot be built is an error.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_policy(policy: crate::outbound::OutboundPolicy) -> Result<Self> {
        let client = crate::fetch::client::feed_client_builder(&policy)
            .build()
            .context("创建订阅探测客户端失败")?;
        Ok(Self { client, policy })
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl SubscriptionProbePort for HttpSubscriptionProbe {
    async fn probe(&self, url: &Url) -> Result<SubscriptionProbeOutcome> {
        if !matches!(url.scheme(), "http" | "https") {
            return Err(invalid(anyhow::anyhow!("订阅只支持 HTTP 或 HTTPS 地址。")));
        }
        let (final_url, metadata, content_type, body) = self.fetch(url).await.map_err(network)?;
        // Only the feed parse takes the process-wide parse slot: discovery's work is bounded and
        // its memory small, and a page that makes it work hard should not hold up refresh.
        let feed = {
            #[cfg(not(target_arch = "wasm32"))]
            let _slot = crate::feed_normalization::PARSE_SLOTS.acquire().await;
            parse_subscription_feed(&body.text)
        };
        classify(final_url, metadata, &content_type, &body.text, feed).map_err(invalid)
    }
}

impl HttpSubscriptionProbe {
    /// The response for `url`: its final address, validators, content type and text.
    async fn fetch(&self, url: &Url) -> Result<(Url, RefreshHttpMetadata, String, FeedText)> {
        #[cfg(not(target_arch = "wasm32"))]
        self.policy.check_url(url)?;
        let read = FeedRead::start();
        #[cfg(not(target_arch = "wasm32"))]
        let response =
            self.client.get(url.clone()).send().await.map_err(reqwest::Error::without_url)?;
        #[cfg(not(target_arch = "wasm32"))]
        let (response, final_url) = {
            let final_url = response.url().clone();
            (response, final_url)
        };
        let response = response
            .error_for_status()
            .map_err(reqwest::Error::without_url)
            .context("订阅探测返回非成功状态")?;
        let metadata = RefreshHttpMetadata {
            etag: response
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
            last_modified: response
                .headers()
                .get(header::LAST_MODIFIED)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
        };
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = read.read(response).await?;
        Ok((final_url, metadata, content_type, body))
    }
}

pub fn classify_subscription_response(
    url: Url,
    metadata: RefreshHttpMetadata,
    content_type: &str,
    body: &str,
) -> Result<SubscriptionProbeOutcome> {
    classify(url, metadata, content_type, body, parse_subscription_feed(body))
}

/// The feed `body` holds, if it is one within the size bound.
fn parse_subscription_feed(body: &str) -> Option<crate::feed_normalization::ParsedFeed> {
    if body.len() > MAX_SUBSCRIPTION_BYTES {
        return None;
    }
    crate::feed_normalization::parse_feed_xml(body).ok()
}

/// What `body` is, given the feed parsed from it, if any.
fn classify(
    url: Url,
    metadata: RefreshHttpMetadata,
    content_type: &str,
    body: &str,
    feed: Option<crate::feed_normalization::ParsedFeed>,
) -> Result<SubscriptionProbeOutcome> {
    check_size(body.len() as u64)?;
    if let Some(parsed) = feed {
        return Ok(SubscriptionProbeOutcome::Feed {
            url: rssr_domain::normalize_feed_url(&url),
            update: FeedRefreshUpdate { metadata, feed: parsed.into() },
        });
    }
    let leading = body
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(256)
        .collect::<String>()
        .to_ascii_lowercase();
    let mime = content_type.split(';').next().unwrap_or("").trim();
    if !mime.eq_ignore_ascii_case("text/html")
        && !mime.eq_ignore_ascii_case("application/xhtml+xml")
        && !leading.starts_with("<!doctype html")
        && !leading.starts_with("<html")
    {
        bail!("响应既不是可解析的 RSS/Atom，也不是 HTML 网页。");
    }
    // Some servers label valid feeds as HTML. Apply the page budget only
    // after the feed parser has declined the response.
    if body.len() > MAX_DISCOVERY_PAGE_BYTES {
        bail!("订阅发现网页超过 8 MiB 上限。");
    }
    Ok(SubscriptionProbeOutcome::Html { candidates: html::discover(&url, body), page_url: url })
}
