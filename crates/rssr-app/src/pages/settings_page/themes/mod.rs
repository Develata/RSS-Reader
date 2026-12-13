mod lab;
mod presets;
#[cfg(target_os = "android")]
mod theme_android_export;
#[cfg(any(target_os = "android", all(test, not(target_arch = "wasm32"))))]
mod theme_android_import;
mod theme_file_io;
mod theme_io;

use crate::pages::settings_page::facade::SettingsPageFacade;
use dioxus::prelude::*;

use self::{lab::ThemeLabSection, presets::ThemePresetSections};

#[component]
pub(crate) fn ThemeSettingsSections(facade: SettingsPageFacade) -> Element {
    rsx! {
        ThemePresetSections { facade: facade.clone() }
        ThemeLabSection { facade }
    }
}
