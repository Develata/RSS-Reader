//! The [`Backend`] over this device's own use cases, shared by every host that runs them in
//! process: the desktop app and Android ([`NativeHost`]), the browser build (its host lives in
//! `rssr-app`), and later the server.
//!
//! What all hosts do the same way lives here: adding a subscription (prepare, then save and
//! refresh), refreshing (one batch at a time, see [`refresh_flight`]), turning refresh results
//! into what the UI shows, and the periodic refresh loop. What differs is behind [`LocalHost`]:
//! running background work, sleeping, the clock, the remote configuration store, image
//! localization, refresh concurrency, and whether the network may be used at all.

mod auto_refresh;
#[cfg(not(target_arch = "wasm32"))]
mod image_localization;
#[cfg(not(target_arch = "wasm32"))]
mod native_host;
mod refresh_flight;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use rssr_api::{Backend, Result as BackendResult};
use rssr_application::{
    AddSubscriptionInput, AddSubscriptionLifecycleInput, AddSubscriptionOutcome, AppUseCases,
    ConfigImportOutcome, EntriesBootstrapInput, EntriesBootstrapOutcome, EntriesListOutcome,
    EntryFlagOutcome, FeedsSnapshotOutcome, OpmlImportOutcome, PrepareSubscriptionOutcome,
    ReaderEntrySnapshot, RefreshAllExecutionOutcome, RefreshAllInput, RefreshAllOutcome,
    RefreshFailureItem, RefreshFeedExecutionOutcome, RefreshFeedOutcome, RefreshFeedResult,
    RefreshLocalizationCandidate, RemoteConfigPullOutcome, RemoteConfigPushOutcome,
    RemoteConfigStore, RemoteSyncBase, RemoteSyncOutcome, RemoteSyncProfile,
    RemoteSyncProfileStore, RemoteSyncReport, RemoteSyncTrigger, RemoteSyncView, RemoteTarget,
    RemoveSubscriptionInput, SavedRemote, SettingsPatch, StartupTarget, display_endpoint,
};
use rssr_domain::{
    ConfigFingerprint, EntriesWorkspaceState, EntryQuery, MarkReadOutcome, MarkReadPreview,
    UserSettings,
};
use time::OffsetDateTime;

#[cfg(not(target_arch = "wasm32"))]
pub use native_host::{
    NativeHost, native_local_backend, native_local_backend_in, native_local_backend_with,
};
use refresh_flight::RefreshFlight;

/// Background work a host runs: `Send` on native targets, anything on wasm32.
#[cfg(not(target_arch = "wasm32"))]
pub type LocalTask = Pin<Box<dyn Future<Output = ()> + Send>>;
/// Background work a host runs: `Send` on native targets, anything on wasm32.
#[cfg(target_arch = "wasm32")]
pub type LocalTask = Pin<Box<dyn Future<Output = ()>>>;

/// What a host must be to sit behind a [`Backend`]: shareable across threads on native targets
/// (the backend's futures are `Send` there), anything on wasm32.
#[cfg(not(target_arch = "wasm32"))]
pub trait HostBound: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync> HostBound for T {}
/// What a host must be to sit behind a [`Backend`]: shareable across threads on native targets
/// (the backend's futures are `Send` there), anything on wasm32.
#[cfg(target_arch = "wasm32")]
pub trait HostBound {}
#[cfg(target_arch = "wasm32")]
impl<T> HostBound for T {}

/// What differs between the hosts that run the use cases in process.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait LocalHost: HostBound + 'static {
    /// Subscriptions refreshed at once when refreshing all of them.
    fn refresh_concurrency(&self) -> usize;
    /// Fails when this host may not use the network (the Pages demo).
    fn require_network(&self) -> Result<()> {
        Ok(())
    }
    /// Whether the periodic refresh runs on this host.
    fn runs_auto_refresh(&self) -> bool {
        true
    }
    fn now_utc(&self) -> OffsetDateTime;
    /// Runs `task` in the background.
    fn spawn(&self, task: LocalTask);
    async fn sleep(&self, duration: Duration);
    /// Where this host keeps the saved WebDAV synchronization profile; `None`: no automatic
    /// synchronization here.
    fn remote_sync_profiles(&self) -> Option<&dyn RemoteSyncProfileStore> {
        None
    }
    /// The store a configuration is pushed to or pulled from.
    fn remote_config_store(
        &self,
        endpoint: &str,
        remote_path: &str,
    ) -> Result<Box<dyn RemoteConfigStore>>;
    /// A refresh stored new or changed bodies of `feed_id`; they may hold images to keep locally.
    fn feed_refreshed(&self, _feed_id: i64, _entries: Vec<RefreshLocalizationCandidate>) {}
    /// Stores the entry's images locally where this host can; `true` when it did.
    async fn localize_entry_assets(&self, _entry_id: i64) -> Result<bool> {
        Ok(false)
    }
}

/// The use cases of this device behind the [`Backend`] interface. Cheap to clone.
pub struct LocalBackend<H> {
    inner: Arc<Inner<H>>,
}

impl<H> Clone for LocalBackend<H> {
    fn clone(&self) -> Self {
        Self { inner: Arc::clone(&self.inner) }
    }
}

struct Inner<H> {
    use_cases: AppUseCases,
    host: H,
    refresh_flight: RefreshFlight,
    auto_refresh_started: AtomicBool,
    /// Serializes everything that reads or writes the synchronization profile.
    remote_sync: tokio::sync::Mutex<()>,
    /// A synchronization after a change is scheduled and has not taken the lock yet.
    after_change_pending: AtomicBool,
    startup_sync: tokio::sync::watch::Sender<StartupSync>,
    /// The last result whose profile could not be written, shown until one is written again
    /// (re-review R2: the file that failed cannot carry it).
    unrecorded: std::sync::Mutex<Option<RemoteSyncReport>>,
}

/// The synchronization after the first periodic refresh of this process.
#[derive(Debug, Clone, PartialEq)]
enum StartupSync {
    Pending,
    Done(Option<RemoteSyncReport>),
}

/// Ends the startup synchronization's wait however the first refresh ends, a panic included:
/// still pending when dropped, it becomes "nothing to report" (re-review N3).
struct StartupSyncGuard(tokio::sync::watch::Sender<StartupSync>);

impl Drop for StartupSyncGuard {
    fn drop(&mut self) {
        self.0.send_if_modified(|state| {
            let pending = *state == StartupSync::Pending;
            if pending {
                *state = StartupSync::Done(None);
            }
            pending
        });
    }
}

/// Clears the periodic refresh's "in progress" flag when dropped.
struct InProgress(Arc<AtomicBool>);

impl Drop for InProgress {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// How long a synchronization after a change waits, so a burst of changes uploads once.
const AFTER_CHANGE_SYNC_DELAY: Duration = Duration::from_secs(3);

/// How long the periodic refresh waits after failing to read the settings.
const AUTO_REFRESH_RETRY_DELAY: Duration = Duration::from_secs(30);
/// The periodic refresh reads the settings at least this often, so an interval changed
/// elsewhere (another device's page, the CLI on the same library) is seen within it, even while
/// a refresh runs (v0.2 phase C, C5).
const AUTO_REFRESH_SETTINGS_PERIOD: Duration = Duration::from_secs(60);

impl<H: LocalHost> LocalBackend<H> {
    pub fn new(use_cases: AppUseCases, host: H) -> Self {
        Self {
            inner: Arc::new(Inner {
                use_cases,
                host,
                refresh_flight: RefreshFlight::default(),
                auto_refresh_started: AtomicBool::new(false),
                remote_sync: tokio::sync::Mutex::new(()),
                after_change_pending: AtomicBool::new(false),
                startup_sync: tokio::sync::watch::Sender::new(StartupSync::Pending),
                unrecorded: std::sync::Mutex::new(None),
            }),
        }
    }

    pub fn use_cases(&self) -> &AppUseCases {
        &self.inner.use_cases
    }

    pub fn host(&self) -> &H {
        &self.inner.host
    }

    /// The display names of failed subscriptions, read once after the refresh; a failure to
    /// read them only leaves the names out (the address is shown instead). Only the failures a
    /// result can list ([`rssr_application::MAX_LISTED_FAILURES`]) are named (review C3-R1 F08).
    async fn named(&self, mut failures: Vec<RefreshFailureItem>) -> Vec<RefreshFailureItem> {
        failures.truncate(rssr_application::MAX_LISTED_FAILURES);
        if failures.is_empty() {
            return failures;
        }
        match self.inner.use_cases.feeds_snapshot_service.load_snapshot().await {
            Ok(snapshot) => {
                let names = snapshot
                    .feeds
                    .into_iter()
                    .map(|feed| (feed.id, feed.title))
                    .collect::<std::collections::HashMap<_, _>>();
                for failure in &mut failures {
                    failure.name = names.get(&failure.feed_id).cloned();
                }
            }
            Err(error) => tracing::warn!(error = %format!("{error:#}"), "读取订阅名称失败"),
        }
        failures
    }

    async fn handle_refresh_all_outcome(
        &self,
        outcome: RefreshAllOutcome,
    ) -> RefreshAllExecutionOutcome {
        // Only the failures a result can list are built (review C3-R2 R2-03).
        let summary = outcome.summary_listing(rssr_application::MAX_LISTED_FAILURES);
        for feed in outcome.feeds {
            match feed.result {
                RefreshFeedResult::Updated { localization_entries, .. } => {
                    tracing::debug!(feed_id = feed.feed_id, "刷新订阅成功");
                    self.inner.host.feed_refreshed(feed.feed_id, localization_entries);
                }
                RefreshFeedResult::NotModified => {
                    tracing::debug!(feed_id = feed.feed_id, "订阅未变化");
                }
                RefreshFeedResult::Failed { message, .. } => {
                    tracing::warn!(feed_id = feed.feed_id, error = %message, "刷新订阅失败");
                }
            }
        }
        RefreshAllExecutionOutcome::bounded(
            summary.inserted_count,
            summary.total_count as u64,
            summary.failed_count as u64,
            self.named(summary.failures).await,
        )
    }

    /// Hands new entries to the host's image localization before turning the outcome into what
    /// the user interface receives.
    async fn handle_refresh_feed_outcome(
        &self,
        outcome: RefreshFeedOutcome,
    ) -> RefreshFeedExecutionOutcome {
        let inserted_count = outcome.inserted_count();
        // Built within the bounds of a result (review C3-R4 R4-04).
        let failure = outcome.bounded_failure_summary();
        match outcome.result {
            RefreshFeedResult::Updated { localization_entries, .. } => {
                self.inner.host.feed_refreshed(outcome.feed_id, localization_entries);
            }
            RefreshFeedResult::NotModified => {}
            RefreshFeedResult::Failed { message, .. } => {
                tracing::warn!(feed_id = outcome.feed_id, error = %message, "刷新订阅失败");
            }
        }
        let failure = self.named(failure.into_iter().collect()).await.pop();
        RefreshFeedExecutionOutcome {
            inserted_count,
            failure: failure.map(RefreshFailureItem::bounded),
        }
    }

    /// The periodic refresh: reads the settings at least every
    /// [`AUTO_REFRESH_SETTINGS_PERIOD`] and, when a refresh of everything is due, starts it in
    /// the background without waiting for it. A new interval does not cancel a refresh in
    /// progress; the next one is due by the new interval from the last start. At most one
    /// refresh it started is in progress: one due while it still runs is not started (nor a
    /// waiter for it made, review C3-R1 F11) and starts at the first check after it ends.
    async fn auto_refresh_loop(self) {
        let mut last_refresh_started_at = None;
        let in_progress = Arc::new(AtomicBool::new(false));
        loop {
            let settings = match self.inner.use_cases.settings_service.load().await {
                Ok(settings) => settings,
                Err(error) => {
                    tracing::warn!(error = %error, "读取自动刷新设置失败，稍后重试");
                    self.inner.host.sleep(AUTO_REFRESH_RETRY_DELAY).await;
                    continue;
                }
            };
            let now = self.inner.host.now_utc();
            let due = auto_refresh::should_trigger(
                last_refresh_started_at,
                settings.refresh_interval_minutes,
                now,
            );
            let started = due && !in_progress.swap(true, Ordering::SeqCst);
            if started {
                let first = last_refresh_started_at.is_none();
                tracing::info!(
                    refresh_interval_minutes = settings.refresh_interval_minutes,
                    "触发后台自动刷新全部订阅"
                );
                let backend = self.clone();
                let done = InProgress(Arc::clone(&in_progress));
                let startup = first.then(|| StartupSyncGuard(self.inner.startup_sync.clone()));
                self.inner.host.spawn(Box::pin(async move {
                    // Cleared when the refresh ends, however it ends.
                    let _done = done;
                    let _startup = startup;
                    if let Err(error) = backend.refresh_all().await {
                        tracing::warn!(error = %error, "后台自动刷新失败");
                    }
                    if first {
                        backend.finish_startup_sync().await;
                    }
                }));
                last_refresh_started_at = Some(now);
            }
            let wait_for = if due && !started {
                // Due while the last one still runs: check again a settings period later.
                AUTO_REFRESH_SETTINGS_PERIOD
            } else {
                auto_refresh::wait_duration(
                    last_refresh_started_at,
                    settings.refresh_interval_minutes,
                    self.inner.host.now_utc(),
                )
                .min(AUTO_REFRESH_SETTINGS_PERIOD)
            };
            self.inner.host.sleep(wait_for).await;
        }
    }
}

/// No saved endpoint where one is needed.
fn no_saved_endpoint() -> anyhow::Error {
    rssr_domain::DomainError::InvalidInput("还没有保存 WebDAV 自动同步的端点".to_string()).into()
}

/// What the user sees of a failed synchronization.
fn failed(error: &anyhow::Error) -> RemoteSyncOutcome {
    tracing::warn!(error = %format!("{error:#}"), "WebDAV 同步失败");
    RemoteSyncOutcome::Failed { message: rssr_application::classify(error).message }
}

/// The transfer happened but its base could not be kept: automatic synchronization would go
/// on from the old base (independent review, finding 9).
const NOT_RECORDED: &str =
    "已完成传输，但无法保存同步状态，自动同步暂不可靠；请稍后再手动上传或下载一次";

impl<H: LocalHost> LocalBackend<H> {
    /// The profile store, where this host keeps one and may use the network.
    fn remote_sync_profiles(&self) -> Option<&dyn RemoteSyncProfileStore> {
        self.inner.host.require_network().ok()?;
        self.inner.host.remote_sync_profiles()
    }

    fn sync_report(
        &self,
        trigger: RemoteSyncTrigger,
        outcome: RemoteSyncOutcome,
    ) -> RemoteSyncReport {
        RemoteSyncReport { at: self.inner.host.now_utc(), trigger, outcome, unrecorded: false }
    }

    /// Keeps `profile` with `report` as its last result. When it cannot be written, the
    /// report says so and stays visible from memory; `false` then.
    async fn record(
        &self,
        profiles: &dyn RemoteSyncProfileStore,
        profile: &mut RemoteSyncProfile,
        report: &mut RemoteSyncReport,
    ) -> bool {
        profile.last_report = Some(report.clone());
        let unrecorded = &self.inner.unrecorded;
        match profiles.save(profile).await {
            Ok(()) => {
                *unrecorded.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                true
            }
            Err(error) => {
                tracing::warn!(error = %format!("{error:#}"), "保存 WebDAV 同步结果失败");
                report.unrecorded = true;
                *unrecorded.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(report.clone());
                false
            }
        }
    }

    /// One automatic synchronization with the saved profile; its result is recorded there.
    /// `None` when there is no profile or it did nothing.
    async fn run_remote_sync(&self, trigger: RemoteSyncTrigger) -> Option<RemoteSyncReport> {
        let after_change = trigger == RemoteSyncTrigger::AfterChange;
        let Some(profiles) = self.remote_sync_profiles() else {
            if after_change {
                self.inner.after_change_pending.store(false, Ordering::SeqCst);
            }
            return None;
        };
        let _serialized = self.inner.remote_sync.lock().await;
        // Held from scheduling until here, then the lock shows it: never seen as idle between.
        // A change from now on schedules another synchronization; this one reads the
        // configuration after this point, so a change before it is covered.
        if after_change {
            self.inner.after_change_pending.store(false, Ordering::SeqCst);
        }
        let mut profile = match profiles.load().await {
            Ok(Some(profile)) => profile,
            Ok(None) => return None,
            // Unreadable: the user is told; nothing can be recorded in it.
            Err(error) => return Some(self.sync_report(trigger, failed(&error))),
        };
        let synced = async {
            let remote =
                self.inner.host.remote_config_store(&profile.endpoint, &profile.remote_path)?;
            self.inner
                .use_cases
                .import_export_service
                .sync_remote_config(remote.as_ref(), profile.base.as_ref(), trigger)
                .await
        }
        .await;
        let outcome = match synced {
            Ok(None) => return None,
            Ok(Some(step)) => {
                if let Some(base) = step.base {
                    profile.base = Some(base);
                }
                step.outcome
            }
            Err(error) => failed(&error),
        };
        let mut report = self.sync_report(trigger, outcome);
        self.record(profiles, &mut profile, &mut report).await;
        Some(report)
    }

    /// The synchronization after the first periodic refresh; whoever waits for it is told.
    async fn finish_startup_sync(&self) {
        let report = self.run_remote_sync(RemoteSyncTrigger::Startup).await;
        self.inner.startup_sync.send_replace(StartupSync::Done(report));
    }

    /// After an operation that may have changed the configuration: synchronizes a moment later
    /// (once for a burst of changes). Nothing goes over the network while the configuration
    /// equals the base.
    fn config_may_have_changed(&self) {
        if self.remote_sync_profiles().is_none()
            || self.inner.after_change_pending.swap(true, Ordering::SeqCst)
        {
            return;
        }
        let backend = self.clone();
        self.inner.host.spawn(Box::pin(async move {
            backend.inner.host.sleep(AFTER_CHANGE_SYNC_DELAY).await;
            backend.run_remote_sync(RemoteSyncTrigger::AfterChange).await;
        }));
    }

    /// Whether a synchronization is scheduled: the one after the start, or one after a change
    /// that has not taken the lock yet.
    fn remote_sync_scheduled(&self) -> bool {
        let startup_pending = self.inner.auto_refresh_started.load(Ordering::SeqCst)
            && *self.inner.startup_sync.borrow() == StartupSync::Pending;
        startup_pending || self.inner.after_change_pending.load(Ordering::SeqCst)
    }

    /// Whether a synchronization is scheduled or running (its result is not recorded yet).
    fn remote_sync_in_progress(&self) -> bool {
        self.remote_sync_scheduled() || self.inner.remote_sync.try_lock().is_err()
    }

    /// The last result that could not be written to the profile, if any.
    fn unrecorded_report(&self) -> Option<RemoteSyncReport> {
        self.inner.unrecorded.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Runs `transfer` with the saved profile the user meant (`saved`) and records its result
    /// there: a success's base, and the report either way. Another saved endpoint by now is a
    /// conflict: the user confirmed this one (independent review, finding 3).
    async fn with_saved_profile<T, F, Fut>(
        &self,
        saved: &SavedRemote,
        transfer: F,
        report: impl FnOnce(&T) -> RemoteSyncOutcome,
    ) -> BackendResult<T>
    where
        F: FnOnce(Box<dyn RemoteConfigStore>) -> Fut,
        Fut: Future<Output = Result<(T, Option<RemoteSyncBase>)>>,
    {
        let profiles = self.remote_sync_profiles().ok_or_else(no_saved_endpoint)?;
        let _serialized = self.inner.remote_sync.lock().await;
        let mut profile = profiles.load().await?.ok_or_else(no_saved_endpoint)?;
        if !saved.is(&profile) {
            return Err(anyhow::Error::from(rssr_domain::DomainError::Conflict(
                "保存的 WebDAV 端点已更改，请重新读取后再操作".to_string(),
            ))
            .into());
        }
        let remote =
            self.inner.host.remote_config_store(&profile.endpoint, &profile.remote_path)?;
        let result = transfer(remote).await;
        let outcome = match &result {
            Ok((value, base)) => {
                if let Some(base) = base {
                    profile.base = Some(base.clone());
                }
                report(value)
            }
            Err(error) => failed(error),
        };
        let mut report = self.sync_report(RemoteSyncTrigger::Manual, outcome);
        let recorded = self.record(profiles, &mut profile, &mut report).await;
        let (value, _) = result?;
        if !recorded {
            return Err(rssr_api::BackendError::new(rssr_api::ErrorCode::Storage, NOT_RECORDED));
        }
        Ok(value)
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
impl<H: LocalHost> Backend for LocalBackend<H> {
    async fn load_settings(&self) -> BackendResult<UserSettings> {
        Ok(self.inner.use_cases.settings_service.load().await?)
    }

    async fn update_settings(&self, patch: SettingsPatch) -> BackendResult<UserSettings> {
        let settings = self.inner.use_cases.settings_service.update(patch).await?;
        self.config_may_have_changed();
        Ok(settings)
    }

    fn ensure_auto_refresh_started(&self) {
        if !self.inner.host.runs_auto_refresh()
            || self.inner.auto_refresh_started.swap(true, Ordering::SeqCst)
        {
            return;
        }
        self.inner.host.spawn(Box::pin(self.clone().auto_refresh_loop()));
    }

    async fn resolve_startup_target(&self) -> BackendResult<StartupTarget> {
        Ok(self.inner.use_cases.startup_service.resolve_startup_target().await?)
    }

    async fn push_remote_config(
        &self,
        target: &RemoteTarget,
    ) -> BackendResult<RemoteConfigPushOutcome> {
        self.inner.host.require_network()?;
        let service = &self.inner.use_cases.import_export_service;
        match target {
            // Serialized with the automatic synchronization too (independent review, finding 2).
            RemoteTarget::Endpoint(remote) => {
                let _serialized = self.inner.remote_sync.lock().await;
                let store =
                    self.inner.host.remote_config_store(&remote.endpoint, &remote.remote_path)?;
                Ok(service.push_remote_config(store.as_ref()).await?)
            }
            RemoteTarget::Saved(saved) => {
                self.with_saved_profile(
                    saved,
                    |remote| async move {
                        let (outcome, base) =
                            service.push_remote_config_tracked(remote.as_ref()).await?;
                        Ok((outcome, Some(base)))
                    },
                    |outcome| RemoteSyncOutcome::Pushed {
                        exported_feed_count: outcome.exported_feed_count,
                    },
                )
                .await
            }
        }
    }

    async fn pull_remote_config(
        &self,
        target: &RemoteTarget,
    ) -> BackendResult<RemoteConfigPullOutcome> {
        self.inner.host.require_network()?;
        let service = &self.inner.use_cases.import_export_service;
        match target {
            RemoteTarget::Endpoint(remote) => {
                let outcome = {
                    let _serialized = self.inner.remote_sync.lock().await;
                    let store = self
                        .inner
                        .host
                        .remote_config_store(&remote.endpoint, &remote.remote_path)?;
                    service.pull_remote_config(store.as_ref()).await?
                };
                self.config_may_have_changed();
                Ok(outcome)
            }
            RemoteTarget::Saved(saved) => {
                self.with_saved_profile(
                    saved,
                    |remote| async move {
                        service.pull_remote_config_tracked(remote.as_ref()).await
                    },
                    |outcome: &RemoteConfigPullOutcome| match outcome.import() {
                        Some(import) => RemoteSyncOutcome::Pulled {
                            imported_feed_count: import.imported_feed_count,
                            removed_feed_count: import.removed_feed_count,
                        },
                        None => RemoteSyncOutcome::Failed {
                            message: "远端还没有配置文件".to_string(),
                        },
                    },
                )
                .await
            }
        }
    }

    async fn load_remote_sync(&self) -> BackendResult<RemoteSyncView> {
        let Some(profiles) = self.remote_sync_profiles() else {
            return Ok(RemoteSyncView::default());
        };
        let syncing = self.remote_sync_in_progress();
        Ok(match profiles.load().await {
            Ok(profile) => {
                let mut profile = profile.map(|profile| profile.view());
                // A newer result the file could not take.
                if let (Some(view), Some(report)) = (profile.as_mut(), self.unrecorded_report()) {
                    view.last_report = Some(report);
                }
                RemoteSyncView { available: true, profile, syncing, problem: None }
            }
            // Still available, so the page offers to forget it (independent review, finding 8).
            Err(error) => RemoteSyncView {
                available: true,
                profile: None,
                syncing,
                problem: Some(format!("{error:#}")),
            },
        })
    }

    async fn save_remote_sync(
        &self,
        endpoint: &str,
        remote_path: &str,
    ) -> BackendResult<RemoteSyncView> {
        let profiles = self.remote_sync_profiles().ok_or_else(|| {
            anyhow::Error::from(rssr_domain::DomainError::InvalidInput(
                "此处不能保存 WebDAV 自动同步".to_string(),
            ))
        })?;
        // The same checks as an upload's, before anything is kept.
        self.inner.host.remote_config_store(endpoint, remote_path)?;
        let _serialized = self.inner.remote_sync.lock().await;
        let mut profile = RemoteSyncProfile::new(endpoint, remote_path);
        // New credentials for the same remote keep the base: the remote did not change.
        if let Ok(Some(saved)) = profiles.load().await
            && display_endpoint(&saved.endpoint) == display_endpoint(endpoint)
            && saved.remote_path == remote_path
        {
            profile.base = saved.base;
            profile.last_report = saved.last_report;
        }
        profiles.save(&profile).await?;
        // The lock is held here: only what is scheduled counts.
        let syncing = self.remote_sync_scheduled();
        Ok(RemoteSyncView {
            available: true,
            profile: Some(profile.view()),
            syncing,
            problem: None,
        })
    }

    async fn clear_remote_sync(&self) -> BackendResult<()> {
        let Some(profiles) = self.inner.host.remote_sync_profiles() else {
            return Ok(());
        };
        let _serialized = self.inner.remote_sync.lock().await;
        Ok(profiles.clear().await?)
    }

    async fn startup_remote_sync(&self) -> BackendResult<Option<RemoteSyncReport>> {
        if self.remote_sync_profiles().is_none()
            || !self.inner.auto_refresh_started.load(Ordering::SeqCst)
        {
            return Ok(None);
        }
        let mut state = self.inner.startup_sync.subscribe();
        let done = state
            .wait_for(|state| matches!(state, StartupSync::Done(_)))
            .await
            .map_err(|_| anyhow::anyhow!("启动同步的状态已关闭"))?;
        match &*done {
            StartupSync::Done(report) => Ok(report.clone()),
            StartupSync::Pending => Ok(None),
        }
    }

    async fn bootstrap_entries(
        &self,
        input: EntriesBootstrapInput,
    ) -> BackendResult<EntriesBootstrapOutcome> {
        Ok(self.inner.use_cases.entries_workspace_service.bootstrap(input).await?)
    }

    async fn remember_opened_feed(&self, feed_id: i64) -> BackendResult<()> {
        Ok(self.inner.use_cases.entries_workspace_service.remember_opened_feed(feed_id).await?)
    }

    async fn patch_entries_workspace(
        &self,
        patch: rssr_domain::EntriesWorkspacePatch,
    ) -> BackendResult<EntriesWorkspaceState> {
        Ok(self.inner.use_cases.entries_workspace_service.patch_workspace(patch).await?)
    }

    async fn save_entries_workspace_if_changed(
        &self,
        workspace: EntriesWorkspaceState,
    ) -> BackendResult<bool> {
        Ok(self
            .inner
            .use_cases
            .entries_workspace_service
            .save_workspace_if_changed(workspace)
            .await?
            .changed)
    }

    async fn list_entries(&self, query: &EntryQuery) -> BackendResult<EntriesListOutcome> {
        Ok(self.inner.use_cases.entries_list_service.list_entries(query).await?)
    }

    async fn set_entry_read(&self, entry_id: i64, read: bool) -> BackendResult<EntryFlagOutcome> {
        Ok(self.inner.use_cases.entry_flags_service.set_read(entry_id, read).await?)
    }

    async fn set_entry_starred(
        &self,
        entry_id: i64,
        starred: bool,
    ) -> BackendResult<EntryFlagOutcome> {
        Ok(self.inner.use_cases.entry_flags_service.set_starred(entry_id, starred).await?)
    }

    async fn preview_mark_read(&self, query: &EntryQuery) -> BackendResult<MarkReadPreview> {
        Ok(self.inner.use_cases.entries_list_service.preview_mark_read(query).await?)
    }

    async fn mark_read_if_unchanged(
        &self,
        preview: &MarkReadPreview,
    ) -> BackendResult<MarkReadOutcome> {
        Ok(self.inner.use_cases.entries_list_service.mark_read_if_unchanged(preview).await?)
    }

    async fn load_reader_entry(&self, entry_id: i64) -> BackendResult<ReaderEntrySnapshot> {
        Ok(self.inner.use_cases.reader_service.load_entry(entry_id).await?)
    }

    async fn localize_entry_assets(&self, entry_id: i64) -> BackendResult<bool> {
        Ok(self.inner.host.localize_entry_assets(entry_id).await?)
    }

    async fn apply_entry_batch(
        &self,
        request: rssr_domain::EntryBatchRequest,
    ) -> BackendResult<u64> {
        Ok(self.inner.use_cases.entry_batch_service.apply(request).await?)
    }
    async fn feed_edit_details(&self, feed_id: i64) -> BackendResult<rssr_domain::FeedEditDetails> {
        Ok(self.inner.use_cases.feed_edit_service.details(feed_id).await?)
    }
    async fn update_subscription(&self, edit: rssr_domain::FeedEditRequest) -> BackendResult<()> {
        self.inner.use_cases.feed_edit_service.update(edit).await?;
        self.config_may_have_changed();
        Ok(())
    }

    async fn load_feeds_snapshot(&self) -> BackendResult<FeedsSnapshotOutcome> {
        Ok(self.inner.use_cases.feeds_snapshot_service.load_snapshot().await?)
    }

    async fn add_subscription(
        &self,
        raw_url: &str,
        fallback_site_url: Option<url::Url>,
    ) -> BackendResult<AddSubscriptionOutcome> {
        self.inner.host.require_network()?;
        let workflow = &self.inner.use_cases.subscription_workflow;
        let prepared = match workflow.prepare_subscription(raw_url).await? {
            PrepareSubscriptionOutcome::Ready(prepared) => {
                prepared.with_fallback_site_url(fallback_site_url)
            }
            PrepareSubscriptionOutcome::NeedsSelection { page_url, candidates } => {
                let outcome = AddSubscriptionOutcome::needs_selection(page_url, candidates);
                return Ok(outcome.map_err(anyhow::Error::from)?);
            }
        };
        let outcome = workflow
            .add_prepared_subscription(
                AddSubscriptionLifecycleInput {
                    subscription: AddSubscriptionInput {
                        url: raw_url.to_string(),
                        title: None,
                        folder: None,
                    },
                    refresh_after_add: true,
                },
                prepared,
            )
            .await
            .context("保存订阅失败")?;
        self.config_may_have_changed();
        let refresh = outcome.first_refresh.expect("refresh_after_add produces refresh outcome");
        match self.handle_refresh_feed_outcome(refresh).await.failure {
            Some(failure) => Ok(AddSubscriptionOutcome::SavedRefreshFailed { failure }),
            None => Ok(AddSubscriptionOutcome::SavedAndRefreshed),
        }
    }

    async fn refresh_all(&self) -> BackendResult<RefreshAllExecutionOutcome> {
        self.inner.host.require_network()?;
        self.inner
            .refresh_flight
            .run(async {
                let outcome = self
                    .inner
                    .use_cases
                    .refresh_service
                    .refresh_all(RefreshAllInput {
                        max_concurrency: self.inner.host.refresh_concurrency(),
                    })
                    .await?;
                Ok(self.handle_refresh_all_outcome(outcome).await)
            })
            .await
    }

    async fn refresh_feed(&self, feed_id: i64) -> BackendResult<RefreshFeedExecutionOutcome> {
        self.inner.host.require_network()?;
        let outcome = self.inner.use_cases.refresh_service.refresh_feed(feed_id).await?;
        Ok(self.handle_refresh_feed_outcome(outcome).await)
    }

    async fn remove_feed(&self, feed_id: i64) -> BackendResult<()> {
        self.inner
            .use_cases
            .subscription_workflow
            .remove_subscription(RemoveSubscriptionInput { feed_id, purge_entries: true })
            .await?;
        self.config_may_have_changed();
        Ok(())
    }

    async fn export_config_json(&self) -> BackendResult<String> {
        Ok(self.inner.use_cases.import_export_service.export_config_json().await?)
    }

    async fn import_config_json(
        &self,
        raw: &str,
        expected: &ConfigFingerprint,
    ) -> BackendResult<ConfigImportOutcome> {
        let outcome =
            self.inner.use_cases.import_export_service.import_config_json(raw, expected).await?;
        self.config_may_have_changed();
        Ok(outcome)
    }

    async fn export_opml(&self) -> BackendResult<String> {
        Ok(self.inner.use_cases.import_export_service.export_opml().await?)
    }

    async fn import_opml(&self, raw: &str) -> BackendResult<OpmlImportOutcome> {
        let outcome = self.inner.use_cases.import_export_service.import_opml(raw).await?;
        self.config_may_have_changed();
        Ok(outcome)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::composition::compose_library_use_cases;
    use crate::store::LibraryStore;

    /// Records what the backend asks of its host; runs nothing.
    struct RecordingHost {
        runs_auto_refresh: bool,
        spawned: Mutex<usize>,
    }

    #[async_trait::async_trait]
    impl LocalHost for RecordingHost {
        fn refresh_concurrency(&self) -> usize {
            1
        }
        fn runs_auto_refresh(&self) -> bool {
            self.runs_auto_refresh
        }
        fn now_utc(&self) -> OffsetDateTime {
            OffsetDateTime::UNIX_EPOCH
        }
        fn spawn(&self, _task: LocalTask) {
            *self.spawned.lock().unwrap() += 1;
        }
        async fn sleep(&self, _duration: Duration) {}
        fn remote_config_store(&self, _: &str, _: &str) -> Result<Box<dyn RemoteConfigStore>> {
            anyhow::bail!("unused")
        }
    }

    async fn recording_backend(runs_auto_refresh: bool) -> LocalBackend<RecordingHost> {
        let store = LibraryStore::open_in_memory().await.unwrap();
        LocalBackend::new(
            compose_library_use_cases(store).use_cases,
            RecordingHost { runs_auto_refresh, spawned: Mutex::new(0) },
        )
    }

    /// A host whose clock and sleeps the test controls; it runs what it spawns.
    struct ControlledHost {
        now: Mutex<OffsetDateTime>,
        /// Every sleep the periodic refresh asked for.
        sleeps: Mutex<Vec<Duration>>,
        /// Releases one sleep.
        wake: tokio::sync::Notify,
        spawned: Mutex<usize>,
    }

    #[async_trait::async_trait]
    impl LocalHost for ControlledHost {
        fn refresh_concurrency(&self) -> usize {
            1
        }
        fn now_utc(&self) -> OffsetDateTime {
            *self.now.lock().unwrap()
        }
        fn spawn(&self, task: LocalTask) {
            *self.spawned.lock().unwrap() += 1;
            tokio::spawn(task);
        }
        async fn sleep(&self, duration: Duration) {
            self.sleeps.lock().unwrap().push(duration);
            self.wake.notified().await;
        }
        fn remote_config_store(&self, _: &str, _: &str) -> Result<Box<dyn RemoteConfigStore>> {
            anyhow::bail!("unused")
        }
    }

    async fn controlled_backend() -> LocalBackend<ControlledHost> {
        let store = LibraryStore::open_in_memory().await.unwrap();
        LocalBackend::new(
            compose_library_use_cases(store).use_cases,
            ControlledHost {
                now: Mutex::new(OffsetDateTime::UNIX_EPOCH),
                sleeps: Mutex::default(),
                wake: tokio::sync::Notify::new(),
                spawned: Mutex::new(0),
            },
        )
    }

    impl LocalBackend<ControlledHost> {
        /// Waits until the periodic refresh has asked for its `count`-th sleep; that sleep.
        async fn sleep_number(&self, count: usize) -> Duration {
            for _ in 0..500 {
                if let Some(duration) = self.host().sleeps.lock().unwrap().get(count - 1) {
                    return *duration;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("the periodic refresh did not sleep {count} times");
        }

        /// Moves the clock by `by` and ends the current sleep.
        fn pass(&self, by: time::Duration) {
            *self.host().now.lock().unwrap() += by;
            self.host().wake.notify_one();
        }

        /// Refreshes the periodic refresh has started (the loop itself is the first spawn).
        fn refreshes_started(&self) -> usize {
            *self.host().spawned.lock().unwrap() - 1
        }

        async fn set_interval(&self, minutes: u32) {
            let patch = rssr_application::SettingsPatch {
                refresh_interval_minutes: Some(minutes),
                ..Default::default()
            };
            self.update_settings(patch).await.unwrap();
        }
    }

    /// The settings are read again every minute, so a long interval shortened elsewhere (the CLI,
    /// another device) takes effect within a minute instead of after the old interval.
    #[tokio::test]
    async fn a_shortened_interval_is_seen_within_a_minute() {
        let backend = controlled_backend().await;
        backend.set_interval(24 * 60).await;
        backend.ensure_auto_refresh_started();
        assert_eq!(backend.sleep_number(1).await, AUTO_REFRESH_SETTINGS_PERIOD);
        assert_eq!(backend.refreshes_started(), 1, "never refreshed: at once");

        backend.set_interval(30).await;
        backend.pass(time::Duration::minutes(29));
        backend.sleep_number(2).await;
        assert_eq!(backend.refreshes_started(), 1, "not due yet under the new interval");
        backend.pass(time::Duration::minutes(1));
        backend.sleep_number(3).await;
        assert_eq!(backend.refreshes_started(), 2, "due by the new interval from the last start");
    }

    /// The loop does not wait for a refresh: while one is in progress the settings are read
    /// again (a shorter wait shows the new interval) and the refresh is not cancelled. A refresh
    /// due while it runs is not started (nor waited for); it starts once the first one ends.
    #[tokio::test]
    async fn a_refresh_in_progress_does_not_hold_the_loop() {
        // A feed server that accepts and never answers: the refresh stays in progress.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let accepted = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let held = Arc::new(Mutex::new(Vec::new()));
        std::thread::spawn({
            let accepted = Arc::clone(&accepted);
            let held = Arc::clone(&held);
            move || {
                for stream in listener.incoming() {
                    accepted.fetch_add(1, Ordering::SeqCst);
                    held.lock().unwrap().push(stream);
                }
            }
        });
        let backend = controlled_backend().await;
        backend
            .use_cases()
            .feed_service
            .add_subscription(&AddSubscriptionInput {
                url: format!("http://{address}/feed.xml"),
                title: None,
                folder: None,
            })
            .await
            .unwrap();
        backend.set_interval(10).await;
        backend.ensure_auto_refresh_started();
        backend.sleep_number(1).await;
        for _ in 0..500 {
            if accepted.load(Ordering::SeqCst) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(accepted.load(Ordering::SeqCst), 1, "the refresh is in progress");

        backend.set_interval(1).await;
        backend.pass(time::Duration::seconds(30));
        assert_eq!(
            backend.sleep_number(2).await,
            Duration::from_secs(30),
            "the new interval was read while the refresh ran"
        );
        backend.pass(time::Duration::seconds(30));
        assert_eq!(backend.sleep_number(3).await, AUTO_REFRESH_SETTINGS_PERIOD);
        assert_eq!(backend.refreshes_started(), 1, "due, but the first still runs");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(accepted.load(Ordering::SeqCst), 1, "the first was not cancelled");

        // The first refresh ends (its connection is closed): the due one starts at the next check.
        held.lock().unwrap().clear();
        for _ in 0..500 {
            let feeds = backend.load_feeds_snapshot().await.unwrap().feeds;
            if feeds[0].fetch_error.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        backend.pass(time::Duration::ZERO);
        backend.sleep_number(4).await;
        assert_eq!(backend.refreshes_started(), 2);
        for _ in 0..500 {
            if accepted.load(Ordering::SeqCst) == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(accepted.load(Ordering::SeqCst), 2);
    }
    /// A remote document shared by every store the host hands out.
    #[derive(Clone, Default)]
    struct SharedRemote(Arc<Mutex<Option<String>>>);

    #[async_trait::async_trait]
    impl RemoteConfigStore for SharedRemote {
        async fn upload_config(&self, raw: &str) -> Result<()> {
            *self.0.lock().unwrap() = Some(raw.to_owned());
            Ok(())
        }
        async fn download_config(&self) -> Result<Option<String>> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    #[derive(Default)]
    struct MemoryProfiles(
        Mutex<Option<RemoteSyncProfile>>,
        /// The saved profile cannot be read.
        AtomicBool,
        /// Saving fails.
        AtomicBool,
    );

    #[async_trait::async_trait]
    impl RemoteSyncProfileStore for MemoryProfiles {
        async fn load(&self) -> Result<Option<RemoteSyncProfile>> {
            anyhow::ensure!(!self.1.load(Ordering::SeqCst), "WebDAV 同步档案无法识别");
            Ok(self.0.lock().unwrap().clone())
        }
        async fn save(&self, profile: &RemoteSyncProfile) -> Result<()> {
            anyhow::ensure!(!self.2.load(Ordering::SeqCst), "磁盘已满");
            *self.0.lock().unwrap() = Some(profile.clone());
            Ok(())
        }
        async fn clear(&self) -> Result<()> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    /// A host that keeps a profile and one remote; it runs what it spawns. The wait before a
    /// synchronization after a change passes at once; every other sleep (the periodic refresh's)
    /// never ends.
    #[derive(Default)]
    struct SyncHost {
        profiles: MemoryProfiles,
        remote: SharedRemote,
        /// The endpoints stores were made for (credentials included).
        endpoints: Mutex<Vec<String>>,
    }

    #[async_trait::async_trait]
    impl LocalHost for SyncHost {
        fn refresh_concurrency(&self) -> usize {
            1
        }
        fn now_utc(&self) -> OffsetDateTime {
            OffsetDateTime::UNIX_EPOCH
        }
        fn spawn(&self, task: LocalTask) {
            tokio::spawn(task);
        }
        async fn sleep(&self, duration: Duration) {
            if duration != AFTER_CHANGE_SYNC_DELAY {
                std::future::pending::<()>().await;
            }
        }
        fn remote_sync_profiles(&self) -> Option<&dyn RemoteSyncProfileStore> {
            Some(&self.profiles)
        }
        fn remote_config_store(
            &self,
            endpoint: &str,
            _remote_path: &str,
        ) -> Result<Box<dyn RemoteConfigStore>> {
            self.endpoints.lock().unwrap().push(endpoint.to_owned());
            Ok(Box::new(self.remote.clone()))
        }
    }

    async fn sync_backend() -> LocalBackend<SyncHost> {
        let store = LibraryStore::open_in_memory().await.unwrap();
        LocalBackend::new(compose_library_use_cases(store).use_cases, SyncHost::default())
    }

    impl LocalBackend<SyncHost> {
        fn last_report(&self) -> Option<RemoteSyncReport> {
            self.host().profiles.0.lock().unwrap().as_ref()?.last_report.clone()
        }

        /// Waits until the profile's last report came from `trigger`.
        async fn report_from(&self, trigger: RemoteSyncTrigger) -> RemoteSyncReport {
            for _ in 0..500 {
                if let Some(report) = self.last_report().filter(|report| report.trigger == trigger)
                {
                    return report;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("no report from {trigger:?}");
        }
    }

    /// Saving keeps the credentials but shows none; the start, a change and the user's upload
    /// each synchronize with the saved endpoint and record their result; forgetting it ends
    /// all of that.
    #[tokio::test]
    async fn a_saved_endpoint_synchronizes_at_start_after_a_change_and_on_demand() {
        let backend = sync_backend().await;
        let view = backend.load_remote_sync().await.unwrap();
        assert!(view.available && view.profile.is_none());

        let endpoint = "https://alice:s3cret@dav.example/base/";
        let view = backend.save_remote_sync(endpoint, "rssr.json").await.unwrap();
        let shown = view.profile.expect("saved");
        assert_eq!(shown.endpoint, "https://alice@dav.example/base/", "no password shown");
        assert!(!shown.has_base);

        // The start: the remote is empty, so it uploads.
        backend.ensure_auto_refresh_started();
        let report = backend.startup_remote_sync().await.unwrap().expect("a report");
        assert_eq!(report.trigger, RemoteSyncTrigger::Startup);
        assert_eq!(report.outcome, RemoteSyncOutcome::Pushed { exported_feed_count: 0 });
        assert_eq!(backend.host().endpoints.lock().unwrap()[0], endpoint, "with the credentials");
        assert!(backend.load_remote_sync().await.unwrap().profile.unwrap().has_base);

        // A change uploads a moment later.
        let patch = rssr_application::SettingsPatch {
            refresh_interval_minutes: Some(45),
            ..Default::default()
        };
        backend.update_settings(patch).await.unwrap();
        assert!(backend.load_remote_sync().await.unwrap().syncing, "scheduled: not recorded yet");
        let report = backend.report_from(RemoteSyncTrigger::AfterChange).await;
        assert!(!backend.load_remote_sync().await.unwrap().syncing);
        assert_eq!(report.outcome, RemoteSyncOutcome::Pushed { exported_feed_count: 0 });
        let uploaded = backend.host().remote.0.lock().unwrap().clone().unwrap();
        assert!(uploaded.contains("\"refresh_interval_minutes\": 45"), "{uploaded}");

        // The user's download from the saved endpoint is recorded as manual.
        let saved = RemoteTarget::Saved(rssr_application::SavedRemote {
            endpoint: "https://alice@dav.example/base/".into(),
            remote_path: "rssr.json".into(),
        });
        let pulled = backend.pull_remote_config(&saved).await.unwrap();
        assert!(pulled.found());
        assert_eq!(backend.last_report().unwrap().trigger, RemoteSyncTrigger::Manual);

        // A download confirmed for another saved endpoint is refused, and records nothing.
        let other = RemoteTarget::Saved(rssr_application::SavedRemote {
            endpoint: "https://alice@dav.example/other/".into(),
            remote_path: "rssr.json".into(),
        });
        let before = backend.last_report();
        let error = backend.pull_remote_config(&other).await.unwrap_err();
        assert_eq!(error.code, rssr_api::ErrorCode::Conflict);
        assert_eq!(backend.last_report(), before);

        // New credentials for the same remote keep the base.
        let view =
            backend.save_remote_sync("https://alice:new@dav.example/base/", "rssr.json").await;
        assert!(view.unwrap().profile.unwrap().has_base);
        // Another remote starts over.
        let view = backend.save_remote_sync("https://dav.example/other/", "rssr.json").await;
        assert!(!view.unwrap().profile.unwrap().has_base);

        backend.clear_remote_sync().await.unwrap();
        assert!(backend.load_remote_sync().await.unwrap().profile.is_none());
        let error = backend.push_remote_config(&saved).await.unwrap_err();
        assert_eq!(error.code, rssr_api::ErrorCode::InvalidInput);
    }

    /// A profile that cannot be read is shown as such, and can still be forgotten; a result that
    /// cannot be recorded is not reported as a success (independent review, findings 8 and 9).
    #[tokio::test]
    async fn an_unreadable_or_unwritable_profile_is_never_reported_as_working() {
        let backend = sync_backend().await;
        backend.save_remote_sync("https://dav.example/", "r.json").await.unwrap();
        let saved = RemoteTarget::Saved(rssr_application::SavedRemote {
            endpoint: "https://dav.example/".into(),
            remote_path: "r.json".into(),
        });

        // The upload happens, but its base cannot be kept.
        backend.host().profiles.2.store(true, Ordering::SeqCst);
        let error = backend.push_remote_config(&saved).await.unwrap_err();
        assert_eq!(error.code, rssr_api::ErrorCode::Storage);
        assert!(error.message.contains("无法保存同步状态"), "{}", error.message);
        assert!(backend.host().remote.0.lock().unwrap().is_some(), "the upload happened");
        backend.ensure_auto_refresh_started();
        let report = backend.startup_remote_sync().await.unwrap().expect("a report");
        // What happened stays what it is; that it is not recorded is said beside it.
        assert_eq!(report.outcome, RemoteSyncOutcome::UpToDate, "{report:?}");
        assert!(report.unrecorded);
        let shown = backend.load_remote_sync().await.unwrap().profile.unwrap().last_report;
        assert_eq!(shown, Some(report), "shown from memory, the file could not take it");
        backend.host().profiles.2.store(false, Ordering::SeqCst);
        // Written again: the memory gives way to the file.
        backend.push_remote_config(&saved).await.unwrap();
        let shown = backend.load_remote_sync().await.unwrap().profile.unwrap().last_report;
        assert!(shown.is_some_and(|report| !report.unrecorded));

        // Unreadable: the view says so and forgetting it works.
        backend.host().profiles.1.store(true, Ordering::SeqCst);
        let view = backend.load_remote_sync().await.unwrap();
        assert!(view.available && view.profile.is_none());
        assert!(view.problem.is_some_and(|problem| problem.contains("无法识别")));
        backend.clear_remote_sync().await.expect("forgetting needs no reading");
        backend.host().profiles.1.store(false, Ordering::SeqCst);
        assert_eq!(backend.load_remote_sync().await.unwrap().profile, None);
    }

    /// A first refresh that ends without its synchronization (a panic) does not leave the
    /// start waiting, nor the page following a synchronization that never comes.
    #[tokio::test]
    async fn the_start_never_stays_pending() {
        let backend = sync_backend().await;
        backend.save_remote_sync("https://dav.example/", "r.json").await.unwrap();
        backend.inner.auto_refresh_started.store(true, Ordering::SeqCst);
        assert!(backend.load_remote_sync().await.unwrap().syncing);
        let guard = StartupSyncGuard(backend.inner.startup_sync.clone());
        let task = tokio::spawn(async move {
            let _guard = guard;
            panic!("the first refresh failed hard");
        });
        assert!(task.await.unwrap_err().is_panic());
        assert_eq!(backend.startup_remote_sync().await.unwrap(), None);
        assert!(!backend.load_remote_sync().await.unwrap().syncing);
    }

    /// `Debug` of what carries an endpoint shows no password (independent review, finding 4).
    #[test]
    fn debug_output_shows_no_password() {
        let raw = "https://alice:s3cret@dav.example/base/";
        let profile = RemoteSyncProfile::new(raw, "r.json");
        let endpoint =
            rssr_application::RemoteEndpoint { endpoint: raw.into(), remote_path: "r.json".into() };
        for shown in [
            format!("{profile:?}"),
            format!("{endpoint:?}"),
            format!("{:?}", RemoteTarget::Endpoint(endpoint.clone())),
        ] {
            assert!(!shown.contains("s3cret"), "{shown}");
            assert!(shown.contains("alice@dav.example"), "{shown}");
        }
    }

    /// Without a profile store (the Pages demo, a backend over no data directory) nothing is
    /// available, nothing is saved, and the start reports nothing.
    #[tokio::test]
    async fn without_a_profile_store_there_is_no_automatic_synchronization() {
        let backend = recording_backend(true).await;
        let view = backend.load_remote_sync().await.unwrap();
        assert!(!view.available && view.profile.is_none());
        let error = backend.save_remote_sync("https://dav.example/", "r.json").await.unwrap_err();
        assert_eq!(error.code, rssr_api::ErrorCode::InvalidInput);
        backend.ensure_auto_refresh_started();
        assert_eq!(backend.startup_remote_sync().await.unwrap(), None);
        backend.clear_remote_sync().await.expect("nothing to forget is no error");
    }

    #[tokio::test]
    async fn the_periodic_refresh_starts_once_and_not_where_the_host_does_not_run_it() {
        let backend = recording_backend(true).await;
        backend.ensure_auto_refresh_started();
        backend.clone().ensure_auto_refresh_started();
        assert_eq!(*backend.host().spawned.lock().unwrap(), 1, "once per backend, clones included");

        let disabled = recording_backend(false).await;
        disabled.ensure_auto_refresh_started();
        assert_eq!(*disabled.host().spawned.lock().unwrap(), 0);
        // Not marked as started: a host that later allows it is not locked out.
        assert!(!disabled.inner.auto_refresh_started.load(Ordering::SeqCst));
    }

    /// Each failure reaches the UI with its code; only the kinds meant for the user keep their
    /// own text. (`unavailable` needs a busy library and `network` a remote; both are covered
    /// where they arise: the store's error mapping and the remote adapters.)
    #[tokio::test]
    async fn failures_reach_the_ui_with_their_codes() {
        use rssr_api::ErrorCode;

        let backend = recording_backend(false).await;
        let invalid =
            rssr_application::SettingsPatch { entries_page_size: Some(0), ..Default::default() };
        let error = backend.update_settings(invalid).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert!(error.message.starts_with("文章页每页数量"), "{}", error.message);

        let error = backend.remove_feed(999).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound);
        let error = backend.refresh_feed(999).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound);

        let error = backend.add_subscription("not a url", None).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        let error = backend.import_opml("<opml").await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);

        let stale = backend.load_feeds_snapshot().await.unwrap().fingerprint;
        backend
            .update_settings(rssr_application::SettingsPatch {
                refresh_interval_minutes: Some(45),
                ..Default::default()
            })
            .await
            .unwrap();
        let package = backend.export_config_json().await.unwrap();
        let error = backend.import_config_json(&package, &stale).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        let error = backend.import_config_json("{", &stale).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert!(error.message.contains("JSON"), "{}", error.message);
    }

    /// A failed refresh reaches the UI as a structured item with the subscription's name, so
    /// the GUI and the CLI word it themselves.
    #[tokio::test]
    async fn refresh_failures_carry_the_subscription_name() {
        let backend = recording_backend(false).await;
        // Nothing listens on the discard port: the fetch fails at once, without a network.
        let feed = backend
            .use_cases()
            .feed_service
            .add_subscription(&AddSubscriptionInput {
                url: "http://127.0.0.1:9/feed.xml".into(),
                title: Some("Named".into()),
                folder: None,
            })
            .await
            .unwrap();

        let failure = backend.refresh_feed(feed.id).await.unwrap().failure.expect("failed");
        assert_eq!((failure.feed_id, failure.name.as_deref()), (feed.id, Some("Named")));
        assert_eq!(failure.kind, rssr_application::ErrorKind::Network);

        let all = backend.refresh_all().await.unwrap();
        assert_eq!((all.total_count, all.failed_count), (1, 1));
        assert_eq!(all.failures[0].name.as_deref(), Some("Named"));
    }

    /// More failures than a result lists: the first ones are listed and named, the count is
    /// whole and the result says some are not listed (review C3-R1 F08).
    #[tokio::test]
    async fn more_failures_than_a_result_lists() {
        // A server that answers every request with a failure at once (a refused connection can
        // take seconds on Windows).
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0_u8; 4096]);
                let _ = stream.write_all(
                    b"HTTP/1.1 500 Internal Server Error
Content-Length: 0
Connection: close

",
                );
            }
        });
        let backend = recording_backend(false).await;
        let count = rssr_application::MAX_LISTED_FAILURES + 3;
        for index in 0..count {
            backend
                .use_cases()
                .feed_service
                .add_subscription(&AddSubscriptionInput {
                    url: format!("http://{address}/{index}.xml"),
                    title: Some(format!("Named {index}")),
                    folder: None,
                })
                .await
                .unwrap();
        }
        let all = backend.refresh_all().await.unwrap();
        assert_eq!((all.total_count, all.failed_count), (count as u64, count as u64));
        assert_eq!(all.failures.len(), rssr_application::MAX_LISTED_FAILURES);
        assert!(all.failures_truncated);
        assert!(all.failures.iter().all(|failure| failure.name.is_some()));
    }

    /// An archive cutoff must be a whole second: the library compares RFC3339 text, so a
    /// fractional one would not match the browser's comparison. It is refused, not compared.
    #[tokio::test]
    async fn a_fractional_archive_cutoff_is_refused() {
        use rssr_api::ErrorCode;
        use rssr_domain::ArchiveFilter;

        let backend = recording_backend(false).await;
        let whole = OffsetDateTime::UNIX_EPOCH + Duration::from_secs(86_400);
        let query = |cutoff| EntryQuery {
            archive_filter: ArchiveFilter::ExcludeArchived { cutoff },
            ..EntryQuery::default()
        };
        backend.list_entries(&query(whole)).await.expect("a whole second is accepted");

        let fractional = whole + Duration::from_millis(250);
        let error = backend.list_entries(&query(fractional)).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        let error = backend.preview_mark_read(&query(fractional)).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
    }
}
