#[derive(Debug, Clone)]
pub(crate) enum FeedsCommand {
    LoadEdit {
        feed_id: i64,
        generation: u64,
    },
    SaveEdit {
        edit: rssr_domain::FeedEditRequest,
        generation: u64,
    },
    LoadSnapshot,
    /// `token`: the page's operation it answers (C4b item 3); its results carry it back.
    AddFeed {
        raw_url: String,
        fallback_site_url: Option<url::Url>,
        token: u64,
    },
    RefreshFeed {
        feed_id: i64,
        feed_title: String,
    },
    Exchange(rssr_presentation::subscriptions::exchange::Submission),
}
