use dioxus::prelude::*;
use rssr_domain::UserSettings;
use rssr_presentation::theme::{PreviewOwner, ThemeAppearance, ThemePreview};

#[derive(Clone, Copy, PartialEq)]
pub struct ThemeController {
    pub settings: Signal<UserSettings>,
    /// How many times settings the library stored were applied (read or written). A read issued
    /// before a later application does not overwrite it (C4b item 2; design review C4D-R2 R2-03).
    stored: Signal<u64>,
    preview: Signal<ThemePreview>,
}

/// A controller with the default settings, none from the library yet.
pub fn use_theme_controller() -> ThemeController {
    ThemeController {
        settings: use_signal(UserSettings::default),
        stored: use_signal(|| 0),
        preview: use_signal(ThemePreview::default),
    }
}

impl ThemeController {
    pub(crate) fn preview_changed(self) -> bool {
        self.preview.read().appearance().is_some_and(|a| a.differs_from(&self.settings.read()))
    }

    pub(crate) fn appearance(self) -> ThemeAppearance {
        self.preview
            .read()
            .appearance()
            .cloned()
            .unwrap_or_else(|| ThemeAppearance::from(&*self.settings.read()))
    }

    /// A page owns its preview until it leaves. A late cleanup from an older page must not
    /// clear the preview of a newly mounted settings page.
    pub(crate) fn begin_preview(mut self) -> PreviewOwner {
        let (next, owner) = ThemePreview::open();
        self.preview.set(next);
        owner
    }

    pub(crate) fn preview(mut self, owner: &PreviewOwner, appearance: ThemeAppearance) {
        let next = self.preview.peek().updated(owner, appearance);
        if let Some(next) = next {
            self.preview.set(next);
        }
    }

    pub(crate) fn end_preview(mut self, owner: &PreviewOwner) {
        let next = self.preview.peek().ended(owner);
        if let Some(next) = next {
            self.preview.set(next);
        }
    }

    /// Applies settings the library stored (read, saved, imported or pulled).
    pub fn store(mut self, settings: UserSettings) {
        *self.stored.write() += 1;
        self.settings.set(settings);
    }

    /// How many times settings from the library were applied so far.
    pub fn stored_count(self) -> u64 {
        *self.stored.peek()
    }

    /// How many times settings from the library were applied (reactive: a component reading it
    /// follows).
    pub fn stored_revision(self) -> u64 {
        *self.stored.read()
    }

    /// Whether settings from the library were applied (reactive: a component reading it
    /// follows).
    pub fn has_stored(self) -> bool {
        *self.stored.read() > 0
    }
}

pub fn theme_class(mode: rssr_domain::ThemeMode) -> &'static str {
    match mode {
        rssr_domain::ThemeMode::Light => "theme-light",
        rssr_domain::ThemeMode::Dark => "theme-dark",
        rssr_domain::ThemeMode::System => "theme-system",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_domain::ThemeMode;

    #[test]
    fn legacy_density_does_not_change_appearance() {
        let comfortable = UserSettings {
            theme: ThemeMode::Dark,
            reader_font_scale: 1.1,
            custom_css: ".app-shell { color: red; }".into(),
            ..UserSettings::default()
        };
        let compact =
            UserSettings { list_density: rssr_domain::ListDensity::Compact, ..comfortable.clone() };
        assert!(ThemeAppearance::from(&compact) == ThemeAppearance::from(&comfortable));
    }

    #[test]
    fn an_older_page_cannot_replace_or_clear_a_newer_preview() {
        fn harness() -> Element {
            let theme = use_theme_controller();
            use_context_provider(|| theme);
            rsx! {}
        }

        let mut dom = VirtualDom::new(harness);
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::APP, || {
            let theme = consume_context::<ThemeController>();
            let old = theme.begin_preview();
            let current = theme.begin_preview();
            let dark = UserSettings { theme: ThemeMode::Dark, ..UserSettings::default() };
            theme.preview(&current, ThemeAppearance::from(&dark));
            theme.preview(&old, ThemeAppearance::from(&UserSettings::default()));
            theme.end_preview(&old);
            assert_eq!(theme.appearance().theme, ThemeMode::Dark);
            assert_eq!(theme.stored_count(), 0);
            theme.end_preview(&current);
            theme.preview(&current, ThemeAppearance::from(&dark));
            assert_eq!(theme.appearance().theme, UserSettings::default().theme);
        });
    }
}
