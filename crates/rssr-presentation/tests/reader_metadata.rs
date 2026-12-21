use rssr_presentation::reader::{ImageViewerState, ReaderImage, ReaderLoad, ReaderMetadata};
use std::sync::Arc;
use url::Url;

#[test]
fn loading_and_missing_fields_have_distinct_sources() {
    let loading = ReaderMetadata::loading();
    assert_eq!(loading.title, "正在加载…");
    assert_eq!(loading.source, "");
    assert_eq!(loading.published_at, "未知发布时间");
    assert_eq!(loading.author, None);
    assert_eq!(loading.original_url, None);

    for author in [None, Some("".into()), Some(" \t\n　".into())] {
        let loaded = ReaderMetadata::loaded(String::new(), None, author, None, None);
        assert_eq!(loaded.title, "");
        assert_eq!(loaded.source, "未知来源");
        assert_eq!(loaded.author, None);
        assert_eq!(loaded.original_url, None);
        assert_eq!(loaded.published_at, "未知发布时间");
    }
}

#[test]
fn preserve_supplied_fields_including_nonblank_author_and_local_time() {
    for source in ["", "  ", "Tech", "https://example.invalid/rss"] {
        let fields = ReaderMetadata::loaded(
            " <标题> ".into(),
            Some(source.into()),
            Some(" 作者 ".into()),
            None,
            Some("2026-09-02 17:45 UTC+05:45".into()),
        );
        assert_eq!(fields.title, " <标题> ");
        assert_eq!(fields.source, source);
        assert_eq!(fields.author.as_deref(), Some(" 作者 "));
        assert_eq!(fields.published_at, "2026-09-02 17:45 UTC+05:45");
    }
}

#[test]
fn original_links_keep_only_http_and_https_and_reuse_the_parsed_url() {
    for raw in ["http://example.invalid", "HTTPS://EXAMPLE.invalid:443/图 文?q=甲#p"] {
        let url = Url::parse(raw).unwrap();
        let normalized = url.as_str().to_owned();
        let allocation = url.as_str().as_ptr();
        let fields = ReaderMetadata::loaded(String::new(), None, None, Some(url), None);
        let link = fields.original_url.unwrap();
        assert_eq!(link, normalized);
        assert_eq!(link.as_ptr(), allocation);
    }
    for raw in [
        "mailto:user@example.invalid",
        "file:///reader",
        "data:text/plain,body",
        "ftp://example.invalid/",
    ] {
        let url = Url::parse(raw).unwrap();
        assert_eq!(
            ReaderMetadata::loaded(String::new(), None, None, Some(url), None).original_url,
            None
        );
    }
}

fn activate(load: ReaderLoad, current: u64, issued: u64, src: &str) -> Option<ImageViewerState> {
    ImageViewerState::from_activation(
        load,
        current,
        issued,
        ReaderImage { src: src.into(), alt: "中文 image".into() },
    )
}

#[test]
fn image_activation_requires_loaded_content_and_the_original_visit() {
    for load in [ReaderLoad::OtherEntry, ReaderLoad::Loading, ReaderLoad::Failed] {
        assert!(activate(load, 1, 1, "image.png").is_none());
    }
    assert!(activate(ReaderLoad::Loaded, 1, 1, "image.png").is_some());
    assert!(activate(ReaderLoad::Loaded, 2, 1, "image.png").is_none(), "another entry");
    assert!(activate(ReaderLoad::Loaded, 3, 1, "image.png").is_none(), "a new visit to A");
    assert!(activate(ReaderLoad::Loaded, u64::MAX, u64::MAX, "image.png").is_some());
    assert!(activate(ReaderLoad::Loaded, u64::MAX, u64::MAX - 1, "image.png").is_none());
}

#[test]
fn viewer_shares_the_rendered_source_and_consumes_close_only_once() {
    for blank in ["", " \t　"] {
        assert!(activate(ReaderLoad::Loaded, 1, 1, blank).is_none());
    }
    for src in
        ["data:image/png;base64,abcd", "asset://local/image.png", " https://example.com/图 片.png "]
    {
        let mut viewer = activate(ReaderLoad::Loaded, 1, 1, src).unwrap();
        let ImageViewerState::Open(copy) = viewer.clone() else { panic!("expected open viewer") };
        let ImageViewerState::Open(original) = &viewer else { unreachable!() };
        assert!(Arc::ptr_eq(original, &copy));
        assert_eq!(original.src, src);
        assert_eq!(original.alt, "中文 image");
        assert!(viewer.close());
        assert_eq!(viewer, ImageViewerState::Closed);
        assert!(!viewer.close());
    }
}
