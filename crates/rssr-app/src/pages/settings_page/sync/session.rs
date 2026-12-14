use std::future::Future;

use dioxus::prelude::*;
use rssr_presentation::settings::webdav::{
    Card, Direction, Edit, FOLLOW_INTERVAL, FollowTicket, ProfileResult, ProfileTicket, Transfer,
};

use super::adapter;
use crate::{
    pages::settings_page::session::SettingsPageSession,
    ui::{AppShellState, SettingsCommand, UiCommand, UiIntent, run_ui_command},
};

/// The shell owns accepted transfers. Profile requests and timers are scoped
/// to this mount, and never hold a signal borrow across an await.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct SettingsPageSyncSession {
    page: SettingsPageSession,
    shell: AppShellState,
}

impl SettingsPageSyncSession {
    pub(crate) fn new(page: SettingsPageSession, shell: AppShellState) -> Self {
        Self { page, shell }
    }

    /// Subscribe just the card and borrow inputs only while painting. Cloning
    /// the settings facade for unrelated controls never copies the password.
    pub(crate) fn with_card<T>(self, render: impl FnOnce(&Card) -> T) -> T {
        render(self.page.rules.read().webdav())
    }

    pub(crate) fn edit(mut self, edit: Edit) {
        self.page.rules.write().edit_webdav(edit);
    }

    pub(crate) fn push(self) {
        self.transfer_with(Direction::Upload, run_ui_command);
    }

    pub(crate) fn pull(self) {
        self.transfer_with(Direction::Download, run_ui_command);
    }

    fn transfer_with<F: Future<Output = Vec<UiIntent>> + 'static>(
        mut self,
        direction: Direction,
        execute: impl FnOnce(UiCommand) -> F,
    ) {
        let prepared = self.page.rules.write().begin_transfer(direction, adapter::resolve);
        let Transfer { target, ticket } = match prepared {
            Ok(transfer) => transfer,
            Err(notice) => {
                self.page.set_status(notice.message, notice.tone);
                return;
            }
        };
        let command = match direction {
            Direction::Upload => SettingsCommand::PushConfig { target },
            Direction::Download => SettingsCommand::PullConfig { target },
        };
        let task = execute(UiCommand::Settings(command));
        self.shell.spawn_in_shell(async move {
            let intents = task.await.into_iter().filter_map(UiIntent::into_settings_page_intent);
            self.shell.reread_now();
            if let Some((message, tone)) = self.page.finish_transfer(ticket, intents) {
                self.shell.report_job(message, tone);
            }
        });
    }

    pub(crate) fn load_remote_sync(mut self) {
        let ticket = self.page.rules.write().begin_profile_read();
        if let Some(ticket) = ticket {
            self.run_profile(ticket, SettingsCommand::LoadRemoteSync);
        }
    }

    pub(crate) fn save_remote_sync(self) {
        let target = adapter::typed_endpoint(self.page.rules.peek().webdav().input());
        match target {
            Ok(remote) => self.write_profile(SettingsCommand::SaveRemoteSync(remote)),
            Err(message) => self.page.set_status(message, "error"),
        }
    }

    pub(crate) fn clear_remote_sync(self) {
        self.write_profile(SettingsCommand::ClearRemoteSync);
    }

    fn write_profile(mut self, command: SettingsCommand) {
        let ticket = self.page.rules.write().begin_profile_write();
        match ticket {
            Ok(ticket) => self.run_profile(ticket, command),
            Err(notice) => self.page.set_status(notice.message, notice.tone),
        }
    }

    fn run_profile(self, ticket: ProfileTicket, command: SettingsCommand) {
        spawn(async move {
            let intents = run_ui_command(UiCommand::Settings(command)).await;
            self.receive_profile(ticket, intents);
        });
    }

    fn receive_profile(mut self, ticket: ProfileTicket, intents: Vec<UiIntent>) {
        if !self.page.is_open() {
            return;
        }
        let mut view = None;
        let mut status = None;
        for intent in intents {
            match intent {
                UiIntent::RemoteSyncLoaded(loaded) => view = Some(adapter::summary(loaded)),
                other => {
                    if let Some(intent) = other.into_settings_page_intent() {
                        status = Some(intent);
                    }
                }
            }
        }
        let result = self.page.rules.write().finish_profile(ticket, view);
        let ProfileResult::Applied { follow } = result else { return };
        if let Some(intent) = status {
            self.page.dispatch(intent);
        }
        if let Some(ticket) = follow {
            self.follow(ticket);
        }
    }

    fn follow(mut self, ticket: FollowTicket) {
        spawn(async move {
            crate::ui::shell_browser::sleep(FOLLOW_INTERVAL).await;
            if self.page.is_open() {
                let read = self.page.rules.write().follow_profile(ticket);
                if let Some(read) = read {
                    self.run_profile(read, SettingsCommand::LoadRemoteSync);
                }
            }
        });
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use dioxus::core::current_scope_id;
    use rssr_domain::{ThemeMode, UserSettings};
    use tokio::sync::oneshot;

    use super::*;
    use crate::pages::settings_page::intent::SettingsPageIntent;
    use crate::theme::{ThemeController, use_theme_controller};
    use crate::ui::use_app_shell_state;

    #[derive(Clone, Copy)]
    struct Probe {
        show_page: Signal<bool>,
        page: Signal<Option<(SettingsPageSyncSession, ScopeId)>>,
    }

    fn app() -> Element {
        let shell = use_app_shell_state();
        let theme = use_theme_controller();
        let show_page = use_signal(|| true);
        let page = use_signal(|| None);
        use_context_provider(|| shell);
        use_context_provider(|| theme);
        use_context_provider(|| Probe { show_page, page });
        rsx! {
            if show_page() {
                SyncProbe {}
            }
        }
    }

    #[component]
    fn SyncProbe() -> Element {
        let theme = use_context::<ThemeController>();
        let shell = use_context::<AppShellState>();
        let mut probe = use_context::<Probe>();
        let page = SettingsPageSession::new(theme);
        use_hook(|| {
            let session = SettingsPageSyncSession::new(page, shell);
            probe.page.set(Some((session, current_scope_id())));
        });
        rsx! {}
    }

    fn pulled(theme: ThemeMode) -> Vec<UiIntent> {
        vec![
            UiIntent::SettingsPage(SettingsPageIntent::SettingsLoaded(UserSettings {
                theme,
                ..UserSettings::default()
            })),
            UiIntent::SettingsPage(SettingsPageIntent::SetStatus {
                message: "已从 WebDAV 下载并导入配置。".into(),
                tone: "info".into(),
            }),
        ]
    }

    /// Starts a confirmed download whose answer comes from `receiver`.
    fn start_pull(sync: SettingsPageSyncSession, receiver: oneshot::Receiver<Vec<UiIntent>>) {
        sync.transfer_with(Direction::Download, |_| -> std::future::Ready<Vec<UiIntent>> {
            panic!("the first click asks to confirm")
        });
        sync.transfer_with(Direction::Download, move |command| {
            assert!(matches!(command, UiCommand::Settings(SettingsCommand::PullConfig { .. })));
            async move { receiver.await.expect("the download's answer") }
        });
    }

    /// A download ending after the page was left still applies the settings it stored, shows its
    /// result as the shell's notice and re-reads every page (C4b item 3).
    #[tokio::test(flavor = "current_thread")]
    async fn a_download_ending_after_the_page_was_left_still_applies() {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let (probe, shell, theme) = dom.in_scope(ScopeId::APP, || {
            (consume_context::<Probe>(), consume_context::<AppShellState>(), consume_context())
        });
        let theme: ThemeController = theme;
        let (sync, scope) = probe.page.peek().expect("settings page");
        let (sender, receiver) = oneshot::channel();
        dom.in_scope(scope, || start_pull(sync, receiver));
        dom.render_immediate_to_vec();

        let mut show_page = probe.show_page;
        dom.in_scope(ScopeId::APP, || show_page.set(false));
        dom.render_immediate_to_vec();
        assert!(!sync.page.is_open());

        sender.send(pulled(ThemeMode::Dark)).expect("answer");
        dom.render_immediate_to_vec();
        dom.in_scope(ScopeId::APP, || {
            assert_eq!(theme.settings.peek().theme, ThemeMode::Dark);
            let notice = shell.job_notice().map(|notice| (notice.message, notice.tone));
            assert_eq!(notice, Some(("已从 WebDAV 下载并导入配置。".into(), "info".into())));
            assert_eq!(shell.library_revision(), 1);
        });
    }

    /// With the page open, the download's results are the page's: its stored settings, its
    /// status, and the write it held ends (the next one may start).
    #[test]
    fn a_download_ending_on_its_page_is_the_pages() {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let (probe, shell) = dom.in_scope(ScopeId::APP, || {
            (consume_context::<Probe>(), consume_context::<AppShellState>())
        });
        let (sync, scope) = probe.page.peek().expect("settings page");
        let (sender, receiver) = oneshot::channel();
        dom.in_scope(scope, || start_pull(sync, receiver));
        dom.render_immediate_to_vec();
        sender.send(pulled(ThemeMode::Dark)).expect("answer");
        dom.render_immediate_to_vec();
        dom.in_scope(scope, || {
            assert_eq!(sync.page.status(), "已从 WebDAV 下载并导入配置。");
            assert_eq!(sync.page.draft().theme, ThemeMode::Dark);
            let mut page = sync.page;
            assert!(page.rules.write().begin_pull().is_some(), "the download's write ended");
        });
        dom.in_scope(ScopeId::APP, || assert_eq!(shell.job_notice(), None));
    }

    #[test]
    fn stale_profile_failures_are_silent_and_duplicates_cannot_unlock_a_new_write() {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let probe = dom.in_scope(ScopeId::APP, consume_context::<Probe>);
        let (mut sync, scope) = probe.page.peek().unwrap();
        dom.in_scope(scope, || {
            let failed = || {
                vec![UiIntent::SettingsPage(SettingsPageIntent::Failed(crate::ui::failure::plain(
                    "late",
                )))]
            };
            let read = sync.page.rules.write().begin_profile_read().unwrap();
            let write = sync.page.rules.write().begin_profile_write().unwrap();
            sync.page.set_status("keep", "info");
            sync.receive_profile(read, failed());
            assert_eq!(sync.page.status(), "keep");
            sync.receive_profile(write.clone(), failed());
            assert!(sync.page.status().contains("late"));
            assert_eq!(sync.page.status_tone(), "error");
            let next = sync.page.rules.write().begin_profile_write().unwrap();
            sync.page.set_status("next", "info");
            sync.receive_profile(write, failed());
            assert_eq!(sync.page.status(), "next");
            assert!(sync.page.rules.write().begin_profile_read().is_none());
            sync.receive_profile(next, Vec::new());
            assert!(sync.page.rules.write().begin_profile_read().is_some());
        });
    }

    #[tokio::test(flavor = "current_thread")]
    async fn late_upload_with_unknown_outcome_rereads_once_and_does_not_notify_a_reopened_page() {
        use rssr_api::{BackendError, ErrorCode};
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let (mut probe, shell) = dom.in_scope(ScopeId::APP, || {
            (consume_context::<Probe>(), consume_context::<AppShellState>())
        });
        let (old, scope) = probe.page.peek().unwrap();
        let (sender, receiver) = oneshot::channel();
        dom.in_scope(scope, || {
            old.transfer_with(Direction::Upload, move |command| {
                assert!(matches!(command, UiCommand::Settings(SettingsCommand::PushConfig { .. })));
                async move { receiver.await.unwrap() }
            })
        });
        dom.render_immediate_to_vec();
        for show in [false, true] {
            dom.in_scope(ScopeId::APP, || probe.show_page.set(show));
            dom.render_immediate_to_vec();
        }
        let (new, scope) = probe.page.peek().unwrap();
        assert!(!old.page.is_open());
        dom.in_scope(scope, || new.page.set_status("new", "info"));
        let failure = crate::ui::failure::UiFailure::new(
            "上传配置",
            BackendError::new(ErrorCode::OutcomeUnknown, "结果未知"),
        );
        sender.send(vec![UiIntent::SettingsPage(SettingsPageIntent::Failed(failure))]).unwrap();
        dom.render_immediate_to_vec();
        dom.in_scope(scope, || assert_eq!(new.page.status(), "new"));
        dom.in_scope(ScopeId::APP, || {
            let notice = shell.job_notice().unwrap();
            assert_eq!(notice.tone, "unknown");
            assert_eq!(notice.message, "上传配置：结果未知");
            assert_eq!(shell.library_revision(), 1);
        });
    }
}
