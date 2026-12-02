use rssr_domain::{
    ThemeMode, UserSettings,
    validation::{MAX_READER_FONT_SCALE, MIN_READER_FONT_SCALE},
};

/// The values a renderer needs to display the active theme.
#[derive(Clone, PartialEq)]
pub(crate) struct ThemeAppearance {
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
    pub(crate) fn for_preview(
        draft: &UserSettings,
        stored: &UserSettings,
        css: Option<&str>,
    ) -> Self {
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

#[derive(Default, PartialEq)]
pub(super) struct Preview {
    pub(super) owner: u64,
    pub(super) appearance: Option<ThemeAppearance>,
}

impl Preview {
    /// Opening or closing a preview retires every message from its previous owner.
    pub(super) fn next_owner(&self) -> Self {
        Self { owner: self.owner.wrapping_add(1), appearance: None }
    }

    pub(super) fn updated(&self, owner: u64, appearance: ThemeAppearance) -> Option<Self> {
        (self.owner == owner && self.appearance.as_ref() != Some(&appearance))
            .then_some(Self { owner, appearance: Some(appearance) })
    }

    pub(super) fn ended(&self, owner: u64) -> Option<Self> {
        (self.owner == owner).then(|| self.next_owner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let first = Preview::default().next_owner();
        let current = first.next_owner();
        let appearance = ThemeAppearance::from(&UserSettings::default());
        assert!(current.updated(first.owner, appearance.clone()).is_none());
        assert!(current.ended(first.owner).is_none());
        let applied = current.updated(current.owner, appearance.clone()).unwrap();
        assert!(applied.updated(current.owner, appearance.clone()).is_none());
        let closed = applied.ended(current.owner).unwrap();
        assert!(closed.appearance.is_none());
        assert!(closed.updated(current.owner, appearance).is_none());
    }
}
