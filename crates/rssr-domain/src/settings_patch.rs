use crate::{
    DomainError, ListDensity, StartupView, ThemeMode, UserSettings, validate_user_settings,
    validation::validate_custom_css,
};
use serde::{Deserialize, Serialize};

/// A change to some settings fields; an absent field keeps its stored value.
///
/// `custom_css: Some("")` clears the custom CSS. Unknown fields are refused when deserialized.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeMode>,
    /// Legacy 0.2.x API/CLI compatibility; ignored by the UI and removed in 0.3.x.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_density: Option<ListDensity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub startup_view: Option<StartupView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_interval_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_after_months: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entries_page_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reader_font_scale: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_css: Option<String>,
}

impl SettingsPatch {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The fields of `edited` that differ from `base`.
    pub fn between(base: &UserSettings, edited: &UserSettings) -> Self {
        fn changed<T: PartialEq + Clone>(base: &T, edited: &T) -> Option<T> {
            (base != edited).then(|| edited.clone())
        }
        Self {
            theme: changed(&base.theme, &edited.theme),
            list_density: changed(&base.list_density, &edited.list_density),
            startup_view: changed(&base.startup_view, &edited.startup_view),
            refresh_interval_minutes: changed(
                &base.refresh_interval_minutes,
                &edited.refresh_interval_minutes,
            ),
            archive_after_months: changed(&base.archive_after_months, &edited.archive_after_months),
            entries_page_size: changed(&base.entries_page_size, &edited.entries_page_size),
            reader_font_scale: changed(&base.reader_font_scale, &edited.reader_font_scale),
            custom_css: changed(&base.custom_css, &edited.custom_css),
        }
    }

    /// This patch with `later`'s fields put in: a field `later` sets wins.
    pub fn followed_by(self, later: SettingsPatch) -> Self {
        Self {
            theme: later.theme.or(self.theme),
            list_density: later.list_density.or(self.list_density),
            startup_view: later.startup_view.or(self.startup_view),
            refresh_interval_minutes: later
                .refresh_interval_minutes
                .or(self.refresh_interval_minutes),
            archive_after_months: later.archive_after_months.or(self.archive_after_months),
            entries_page_size: later.entries_page_size.or(self.entries_page_size),
            reader_font_scale: later.reader_font_scale.or(self.reader_font_scale),
            custom_css: later.custom_css.or(self.custom_css),
        }
    }

    /// `settings` with this patch's fields put in; nothing is checked.
    pub fn applied(&self, settings: &UserSettings) -> UserSettings {
        let mut next = settings.clone();
        if let Some(theme) = self.theme {
            next.theme = theme;
        }
        if let Some(list_density) = self.list_density {
            next.list_density = list_density;
        }
        if let Some(startup_view) = self.startup_view {
            next.startup_view = startup_view;
        }
        if let Some(minutes) = self.refresh_interval_minutes {
            next.refresh_interval_minutes = minutes;
        }
        if let Some(months) = self.archive_after_months {
            next.archive_after_months = months;
        }
        if let Some(page_size) = self.entries_page_size {
            next.entries_page_size = page_size;
        }
        if let Some(scale) = self.reader_font_scale {
            next.reader_font_scale = scale;
        }
        if let Some(custom_css) = &self.custom_css {
            next.custom_css.clone_from(custom_css);
        }
        next
    }

    /// The one merge rule both stores apply inside their write: put the fields in, check the
    /// ranges of the result, and check the custom CSS only when this patch sets it (stored CSS
    /// from before the check never blocks an unrelated change).
    pub fn merge(&self, current: &UserSettings) -> crate::Result<UserSettings> {
        let next = self.applied(current);
        validate_user_settings(&next)?;
        if let Some(custom_css) = &self.custom_css {
            validate_custom_css(custom_css).map_err(|reason| {
                DomainError::InvalidInput(format!("自定义 CSS 格式无效：{reason}"))
            })?;
        }
        Ok(next)
    }
}
