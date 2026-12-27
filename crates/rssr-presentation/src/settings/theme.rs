//! The form owns the editable CSS and its explicit preview independently.
//! Hosts own the picker, asynchronous I/O, editor selection and publication.
use super::{Notice, SettingsSession, request_lifecycle::Identity};
use crate::theme::{Preset, ThemeAppearance, ThemeChoice};
use rssr_domain::{SettingsPatch, validation::validate_custom_css};

pub(super) struct ThemeDraft {
    page: Identity,
    selection: Preset,
    preview: Option<String>,
    import: Option<Identity>,
}

impl ThemeDraft {
    pub(super) fn new(css: &str) -> Self {
        Self {
            page: Identity::default(),
            selection: Preset::detect(css),
            preview: None,
            import: None,
        }
    }

    pub(super) fn invalidate_import(&mut self) {
        self.import = None;
    }

    pub(super) fn project(&mut self, css: &str, projection: &super::Projection) {
        if projection.css_changed {
            self.invalidate_import();
        }
        if projection.refresh_preset {
            self.selection = Preset::detect(css);
        }
        if projection.clear_css_preview {
            self.preview = None;
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThemeAction {
    Editor,
    Select(ThemeChoice),
}

#[derive(Clone, Debug)]
pub struct ThemeImportTicket(Identity);

pub enum ThemeImport {
    Css(String),
    Failed(String),
    Cancelled,
    /// A dismissed browser input leaves the previous feedback intact.
    Dismissed,
}

impl ThemeImport {
    /// A picker that could not start has no ticket. Format its error without
    /// consuming or replacing a request already in progress.
    pub fn failure_notice(error: &str) -> Notice {
        Notice { message: format!("载入 CSS 文件失败：{error}"), tone: "error" }
    }
}

#[derive(Debug)]
pub enum ThemeUpdate {
    Preview { editor_changed: bool, notice: Notice },
    Feedback(Notice),
}

/// A single export has one immutable payload. A later edit or another export
/// does not change it. Completing it consumes the job, including on failure.
#[derive(Debug)]
pub struct ThemeExport {
    page: Identity,
    css: String,
}

impl ThemeExport {
    pub fn css(&self) -> &str {
        &self.css
    }
}

pub(super) fn check_css(raw: &str) -> Result<(), String> {
    validate_custom_css(raw).map_err(|err| format!("自定义 CSS 格式无效：{err}"))
}

impl SettingsSession {
    pub fn appearance(&self) -> ThemeAppearance {
        ThemeAppearance::for_preview(&self.draft, &self.stored, self.theme.preview.as_deref())
    }

    pub fn preset(&self) -> Preset {
        self.theme.selection
    }

    /// A selector may change independently while a save is in flight. Only
    /// preview_theme(Select(...)) replaces the text with a current snapshot.
    pub fn select_preset(&mut self, preset: Preset) {
        self.theme.invalidate_import();
        self.theme.selection = preset;
    }

    /// Typed text changes the draft and card selection, never the applied CSS.
    pub fn set_custom_css(&mut self, raw: String) -> bool {
        self.theme.invalidate_import();
        if raw == self.draft.custom_css {
            return false;
        }
        self.theme.selection = Preset::detect(&raw);
        self.edits.record(SettingsPatch { custom_css: Some(raw.clone()), ..Default::default() });
        self.draft.custom_css = raw;
        true
    }

    pub fn preview_theme(&mut self, action: ThemeAction) -> ThemeUpdate {
        self.theme.invalidate_import();
        match action {
            ThemeAction::Editor => self
                .preview_css(self.draft.custom_css.clone(), "正在预览当前输入框中的自定义 CSS。"),
            ThemeAction::Select(choice) => self.preview_css(
                choice.css().to_owned(),
                match choice {
                    ThemeChoice::Default => "正在预览默认主题。",
                    ThemeChoice::AmethystGlass => "正在预览 Amethyst Glass。",
                },
            ),
        }
    }

    fn preview_css(&mut self, raw: String, success: &str) -> ThemeUpdate {
        if let Err(message) = check_css(&raw) {
            return ThemeUpdate::Feedback(Notice { message, tone: "error" });
        }
        let editor_changed = raw != self.draft.custom_css;
        if editor_changed {
            self.set_custom_css(raw.clone());
        }
        self.theme.preview = Some(raw);
        let mut message = success.to_owned();
        if self.edits.has_unsaved_changes() {
            message.push_str(" 尚未保存。");
        }
        ThemeUpdate::Preview { editor_changed, notice: Notice { message, tone: "info" } }
    }

    /// Issue at picker opening, before any await. Newer cancellation does not
    /// reinstate an older read.
    pub fn begin_theme_import(&mut self) -> ThemeImportTicket {
        let id = Identity::default();
        self.theme.import = Some(id.clone());
        ThemeImportTicket(id)
    }

    pub fn is_theme_import_current(&self, ticket: &ThemeImportTicket) -> bool {
        self.theme.import.as_ref().is_some_and(|id| id.matches(&ticket.0))
    }

    pub fn finish_theme_import(
        &mut self,
        ticket: ThemeImportTicket,
        result: ThemeImport,
    ) -> Option<ThemeUpdate> {
        if !self.is_theme_import_current(&ticket) {
            return None;
        }
        self.theme.invalidate_import();
        Some(match result {
            ThemeImport::Dismissed => return None,
            ThemeImport::Cancelled => ThemeUpdate::Feedback(Notice {
                message: "已取消载入 CSS 文件。".into(),
                tone: "info",
            }),
            ThemeImport::Failed(err) => ThemeUpdate::Feedback(ThemeImport::failure_notice(&err)),
            ThemeImport::Css(raw) => self.preview_css(raw, "已从文件载入并预览自定义 CSS。"),
        })
    }

    /// An invalid editor draft may still be exported and repaired elsewhere.
    pub fn begin_theme_export(&self) -> Result<ThemeExport, Notice> {
        if self.draft.custom_css.trim().is_empty() {
            return Err(Notice {
                message: "当前没有可导出的自定义 CSS。".into(), tone: "info"
            });
        }
        Ok(ThemeExport { page: self.theme.page.clone(), css: self.draft.custom_css.clone() })
    }

    pub fn finish_theme_export(
        &self,
        job: ThemeExport,
        result: Result<bool, String>,
    ) -> Option<Notice> {
        if !self.theme.page.matches(&job.page) {
            return None;
        }
        Some(match result {
            Ok(true) => Notice { message: "已导出当前自定义 CSS。".into(), tone: "info" },
            Ok(false) => Notice { message: "已取消导出 CSS 文件。".into(), tone: "info" },
            Err(err) => {
                Notice { message: format!("导出 CSS 文件失败：{err}"), tone: "error" }
            }
        })
    }
}
