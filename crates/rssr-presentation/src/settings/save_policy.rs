//! Preparation and receipt folding for per-field SettingsPatch saves. Draft overlays
//! live in draft_edits, read/write ordering in request_lifecycle; the session owns effects.
use rssr_domain::{
    DEFAULT_ENTRIES_PAGE_SIZE, SettingsPatch, UserSettings, validation::validate_custom_css,
};

use super::{
    LoadedSettings, Projection, ProjectionSource, SettingsSession, request_lifecycle::Identity,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveState {
    Clean,
    Dirty,
    Pending,
}

impl SaveState {
    pub fn is_pending(self) -> bool {
        self == Self::Pending
    }

    pub fn state(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Dirty => "dirty",
            Self::Pending => "pending",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "没有未保存修改",
            Self::Dirty => "有未保存修改",
            Self::Pending => "正在保存设置…",
        }
    }

    pub fn button_label(self) -> &'static str {
        if self.is_pending() { "正在保存…" } else { "保存设置" }
    }

    pub fn button_state(self) -> &'static str {
        if self.is_pending() { "pending" } else { "idle" }
    }
}

#[derive(Debug)]
pub struct Notice {
    pub message: String,
    pub tone: &'static str,
}

#[derive(Clone, Debug)]
pub struct SaveTicket {
    id: Identity,
    submitted_preset: String,
}

#[derive(Debug)]
pub struct Submission {
    pub ticket: SaveTicket,
    pub patch: SettingsPatch,
    pub success_message: String,
}

pub enum SaveOutcome {
    Saved { projection: Projection, message: String },
    Unsaved { notice: Notice, held: Option<LoadedSettings> },
}

/// The host converts its existing typed backend messages without reclassifying errors.
pub enum SaveEvent {
    Stored(UserSettings),
    Message(String),
    Failed { message: String, unknown: bool },
}

impl SettingsSession {
    pub fn save_state(&self) -> SaveState {
        if self.edits.saving() {
            SaveState::Pending
        } else if self.edits.has_unsaved_changes() {
            SaveState::Dirty
        } else {
            SaveState::Clean
        }
    }

    /// Freeze exactly the edited fields before dispatching an explicit save.
    pub fn begin_save(
        &mut self,
        mut success_message: String,
        preset: &str,
    ) -> Result<Submission, Notice> {
        if self.edits.saving() {
            return Err(Notice {
                message: "上一份设置仍在保存；新修改已保留在草稿中，完成后请再次保存。".into(),
                tone: "info",
            });
        }
        validate_patch(self.pending()).map_err(|message| Notice { message, tone: "error" })?;
        let Some(id) = self.requests.begin_write() else {
            return Err(Notice {
                message: "正在从 WebDAV 下载配置；修改已保留在草稿中，完成后请再次保存。".into(),
                tone: "info",
            });
        };
        let patch = normalize_submission(self.edits.submit(), &mut success_message);
        Ok(Submission {
            ticket: SaveTicket { id, submitted_preset: preset.into() },
            patch,
            success_message,
        })
    }

    /// Ignore unrelated or already consumed receipts, including their messages.
    pub fn finish_save(
        &mut self,
        ticket: SaveTicket,
        events: impl IntoIterator<Item = SaveEvent>,
        current_preset: &str,
    ) -> Option<SaveOutcome> {
        if !self.requests.owns(&ticket.id) {
            return None;
        }
        match SaveCompletion::collect(events) {
            SaveCompletion::Saved { settings, message } => {
                self.requests.settings_stored();
                self.requests.end_write(ticket.id);
                self.edits.saved();
                let projection = self.project(
                    settings,
                    ProjectionSource::Saved {
                        current_preset,
                        submitted_preset: &ticket.submitted_preset,
                    },
                );
                Some(SaveOutcome::Saved {
                    projection,
                    message: saved_status_message(message, self.edits.has_unsaved_changes()),
                })
            }
            SaveCompletion::Failed { message, tone } => {
                self.edits.failed();
                Some(SaveOutcome::Unsaved {
                    notice: Notice { message, tone },
                    held: self.requests.end_write(ticket.id),
                })
            }
        }
    }
}

pub(super) fn validate_patch(patch: &SettingsPatch) -> Result<(), String> {
    if let Some(css) = &patch.custom_css {
        validate_custom_css(css).map_err(|err| format!("自定义 CSS 格式无效：{err}"))?;
    }
    Ok(())
}

pub(super) fn normalize_submission(
    mut patch: SettingsPatch,
    message: &mut String,
) -> SettingsPatch {
    if patch.entries_page_size == Some(0) {
        patch.entries_page_size = Some(DEFAULT_ENTRIES_PAGE_SIZE);
        message.push_str(&format!(
            " 文章页每页数量输入为 0，已回退为默认值 {DEFAULT_ENTRIES_PAGE_SIZE}。"
        ));
    }
    patch
}

pub(super) enum SaveCompletion {
    Saved { settings: UserSettings, message: String },
    Failed { message: String, tone: &'static str },
}

impl SaveCompletion {
    pub(super) fn collect(intents: impl IntoIterator<Item = SaveEvent>) -> Self {
        let mut saved = None;
        let mut message = String::new();
        let mut tone = "error";
        for intent in intents {
            match intent {
                SaveEvent::Stored(settings) => saved = Some(settings),
                SaveEvent::Message(next) => message = next,
                SaveEvent::Failed { message: next, unknown } => {
                    message = next;
                    tone = if unknown { "unknown" } else { "error" };
                }
            }
        }
        match saved {
            Some(settings) => Self::Saved { settings, message },
            None => {
                message.push_str(" 草稿已保留，可修改后重试。");
                Self::Failed { message, tone }
            }
        }
    }
}

pub(super) fn saved_status_message(mut message: String, has_unsaved_edits: bool) -> String {
    if has_unsaved_edits {
        message.push_str(" 保存期间的新修改仍保留在草稿中，尚未保存。");
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_only_checks_and_normalizes_present_fields() {
        let empty = SettingsPatch::default();
        assert!(validate_patch(&empty).is_ok());
        let mut message = "saved".to_owned();
        assert!(normalize_submission(empty, &mut message).is_empty());
        assert_eq!(message, "saved");
        let patch = SettingsPatch { entries_page_size: Some(0), ..Default::default() };
        assert_eq!(
            normalize_submission(patch, &mut message).entries_page_size,
            Some(DEFAULT_ENTRIES_PAGE_SIZE)
        );
        assert!(message.contains("已回退"));
        assert!(
            validate_patch(&SettingsPatch { custom_css: Some("}".into()), ..Default::default() })
                .is_err()
        );
    }

    #[test]
    fn a_status_alone_is_not_a_save_receipt() {
        let complete = SaveCompletion::collect([SaveEvent::Message("info".into())]);
        let SaveCompletion::Failed { message, tone } = complete else {
            panic!("missing stored settings")
        };
        assert_eq!(tone, "error");
        assert!(message.ends_with("草稿已保留，可修改后重试。"));
    }

    #[test]
    fn latest_stored_settings_and_message_win_independently() {
        let settings = UserSettings { entries_page_size: 80, ..Default::default() };
        let complete = SaveCompletion::collect([
            SaveEvent::Stored(UserSettings::default()),
            SaveEvent::Message("first".into()),
            SaveEvent::Stored(settings.clone()),
            SaveEvent::Message("last".into()),
        ]);
        let SaveCompletion::Saved { settings: saved, message } = complete else { panic!("stored") };
        assert_eq!(saved, settings);
        assert_eq!(message, "last");
    }
}
