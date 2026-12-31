//! Shared transport boundary for subscription discovery and feed refresh.
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use encoding_rs::{CoderResult, Encoding, UTF_8, UTF_16BE, UTF_16LE};
use futures_util::StreamExt;
use reqwest::header;
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::{Instant, timeout_at};

use crate::xml_declaration::leading_declared_encoding;

pub(crate) const FEED_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const MIB: usize = 1024 * 1024;
pub(crate) const MAX_FEED_RESPONSE_BYTES: usize = 32 * MIB;
const SMALL_RESPONSE_BYTES: usize = 8 * MIB;
static LARGE_RESPONSE: Semaphore = Semaphore::const_new(1);

pub(crate) fn check_size(bytes: u64) -> Result<()> {
    ensure!(
        bytes <= MAX_FEED_RESPONSE_BYTES as u64,
        "订阅响应超过 {} MiB 上限。",
        MAX_FEED_RESPONSE_BYTES / MIB
    );
    Ok(())
}

/// The probe and refresh adapter keep this owner through parsing. Small feeds
/// can still make progress while a larger download is waiting on its peer.
pub(crate) struct FeedText {
    pub text: String,
    _large: Option<SemaphorePermit<'static>>,
}

/// Start before sending so waiting for memory cannot reset the HTTP deadline.
/// Never wait for this slot while holding the parser slot.
pub(crate) struct FeedRead {
    deadline: Instant,
    large: Option<SemaphorePermit<'static>>,
}

impl FeedRead {
    pub(crate) fn start() -> Self {
        Self { deadline: Instant::now() + FEED_REQUEST_TIMEOUT, large: None }
    }

    pub(crate) async fn read(mut self, response: reqwest::Response) -> Result<FeedText> {
        // Content-Length is only an early rejection. Count actual decoded chunks too.
        if let Some(length) = response.content_length() {
            check_size(length)?;
        }
        let charset = http_charset(response.headers());
        let mut bytes = Vec::new();
        let stream = response.bytes_stream();
        futures_util::pin_mut!(stream);
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("读取 feed 响应正文失败")?;
            self.append(&mut bytes, &chunk).await?;
        }
        let text = self.decode(bytes, charset).await?;
        Ok(FeedText { text, _large: self.large })
    }

    /// Count each representation separately. A short response that grows
    /// during transcoding must acquire the same slot, at most once.
    async fn append(&mut self, buf: &mut Vec<u8>, chunk: &[u8]) -> Result<()> {
        let len = buf.len().saturating_add(chunk.len());
        check_size(len as u64)?;
        if len > SMALL_RESPONSE_BYTES && self.large.is_none() {
            let slot = timeout_at(self.deadline, LARGE_RESPONSE.acquire())
                .await
                .context("等待大订阅处理超时")??;
            // A ready permit can win the same poll as an expired timer.
            ensure!(Instant::now() < self.deadline, "等待大订阅处理超时");
            self.large = Some(slot);
        }
        // Don't let geometric growth reserve past either threshold.
        if len > buf.capacity() {
            let cap = if len <= SMALL_RESPONSE_BYTES {
                SMALL_RESPONSE_BYTES
            } else {
                MAX_FEED_RESPONSE_BYTES
            };
            let target = len.max(buf.capacity() * 2).min(cap);
            buf.try_reserve_exact(target - buf.len()).context("订阅响应缓冲区分配失败")?;
        }
        buf.extend_from_slice(chunk);
        Ok(())
    }

    /// RFC 7303 §3.2: BOM, HTTP charset, XML declaration, then UTF-8.
    /// Leave the declaration intact. parse_feed_xml pins the parser to UTF-8.
    async fn decode(
        &mut self,
        bytes: Vec<u8>,
        charset: Option<&'static Encoding>,
    ) -> Result<String> {
        let (encoding, bom) = Encoding::for_bom(&bytes)
            .unwrap_or_else(|| (charset.or_else(|| declared_encoding(&bytes)).unwrap_or(UTF_8), 0));
        // Reuse the HTTP allocation on the common path. Malformed UTF-8 must
        // retain the same replacement semantics as other encoding_rs inputs.
        let bytes = if encoding == UTF_8 {
            match String::from_utf8(bytes) {
                Ok(mut text) => {
                    if bom != 0 {
                        text.drain(..bom);
                    }
                    return Ok(text);
                }
                Err(error) => error.into_bytes(),
            }
        } else {
            bytes
        };
        let mut input = &bytes[bom..];
        let mut decoder = encoding.new_decoder_without_bom_handling();
        let mut chunk = vec![0; 16 * 1024];
        let mut out = Vec::new();
        loop {
            let (status, read, written, _) = decoder.decode_to_utf8(input, &mut chunk, true);
            self.append(&mut out, &chunk[..written]).await?;
            if status == CoderResult::InputEmpty {
                return String::from_utf8(out).context("订阅文本转码失败");
            }
            input = &input[read..];
        }
    }
}

fn http_charset(headers: &header::HeaderMap) -> Option<&'static Encoding> {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|content_type| {
            content_type.split(';').skip(1).find_map(|part| {
                let (key, value) = part.trim().split_once('=')?;
                key.trim().eq_ignore_ascii_case("charset").then(|| value.trim().trim_matches('"'))
            })
        })
        .and_then(|label| Encoding::for_label(label.as_bytes()))
}

/// A declaration found by ASCII matching implies an ASCII-compatible stream without a BOM, so a
/// UTF-16 label there contradicts the bytes; like HTML's `<meta charset>`, read it as UTF-8.
/// Labels encoding_rs does not know fall back to UTF-8 as well.
fn declared_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    let encoding = Encoding::for_label(&bytes[leading_declared_encoding(bytes)?])?;
    Some(if encoding == UTF_16LE || encoding == UTF_16BE { UTF_8 } else { encoding })
}

#[cfg(test)]
mod tests {
    use encoding_rs::{GBK, WINDOWS_1252};

    use super::*;

    async fn decode(bytes: &[u8], charset: Option<&'static Encoding>) -> String {
        FeedRead::start().decode(bytes.to_vec(), charset).await.expect("decode")
    }

    #[tokio::test]
    async fn declaration_decides_without_bom_or_charset() {
        let xml = r#"<?xml version="1.0" encoding="GBK" standalone="yes"?><rss><title>中文</title></rss>"#;
        let (bytes, _, _) = GBK.encode(xml);
        assert_eq!(decode(&bytes, None).await, xml);
        // The declaration may be padded beyond any fixed lookahead (XML 1.0 §2.8 `S?`).
        let padded =
            format!(r#"<?xml version="1.0" encoding="GBK"{}?><t>中文</t>"#, " ".repeat(1100));
        let (bytes, _, _) = GBK.encode(&padded);
        assert_eq!(decode(&bytes, None).await, padded);
    }

    #[tokio::test]
    async fn charset_outranks_the_declaration_and_bom_outranks_both() {
        let xml = r#"<?xml version="1.0" encoding='GBK'?><t>café</t>"#;
        let (latin1, _, _) = WINDOWS_1252.encode(xml);
        assert_eq!(decode(&latin1, Some(WINDOWS_1252)).await, xml);
        let with_bom = [b"\xef\xbb\xbf".as_slice(), xml.as_bytes()].concat();
        assert_eq!(decode(&with_bom, Some(WINDOWS_1252)).await, xml);
    }

    #[tokio::test]
    async fn utf16_bom_text_is_decoded() {
        let xml = r#"<?xml version="1.0" encoding="UTF-16"?><t>中文</t>"#;
        let bytes =
            [&[0xff, 0xfe][..], &xml.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()]
                .concat();
        assert_eq!(decode(&bytes, None).await, xml);
    }

    #[tokio::test]
    async fn contradictory_or_unknown_declarations_fall_back_to_utf8() {
        for label in ["UTF-16", "x-no-such-encoding", "1bad"] {
            let xml = format!(r#"<?xml version="1.0" encoding="{label}"?><t>中文</t>"#);
            assert_eq!(decode(xml.as_bytes(), None).await, xml, "{label}");
        }
    }

    #[tokio::test]
    async fn plain_utf8_feed_is_returned_verbatim() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><t>中文</t>"#;
        assert_eq!(decode(xml.as_bytes(), None).await, xml);
        assert_eq!(decode(b"<rss/>", None).await, "<rss/>");
    }

    #[tokio::test]
    async fn valid_utf8_reuses_the_download_even_with_a_bom() {
        for original in ["<rss>中文</rss>", "\u{feff}<rss>中文</rss>"] {
            let bytes = original.as_bytes().to_vec();
            let start = bytes.as_ptr();
            let result = FeedRead::start().decode(bytes, None).await.unwrap();
            assert_eq!(result.as_ptr(), start);
            assert_eq!(result, "<rss>中文</rss>");
        }
    }

    #[tokio::test]
    async fn chunked_conversion_matches_the_original_decoder_across_boundaries() {
        for (encoding, suffix) in [
            (WINDOWS_1252, &[0x80, 0xe9][..]),
            (GBK, &[0xd6, 0xd0, 0xd6][..]),
            (UTF_8, &[0xf0, 0x80, 0x82, b'<', 0xee][..]),
            (UTF_16LE, &[0x2d, 0x4e, 0x00][..]),
        ] {
            let mut bytes = vec![b'a'; 16 * 1024 - 1];
            bytes.extend_from_slice(&suffix.repeat(9000));
            assert_eq!(decode(&bytes, Some(encoding)).await, encoding.decode(&bytes).0);
        }
    }

    #[tokio::test]
    async fn large_reads_wait_without_blocking_small_ones_or_leaking_a_slot() {
        use futures_util::poll;
        use std::pin::pin;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        // Keep the completed HTTP body alive just as the parser does.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            assert_ne!(socket.read(&mut [0; 4096]).await.unwrap(), 0);
            socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").await.unwrap();
            let block = vec![b'a'; 64 * 1024];
            for _ in 0..SMALL_RESPONSE_BYTES / block.len() + 2 {
                socket.write_all(&block).await.unwrap();
            }
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let owner = FeedRead::start().read(client.get(url).send().await.unwrap()).await.unwrap();
        server.await.unwrap();
        assert_eq!(owner.text.len(), SMALL_RESPONSE_BYTES + 128 * 1024);
        assert!(owner._large.is_some());

        let mut other = FeedRead::start();
        let mut pending = vec![0; SMALL_RESPONSE_BYTES];
        {
            let mut wait = pin!(other.append(&mut pending, b"x"));
            assert!(poll!(&mut wait).is_pending());
            let mut ordinary = FeedRead::start();
            let mut short = Vec::new();
            ordinary
                .append(&mut short, &owner.text.as_bytes()[..SMALL_RESPONSE_BYTES])
                .await
                .unwrap();
            assert!(ordinary.large.is_none());
        }
        assert_eq!(pending.len(), SMALL_RESPONSE_BYTES);
        other.deadline = Instant::now();
        let error = other.append(&mut pending, b"x").await.unwrap_err();
        assert!(error.to_string().contains("超时"));
        assert_eq!(pending.len(), SMALL_RESPONSE_BYTES);
        drop(owner);
        // A read that has run out of time must not start a large allocation
        // even if the permit is already available now.
        assert!(other.append(&mut pending, b"x").await.is_err());
        assert_eq!(pending.len(), SMALL_RESPONSE_BYTES);
        let mut next = FeedRead::start();
        next.append(&mut pending, b"x").await.unwrap();
        assert!(next.large.is_some());
    }

    #[tokio::test]
    async fn a_small_legacy_encoding_can_grow_into_a_large_response() {
        let bytes = vec![0xe9; SMALL_RESPONSE_BYTES / 2 + 1];
        let mut read = FeedRead::start();
        let text = read.decode(bytes, Some(WINDOWS_1252)).await.unwrap();
        assert_eq!(text.len(), SMALL_RESPONSE_BYTES + 2);
        assert!(read.large.is_some());
    }
}
