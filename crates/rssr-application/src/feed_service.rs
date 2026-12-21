use std::sync::Arc;

use anyhow::{Context, Result};
use rssr_domain::{
    DomainError, Feed, FeedRepository, NewFeedSubscription, normalize_feed_url, parse_feed_url,
};
use url::Url;

use crate::{ActivatedSubscription, SubscriptionActivationPort, SubscriptionRemovalPort};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddSubscriptionInput {
    pub url: String,
    pub title: Option<String>,
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveSubscriptionInput {
    /// The CLI removes immediately by ID. An interactive confirmation always has a revision.
    pub expected: Option<rssr_domain::FeedRevision>,
    pub feed_id: i64,
    pub purge_entries: bool,
}

#[derive(Clone)]
pub struct FeedService {
    feed_repository: Arc<dyn FeedRepository>,
    activation_port: Arc<dyn SubscriptionActivationPort>,
    removal_port: Arc<dyn SubscriptionRemovalPort>,
}

impl FeedService {
    pub fn new(
        feed_repository: Arc<dyn FeedRepository>,
        activation_port: Arc<dyn SubscriptionActivationPort>,
        removal_port: Arc<dyn SubscriptionRemovalPort>,
    ) -> Self {
        Self { feed_repository, activation_port, removal_port }
    }

    pub async fn add_subscription(&self, input: &AddSubscriptionInput) -> Result<Feed> {
        Ok(self.activate_subscription_with_site(input, None, None).await?.feed)
    }

    pub(crate) async fn ensure_not_subscribed(&self, url: &Url) -> Result<()> {
        let url = normalize_feed_url(url);
        if self.feed_repository.has_active_subscription_url(&url).await? {
            return Err(DomainError::InvalidInput(format!("该地址已订阅：{url}")).into());
        }
        Ok(())
    }

    /// `input.title` 是用户指定的名称；`source_title` 是探测到的源标题，两者分开保存（审计 B6）。
    pub(crate) async fn activate_subscription_with_site(
        &self,
        input: &AddSubscriptionInput,
        site_url: Option<Url>,
        source_title: Option<String>,
    ) -> Result<ActivatedSubscription> {
        let url = parse_feed_url(&input.url).context("订阅 URL 不合法")?;
        self.activation_port
            .activate_subscription(NewFeedSubscription {
                site_url,
                url,
                title: input.title.clone(),
                source_title,
                folder: input.folder.clone(),
            })
            .await
    }

    pub async fn remove_subscription(&self, input: RemoveSubscriptionInput) -> Result<()> {
        self.removal_port.remove_subscription(input).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use anyhow::Result;
    use rssr_domain::{Feed, FeedRepository, NewFeedSubscription};
    use time::OffsetDateTime;

    use crate::{ActivatedSubscription, SubscriptionActivationPort, SubscriptionRemovalPort};

    use super::{AddSubscriptionInput, FeedService, RemoveSubscriptionInput};

    struct FeedRepositoryStub {
        upserted: Mutex<Vec<NewFeedSubscription>>,
    }

    #[async_trait::async_trait]
    impl FeedRepository for FeedRepositoryStub {
        async fn upsert_subscriptions(
            &self,
            new_feeds: &[rssr_domain::NewFeedSubscription],
        ) -> rssr_domain::Result<Vec<rssr_domain::Feed>> {
            let mut feeds = Vec::with_capacity(new_feeds.len());
            for new_feed in new_feeds {
                feeds.push(self.upsert_subscription(new_feed).await?);
            }
            Ok(feeds)
        }

        async fn upsert_subscription(
            &self,
            new_feed: &NewFeedSubscription,
        ) -> rssr_domain::Result<Feed> {
            self.upserted.lock().expect("lock upserted").push(new_feed.clone());
            Ok(Feed {
                id: 1,
                url: new_feed.url.clone(),
                title: new_feed.title.clone(),
                source_title: new_feed.source_title.clone(),
                site_url: None,
                description: None,
                icon_url: None,
                folder: new_feed.folder.clone(),
                etag: None,
                last_modified: None,
                last_fetched_at: None,
                last_success_at: None,
                fetch_error: None,
                is_deleted: false,
                created_at: OffsetDateTime::UNIX_EPOCH,
                updated_at: OffsetDateTime::UNIX_EPOCH,
            })
        }

        async fn set_deleted(&self, _feed_id: i64, _is_deleted: bool) -> rssr_domain::Result<()> {
            Ok(())
        }

        async fn list_feeds(&self) -> rssr_domain::Result<Vec<Feed>> {
            Ok(Vec::new())
        }

        async fn get_feed(&self, _feed_id: i64) -> rssr_domain::Result<Option<Feed>> {
            Ok(None)
        }

        async fn list_summaries(&self) -> rssr_domain::Result<Vec<rssr_domain::FeedSummary>> {
            Ok(Vec::new())
        }
    }

    #[derive(Default)]
    struct RemovalStub {
        calls: Mutex<Vec<(i64, bool)>>,
    }

    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    impl SubscriptionRemovalPort for RemovalStub {
        async fn remove_subscription(&self, input: crate::RemoveSubscriptionInput) -> Result<()> {
            let crate::RemoveSubscriptionInput { feed_id, purge_entries, .. } = input;
            self.calls.lock().expect("lock removal calls").push((feed_id, purge_entries));
            Ok(())
        }
    }

    #[derive(Default)]
    struct ActivationStub {
        upserted: Mutex<Vec<NewFeedSubscription>>,
    }

    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    impl SubscriptionActivationPort for ActivationStub {
        async fn activate_subscription(
            &self,
            new_feed: NewFeedSubscription,
        ) -> Result<ActivatedSubscription> {
            self.upserted.lock().expect("lock activation upserts").push(new_feed.clone());
            Ok(ActivatedSubscription {
                feed: Feed {
                    id: 1,
                    url: new_feed.url,
                    title: new_feed.title,
                    source_title: new_feed.source_title.clone(),
                    site_url: new_feed.site_url,
                    description: None,
                    icon_url: None,
                    folder: new_feed.folder,
                    etag: None,
                    last_modified: None,
                    last_fetched_at: None,
                    last_success_at: None,
                    fetch_error: None,
                    is_deleted: false,
                    created_at: OffsetDateTime::UNIX_EPOCH,
                    updated_at: OffsetDateTime::UNIX_EPOCH,
                },
                generation: 0,
                ticket: crate::RefreshTicket::from_counters(1, 0).unwrap(),
            })
        }
    }

    fn service(
        feed_repository: Arc<FeedRepositoryStub>,
        activation: Arc<ActivationStub>,
        removal: Arc<RemovalStub>,
    ) -> FeedService {
        FeedService::new(feed_repository, activation, removal)
    }

    #[tokio::test]
    async fn add_subscription_normalizes_url_before_persisting() {
        let feed_repository = Arc::new(FeedRepositoryStub { upserted: Mutex::new(Vec::new()) });
        let activation = Arc::new(ActivationStub::default());
        let service =
            service(feed_repository.clone(), activation.clone(), Arc::new(RemovalStub::default()));

        let feed = service
            .add_subscription(&AddSubscriptionInput {
                url: "https://example.com:443/feed.xml#fragment".to_string(),
                title: Some("Example".to_string()),
                folder: Some("Tech".to_string()),
            })
            .await
            .expect("add subscription");

        assert_eq!(feed.url.as_str(), "https://example.com/feed.xml");
        let persisted = activation.upserted.lock().expect("lock activation upserts");
        assert_eq!(persisted.len(), 1);
        assert_eq!(persisted[0].url.as_str(), "https://example.com/feed.xml");
    }

    #[tokio::test]
    async fn remove_subscription_delegates_once_to_removal_port() {
        let feed_repository = Arc::new(FeedRepositoryStub { upserted: Mutex::new(Vec::new()) });
        let removal = Arc::new(RemovalStub::default());
        let service =
            service(feed_repository, Arc::new(ActivationStub::default()), removal.clone());

        service
            .remove_subscription(RemoveSubscriptionInput {
                expected: None,
                feed_id: 7,
                purge_entries: true,
            })
            .await
            .expect("remove subscription");

        assert_eq!(removal.calls.lock().expect("lock removal calls").as_slice(), &[(7, true)]);
    }

    #[tokio::test]
    async fn add_subscription_rejects_invalid_urls() {
        let feed_repository = Arc::new(FeedRepositoryStub { upserted: Mutex::new(Vec::new()) });
        let service = service(
            feed_repository,
            Arc::new(ActivationStub::default()),
            Arc::new(RemovalStub::default()),
        );

        let error = service
            .add_subscription(&AddSubscriptionInput {
                url: "not a url".to_string(),
                title: None,
                folder: None,
            })
            .await
            .expect_err("invalid url should fail");

        let diagnostic = format!("{error:#}");
        assert!(diagnostic.contains("订阅 URL 不合法"));
        assert!(diagnostic.contains("无效的 feed URL"));
    }
}
