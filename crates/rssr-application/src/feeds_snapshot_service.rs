use std::{collections::HashMap, sync::Arc};

use anyhow::Context;
use rssr_domain::{ConfigFingerprint, FeedSummary};

use crate::RefreshFailureItem;
use crate::library_queries::{FeedsOverview, LibraryQueryPort};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FeedsSnapshotOutcome {
    pub feeds: Vec<FeedSummary>,
    pub feed_count: u64,
    pub entry_count: u64,
    pub unread_count: u64,
    pub archived_count: u64,
    /// What a configuration import from this page expects to replace.
    pub fingerprint: ConfigFingerprint,
}

#[derive(Clone)]
pub struct FeedsSnapshotService {
    queries: Arc<dyn LibraryQueryPort>,
}

impl FeedsSnapshotService {
    pub fn new(queries: Arc<dyn LibraryQueryPort>) -> Self {
        Self { queries }
    }

    /// Resolve only the failures the caller will show. A failed lookup leaves the
    /// original refresh outcome untouched, including its fallback addresses.
    pub async fn name_refresh_failures(
        &self,
        failures: &mut [RefreshFailureItem],
    ) -> anyhow::Result<()> {
        if failures.is_empty() {
            return Ok(());
        }
        let snapshot = self.load_snapshot().await?;
        if let [failure] = failures {
            failure.name = snapshot
                .feeds
                .into_iter()
                .find(|feed| feed.id == failure.feed_id)
                .map(|feed| feed.title);
            return Ok(());
        }
        // Index only the requested IDs. The snapshot can be in another order
        // and a feed may have been removed since the refresh.
        let mut names: HashMap<_, _> =
            failures.iter().map(|failure| (failure.feed_id, None)).collect();
        for feed in snapshot.feeds {
            if let Some(name) = names.get_mut(&feed.id) {
                *name = Some(feed.title);
            }
        }
        for failure in failures {
            failure.name = names[&failure.feed_id].clone();
        }
        Ok(())
    }

    /// The subscriptions and the configuration fingerprint from one read snapshot.
    pub async fn load_snapshot(&self) -> anyhow::Result<FeedsSnapshotOutcome> {
        let FeedsOverview { feeds, fingerprint, archived_count } =
            self.queries.feeds_overview().await.context("读取订阅失败")?;
        let feed_count = feeds.len() as u64;
        let entry_count = feeds.iter().map(|feed| feed.entry_count).sum();
        let unread_count = feeds.iter().map(|feed| feed.unread_count).sum();
        Ok(FeedsSnapshotOutcome {
            feeds,
            feed_count,
            entry_count,
            unread_count,
            archived_count,
            fingerprint,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{ErrorKind, RefreshFailureItem};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use rssr_domain::{Feed, FeedRepository, FeedSummary, NewFeedSubscription};

    use super::FeedsSnapshotService;
    use crate::library_queries::test_support::RepositoryQueries;

    struct FeedRepositoryStub {
        summaries: Vec<FeedSummary>,
        reads: AtomicUsize,
        fail: bool,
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
            _new_feed: &NewFeedSubscription,
        ) -> rssr_domain::Result<Feed> {
            Err(rssr_domain::DomainError::InvalidInput(
                "upsert not used in feeds snapshot tests".to_string(),
            ))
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

        async fn list_summaries(&self) -> rssr_domain::Result<Vec<FeedSummary>> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            if self.fail {
                return Err(rssr_domain::DomainError::InvalidInput("unavailable".into()));
            }
            Ok(self.summaries.clone())
        }
    }
    fn service(feeds: Vec<FeedSummary>) -> FeedsSnapshotService {
        service_with(Arc::new(FeedRepositoryStub {
            summaries: feeds,
            reads: AtomicUsize::new(0),
            fail: false,
        }))
    }
    fn service_with(stub: Arc<FeedRepositoryStub>) -> FeedsSnapshotService {
        let queries = RepositoryQueries {
            feeds: Some(stub),
            settings: Some(Arc::new(crate::settings_service::tests::MemorySettings::default())),
            ..RepositoryQueries::default()
        };
        FeedsSnapshotService::new(Arc::new(queries))
    }

    fn feed(id: i64, entry_count: u64) -> FeedSummary {
        FeedSummary {
            revision: rssr_domain::FeedRevision("fixture".into()),
            id,
            title: format!("Feed {id}"),
            url: format!("https://example.com/{id}.xml"),
            unread_count: 0,
            entry_count,
            last_fetched_at: None,
            last_success_at: None,
            fetch_error: None,
        }
    }

    #[tokio::test]
    async fn load_snapshot_counts_feeds_and_entries_from_feed_summaries() {
        let outcome = service(vec![feed(1, 3), feed(2, 5)])
            .load_snapshot()
            .await
            .expect("load feeds snapshot");

        assert_eq!(outcome.feed_count, 2);
        assert_eq!(outcome.entry_count, 8);
        assert_eq!(outcome.feeds.len(), 2);
    }

    fn failure(feed_id: i64) -> RefreshFailureItem {
        RefreshFailureItem {
            feed_id,
            url: format!("https://old.example/{feed_id}"),
            name: None,
            kind: ErrorKind::Network,
            message: "offline".into(),
        }
    }

    #[tokio::test]
    async fn one_snapshot_names_the_requested_ids_without_changing_order_or_details() {
        let stub = Arc::new(FeedRepositoryStub {
            summaries: vec![feed(2, 0), feed(1, 0)],
            reads: AtomicUsize::new(0),
            fail: false,
        });
        let service = service_with(stub.clone());
        service.name_refresh_failures(&mut []).await.unwrap();
        assert_eq!(stub.reads.load(Ordering::Relaxed), 0);
        let mut all = [failure(1), failure(3), failure(2), failure(1)];
        service.name_refresh_failures(&mut all).await.unwrap();
        assert_eq!(stub.reads.load(Ordering::Relaxed), 1);
        for (actual, id) in all.iter().zip([1, 3, 2, 1]) {
            let mut expected = failure(id);
            expected.name = (id != 3).then(|| format!("Feed {id}"));
            assert_eq!(actual, &expected);
        }
        let mut one = failure(2);
        service.name_refresh_failures(std::slice::from_mut(&mut one)).await.unwrap();
        assert_eq!(one.name.as_deref(), Some("Feed 2"));
        assert_eq!(stub.reads.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn unavailable_snapshot_keeps_the_original_failure_for_address_fallback() {
        let service = service_with(Arc::new(FeedRepositoryStub {
            summaries: vec![],
            reads: AtomicUsize::new(0),
            fail: true,
        }));
        let mut errors = [failure(9), failure(5)];
        assert!(service.name_refresh_failures(&mut errors).await.is_err());
        assert_eq!(errors, [failure(9), failure(5)]);
    }
}
