use dioxus::prelude::*;
use rssr_presentation::subscriptions::{exchange::Format, labels};

use crate::pages::feeds_page::facade::FeedsPageFacade;

#[component]
pub(crate) fn ConfigExchangeSection(facade: FeedsPageFacade) -> Element {
    let config_input_facade = facade.clone();
    let export_config_facade = facade.clone();
    let import_config_facade = facade.clone();
    let opml_input_facade = facade.clone();
    let export_opml_facade = facade.clone();
    let import_opml_facade = facade.clone();

    rsx! {
        div { "data-layout": "exchange-header", "data-section": "config-exchange",
            h2 { "data-slot": "card-title", "配置交换" }
        }
        div { "data-layout": "exchange-grid",
            div { "data-layout": "exchange-card", "data-section": "config-json",
                div { "data-slot": "settings-card-header",
                    h3 { "data-slot": "card-title", "配置包 JSON" }
                }
                label { class: "sr-only", "data-part": "label", r#for: "config-text", "配置包 JSON 文本" }
                textarea {
                    id: "config-text",
                    name: "config_text",
                    class: "text-area",
                    "data-field": "config-text",
                    value: "{facade.config_text()}",
                    placeholder: "{{\n  \"version\": 1,\n  ...\n}}",
                    oninput: move |event| config_input_facade.set_config_text(event.value())
                }
                div { class: "inline-actions", "data-layout": "exchange-card-actions",
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "export-config",
                        disabled: facade.is_exporting(Format::Config),
                        aria_busy: facade.is_exporting(Format::Config),
                        onclick: move |_| export_config_facade.export_config(),
                        crate::components::icon::Icon { name: "download", alternative: true }
                        span { "data-part": "text", "导出配置" }
                    }
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "{facade.config_import_button_variant()}",
                        "data-state": "{facade.config_import_state()}",
                        "data-action": "import-config",
                        disabled: facade.is_importing(Format::Config),
                        aria_busy: facade.is_importing(Format::Config),
                        onclick: move |_| import_config_facade.import_config(),
                        crate::components::icon::Icon { name: "upload", alternative: true }
                        span { "data-part": "text", "{facade.config_import_button_label()}" }
                    }
                }
                if facade.is_confirming_config_import() {
                    p { "data-slot": "confirm-hint",
                        {labels::CONFIG_HINT}
                    }
                }
            }
            div { "data-layout": "exchange-card", "data-section": "opml",
                div { "data-slot": "settings-card-header",
                    h3 { "data-slot": "card-title", "OPML" }
                }
                label { class: "sr-only", "data-part": "label", r#for: "opml-text", "OPML 文本" }
                textarea {
                    id: "opml-text",
                    name: "opml_text",
                    class: "text-area",
                    "data-field": "opml-text",
                    value: "{facade.opml_text()}",
                    placeholder: "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
                    oninput: move |event| opml_input_facade.set_opml_text(event.value())
                }
                div { class: "inline-actions", "data-layout": "exchange-card-actions",
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "export-opml",
                        disabled: facade.is_exporting(Format::Opml),
                        aria_busy: facade.is_exporting(Format::Opml),
                        onclick: move |_| export_opml_facade.export_opml(),
                        crate::components::icon::Icon { name: "download", alternative: true }
                        span { "data-part": "text", "导出 OPML" }
                    }
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "import-opml",
                        disabled: facade.is_importing(Format::Opml),
                        aria_busy: facade.is_importing(Format::Opml),
                        onclick: move |_| import_opml_facade.import_opml(),
                        crate::components::icon::Icon { name: "upload", alternative: true }
                        span { "data-part": "text", "导入 OPML" }
                    }
                }
            }
        }
    }
}
