mod adapter;
mod session;

use dioxus::prelude::*;

pub(crate) use self::session::SettingsPageSyncSession;
use super::facade::SettingsPageFacade;
use rssr_presentation::settings::webdav::{Card, Edit, Profile};

/// The eye of a password field: open while the password is shown, struck through while hidden.
#[component]
fn PasswordEye(shown: bool) -> Element {
    rsx! {
        svg { "data-part": "icon",
            xmlns: "http://www.w3.org/2000/svg",
            view_box: "0 0 24 24",
            width: "20",
            height: "20",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: "M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" }
            circle { cx: "12", cy: "12", r: "3" }
            if !shown {
                path { d: "M4 4l16 16" }
            }
        }
    }
}

#[component]
pub(crate) fn WebDavSettingsCard(facade: SettingsPageFacade) -> Element {
    facade.with_webdav(|card| render_card(&facade, card))
}

fn render_card(facade: &SettingsPageFacade, card: &Card) -> Element {
    let endpoint_facade = facade.clone();
    let username_facade = facade.clone();
    let password_facade = facade.clone();
    let toggle_password_facade = facade.clone();
    let pull_facade = facade.clone();
    let password_visible = card.password_visible();
    let (variant, state) =
        if card.confirming() { ("danger", "confirm") } else { ("secondary", "idle") };
    let push_facade = facade.clone();
    let save_sync_facade = facade.clone();
    let clear_sync_facade = facade.clone();
    let clear_damaged_facade = facade.clone();

    rsx! {
        div { "data-layout": "settings-card", "data-section": "webdav-sync",
            div { "data-slot": "settings-card-header",
                h2 { "data-slot": "card-title", "WebDAV 配置交换" }
            }
            if let Profile::Damaged(_) = card.profile() {
                div { "data-layout": "settings-card-section", "data-section": "webdav-auto-sync",
                    div { "data-slot": "settings-card-section-header",
                        h3 { "data-slot": "settings-card-section-title", "自动同步" }
                    }
                    p { "data-slot": "page-intro", "data-part": "error", "data-state": "invalid", "data-field": "webdav-sync-status",
                        {card.profile().description()}
                    }
                    div { class: "inline-actions", "data-layout": "settings-card-actions",
                        button {
                            class: "button inline-actions__item",
                            "data-variant": "secondary",
                            "data-action": "clear-webdav-sync",
                            onclick: move |_| clear_damaged_facade.clear_remote_sync(),
                            crate::components::icon::Icon { name: "close", alternative: true } span { "data-part": "text", "停用自动同步" }
                        }
                    }
                }
            } else if let Profile::Saved {status, attention, ..} = card.profile() {
                div { "data-layout": "settings-card-section", "data-section": "webdav-auto-sync",
                    div { "data-slot": "settings-card-section-header",
                        h3 { "data-slot": "settings-card-section-title", "自动同步" }
                    }
                    p { "data-slot": "page-intro", "data-field": "webdav-saved-endpoint", "data-part": "value",
                        {card.profile().description()}
                    }
                    if !status.is_empty() {
                        p {
                            "data-slot": "page-intro",
                            "data-part": if *attention { "error" } else { "help" },
                            "data-state": if *attention { "invalid" } else { "idle" },
                            "data-field": "webdav-sync-status",
                            "{status}"
                        }
                    }
                    div { class: "inline-actions", "data-layout": "settings-card-actions",
                        button {
                            class: "button inline-actions__item",
                            "data-variant": "secondary",
                            "data-action": "clear-webdav-sync",
                            onclick: move |_| clear_sync_facade.clear_remote_sync(),
                            crate::components::icon::Icon { name: "close", alternative: true } span { "data-part": "text", "停用自动同步" }
                        }
                    }
                }
            } else {
                div { "data-layout": "settings-card-section", "data-section": "webdav-endpoint",
                    div { "data-slot": "settings-card-section-header",
                        h3 { "data-slot": "settings-card-section-title", "远端配置端点" }
                    }
                    div { "data-layout": "settings-form-grid",
                        div { "data-slot": "settings-form-grid-item", "data-span": "full", "data-for": "webdav-endpoint",
                            label { class: "field-label", "data-part": "label", r#for: "settings-webdav-endpoint", "Endpoint" }
                            input {
                                id: "settings-webdav-endpoint",
                                name: "webdav_endpoint",
                                class: "text-input",
                                "data-field": "webdav-endpoint",
                                value: "{card.input().endpoint()}",
                                placeholder: "https://example.com/dav/path/",
                                oninput: move |event| endpoint_facade.edit_webdav(Edit::Endpoint(event.value()))
                            }
                            p { "data-slot": "page-intro", "data-part": "help",
                                "Endpoint 只填文件夹地址，配置保存为其中的 rss-reader.json；需要登录的 WebDAV 服务，在下面填写用户名和密码，任何字符都不必转义。不记住时只保存在当前会话；记住后以明文保存在本机数据目录（自托管 Web 为服务器数据目录），不会写入配置包。"
                            }
                        }
                        div { "data-slot": "settings-form-grid-item", "data-for": "webdav-username",
                            label { class: "field-label", "data-part": "label", r#for: "settings-webdav-username", "用户名" }
                            input {
                                id: "settings-webdav-username",
                                name: "webdav_username",
                                class: "text-input",
                                "data-field": "webdav-username",
                                autocomplete: "username",
                                autocapitalize: "off",
                                spellcheck: "false",
                                value: "{card.input().username()}",
                                oninput: move |event| username_facade.edit_webdav(Edit::Username(event.value()))
                            }
                        }
                        div { "data-slot": "settings-form-grid-item", "data-for": "webdav-password",
                            label { class: "field-label", "data-part": "label", r#for: "settings-webdav-password", "密码" }
                            div { "data-slot": "password-field",
                                input {
                                    id: "settings-webdav-password",
                                    name: "webdav_password",
                                    class: "text-input",
                                    "data-field": "webdav-password",
                                    r#type: if password_visible { "text" } else { "password" },
                                    autocomplete: "current-password",
                                    autocapitalize: "off",
                                    spellcheck: "false",
                                    value: "{card.input().password()}",
                                    oninput: move |event| password_facade.edit_webdav(Edit::Password(event.value()))
                                }
                                button {
                                    r#type: "button",
                                    "data-action": "toggle-password-visibility",
                                    "data-state": if password_visible { "shown" } else { "hidden" },
                                    aria_label: card.password_toggle_label(),
                                    title: card.password_toggle_label(),
                                    aria_pressed: if password_visible { "true" } else { "false" },
                                    aria_controls: "settings-webdav-password",
                                    onclick: move |_| toggle_password_facade.edit_webdav(Edit::TogglePassword),
                                    PasswordEye { shown: password_visible }
                                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "{card.password_toggle_label()}" }
                                }
                            }
                        }
                    }
                    if matches!(card.profile(), Profile::Unsaved) {
                        div { class: "inline-actions", "data-layout": "settings-card-actions",
                            button {
                                class: "button inline-actions__item",
                                "data-variant": "secondary",
                                "data-action": "save-webdav-sync",
                                onclick: move |_| save_sync_facade.save_remote_sync(),
                                crate::components::icon::Icon { name: "save", alternative: true } span { "data-part": "text", "记住并自动同步" }
                            }
                        }
                    }
                }
            }
            div { "data-layout": "settings-card-section", "data-section": "webdav-actions",
                div { "data-slot": "settings-card-section-header",
                    h3 { "data-slot": "settings-card-section-title", "同步动作" }
                }
                div { class: "inline-actions", "data-layout": "settings-card-actions",
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "secondary",
                        "data-action": "push-webdav",
                        onclick: move |_| push_facade.push(),
                        crate::components::icon::Icon { name: "upload", alternative: true } span { "data-part": "text", "上传配置" }
                    }
                    button {
                        class: "button inline-actions__item",
                        "data-variant": "{variant}",
                        "data-state": "{state}",
                        "data-action": "pull-webdav",
                        onclick: move |_| pull_facade.pull(),
                        crate::components::icon::Icon { name: "download", alternative: true } span { "data-part": "text", "{card.download_label()}" }
                    }
                }
                if card.confirming() {
                    p { "data-slot": "confirm-hint",
                        "WebDAV 下载配置会覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击「确认下载并覆盖」才会执行。"
                    }
                }
            }
        }
    }
}
