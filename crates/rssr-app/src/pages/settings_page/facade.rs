use super::{
    save::SettingsPageSaveSession, session::SettingsPageSession, sync::SettingsPageSyncSession,
};
use rssr_domain::UserSettings;
use rssr_presentation::settings::webdav::{Card, Edit};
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
}

impl SettingsPageFacade {
    pub(crate) fn new(
        page: SettingsPageSession,
        save: SettingsPageSaveSession,
        save_snapshot: SaveState,
        sync: SettingsPageSyncSession,
    ) -> Self {
        Self { page, save, save_snapshot, sync }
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

    #[cfg(any(test, target_os = "android"))]
    pub(super) fn set_status(&self, message: impl Into<String>, tone: impl Into<String>) {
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

    pub(super) fn with_webdav<T>(&self, render: impl FnOnce(&Card) -> T) -> T {
        self.sync.with_card(render)
    }

    pub(super) fn edit_webdav(&self, edit: Edit) {
        self.sync.edit(edit);
    }

    pub(super) fn push(&self) {
        self.sync.push();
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
