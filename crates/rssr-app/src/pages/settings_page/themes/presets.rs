use dioxus::prelude::*;

use crate::pages::settings_page::facade::SettingsPageFacade;

use rssr_presentation::{settings::ThemeAction, theme::ThemeChoice};

#[component]
pub(super) fn ThemePresetSections(facade: SettingsPageFacade) -> Element {
    let selected = facade.preset();

    rsx! {
        div {
            "data-layout": "theme-presets",
            "data-section": "settings-theme-presets",
            div { "data-slot": "settings-card-section-header",
                h3 { "data-slot": "settings-card-section-title", "主题" }
                p { "data-slot": "page-intro", "data-part": "help", "选择后预览，点击保存设置以保留。" }
            }
            if let Some(hint) = selected.hint() {
                p { "data-slot": "page-intro", "data-part": "help", "{hint}" }
            }
            div { "data-layout": "theme-gallery",
                for choice in ThemeChoice::ALL {
                    {
                        let facade = facade.clone();
                        let card = choice.card(selected);
                        let key = choice.key();
                        let (action, button_key) = match choice {
                            ThemeChoice::Default => ("clear-custom-css", None),
                            ThemeChoice::AmethystGlass => ("apply-theme-preset", Some(key)),
                        };
                        rsx! {
                            article {
                                key: "{key}",
                                "data-layout": "theme-card",
                                "data-state": if card.active { "active" } else { "inactive" },
                                "data-theme-preset": key,
                                h4 { "data-slot": "theme-card-title", "{card.name}" }
                                p { "data-slot": "page-intro", "data-part": "help", "{card.description}" }
                                div { "data-slot": "theme-card-swatches", aria_hidden: "true",
                                    for swatch in card.swatches {
                                        span { "data-slot": "theme-card-swatch", style: "background:{swatch}" }
                                    }
                                }
                                button {
                                    class: "button",
                                    "data-variant": if card.active { "primary" } else { "secondary" },
                                    "data-action": action,
                                    "data-theme-preset": button_key,
                                    aria_pressed: card.active,
                                    aria_label: card.accessible_name,
                                    onclick: move |_| facade.preview_theme(ThemeAction::Select(choice)),
                                    crate::components::icon::Icon { name: "check", alternative: true } span { "data-part": "text", "{card.button}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
