use super::facade::FeedsPageFacade;
use crate::components::{dialog::Dialog, icon::Icon};
use dioxus::prelude::*;
use rssr_presentation::subscriptions::labels;

#[component]
pub(super) fn FeedEditDialog(facade: FeedsPageFacade) -> Element {
    let close = facade.clone();
    let cancel = facade.clone();
    let dismiss = facade.clone();
    let name = facade.clone();
    let url = facade.clone();
    let reset = facade.clone();
    let save = facade.clone();
    let editor = facade.editor();
    let details = editor.details();
    let saving = editor.is_saving();
    rsx! {
        Dialog { id: "feed-edit-dialog", label: "编辑来源", on_close: move |_| close.edit_close(),
            div { class: "workspace-dialog-heading", "data-layout": "dialog-heading",
                h2 { "data-slot": "dialog-title", "编辑来源" }
                button { class: "workspace-icon-button", "data-action": "close-feed-edit", aria_label: "关闭来源编辑", disabled: saving, onclick: move |_| dismiss.edit_close(), Icon { name: "close" } span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "关闭来源编辑" } }
            }
            if let Some(error) = editor.error() { p { role: "alert", class: "feed-edit-error", "data-slot": "feed-edit-error", "data-part": "error", "{error}" } }
            if let Some(details) = details {
                form { class: "feed-edit-form", "data-layout": "feed-edit-form", onsubmit: move |event| { event.prevent_default(); save.edit_save(); },
                    label { "data-part": "label", r#for: "feed-edit-name", "自定义名称" }
                    input { id: "feed-edit-name", "data-field": "feed-edit-name", class: "text-input", value: details.custom_title.clone().unwrap_or_default(),
                        placeholder: editor.title_placeholder(), maxlength: 200, disabled: saving,
                        oninput: move |event| name.edit_title(event.value()),
                    }
                    div { class: "feed-edit-original", "data-layout": "feed-edit-original",
                        small { "data-slot": "feed-original-title",
                            span { "data-part": "label", "原始名称：" }
                            span { "data-part": "value", {editor.original_title_value()} }
                        }
                        button { r#type: "button", class: "text-button", "data-action": "reset-feed-title", disabled: saving, onclick: move |_| reset.edit_title(String::new()), Icon { name: "refresh", alternative: true } span { "data-part": "text", "使用原名" } }
                    }
                    label { "data-part": "label", r#for: "feed-edit-url", "RSS / Atom 地址" }
                    input { id: "feed-edit-url", "data-field": "feed-edit-url", class: "text-input", r#type: "url", required: true, value: details.url.clone(), disabled: saving,
                        oninput: move |event| url.edit_url(event.value()),
                    }
                    p { class: "feed-edit-hint", "data-slot": "feed-edit-hint", "data-part": "help", "更换地址后，已有文章及阅读、收藏状态保留。" }
                    div { class: "workspace-dialog-actions", "data-layout": "dialog-actions",
                        button { r#type: "button", class: "button", "data-variant": "secondary", "data-action": "cancel-feed-edit", disabled: saving, onclick: move |_| cancel.edit_close(), Icon { name: "close", alternative: true } span { "data-part": "text", "取消" } }
                        button { r#type: "submit", class: "button", "data-action": "save-feed-edit", disabled: !editor.can_save(), Icon { name: "save", alternative: true } span { "data-part": "text", {editor.save_label()} } }
                    }
                }
            } else if editor.is_busy() { p { role: "status", {labels::LOADING_SOURCE} } }
        }
    }
}
