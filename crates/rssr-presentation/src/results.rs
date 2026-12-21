//! User-facing fragments shared by the application and CLI.
use rssr_application::{ConfigImportOutcome, RefreshFailureItem};

/// Number of new articles, without the caller’s prefix or final punctuation.
pub fn new_entries_message(inserted_count: u64) -> String {
    if inserted_count == 0 {
        "没有新文章".into()
    } else {
        format!("新增 {inserted_count} 篇文章")
    }
}

/// One refresh failure, falling back to its address when the source is gone.
pub fn failure_line(failure: &RefreshFailureItem) -> String {
    let mut text = String::new();
    append_failure(&mut text, failure);
    text
}

fn append_failure(text: &mut String, failure: &RefreshFailureItem) {
    text.push_str(failure.name.as_deref().unwrap_or(&failure.url));
    text.push_str(": ");
    text.push_str(&failure.message);
}

/// Render exactly the caller's list in receipt order. The CLI can supply the
/// full list while the app supplies the bounded subset returned by Backend.
pub fn failure_lines(failures: &[RefreshFailureItem]) -> Option<String> {
    let (first, rest) = failures.split_first()?;
    let mut text = failure_line(first);
    for failure in rest {
        text.push_str(" | ");
        append_failure(&mut text, failure);
    }
    Some(text)
}

/// What a configuration import changed, for the status line.
pub fn config_import_summary(outcome: &ConfigImportOutcome) -> String {
    let settings = if outcome.settings_updated { "设置已更新" } else { "设置未变化" };
    format!(
        "导入 {} 个订阅，清理 {} 个缺失订阅，{settings}",
        outcome.imported_feed_count, outcome.removed_feed_count
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_application::ErrorKind;

    #[test]
    fn a_failure_names_the_subscription_or_its_address() {
        let failure = |name: Option<&str>| RefreshFailureItem {
            feed_id: 1,
            url: "https://example.com/feed.xml".into(),
            name: name.map(str::to_string),
            kind: ErrorKind::Network,
            message: "HTTP 404".into(),
        };
        assert_eq!(super::failure_line(&failure(Some("技术资讯"))), "技术资讯: HTTP 404");
        assert_eq!(super::failure_line(&failure(None)), "https://example.com/feed.xml: HTTP 404");
        assert_eq!(
            super::failure_lines(&[failure(Some("甲")), failure(None)]).as_deref(),
            Some("甲: HTTP 404 | https://example.com/feed.xml: HTTP 404")
        );
    }

    #[test]
    fn result_phrases_do_not_include_host_punctuation_or_truncate_details() {
        assert_eq!(new_entries_message(0), "没有新文章");
        assert_eq!(new_entries_message(1), "新增 1 篇文章");
        assert_eq!(failure_lines(&[]), None);
        for (updated, suffix) in [(true, "设置已更新"), (false, "设置未变化")] {
            let outcome = ConfigImportOutcome {
                imported_feed_count: 23,
                removed_feed_count: 4,
                settings_updated: updated,
                settings: Default::default(),
            };
            assert_eq!(
                config_import_summary(&outcome),
                format!("导入 23 个订阅，清理 4 个缺失订阅，{suffix}")
            );
        }
        let failures: Vec<_> = (0..=rssr_application::MAX_LISTED_FAILURES)
            .map(|i| RefreshFailureItem {
                feed_id: i as i64,
                url: format!("url-{i}"),
                name: Some(format!("来源{i}")),
                kind: ErrorKind::Network,
                message: "失败".into(),
            })
            .collect();
        let text = failure_lines(&failures).unwrap();
        assert_eq!(text.split(" | ").count(), failures.len());
        assert!(text.ends_with(&failure_line(failures.last().unwrap())));
    }
}
