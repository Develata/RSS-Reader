use rssr_domain::{
    ThemeMode, UserSettings,
    validation::{MAX_READER_FONT_SCALE, MIN_READER_FONT_SCALE},
};
use std::sync::Arc;

/// The values a renderer needs to display the active theme.
#[derive(Clone, PartialEq)]
pub struct ThemeAppearance {
    pub theme: ThemeMode,
    pub reader_font_scale: f32,
    pub custom_css: String,
}

impl From<&UserSettings> for ThemeAppearance {
    fn from(settings: &UserSettings) -> Self {
        Self {
            theme: settings.theme,
            reader_font_scale: settings.reader_font_scale,
            custom_css: settings.custom_css.clone(),
        }
    }
}

impl ThemeAppearance {
    /// Previewing an unchanged draft should not mark the current appearance as provisional.
    pub fn differs_from(&self, stored: &UserSettings) -> bool {
        self.theme != stored.theme
            || self.reader_font_scale != stored.reader_font_scale
            || self.custom_css != stored.custom_css
    }

    /// An inline style is already decoded. The first selector must not include
    /// the file signature. Never change the editor, export or persisted bytes.
    pub fn inline_css(&self) -> Option<&str> {
        let text = self.custom_css.strip_prefix('\u{feff}').unwrap_or(&self.custom_css);
        (!text.trim().is_empty()).then_some(text)
    }

    pub fn for_preview(draft: &UserSettings, stored: &UserSettings, css: Option<&str>) -> Self {
        // The editor may hold an invalid scale or unapplied CSS until the user saves or previews.
        let reader_font_scale =
            if (MIN_READER_FONT_SCALE..=MAX_READER_FONT_SCALE).contains(&draft.reader_font_scale) {
                draft.reader_font_scale
            } else {
                stored.reader_font_scale
            };
        Self {
            theme: draft.theme,
            reader_font_scale,
            custom_css: css.unwrap_or(&stored.custom_css).to_owned(),
        }
    }
}

/// An opaque identity for one mounted page, including across app instances.
#[derive(Clone)]
pub struct PreviewOwner(Arc<()>);

#[derive(Default)]
pub struct ThemePreview {
    owner: Option<PreviewOwner>,
    appearance: Option<ThemeAppearance>,
}

impl ThemePreview {
    /// Replace the entire previous preview on mount. Keep the owner in the
    /// page, and publish the returned state at application scope.
    pub fn open() -> (Self, PreviewOwner) {
        let owner = PreviewOwner(Arc::new(()));
        (Self { owner: Some(owner.clone()), appearance: None }, owner)
    }

    pub fn appearance(&self) -> Option<&ThemeAppearance> {
        self.appearance.as_ref()
    }

    fn owns(&self, owner: &PreviewOwner) -> bool {
        self.owner.as_ref().is_some_and(|current| Arc::ptr_eq(&current.0, &owner.0))
    }

    /// A rejected or redundant change does not require a renderer update.
    pub fn updated(&self, owner: &PreviewOwner, appearance: ThemeAppearance) -> Option<Self> {
        (self.owns(owner) && self.appearance() != Some(&appearance))
            .then(|| Self { owner: Some(owner.clone()), appearance: Some(appearance) })
    }

    pub fn ended(&self, owner: &PreviewOwner) -> Option<Self> {
        self.owns(owner).then(Self::default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_marker_tracks_only_effective_appearance_and_clears_on_save() {
        let mut stored = UserSettings::default();
        let mut active = ThemeAppearance::from(&stored);
        assert!(!active.differs_from(&stored));
        active.custom_css.push_str("body {}");
        assert!(active.differs_from(&stored));
        stored.custom_css.clone_from(&active.custom_css);
        assert!(!active.differs_from(&stored));
        active.reader_font_scale += 0.1;
        assert!(active.differs_from(&stored));
    }

    #[test]
    fn preview_uses_only_explicit_css_and_a_valid_draft_scale() {
        let stored = UserSettings { custom_css: "stored".into(), ..Default::default() };
        let mut draft =
            UserSettings { custom_css: "typed".into(), theme: ThemeMode::Dark, ..stored.clone() };
        for (scale, expected) in [
            (MIN_READER_FONT_SCALE, MIN_READER_FONT_SCALE),
            (MAX_READER_FONT_SCALE, MAX_READER_FONT_SCALE),
            (MIN_READER_FONT_SCALE - 0.1, stored.reader_font_scale),
            (MAX_READER_FONT_SCALE + 0.1, stored.reader_font_scale),
            (f32::NAN, stored.reader_font_scale),
        ] {
            draft.reader_font_scale = scale;
            for css in [None, Some(""), Some("explicit")] {
                let appearance = ThemeAppearance::for_preview(&draft, &stored, css);
                assert_eq!(appearance.theme, ThemeMode::Dark);
                assert_eq!(appearance.custom_css, css.unwrap_or("stored"));
                assert_eq!(appearance.reader_font_scale, expected);
            }
        }
    }

    #[test]
    fn only_changed_appearance_from_the_active_owner_is_published() {
        let (_, first) = ThemePreview::open();
        let (current, owner) = ThemePreview::open();
        let appearance = ThemeAppearance::from(&UserSettings::default());
        assert!(current.updated(&first, appearance.clone()).is_none());
        assert!(current.ended(&first).is_none());
        let applied = current.updated(&owner, appearance.clone()).unwrap();
        assert!(applied.updated(&owner, appearance.clone()).is_none());
        let closed = applied.ended(&owner).unwrap();
        assert!(closed.appearance().is_none());
        assert!(closed.updated(&owner, appearance).is_none());
    }
}
