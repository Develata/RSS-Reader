use crate::pages::settings_page::facade::SettingsPageFacade;
use dioxus::prelude::*;

use super::{theme_apply::apply_custom_css_from_raw, theme_io::export_css_file};

#[cfg(not(target_arch = "wasm32"))]
use super::theme_io::import_css_file;

#[cfg(target_arch = "wasm32")]
use super::theme_file_io::{read_css_file_in_browser, trigger_css_file_input_in_browser};
#[cfg(target_arch = "wasm32")]
use super::theme_io::complete_css_import;

#[component]
pub(super) fn ThemeLabSection(facade: SettingsPageFacade) -> Element {
    #[cfg(target_arch = "wasm32")]
    let import_file_facade = facade.clone();
    #[cfg(target_arch = "wasm32")]
    let mut picker_request = use_signal(|| None);
    let import_trigger_facade = facade.clone();
    let apply_facade = facade.clone();
    let export_facade = facade.clone();

    #[cfg(target_arch = "wasm32")]
    let file_import_input = rsx! {
        input {
            id: "custom-css-file-input",
            class: "sr-only-file-input",
            style: "display:none",
            r#type: "file",
            accept: ".css,text/css",
            onchange: move |event| {
                let Some(request) = picker_request.write().take() else { return; };
                let Some(file) = event.files().into_iter().next() else {
                    import_file_facade.complete_theme_import(request);
                    return;
                };
                if !import_file_facade.is_theme_import_current(request) { return; }
                let import_facade = import_file_facade.clone();

                spawn(async move {
                    let result = read_css_file_in_browser(file).await.map(Some);
                    complete_css_import(&import_facade, request, result);
                });
            },
        }
    };

    #[cfg(not(target_arch = "wasm32"))]
    let file_import_input = rsx! {};

    #[cfg(target_arch = "wasm32")]
    let import_css_trigger = rsx! {
        button {
            class: "button inline-actions__item",
            "data-variant": "secondary",
            "data-action": "import-custom-css-file",
            onclick: move |_| {
                let request = import_trigger_facade.begin_theme_import();
                picker_request.set(Some(request));
                if let Err(err) = trigger_css_file_input_in_browser() {
                    picker_request.set(None);
                    complete_css_import(&import_trigger_facade, request, Err(err));
                }
            },
            "导入主题文件"
        }
    };

    #[cfg(not(target_arch = "wasm32"))]
    let import_css_trigger = rsx! {
        button {
            class: "button inline-actions__item",
            "data-variant": "secondary",
            "data-action": "import-custom-css-file",
            onclick: move |_| {
                import_css_file(&import_trigger_facade);
            },
            "导入主题文件"
        }
    };

    rsx! {
        details {
            "data-layout": "theme-advanced",
            summary { "data-slot": "theme-advanced-toggle", "高级：自定义 CSS" }
            div {
                "data-layout": "theme-lab",
                "data-section": "settings-theme-lab",
                label { class: "field-label", r#for: "settings-custom-css", "自定义 CSS" }
                // A new DOM editor is needed only when a file, preset or stored revision replaces its text.
                for revision in [facade.css_editor_revision()] {
                    textarea {
                        key: "{revision}",
                        id: "settings-custom-css",
                        name: "custom_css",
                        class: "text-area",
                        "data-field": "custom-css",
                        initial_value: facade.custom_css(),
                        placeholder: "[data-page=\"reader\"] [data-layout=\"reader-body\"] {{ max-width: 72ch; }}",
                        oninput: {
                            let facade = facade.clone();
                            move |event: FormEvent| facade.set_custom_css(event.value())
                        },
                    }
                }
                div { class: "inline-actions", "data-layout": "theme-lab-actions",
                    {import_css_trigger}
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "apply-custom-css",
                        onclick: move |_| {
                            apply_custom_css_from_raw(
                                &apply_facade,
                                apply_facade.custom_css(),
                                "正在预览当前输入框中的自定义 CSS。",
                            );
                        },
                        "预览当前 CSS"
                    }
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "export-custom-css-file",
                        onclick: move |_| {
                            export_css_file(export_facade.custom_css(), &export_facade);
                        },
                        "导出当前 CSS"
                    }
                }
            }
        }
        {file_import_input}
    }
}
