use dioxus::prelude::*;

use crate::components::status_banner::StatusBanner;

use super::{
    facade::SettingsPageFacade, preferences::ReadingPreferencesSection,
    themes::ThemeSettingsSections,
};

#[component]
pub(crate) fn AppearanceSettingsCard(facade: SettingsPageFacade) -> Element {
    rsx! {
        div { "data-layout": "settings-card", "data-section": "appearance",
            div { "data-slot": "settings-card-header",
                h2 { "data-slot": "card-title", "阅读外观" }
            }
            ReadingPreferencesSection { facade: facade.clone() }
            ThemeSettingsSections { facade }
        }
    }
}

#[component]
pub(crate) fn SettingsSaveRegion(facade: SettingsPageFacade) -> Element {
    let display = facade.save_display();
    let pending = display.is_pending();
    let state = display.state();
    let label = display.label();
    let save_facade = facade.clone();

    rsx! {
        div { "data-layout": "settings-save-region", "data-state": state,
            div { "data-slot": "settings-save-feedback",
                p { "data-slot": "settings-save-status", "{label}" }
                p { id: "settings-save-hint", "data-slot": "settings-save-hint", "data-part": "help", "预览仅在本页有效。离开此页会放弃未保存修改。" }
                StatusBanner { message: facade.status_message(), tone: facade.status_tone(), announce: true }
            }
            button {
                class: "button",
                "data-variant": "primary",
                "data-state": "{display.button_state()}",
                disabled: pending,
                "data-action": "save-settings",
                aria_describedby: "settings-save-hint",
                onclick: move |_| save_facade.save(),
                crate::components::icon::Icon { name: "save", alternative: true } span { "data-part": "text", "{display.button_label()}" }
            }
        }
    }
}
