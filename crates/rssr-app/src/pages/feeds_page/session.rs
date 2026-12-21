use std::future::Future;

use dioxus::prelude::*;
use rssr_presentation::commands::{feed_request, finish_detached_feed};
use rssr_presentation::subscriptions::{Delivery, RefreshFeedback, Request};

use super::{intent::FeedsPageIntent, reducer::reduce_feeds_page_intent, state::FeedsPageState};
use crate::{
    theme::ThemeController,
    ui::{AppShellState, UiCommand, UiIntent, run_ui_command},
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FeedsPageSession {
    state: Signal<FeedsPageState>,
    shell: AppShellState,
    theme: ThemeController,
    query_generation: Signal<u64>,
}

impl FeedsPageSession {
    pub(crate) fn new(
        state: Signal<FeedsPageState>,
        shell: AppShellState,
        theme: ThemeController,
        query_generation: Signal<u64>,
    ) -> Self {
        Self { state, shell, theme, query_generation }
    }

    pub(crate) fn snapshot(self) -> FeedsPageState {
        (self.state)()
    }

    pub(crate) fn dismiss_edit(self) -> bool {
        if self.state.peek().edit.feed_id().is_none() {
            return false;
        }
        // An in-flight save consumes Back too; the reducer keeps its form open
        // until completion rather than letting navigation discard the result.
        self.dispatch_intent(FeedsPageIntent::EditClosed);
        true
    }

    pub(crate) fn reload_tick(self) -> u64 {
        self.state.read().reload_tick
    }

    pub(crate) fn is_refreshing(self) -> bool {
        self.shell.is_refreshing()
    }

    pub(crate) fn set_feed_url(self, value: String) {
        self.dispatch_intent(FeedsPageIntent::FeedUrlChanged(value));
    }

    pub(crate) fn set_config_text(self, value: String) {
        self.dispatch_intent(FeedsPageIntent::ConfigTextChanged(value));
    }

    pub(crate) fn set_opml_text(self, value: String) {
        self.dispatch_intent(FeedsPageIntent::OpmlTextChanged(value));
    }

    pub(crate) fn load_snapshot(self) {
        self.dispatch_intent(FeedsPageIntent::LoadRequested);
    }

    pub(super) fn dispatch_intent(self, intent: FeedsPageIntent) {
        self.dispatch_intent_with(intent, run_ui_command);
    }

    fn dispatch_intent_with<F: Future<Output = Vec<UiIntent>> + 'static>(
        mut self,
        intent: FeedsPageIntent,
        mut execute: impl FnMut(UiCommand) -> F,
    ) {
        if let FeedsPageIntent::SettingsReplaced(settings) = intent {
            // 主题、自定义 CSS、密度与字号由全局设置驱动，导入后立即生效，不必等设置页或重启。
            self.theme.store(settings);
            return;
        }
        let commands = self.state.with_mut(|state| reduce_feeds_page_intent(state, intent));
        for command in commands {
            let plan = feed_request(&command, *self.query_generation.peek());
            if plan == Request::ManualRefresh {
                self.shell.manual_refresh();
                continue;
            }
            if let Request::Snapshot { generation } = plan {
                self.query_generation.set(generation);
            }
            let workspace_order =
                plan.requires_workspace_order().then(|| self.shell.workspace_write_order());
            let ticket = match &command {
                UiCommand::Feeds(crate::ui::FeedsCommand::Exchange(task)) => Some(task.ticket()),
                _ => None,
            };
            let task = execute(command);
            let completion = async move {
                let _workspace_order = match workspace_order {
                    Some(order) => Some(order.lock_owned().await),
                    None => None,
                };
                let mut intents = task.await;
                if plan.outlives_page() {
                    self.shell.reread_now();
                }
                let delivery = plan.delivery(
                    self.state.try_peek().is_ok(),
                    || *self.query_generation.peek(),
                    || self.state.peek().discovery.pending_token(),
                );
                // Do not touch a released signal. Settings and the final global
                // notice still belong to the shell after a configuration import.
                if delivery == Delivery::Page
                    && let Some(ticket) = ticket
                {
                    let exported = intents.iter_mut().find_map(|intent| match intent {
                        UiIntent::FeedsPage(
                            FeedsPageIntent::ConfigTextExported(raw)
                            | FeedsPageIntent::OpmlTextExported(raw),
                        ) => Some(std::mem::take(raw)),
                        _ => None,
                    });
                    if !self.state.with_mut(|state| state.exchange.finish(ticket, exported)) {
                        return;
                    }
                }
                let intents = intents.into_iter().filter_map(UiIntent::into_feeds_page_intent);
                match delivery {
                    Delivery::Discard => return,
                    Delivery::Shell => {
                        if let Some((message, tone)) =
                            finish_detached_feed(intents, |settings| self.theme.store(settings))
                        {
                            self.shell.report_job(message, tone);
                        }
                        return;
                    }
                    Delivery::Page => {
                        for intent in intents {
                            self.dispatch_intent(intent);
                        }
                    }
                }
                if plan == Request::SingleRefresh {
                    let feedback = self.state.with_peek(|state| {
                        RefreshFeedback::capture(
                            state.status_revision,
                            &state.status,
                            &state.status_tone,
                        )
                    });
                    crate::ui::wait_for_refresh_feedback(feedback.delay).await;
                    if self.state.try_peek().is_ok() {
                        self.dispatch_intent(FeedsPageIntent::ClearRefreshStatus(feedback));
                    }
                }
            };
            if plan.outlives_page() {
                self.shell.spawn_in_shell(completion);
            } else {
                spawn(completion);
            }
        }
    }

    pub(crate) fn add_feed(self) {
        self.dispatch_intent(FeedsPageIntent::AddFeedRequested);
    }

    pub(crate) fn refresh_all(self) {
        self.dispatch_intent(FeedsPageIntent::RefreshAllRequested);
    }

    pub(crate) fn export_config(self) {
        self.dispatch_intent(FeedsPageIntent::ExportConfigRequested);
    }

    pub(crate) fn import_config(self) {
        self.dispatch_intent(FeedsPageIntent::ImportConfigRequested);
    }

    pub(crate) fn export_opml(self) {
        self.dispatch_intent(FeedsPageIntent::ExportOpmlRequested);
    }

    pub(crate) fn import_opml(self) {
        self.dispatch_intent(FeedsPageIntent::ImportOpmlRequested);
    }

    pub(crate) fn refresh_feed(self, feed_id: i64, feed_title: String) {
        self.dispatch_intent(FeedsPageIntent::RefreshFeedRequested { feed_id, feed_title });
    }

    pub(crate) fn remove_feed(
        self,
        feed_id: i64,
        feed_title: String,
        revision: rssr_domain::FeedRevision,
    ) {
        self.dispatch_intent(FeedsPageIntent::RemoveFeedRequested {
            feed_id,
            feed_title,
            revision,
        });
    }

    pub(crate) fn cancel_remove_feed(self, feed_id: i64) {
        self.dispatch_intent(FeedsPageIntent::CancelRemoveFeed(feed_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pages::feeds_page::intent::FeedsPageSnapshot,
        ui::{FeedsCommand, use_app_shell_state},
    };
    use rssr_domain::UserSettings;
    use rssr_presentation::subscriptions::exchange::Format;
    use tokio::sync::oneshot;

    fn harness() -> Element {
        let shell = use_app_shell_state();
        let state = use_signal(FeedsPageState::new);
        let theme = crate::theme::use_theme_controller();
        let generation = use_signal(|| 0);
        use_context_provider(|| theme);
        use_context_provider(|| FeedsPageSession::new(state, shell, theme, generation));
        rsx! {}
    }

    fn setup() -> (VirtualDom, FeedsPageSession) {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        let session = dom.in_scope(ScopeId::APP, consume_context);
        (dom, session)
    }

    #[test]
    fn dismiss_edit_consumes_back_without_leaving_a_save_in_flight() {
        let (dom, session) = setup();
        dom.in_scope(ScopeId::APP, || {
            assert!(!session.dismiss_edit());
            let mut state = session.state;
            state.with_mut(|state| {
                state.edit.begin_load(42);
            });
            assert!(session.dismiss_edit(), "loading dialog closes before navigation");
            assert!(state.peek().edit.feed_id().is_none());
            let generation = state.with_mut(|state| {
                let generation = state.edit.begin_load(42).unwrap();
                state.edit.finish_load(
                    42,
                    generation,
                    Ok(rssr_domain::FeedEditDetails {
                        revision: rssr_domain::FeedRevision("fixture".into()),
                        feed_id: 42,
                        url: "https://example.com/feed".into(),
                        original_title: None,
                        custom_title: Some("Draft".into()),
                    }),
                );
                state.edit.begin_save().unwrap().generation
            });
            assert!(session.dismiss_edit(), "saving consumes Back without navigation");
            assert_eq!(state.peek().edit.feed_id(), Some(42));
            state.with_mut(|state| {
                state.edit.finish_save(42, generation, Err("failed".into()));
            });
            assert!(session.dismiss_edit(), "an idle draft can close");
            assert!(!session.dismiss_edit(), "the following Back can navigate normally");
        });
    }

    #[derive(Clone, Copy)]
    struct UnmountProbe {
        show_page: Signal<bool>,
        page: Signal<Option<(FeedsPageSession, ScopeId)>>,
    }

    fn app_with_unmountable_page() -> Element {
        let shell = use_app_shell_state();
        let theme = crate::theme::use_theme_controller();
        let show_page = use_signal(|| true);
        let page = use_signal(|| None);
        use_context_provider(|| shell);
        use_context_provider(|| theme);
        use_context_provider(|| UnmountProbe { show_page, page });
        rsx! {
            if show_page() {
                FeedsPageProbe {}
            }
        }
    }

    #[component]
    fn FeedsPageProbe() -> Element {
        let shell = use_context::<AppShellState>();
        let theme = use_context::<ThemeController>();
        let mut probe = use_context::<UnmountProbe>();
        let state = use_signal(FeedsPageState::new);
        let generation = use_signal(|| 0);
        use_hook(|| {
            let session = FeedsPageSession::new(state, shell, theme, generation);
            probe.page.set(Some((session, dioxus::core::current_scope_id())));
        });
        rsx! {}
    }

    /// 导入已提交、结果还没返回时离开订阅页：任务不被取消，新外观照样生效，
    /// 已卸载页面的回执被丢弃而不是写进已释放的状态（独立评审的反例）。
    #[tokio::test(flavor = "current_thread")]
    async fn config_import_still_applies_settings_after_leaving_the_page() {
        let mut dom = VirtualDom::new(app_with_unmountable_page);
        dom.rebuild_in_place();
        let probe = dom.in_scope(ScopeId::APP, consume_context::<UnmountProbe>);
        let (session, page_scope) = probe.page.peek().expect("feeds page mounted");
        let (sender, receiver) = oneshot::channel();
        let mut receiver = Some(receiver);
        dom.in_scope(page_scope, || {
            session.dispatch_intent(shown_snapshot());
            session.dispatch_intent(FeedsPageIntent::ImportConfigRequested);
            session.dispatch_intent_with(FeedsPageIntent::ImportConfigRequested, |command| {
                assert!(matches!(command, UiCommand::Feeds(FeedsCommand::Exchange(_))));
                let receiver = receiver.take().expect("one import command");
                async move { receiver.await.expect("import result") }
            });
        });
        dom.render_immediate_to_vec();

        let mut show_page = probe.show_page;
        dom.in_scope(ScopeId::APP, || show_page.set(false));
        dom.render_immediate_to_vec();
        assert!(session.state.try_peek().is_err(), "the feeds page must be unmounted");

        // Both page instances issue their first import. Equal local sequence
        // numbers must never let the old completion release the new request.
        dom.in_scope(ScopeId::APP, || show_page.set(true));
        dom.render_immediate_to_vec();
        let (second, scope) = probe.page.peek().expect("reopened");
        let (next_tx, next_rx) = oneshot::channel();
        let mut next_rx = Some(next_rx);
        dom.in_scope(scope, || {
            second.dispatch_intent(shown_snapshot());
            second.set_config_text("next".into());
            second.import_config();
            second.dispatch_intent_with(FeedsPageIntent::ImportConfigRequested, |_| {
                let rx = next_rx.take().unwrap();
                async move { rx.await.unwrap() }
            });
            second.set_config_text("later".into());
            second.dispatch_intent_with(
                FeedsPageIntent::ImportConfigRequested,
                |_| -> std::future::Ready<Vec<UiIntent>> { panic!("duplicate import") },
            );
        });
        dom.render_immediate_to_vec();
        let waiting = dom.in_scope(scope, || second.snapshot());
        assert!(waiting.exchange.importing(Format::Config));

        let replaced = UserSettings {
            theme: rssr_domain::ThemeMode::Dark,
            custom_css: "body { color: red; }".into(),
            ..UserSettings::default()
        };
        sender
            .send(vec![
                UiIntent::FeedsPage(FeedsPageIntent::BumpReload),
                UiIntent::FeedsPage(FeedsPageIntent::SettingsReplaced(replaced.clone())),
                UiIntent::FeedsPage(FeedsPageIntent::SetStatus {
                    message: "配置包已导入".into(),
                    tone: "info".into(),
                }),
            ])
            .expect("deliver import result");
        dom.render_immediate_to_vec();
        dom.in_scope(scope, || assert_eq!(second.snapshot(), waiting));
        next_tx
            .send(vec![UiIntent::FeedsPage(FeedsPageIntent::Failed(crate::ui::failure::plain(
                "retry",
            )))])
            .unwrap();
        dom.in_scope(ScopeId::APP, || {
            let theme = consume_context::<ThemeController>();
            let shell = consume_context::<AppShellState>();
            assert_eq!(*theme.settings.peek(), replaced);
            assert_eq!(shell.library_revision(), 1);
            let notice = shell.job_notice().expect("import result reaches the app");
            assert_eq!(notice.message, "配置包已导入");
            assert_eq!(notice.tone, "info");
        });
        dom.render_immediate_to_vec();
        dom.in_scope(scope, || {
            let state = second.snapshot();
            assert!(!state.exchange.importing(Format::Config));
            assert_eq!(state.exchange.text(Format::Config), "later");
            assert_eq!(state.status_tone, "error");
        });
    }

    /// 导入配置包后外观立即生效，不依赖设置页是否挂载（审计 E1）。
    #[test]
    fn config_import_applies_replaced_settings_to_the_global_theme() {
        let (mut dom, session) = setup();
        let replaced = UserSettings {
            theme: rssr_domain::ThemeMode::Dark,
            custom_css: "body { color: red; }".into(),
            ..UserSettings::default()
        };
        let reply = replaced.clone();
        dom.in_scope(ScopeId::APP, || {
            session.dispatch_intent(shown_snapshot());
            session.dispatch_intent(FeedsPageIntent::ImportConfigRequested);
            let mut reply = Some(reply);
            session.dispatch_intent_with(FeedsPageIntent::ImportConfigRequested, |command| {
                assert!(matches!(command, UiCommand::Feeds(FeedsCommand::Exchange(_))));
                let settings = reply.take().expect("one import command");
                async move {
                    vec![
                        UiIntent::FeedsPage(FeedsPageIntent::BumpReload),
                        UiIntent::FeedsPage(FeedsPageIntent::SettingsReplaced(settings)),
                    ]
                }
            });
        });
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            let theme = consume_context::<ThemeController>();
            assert_eq!(*theme.settings.peek(), replaced);
            assert!(
                !session
                    .snapshot()
                    .exchange
                    .importing(rssr_presentation::subscriptions::exchange::Format::Config)
            );
            // Every page re-reads what the import changed, a settings page opened meanwhile
            // too (review C4B-B-03).
            assert_eq!(session.shell.library_revision(), 1);
        });
    }

    fn start_add(session: FeedsPageSession, expected_url: &str) -> oneshot::Sender<bool> {
        let (sender, receiver) = oneshot::channel();
        let mut receiver = Some(receiver);
        session.dispatch_intent_with(FeedsPageIntent::AddFeedRequested, |command| {
            let UiCommand::Feeds(FeedsCommand::AddFeed { raw_url, token, .. }) = command else {
                panic!("expected subscription command")
            };
            assert_eq!(raw_url, expected_url);
            let receiver = receiver.take().expect("only one command per submission");
            async move {
                vec![UiIntent::FeedsPage(FeedsPageIntent::AddFeedFinished {
                    token,
                    saved: receiver.await.expect("controlled subscription completion"),
                })]
            }
        });
        sender
    }

    #[test]
    fn adding_subscription_gates_repeat_submit_and_preserves_next_address() {
        let (mut dom, session) = setup();
        let sender = dom.in_scope(ScopeId::APP, || {
            session.set_feed_url("https://first.example/feed".into());
            let sender = start_add(session, "https://first.example/feed");
            // Repeated Enter may arrive before the disabled button has rendered.
            session.dispatch_intent_with(
                FeedsPageIntent::AddFeedRequested,
                |_| -> std::future::Ready<Vec<UiIntent>> {
                    panic!("a repeated request must not construct another command future")
                },
            );
            session.set_feed_url("https://next.example/订阅".into());
            sender
        });
        dom.render_immediate_to_vec();
        sender.send(true).expect("complete submitted subscription");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(session.snapshot().discovery.draft(), "https://next.example/订阅");
            assert!(session.snapshot().discovery.pending_token().is_none());
        });
        let next = dom.in_scope(ScopeId::APP, || start_add(session, "https://next.example/订阅"));
        next.send(true).expect("complete next subscription");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert!(session.snapshot().discovery.draft().is_empty());
            assert!(session.snapshot().discovery.pending_token().is_none());
        });
    }

    #[test]
    fn a_superseded_add_cannot_publish_the_rest_of_its_batch() {
        let (mut dom, page) = setup();
        let (tx, rx) = oneshot::channel();
        let mut rx = Some(rx);
        dom.in_scope(ScopeId::APP, || {
            page.set_feed_url("https://old.test/".into());
            page.dispatch_intent_with(FeedsPageIntent::AddFeedRequested, |command| {
                let UiCommand::Feeds(FeedsCommand::AddFeed { token, .. }) = command else {
                    panic!("expected add")
                };
                let rx = rx.take().unwrap();
                async move {
                    rx.await.unwrap();
                    vec![
                        UiIntent::FeedsPage(FeedsPageIntent::AddFeedFinished {
                            token,
                            saved: true,
                        }),
                        UiIntent::FeedsPage(FeedsPageIntent::SetStatus {
                            message: "obsolete status".into(),
                            tone: "info".into(),
                        }),
                    ]
                }
            });
        });
        dom.render_immediate_to_vec();
        // A duplicate batch arrives after the original operation already finished.
        let (next, before) = dom.in_scope(ScopeId::APP, || {
            let token = page.snapshot().discovery.pending_token().unwrap();
            page.dispatch_intent(FeedsPageIntent::AddFeedFinished { token, saved: false });
            page.set_feed_url("https://new.test/".into());
            let next = start_add(page, "https://new.test/");
            (next, page.snapshot())
        });
        tx.send(()).unwrap();
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(page.shell.library_revision(), 1, "the old job did complete");
            assert_eq!(page.snapshot(), before);
        });
        next.send(false).unwrap();
        dom.render_immediate_to_vec();
    }

    #[test]
    fn failed_subscription_retains_address_and_releases_gate_for_retry() {
        let (mut dom, session) = setup();
        let sender = dom.in_scope(ScopeId::APP, || {
            session.set_feed_url("https://retry.example/feed".into());
            start_add(session, "https://retry.example/feed")
        });
        sender.send(false).expect("fail submitted subscription");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(session.snapshot().discovery.draft(), "https://retry.example/feed");
            assert!(session.snapshot().discovery.pending_token().is_none());
        });
        let retry = dom.in_scope(ScopeId::APP, || start_add(session, "https://retry.example/feed"));
        retry.send(true).expect("successful retry");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || assert!(session.snapshot().discovery.draft().is_empty()));
    }

    /// The page showing an empty library: an import from it expects that configuration.
    fn shown_snapshot() -> FeedsPageIntent {
        snapshot(0).into_iter().find_map(UiIntent::into_feeds_page_intent).expect("snapshot")
    }

    fn snapshot(count: u64) -> Vec<UiIntent> {
        vec![UiIntent::FeedsPage(FeedsPageIntent::SnapshotLoaded(Ok(FeedsPageSnapshot {
            feeds: Vec::new(),
            feed_count: count,
            entry_count: count * 10,
            unread_count: 0,
            archived_count: 0,
            fingerprint: rssr_domain::ConfigFingerprint::compute(
                Vec::new(),
                &rssr_domain::UserSettings::default(),
            ),
        })))]
    }

    fn older_snapshot_after_latest(older_result: Vec<UiIntent>) -> FeedsPageState {
        let (mut dom, session) = setup();
        let (older_sender, older_receiver) = oneshot::channel();
        let (latest_sender, latest_receiver) = oneshot::channel();
        dom.in_scope(ScopeId::APP, || {
            for receiver in [older_receiver, latest_receiver] {
                let mut receiver = Some(receiver);
                session.dispatch_intent_with(FeedsPageIntent::LoadRequested, |command| {
                    assert!(matches!(command, UiCommand::Feeds(FeedsCommand::LoadSnapshot)));
                    let receiver = receiver.take().expect("one query");
                    async move { receiver.await.expect("controlled snapshot") }
                });
            }
        });
        dom.render_immediate_to_vec();
        latest_sender.send(snapshot(2)).expect("latest snapshot");
        dom.render_immediate_to_vec();
        older_sender.send(older_result).expect("older snapshot");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || session.snapshot())
    }

    #[test]
    fn older_feed_snapshot_cannot_replace_latest_feed_counts() {
        let state = older_snapshot_after_latest(snapshot(1));
        assert_eq!(state.feed_count, 2);
        assert_eq!(state.entry_count, 20);
    }

    #[test]
    fn older_feed_snapshot_error_cannot_replace_latest_status() {
        let state = older_snapshot_after_latest(vec![UiIntent::FeedsPage(
            FeedsPageIntent::SnapshotLoaded(Err(crate::ui::failure::plain("older read failed"))),
        )]);
        assert_eq!(state.feed_count, 2);
        assert!(state.status.is_empty());
        assert_eq!(state.status_tone, "info");
    }

    /// Runs the app's tasks until `done` holds.
    async fn run_until(dom: &mut VirtualDom, what: &str, mut done: impl FnMut() -> bool) {
        for _ in 0..300 {
            let _ = tokio::time::timeout(std::time::Duration::from_millis(20), dom.wait_for_work())
                .await;
            dom.render_immediate_to_vec();
            if dom.in_scope(ScopeId::APP, &mut done) {
                return;
            }
        }
        panic!("{what}");
    }

    /// The app with the subscriptions page, a scripted backend, and the page's session.
    fn app_with_jobs() -> (VirtualDom, UnmountProbe, AppShellState, FeedsPageSession, ScopeId) {
        let mut dom = VirtualDom::new(app_with_unmountable_page);
        dom.rebuild_in_place();
        let (probe, shell) = dom.in_scope(ScopeId::APP, || (consume_context(), consume_context()));
        let probe: UnmountProbe = probe;
        let (session, scope) = probe.page.peek().expect("feeds page mounted");
        (dom, probe, shell, session, scope)
    }

    #[test]
    fn page_scoped_exchanges_stop_waiting_on_unmount() {
        use FeedsPageIntent::*;
        for action in [
            ExportConfigRequested,
            ExportOpmlRequested,
            ImportOpmlRequested,
            RemoveFeedRequested {
                revision: rssr_domain::FeedRevision("fixture".into()),
                feed_id: 7,
                feed_title: "A".into(),
            },
        ] {
            let (mut dom, mut probe, shell, page, scope) = app_with_jobs();
            let (tx, rx) = oneshot::channel();
            let mut rx = Some(rx);
            dom.in_scope(scope, || {
                if matches!(action, RemoveFeedRequested { .. }) {
                    page.dispatch_intent(action.clone());
                }
                page.dispatch_intent_with(action.clone(), |_| {
                    let rx = rx.take().expect("one request");
                    async move { rx.await.unwrap() }
                });
                page.dispatch_intent_with(action, |_| -> std::future::Ready<Vec<UiIntent>> {
                    panic!("duplicate request")
                });
            });
            dom.render_immediate_to_vec();
            assert!(rx.is_none() && !tx.is_closed());
            dom.in_scope(ScopeId::APP, || probe.show_page.set(false));
            dom.render_immediate_to_vec();
            assert!(tx.is_closed());
            dom.in_scope(ScopeId::APP, || {
                assert_eq!(shell.library_revision(), 0);
                assert!(shell.job_notice().is_none());
            });
        }
    }

    #[test]
    fn late_export_after_edit_drops_text_and_the_rest_of_the_batch() {
        use FeedsPageIntent::*;
        let (mut dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            page.dispatch_intent_with(ExportOpmlRequested, |_| async {
                vec![
                    UiIntent::FeedsPage(OpmlTextExported("obsolete".into())),
                    UiIntent::FeedsPage(SetStatus { message: "stale".into(), tone: "info".into() }),
                    UiIntent::FeedsPage(BumpReload),
                ]
            });
            page.set_opml_text("new".into());
            page.dispatch_intent(SetStatus { message: "keep".into(), tone: "error".into() });
        });
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            let state = page.snapshot();
            assert_eq!(state.exchange.text(Format::Opml), "new");
            assert!(!state.exchange.exporting(Format::Opml));
            assert_eq!(state.reload_tick, 0);
            assert_eq!(state.status, "keep");
            assert_eq!(state.status_tone, "error");
        });
    }

    #[test]
    fn leaving_the_page_cancels_its_snapshot_while_the_app_stays_open() {
        let (mut dom, mut probe, shell, session, scope) = app_with_jobs();
        let (sender, receiver) = oneshot::channel();
        let mut receiver = Some(receiver);
        dom.in_scope(scope, || {
            session.dispatch_intent_with(FeedsPageIntent::LoadRequested, |command| {
                assert!(matches!(command, UiCommand::Feeds(FeedsCommand::LoadSnapshot)));
                let result = receiver.take().expect("one snapshot requested");
                async move { result.await.expect("snapshot result") }
            });
        });
        dom.render_immediate_to_vec();
        assert!(!sender.is_closed());

        dom.in_scope(ScopeId::APP, || probe.show_page.set(false));
        dom.render_immediate_to_vec();
        assert!(session.state.try_peek().is_err());
        assert!(sender.is_closed(), "unmount drops the snapshot wait");
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(shell.library_revision(), 0);
            assert!(shell.job_notice().is_none());
        });
    }

    /// A job started on the page goes on when the page is left (the wait is the app's): its end
    /// re-reads every page, and its result is the shell's notice, not the gone page's
    /// (C4b item 3).
    #[tokio::test(flavor = "current_thread")]
    async fn a_job_outlives_its_page() {
        use crate::ui::runtime::{backend::test_host, fake_backend::Scripted};

        let backend = Scripted::over_new_library();
        let hold = backend.hold("refresh_feed");
        let _host = test_host::install(backend.clone());
        let (mut dom, probe, shell, session, scope) = app_with_jobs();
        dom.in_scope(scope, || session.refresh_feed(1, "甲".into()));
        run_until(&mut dom, "the job waits", || hold.waiting() == 1).await;

        let mut show_page = probe.show_page;
        dom.in_scope(ScopeId::APP, || show_page.set(false));
        dom.render_immediate_to_vec();
        assert!(session.state.try_peek().is_err(), "the page was left");

        hold.release();
        run_until(&mut dom, "the job's notice", || shell.job_notice().is_some()).await;
        assert_eq!(hold.abandoned(), 0, "leaving the page did not stop the wait");
        assert_eq!(backend.calls("refresh_feed"), 1);
        dom.in_scope(ScopeId::APP, || assert_eq!(shell.library_revision(), 1, "pages re-read"));
    }

    /// A job that ends after its page was left and opened again does not touch the new page: its
    /// draft, its gate and its status are its own (R2-02).
    #[tokio::test(flavor = "current_thread")]
    async fn a_job_ending_after_the_page_was_reopened_leaves_the_new_page_alone() {
        use crate::ui::runtime::{backend::test_host, fake_backend::Scripted};

        let backend = Scripted::over_new_library();
        let hold = backend.hold("add_subscription");
        let _host = test_host::install(backend.clone());
        let (mut dom, probe, shell, first, scope) = app_with_jobs();
        dom.in_scope(scope, || {
            first.set_feed_url("https://a.example/feed.xml".into());
            first.add_feed();
        });
        run_until(&mut dom, "the add waits", || hold.waiting() == 1).await;

        let mut show_page = probe.show_page;
        dom.in_scope(ScopeId::APP, || show_page.set(false));
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || show_page.set(true));
        dom.render_immediate_to_vec();
        let (second, scope) = probe.page.peek().expect("the page opened again");
        assert_ne!(second.state, first.state, "a new page");
        dom.in_scope(scope, || second.set_feed_url("https://b.example/feed.xml".into()));

        hold.release();
        run_until(&mut dom, "the add's notice", || shell.job_notice().is_some()).await;
        dom.in_scope(scope, || {
            let state = second.snapshot();
            assert_eq!(state.discovery.draft(), "https://b.example/feed.xml");
            assert_eq!(state.discovery.pending_token(), None);
            assert!(state.status.is_empty(), "{}", state.status);
            assert!(state.discovery.candidates().is_empty());
        });
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_save_after_reopen_updates_the_shell_only_even_with_the_same_editor_generation() {
        let (mut dom, mut probe, shell, first, scope) = app_with_jobs();
        let open = |mut session: FeedsPageSession, title: &str| {
            session.state.with_mut(|page| {
                let generation = page.edit.begin_load(42).unwrap();
                page.edit.finish_load(
                    42,
                    generation,
                    Ok(rssr_domain::FeedEditDetails {
                        revision: rssr_domain::FeedRevision("fixture".into()),
                        feed_id: 42,
                        url: "https://feed.test/".into(),
                        original_title: None,
                        custom_title: Some(title.into()),
                    }),
                );
                generation
            })
        };
        let (tx, rx) = oneshot::channel();
        let mut rx = Some(rx);
        let saved_generation = dom.in_scope(scope, || {
            let saved = open(first, "original");
            first.dispatch_intent_with(FeedsPageIntent::EditSaveRequested, |command| {
                let UiCommand::Feeds(FeedsCommand::SaveEdit { edit, generation }) = command else {
                    panic!("expected save")
                };
                assert_eq!(edit.custom_title.as_deref(), Some("original"));
                let rx = rx.take().unwrap();
                async move {
                    rx.await.unwrap();
                    vec![UiIntent::FeedsPage(FeedsPageIntent::EditSaved {
                        feed_id: edit.feed_id,
                        generation,
                        result: Ok(()),
                    })]
                }
            });
            saved
        });
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || probe.show_page.set(false));
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || probe.show_page.set(true));
        dom.render_immediate_to_vec();
        let (second, scope) = probe.page.peek().unwrap();
        let before = dom.in_scope(scope, || {
            assert_eq!(open(second, "new draft"), saved_generation);
            second.snapshot()
        });
        tx.send(()).unwrap();
        run_until(&mut dom, "the departed editor's notice", || shell.job_notice().is_some()).await;
        dom.in_scope(scope, || {
            assert_eq!(shell.job_notice().unwrap().message, "来源已保存。");
            assert_eq!(shell.library_revision(), 1);
            assert_eq!(second.snapshot(), before);
        });
    }

    /// Closing the app stops waiting for its jobs: the call is dropped (the server's job goes on;
    /// the client's polling and backoff end with the call).
    #[tokio::test(flavor = "current_thread")]
    async fn closing_the_app_stops_waiting_for_its_jobs() {
        use crate::ui::runtime::{backend::test_host, fake_backend::Scripted};

        let backend = Scripted::over_new_library();
        let hold = backend.hold("refresh_feed");
        let _host = test_host::install(backend.clone());
        let (mut dom, _probe, _shell, session, scope) = app_with_jobs();
        dom.in_scope(scope, || session.refresh_feed(1, "甲".into()));
        run_until(&mut dom, "the job waits", || hold.waiting() == 1).await;
        drop(dom);
        assert_eq!(hold.waiting(), 0);
        assert_eq!(hold.abandoned(), 1);
    }
}
