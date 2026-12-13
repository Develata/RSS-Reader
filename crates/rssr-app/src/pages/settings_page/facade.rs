use super::{
    save::SettingsPageSaveSession,
    session::SettingsPageSession,
    sync::{SettingsPageSyncSession, SettingsPageSyncState},
};
use rssr_domain::UserSettings;
use rssr_presentation::{
    settings::{NumericField, SaveState, ThemeAction, ThemeExport, ThemeImport, ThemeImportTicket},
    theme::Preset,
};

#[derive(Clone, PartialEq)]
pub(crate) struct SettingsPageFacade {
    page: SettingsPageSession,
    save: SettingsPageSaveSession,
    save_snapshot: SaveState,
    sync: SettingsPageSyncSession,
    sync_snapshot: SettingsPageSyncState,
}

impl SettingsPageFacade {
    pub(crate) fn new(
        page: SettingsPageSession,
        save: SettingsPageSaveSession,
        save_snapshot: SaveState,
        sync: SettingsPageSyncSession,
        sync_snapshot: SettingsPageSyncState,
    ) -> Self {
        Self { page, save, save_snapshot, sync, sync_snapshot }
    }

    pub(crate) fn draft(&self) -> UserSettings {
        self.page.draft()
    }

    pub(crate) fn update_draft(&self, update: impl FnOnce(&mut UserSettings)) {
        self.page.edit(update);
    }

    pub(super) fn edit_numeric(&self, field: NumericField, text: &str) {
        self.page.edit_numeric(field, text);
    }

    pub(super) fn invalid_numeric_input(&self, field: NumericField) -> Option<String> {
        self.page.invalid_numeric_input(field)
    }

    pub(super) fn begin_theme_import(&self) -> ThemeImportTicket {
        self.page.begin_theme_import()
    }

    pub(super) fn is_theme_import_current(&self, request: &ThemeImportTicket) -> bool {
        self.page.is_theme_import_current(request)
    }

    pub(super) fn finish_theme_import(&self, request: ThemeImportTicket, result: ThemeImport) {
        self.page.finish_theme_import(request, result);
    }

    pub(super) fn begin_theme_export(&self) -> Option<ThemeExport> {
        self.page.begin_theme_export()
    }

    pub(super) fn finish_theme_export(&self, job: ThemeExport, result: anyhow::Result<bool>) {
        self.page.finish_theme_export(job, result.map_err(|err| err.to_string()));
    }

    pub(super) fn custom_css(&self) -> String {
        self.page.custom_css()
    }

    pub(super) fn css_editor_revision(&self) -> u64 {
        self.page.css_editor_revision()
    }

    pub(super) fn set_custom_css(&self, value: String) {
        self.page.set_custom_css(value);
    }

    pub(super) fn preset(&self) -> Preset {
        self.page.preset()
    }

    pub(super) fn preview_theme(&self, action: ThemeAction) {
        self.page.preview_theme(action);
    }

    pub(crate) fn status_message(&self) -> String {
        self.page.status()
    }

    pub(crate) fn status_tone(&self) -> String {
        self.page.status_tone()
    }

    #[cfg(test)]
    pub(crate) fn set_status(&self, message: impl Into<String>, tone: impl Into<String>) {
        self.page.set_status(message, tone);
    }

    pub(crate) fn open_repository(&self) {
        self.page.open_repository();
    }

    pub(crate) fn save(&self) {
        self.save.save();
    }

    #[cfg(test)]
    pub(crate) fn has_unsaved_changes(&self) -> bool {
        self.page.has_unsaved_changes()
    }

    pub(crate) fn save_display(&self) -> SaveState {
        self.save_snapshot
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.sync_snapshot.endpoint
    }

    pub(crate) fn set_endpoint(&self, endpoint: String) {
        self.sync.set_endpoint(endpoint);
    }

    pub(crate) fn username(&self) -> &str {
        &self.sync_snapshot.username
    }

    pub(crate) fn set_username(&self, username: String) {
        self.sync.set_username(username);
    }

    pub(crate) fn password(&self) -> &str {
        &self.sync_snapshot.password
    }

    pub(crate) fn set_password(&self, password: String) {
        self.sync.set_password(password);
    }

    pub(crate) fn is_password_visible(&self) -> bool {
        self.sync_snapshot.password_visible
    }

    pub(crate) fn toggle_password_visible(&self) {
        self.sync.toggle_password_visible();
    }

    pub(crate) fn is_remote_pull_pending(&self) -> bool {
        self.sync_snapshot.pending_remote_pull
    }

    pub(crate) fn remote_pull_button_variant(&self) -> &'static str {
        if self.is_remote_pull_pending() { "danger" } else { "secondary" }
    }

    pub(crate) fn remote_pull_button_label(&self) -> &'static str {
        if self.is_remote_pull_pending() { "确认下载并覆盖" } else { "下载配置" }
    }

    pub(crate) fn remote_pull_state(&self) -> &'static str {
        if self.is_remote_pull_pending() { "confirm" } else { "idle" }
    }

    pub(crate) fn push(&self) {
        self.sync.push();
    }

    /// Whether this backend can keep an endpoint for automatic synchronization.
    pub(crate) fn remote_sync_available(&self) -> bool {
        self.sync_snapshot.remote_sync.as_ref().is_some_and(|view| view.available)
    }

    /// The saved endpoint (without its password) and the line about the last synchronization.
    pub(crate) fn saved_remote_sync(&self) -> Option<(String, String)> {
        let profile = self.sync_snapshot.remote_sync.as_ref()?.profile.as_ref()?;
        let status = match &profile.last_report {
            Some(report) => crate::ui::remote_sync_text::report_text(report),
            None if profile.has_base => String::new(),
            None => "尚未同步：请先手动上传或下载一次，之后会自动同步。".to_string(),
        };
        Some((profile.endpoint.clone(), status))
    }

    /// Whether the last synchronization needs the user (choose a direction, or it failed).
    pub(crate) fn remote_sync_needs_attention(&self) -> bool {
        self.sync_snapshot
            .remote_sync
            .as_ref()
            .and_then(|view| view.profile.as_ref())
            .and_then(|profile| profile.last_report.as_ref())
            .is_some_and(crate::ui::remote_sync_text::report_needs_attention)
    }

    /// Why the saved profile cannot be read, if it cannot.
    pub(crate) fn remote_sync_problem(&self) -> Option<String> {
        self.sync_snapshot.remote_sync.as_ref()?.problem.clone()
    }

    pub(crate) fn save_remote_sync(&self) {
        self.sync.save_remote_sync();
    }

    pub(crate) fn clear_remote_sync(&self) {
        self.sync.clear_remote_sync();
    }

    pub(crate) fn pull(&self) {
        self.sync.pull();
    }
}
