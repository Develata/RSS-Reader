use rssr_presentation::settings::{
    LoadProjection, LoadTicket, LoadedSettings, Notice, NumericField, Projection, PullOutcome,
    SaveEvent, SaveOutcome, SaveState, SaveTicket, SettingsSession, Submission, ThemeAction,
    ThemeExport, ThemeImport, ThemeImportTicket, ThemeUpdate,
    webdav::{Reread, TransferTicket},
};
use rssr_presentation::theme::{Preset, PreviewOwner};
use std::future::Future;

use dioxus::prelude::*;
#[cfg(test)]
use rssr_application::SettingsPatch;
use rssr_domain::UserSettings;

use super::{browser::open_repository_url, intent::SettingsPageIntent};
use crate::{
    theme::ThemeController,
    ui::{
        AppShellState, SettingsCommand, UiCommand, UiIntent, apply_projected_ui_intents, drafts,
        run_ui_command,
    },
};

/// The settings page shows the stored settings with the user's edits on top (B2-D4).
///
/// The shared session owns the stored baseline and the overlays. ThemeController
/// remains the application-wide target for stored settings and transient previews.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct SettingsPageSession {
    theme: ThemeController,
    css_editor_revision: Signal<u64>,
    pub(super) rules: Signal<SettingsSession>,
    preview_owner: Signal<PreviewOwner>,
    status: Signal<String>,
    status_tone: Signal<String>,
    /// The app's shell, which keeps the edits not stored yet across a reload or a sign-in
    /// (C4b item 4); none in tests of the page alone.
    shell: Option<AppShellState>,
}

impl SettingsPageSession {
    pub(super) fn begin_theme_import(mut self) -> ThemeImportTicket {
        self.rules.write().begin_theme_import()
    }

    pub(super) fn is_theme_import_current(self, request: &ThemeImportTicket) -> bool {
        self.rules.peek().is_theme_import_current(request)
    }

    pub(super) fn finish_theme_import(mut self, request: ThemeImportTicket, result: ThemeImport) {
        let update = self.rules.write().finish_theme_import(request, result);
        if let Some(update) = update {
            self.publish_theme(update);
        }
    }

    pub(super) fn begin_theme_export(self) -> Option<ThemeExport> {
        match self.rules.peek().begin_theme_export() {
            Ok(job) => Some(job),
            Err(notice) => {
                self.set_status(notice.message, notice.tone);
                None
            }
        }
    }

    pub(super) fn finish_theme_export(self, job: ThemeExport, result: Result<bool, String>) {
        if let Some(notice) = self.rules.peek().finish_theme_export(job, result) {
            self.set_status(notice.message, notice.tone);
        }
    }

    pub(super) fn css_editor_revision(self) -> u64 {
        (self.css_editor_revision)()
    }

    pub(super) fn preset(self) -> Preset {
        self.rules.read().preset()
    }

    #[cfg(test)]
    pub(super) fn select_preset(mut self, preset: Preset) {
        self.rules.write().select_preset(preset);
    }

    pub(super) fn custom_css(self) -> String {
        self.rules.read().draft().custom_css.clone()
    }

    pub(super) fn set_custom_css(mut self, raw: String) {
        let changed = self.rules.write().set_custom_css(raw);
        if changed {
            self.set_status("", "info");
            self.publish_draft();
        }
    }

    pub(super) fn preview_theme(mut self, action: ThemeAction) {
        let update = self.rules.write().preview_theme(action);
        self.publish_theme(update);
    }

    fn publish_theme(mut self, update: ThemeUpdate) {
        let notice = match update {
            ThemeUpdate::Feedback(notice) => notice,
            ThemeUpdate::Preview { editor_changed, notice } => {
                if editor_changed {
                    self.replace_css_editor();
                    self.publish_draft();
                }
                self.refresh_preview();
                notice
            }
        };
        self.set_status(notice.message, notice.tone);
    }

    // An external replacement remounts the editor. Typing keeps selection and composition.
    fn replace_css_editor(&mut self) {
        self.css_editor_revision.with_mut(|revision| *revision = revision.wrapping_add(1));
    }

    #[cfg(test)]
    fn numeric_revisions(self) -> [u64; 4] {
        NumericField::ALL.map(|field| self.rules.peek().field_revision(field))
    }

    pub(super) fn invalid_numeric_input(self, field: NumericField) -> Option<String> {
        self.rules.read().invalid_input(field).map(str::to_owned)
    }

    /// A draft kept before a reload or a sign-in becomes the pending edits, over the settings the
    /// page then reads; it is not saved by itself (C4b item 4). It leaves the storage only once
    /// the shell has it (review C4B-B-09).
    pub(crate) fn new(theme: ThemeController) -> Self {
        let rules = use_signal(|| {
            SettingsSession::new(theme.settings.peek().clone(), drafts::peek().unwrap_or_default())
        });
        let css_editor_revision = use_signal(|| 0);
        let owner = use_hook(move || theme.begin_preview());
        let preview_owner = use_signal(|| owner.clone());
        use_drop(move || theme.end_preview(&owner));
        let status = use_signal(|| {
            if !rules.peek().pending().is_empty() {
                let mut message = "已恢复重新加载前未保存的设置修改，尚未保存。".to_string();
                if rules.peek().pending().custom_css.is_some() {
                    message.push_str(" CSS 草稿已恢复，需重新预览。");
                }
                message
            } else {
                String::new()
            }
        });
        let status_tone = use_signal(|| "info".to_string());
        let shell = try_consume_context::<AppShellState>();

        let session =
            Self { theme, preview_owner, rules, status, status_tone, shell, css_editor_revision };
        // The shell now owns any restored edits. Also consume a legacy draft whose only
        // field was retired; it must not stay in storage just because no edits remain.
        use_effect(move || {
            session.publish_draft();
            session.refresh_preview();
            drafts::forget();
        });
        session
    }

    /// Tells the shell the edits not stored yet, after every change of them (C4b item 4).
    fn publish_draft(self) {
        if let Some(shell) = self.shell {
            shell.set_settings_draft(self.rules.peek().unsaved());
        }
    }

    /// What the form shows (a reactive read).
    pub(crate) fn draft(self) -> UserSettings {
        self.rules.read().draft().clone()
    }

    pub(crate) fn edit(mut self, change: impl FnOnce(&mut UserSettings)) {
        let changed = self.rules.write().edit(change);
        if changed {
            self.draft_changed();
        }
    }

    pub(super) fn edit_numeric(mut self, field: NumericField, text: &str) {
        let changed = self.rules.write().edit_numeric(field, text);
        if changed {
            self.draft_changed();
        }
    }

    fn draft_changed(self) {
        self.set_status(String::new(), "info");
        self.publish_draft();
        self.refresh_preview();
    }

    fn refresh_preview(self) {
        self.theme.preview(&self.preview_owner.peek(), self.rules.peek().appearance());
    }

    #[cfg(test)]
    pub(crate) fn has_unsaved_changes(self) -> bool {
        self.save_state() != SaveState::Clean
    }

    pub(super) fn save_state(self) -> SaveState {
        self.rules.read().save_state()
    }

    #[cfg(test)]
    pub(crate) fn pending_edits(self) -> SettingsPatch {
        self.rules.peek().pending().clone()
    }

    pub(super) fn begin_save(mut self, message: String) -> Result<Submission, Notice> {
        let preset = self.rules.peek().preset().key();
        let job = self.rules.write().begin_save(message, preset)?;
        self.publish_draft();
        Ok(job)
    }

    pub(super) fn finish_save(
        mut self,
        ticket: SaveTicket,
        events: impl IntoIterator<Item = SaveEvent>,
    ) {
        let preset = self.rules.peek().preset().key();
        let result = self.rules.write().finish_save(ticket, events, preset);
        let Some(result) = result else { return };
        self.publish_draft();
        match result {
            SaveOutcome::Saved { projection, message } => {
                self.publish_projection(projection, true);
                self.set_status(message, "info");
            }
            SaveOutcome::Unsaved { notice, held } => {
                self.set_status(notice.message, notice.tone);
                if let Some(loaded) = held {
                    self.apply_load(loaded);
                }
            }
        }
    }

    /// The original mount can disappear while the shell awaits the result.
    /// Return only the notice that now belongs to the shell.
    pub(super) fn finish_transfer(
        mut self,
        ticket: TransferTicket,
        intents: impl IntoIterator<Item = SettingsPageIntent>,
    ) -> Option<(String, String)> {
        let mut stored = None;
        let mut notice = None;
        for intent in intents {
            match intent {
                SettingsPageIntent::SettingsLoaded(settings) => stored = Some(settings),
                SettingsPageIntent::SetStatus { message, tone } => notice = Some((message, tone)),
                SettingsPageIntent::Failed(failure) => {
                    notice = Some((failure.message(), failure.tone().to_string()))
                }
            }
        }
        let recipient = if self.is_open() {
            ticket.finish(Some(&mut self.rules.write()), stored)
        } else {
            ticket.finish(None, stored)
        };
        match recipient {
            Reread::Shell(settings) => {
                if let Some(settings) = settings {
                    self.theme.store(settings);
                }
                notice
            }
            Reread::Page(outcome) => {
                match outcome {
                    Some(PullOutcome::Stored(projection)) => {
                        self.publish_projection(projection, true)
                    }
                    Some(PullOutcome::Unchanged(Some(loaded))) => self.apply_load(loaded),
                    Some(PullOutcome::Unchanged(None)) | None => {}
                }
                if let Some((message, tone)) = notice {
                    self.set_status(message, tone);
                }
                None
            }
        }
    }

    pub(crate) fn status(self) -> String {
        (self.status)()
    }

    pub(crate) fn status_tone(self) -> String {
        (self.status_tone)()
    }

    pub(crate) fn load(self) {
        self.load_with(|command| run_ui_command(UiCommand::Settings(command)));
    }

    /// Reads the stored settings. Only the latest load's reply applies (an earlier one may have
    /// read before it). A write of the page that stores settings after the load was issued
    /// supersedes it: the read may predate the write, so the whole reply is discarded. A reply
    /// that arrives while a write is in flight waits for the write to end. Settings the app
    /// applied from the library after the load was issued (an import or a download that ended
    /// after its page was left, the shell's start) are not older than the read: the page takes
    /// them instead (C4b item 2, R2-03; reviews C4B-B-01, C4B-B-03).
    pub(super) fn load_with<F: Future<Output = Vec<UiIntent>> + 'static>(
        mut self,
        execute: impl FnOnce(SettingsCommand) -> F,
    ) {
        let request = self.rules.write().begin_load(self.theme.stored_count());
        let loading = execute(SettingsCommand::Load);
        spawn(async move {
            let intents = loading.await;
            if !self.rules.peek().accepts_load(&request) {
                return;
            }
            let mut stored = None;
            apply_projected_ui_intents(intents, UiIntent::into_settings_page_intent, |intent| {
                match intent {
                    SettingsPageIntent::SettingsLoaded(settings) => stored = Some(settings),
                    status => self.dispatch(status),
                }
            });
            self.receive_load(request, stored);
        });
    }

    fn receive_load(mut self, request: LoadTicket, settings: Option<UserSettings>) {
        let loaded = self.rules.write().finish_load(request, settings);
        if let Some(loaded) = loaded {
            self.apply_load(loaded);
        }
    }

    /// A load's settings, unless the app applied settings from the library since the load was
    /// issued (`applied` was its count then): the page then shows those, without applying them
    /// again. They are a write's (an import, a download), which the load may predate, or the
    /// shell's start read; either way nothing written is undone, and the next re-read brings
    /// anything newer.
    fn apply_load(self, loaded: LoadedSettings) {
        match loaded.resolve(self.theme.stored_count()) {
            LoadProjection::Apply(settings) => self.apply_stored_settings(settings),
            LoadProjection::ShowCurrent => {
                self.show_stored_settings(self.theme.settings.peek().clone(), false);
            }
        }
    }

    pub(crate) fn dispatch(self, intent: SettingsPageIntent) {
        match intent {
            SettingsPageIntent::SettingsLoaded(settings) => self.apply_stored_settings(settings),
            SettingsPageIntent::SetStatus { message, tone } => self.set_status(message, tone),
            SettingsPageIntent::Failed(failure) => {
                self.set_status(failure.message(), failure.tone())
            }
        }
    }

    fn apply_stored_settings(self, settings: UserSettings) {
        self.show_stored_settings(settings, true);
    }

    fn show_stored_settings(mut self, settings: UserSettings, publish_to_app: bool) {
        let projection = self.rules.write().show_stored(settings);
        self.publish_projection(projection, publish_to_app);
    }

    fn publish_projection(mut self, projection: Projection, publish_to_app: bool) {
        if projection.css_changed {
            self.replace_css_editor();
        }
        if publish_to_app {
            self.theme.store(self.rules.peek().stored().clone());
        }
        self.refresh_preview();
    }

    /// Whether the page (this instance) is still open: its state is dropped with it.
    pub(crate) fn is_open(self) -> bool {
        self.status.try_peek().is_ok()
    }

    pub(crate) fn set_status(self, message: impl Into<String>, tone: impl Into<String>) {
        crate::status::set_status(self.status, self.status_tone, message, tone);
    }

    pub(crate) fn open_repository(self) {
        if let Err(err) = open_repository_url() {
            self.set_status(format!("打开 GitHub 仓库失败：{err}"), "error");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn harness() -> Element {
        let page = SettingsPageSession::new(crate::theme::use_theme_controller());
        use_context_provider(|| page);
        rsx! {}
    }
    fn setup() -> (VirtualDom, SettingsPageSession) {
        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        let page = dom.in_scope(ScopeId::APP, consume_context);
        (dom, page)
    }

    #[test]
    fn invalid_and_equal_numeric_inputs_supersede_older_imports_without_dirtying_the_draft() {
        let (dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            let initial = page.draft();
            let current = initial.refresh_interval_minutes.to_string();
            for (text, invalid) in [("", true), (current.as_str(), false)] {
                let import = page.begin_theme_import();
                page.edit_numeric(NumericField::RefreshInterval, text);
                assert!(!page.is_theme_import_current(&import));
                assert_eq!(
                    page.invalid_numeric_input(NumericField::RefreshInterval).is_some(),
                    invalid
                );
                assert_eq!(page.draft(), initial);
                assert!(page.pending_edits().is_empty());
            }
        });
    }

    #[test]
    fn stored_projection_retires_only_unedited_numeric_fields_even_for_equal_values() {
        let (dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            page.edit(|draft| draft.entries_page_size = 80);
            let before = page.numeric_revisions();
            page.apply_stored_settings(UserSettings::default());
            let after = page.numeric_revisions();
            assert_eq!(after[2], before[2], "edited page size stays over the stored value");
            assert_eq!(after[0], before[0] + 1, "equal unedited values still retire feedback");
            assert_eq!(page.draft().entries_page_size, 80);
            page.apply_stored_settings(UserSettings {
                refresh_interval_minutes: 90,
                ..Default::default()
            });
            page.apply_stored_settings(UserSettings::default());
            assert_eq!(
                page.numeric_revisions()[0],
                after[0] + 2,
                "A-B-A cannot revive an old hint"
            );
        });
    }

    #[test]
    fn saved_projection_keeps_later_field_edits_and_retires_acknowledged_fields() {
        let (dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            page.edit(|draft| {
                draft.entries_page_size = 0;
                draft.refresh_interval_minutes = 90;
            });
            let job = page.begin_save(String::new()).unwrap();
            page.edit(|draft| draft.refresh_interval_minutes = 60);
            let before = page.numeric_revisions();
            let mut saved = job.patch.applied(&UserSettings::default());
            saved.entries_page_size = 100;
            page.finish_save(job.ticket, [SaveEvent::Stored(saved)]);
            assert!(page.has_unsaved_changes());
            assert_eq!(page.draft().refresh_interval_minutes, 60);
            assert_eq!(page.draft().entries_page_size, 100);
            assert_eq!(
                page.numeric_revisions()[0],
                before[0],
                "later edit still owns its feedback"
            );
            assert_eq!(
                page.numeric_revisions()[2],
                before[2] + 1,
                "normalization retires the acknowledged field"
            );
        });
    }

    #[test]
    fn failed_save_and_held_load_keep_submitted_edits_and_their_feedback() {
        let (dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            page.edit(|draft| draft.entries_page_size = 80);
            let job = page.begin_save(String::new()).unwrap();
            let before = page.numeric_revisions();
            let mut requests = page.rules;
            let request = requests.write().begin_load(page.theme.stored_count());
            page.receive_load(request, Some(UserSettings::default()));
            page.finish_save(job.ticket, []);
            assert_eq!(page.draft().entries_page_size, 80);
            assert_eq!(page.numeric_revisions()[2], before[2]);
            assert_eq!(page.pending_edits().entries_page_size, Some(80));
        });
    }

    #[test]
    fn stored_css_change_invalidates_an_older_file_read_without_discarding_field_edits() {
        let (dom, page) = setup();
        dom.in_scope(ScopeId::APP, || {
            page.edit(|draft| draft.entries_page_size = 80);
            let request = page.begin_theme_import();
            let initial_editor = page.css_editor_revision();
            page.apply_stored_settings(UserSettings {
                custom_css: "/* remote */".into(),
                ..Default::default()
            });
            assert!(!page.is_theme_import_current(&request));
            page.finish_theme_import(request, ThemeImport::Css("/* stale */".into()));
            assert_eq!(page.draft().entries_page_size, 80);
            assert_eq!(page.draft().custom_css, "/* remote */");
            let projected_editor = page.css_editor_revision();
            assert_ne!(projected_editor, initial_editor);
            page.edit(|draft| draft.custom_css = "/* typing */".into());
            page.apply_stored_settings(UserSettings::default());
            assert_eq!(page.css_editor_revision(), projected_editor);
            assert_eq!(page.draft().custom_css, "/* typing */");
        });
    }
}
