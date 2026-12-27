//! Synchronous rules for one open settings form. Hosts keep the async jobs,
//! storage revision, controls and rendering, and return each ticket to its owner.
mod draft_edits;
mod draft_projection;
mod numeric_input;
mod request_lifecycle;
mod save_policy;
mod theme;
pub mod webdav;

pub use theme::{ThemeAction, ThemeExport, ThemeImport, ThemeImportTicket, ThemeUpdate};

pub use numeric_input::NumericField;
pub use request_lifecycle::{LoadProjection, LoadTicket, LoadedSettings, PullTicket};
pub use rssr_domain::{SettingsPatch, UserSettings};
pub use save_policy::{Notice, SaveEvent, SaveOutcome, SaveState, SaveTicket, Submission};

use draft_edits::Edits;
use draft_projection::{ProjectionSource, project_stored};
use numeric_input::NumericFeedback;
use request_lifecycle::Requests;

/// Effects on native controls after the form has been updated.
#[derive(Debug, PartialEq, Eq)]
pub struct Projection {
    pub css_changed: bool,
    pub refresh_preset: bool,
    pub clear_css_preview: bool,
}

pub enum PullOutcome {
    Stored(Projection),
    Unchanged(Option<LoadedSettings>),
}

pub struct SettingsSession {
    stored: UserSettings,
    draft: UserSettings,
    edits: Edits,
    feedback: NumericFeedback,
    numeric_revisions: [u64; 4],
    requests: Requests,
    theme: theme::ThemeDraft,
    webdav: webdav::WebDav,
}

pub const SETTINGS_SAVED: &str = "设置已保存。";

impl SettingsSession {
    /// Restoring a draft never starts a save or applies a CSS preview.
    pub fn new(stored: UserSettings, restored: SettingsPatch) -> Self {
        let edits = Edits::restored(restored);
        let draft = edits.over(&stored);
        Self {
            theme: theme::ThemeDraft::new(&draft.custom_css),
            webdav: webdav::WebDav::default(),
            draft,
            stored,
            edits,
            feedback: NumericFeedback::default(),
            numeric_revisions: [0; 4],
            requests: Requests::default(),
        }
    }

    /// Read once while mounting. Restored CSS still requires explicit preview.
    pub fn restored_message(&self) -> &'static str {
        let pending = self.pending();
        if pending.is_empty() {
            ""
        } else if pending.custom_css.is_some() {
            "已恢复重新加载前未保存的设置修改，尚未保存。 CSS 草稿已恢复，需重新预览。"
        } else {
            "已恢复重新加载前未保存的设置修改，尚未保存。"
        }
    }

    pub fn draft(&self) -> &UserSettings {
        &self.draft
    }

    pub fn stored(&self) -> &UserSettings {
        &self.stored
    }

    /// Edits since submission, or all edits if no save is pending.
    pub fn pending(&self) -> &SettingsPatch {
        self.edits.pending()
    }

    /// Includes unacknowledged submitted fields for reload or sign-in recovery.
    pub fn unsaved(&self) -> Option<SettingsPatch> {
        self.edits.unsaved()
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut UserSettings)) -> bool {
        self.theme.invalidate_import();
        let mut next = self.draft.clone();
        change(&mut next);
        self.record(next)
    }

    /// Returns whether a value changed. Invalid text still updates field feedback.
    pub fn edit_numeric(&mut self, field: NumericField, text: &str) -> bool {
        self.theme.invalidate_import();
        let Some(patch) = self.feedback.input(field, text, self.numeric_revisions) else {
            return false;
        };
        self.record(patch.applied(&self.draft))
    }

    fn record(&mut self, mut next: UserSettings) -> bool {
        next.list_density = self.draft.list_density;
        let changed = SettingsPatch::between(&self.draft, &next);
        if changed.is_empty() {
            return false;
        }
        if let Some(raw) = &changed.custom_css {
            self.select_preset(crate::theme::Preset::detect(raw));
        }
        self.edits.record(changed);
        self.draft = next;
        true
    }

    pub fn invalid_input(&self, field: NumericField) -> Option<&str> {
        self.feedback.invalid_input(field, self.numeric_revisions)
    }

    pub fn field_revision(&self, field: NumericField) -> u64 {
        self.numeric_revisions[field as usize]
    }

    pub fn begin_load(&mut self, applied: u64) -> LoadTicket {
        self.requests.begin_load(applied)
    }

    /// Check before publishing any part of the reply, including failures.
    pub fn accepts_load(&self, ticket: &LoadTicket) -> bool {
        self.requests.accepts(ticket)
    }

    /// A failed read consumes its ticket too. A write may hold the result.
    pub fn finish_load(
        &mut self,
        ticket: LoadTicket,
        settings: Option<UserSettings>,
    ) -> Option<LoadedSettings> {
        self.requests.receive(ticket, settings)
    }

    /// Project an accepted read or the application's more recent settings.
    pub fn show_stored(&mut self, settings: UserSettings) -> Projection {
        self.project(settings, ProjectionSource::Stored)
    }

    pub fn begin_pull(&mut self) -> Option<PullTicket> {
        let ticket = self.requests.begin_write()?;
        self.theme.invalidate_import();
        Some(PullTicket(ticket))
    }

    /// Only the owning download may publish a result or release a held read.
    pub fn finish_pull(
        &mut self,
        ticket: PullTicket,
        stored: Option<UserSettings>,
    ) -> Option<PullOutcome> {
        if !self.requests.owns(&ticket.0) {
            return None;
        }
        if let Some(settings) = stored {
            self.requests.settings_stored();
            self.requests.end_write(ticket.0);
            Some(PullOutcome::Stored(self.show_stored(settings)))
        } else {
            Some(PullOutcome::Unchanged(self.requests.end_write(ticket.0)))
        }
    }

    fn project(&mut self, settings: UserSettings, source: ProjectionSource<'_>) -> Projection {
        let projection = project_stored(
            &self.edits,
            &settings,
            &self.draft.custom_css,
            self.numeric_revisions,
            source,
        );
        self.stored = settings;
        self.draft = projection.draft;
        self.numeric_revisions = projection.numeric_revisions;
        let effects = Projection {
            css_changed: projection.invalidate_theme_import,
            refresh_preset: projection.refresh_preset,
            clear_css_preview: projection.clear_css_preview,
        };
        self.theme.project(&self.draft.custom_css, &effects);
        effects
    }
}
