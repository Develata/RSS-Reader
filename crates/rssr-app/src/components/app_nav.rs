use dioxus::prelude::*;
use rssr_presentation::navigation::NavCommand;

use crate::{router::AppRoute, ui::use_app_nav_shell};

#[component]
pub fn AppNav(
    consume_back: Option<Callback<(), bool>>,
    open_directory: Option<EventHandler>,
    #[props(default)] inline_search: bool,
) -> Element {
    let shell = use_app_nav_shell();
    let refresh = shell.refresh_state();
    let active = shell.is_search();
    let labels = shell.labels(refresh.label());

    rsx! {
        nav { "data-layout": "app-nav-shell", "data-state": shell.nav_state(), "data-search-open": active, "data-search-placement": if inline_search { "inline" } else { "toggle" }, aria_label: "主导航",
            div { "data-layout": "app-nav-topline", id: "app-nav-content",
              if !shell.is_collapsed() {
                if shell.is_reader() {
                    button {
                        class: "icon-link-button", "data-nav": "back", r#type: "button",
                        aria_label: "返回", title: "返回",
                        onclick: move |_| {
                            if !consume_back.is_some_and(|consume| consume.call(())) {
                                shell.back();
                            }
                        },
                        span { "data-part": "icon", aria_hidden: "true", "←" }
                        span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "返回" }
                    }
                }
                if let Some(open) = open_directory {
                    button {
                        class: "icon-link-button", id: "directory-trigger",
                        "data-action": "open-directory", r#type: "button",
                        aria_label: "打开目录", title: "打开目录", aria_expanded: "false",
                        aria_controls: "reading-directory", onclick: move |_| open.call(()),
                        crate::components::icon::Icon { name: "directory" }
                        span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "打开目录" }
                    }
                }
                button {
                    class: "icon-link-button", "data-slot": "app-nav-brand",
                    "data-action": "activate-home", "data-refresh-state": refresh.phase(),
                    r#type: "button", aria_label: labels.home, title: labels.home_title,
                    aria_busy: refresh.is_refreshing(),
                    onclick: move |_| shell.activate(NavCommand::Home),
                    span { "data-slot": "app-nav-brand-mark", "data-part": "icon", aria_hidden: "true", "R" }
                    span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "{labels.home}" }
                }
                button {
                    class: "icon-link-button", "data-action": "toggle-search", r#type: "button",
                    aria_label: "搜索", title: "展开 / 收起搜索", aria_expanded: active,
                    aria_controls: "app-nav-search-input",
                    onclick: move |_| {
                        shell.toggle_search();
                        if inline_search && !active {
                            let _ = document::eval("document.getElementById('app-nav-search-input')?.focus({preventScroll:true})");
                        }
                    },
                    svg { "data-part": "icon", width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                        circle { cx: "10", cy: "10", r: "6" }
                        path { d: "m15 15 6 6" }
                    }
                    span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "搜索" }
                }
                if active || inline_search {
                    form {
                        key: "{shell.search_replacement()}",
                        "data-layout": "app-nav-search",
                        onsubmit: move |event| { event.prevent_default(); shell.activate(NavCommand::SubmitSearch); },
                        label { "data-part": "label", "data-alternative": "text", "data-slot": "search-label", r#for: "app-nav-search-input", "搜索文章标题" }
                        input {
                            id: "app-nav-search-input", "data-slot": "app-nav-search-input", "data-field": "entry-search",
                            r#type: "search", placeholder: "搜索文章标题", aria_label: "搜索文章标题",
                            // The WebView owns live typing. Native IPC can deliver an older echo after the next keystroke.
                            initial_value: shell.entry_search(),
                            onfocus: move |_| { if inline_search { shell.focus_search(); } },
                            onmounted: move |event| async move {
                                if !active { return; }
                                if cfg!(target_os = "android") && shell.is_reader() {
                                    // Default focus can scroll the article underneath the sticky header.
                                    document::eval(
                                        "document.getElementById('app-nav-search-input')?.focus({preventScroll:true})"
                                    );
                                } else {
                                    let _ = event.set_focus(true).await;
                                }
                            },
                            oninput: move |event| shell.record_entry_search(event.value()),
                            onkeydown: move |event| {
                                if event.key() == Key::Escape && shell.escape_search(!event.modifiers().is_empty(), event.is_composing()) {
                                    // A search inside a navigation drawer owns this Escape. Do
                                    // not close its parent or let native search erase the query.
                                    event.prevent_default();
                                    event.stop_propagation();
                                    // Android WebView may scroll the article to center the sticky search button.
                                    document::eval(if shell.is_reader() {
                                        "document.querySelector('[data-action=toggle-search]')?.focus({preventScroll:true})"
                                    } else {
                                        "document.querySelector('[data-action=toggle-search]')?.focus()"
                                    });
                                }
                            },
                        }
                    }
                }
                if !active || inline_search {
                    div { "data-layout": "app-nav-links",
                        Link { class: "icon-link-button", "data-nav": "feeds", to: AppRoute::FeedsPage {}, aria_label: "订阅", title: "Subscribe / 订阅",
                            // 订阅用通行的 feed 波纹图形；单个字母 "S" 需要用户记忆含义。
                            svg { "data-part": "icon", width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
                                path { d: "M5 11a8 8 0 0 1 8 8" }
                                path { d: "M5 5a14 14 0 0 1 14 14" }
                                circle { cx: "6", cy: "18", r: "1.5", fill: "currentColor", stroke: "none" }
                            }
                            span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "订阅" }
                        }
                        Link { class: "icon-link-button", "data-nav": "settings", to: AppRoute::SettingsPage {}, aria_label: "设置", title: "设置",
                            // 与搜索图标同一描边体系；"⚙" 字符在各平台会落到不同 emoji 字体。
                            crate::components::icon::Icon { name: "gear" }
                            span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "设置" }
                        }
                    }
                }
              }
            }
            button {
                class: "icon-link-button", r#type: "button",
                "data-action": "toggle-nav", "data-slot": "app-nav-toggle",
                // While collapsed, the only thing left of the navigation: it shows the refresh's
                // result as a badge, its title the result's text (review C4B-A-R3-01).
                "data-refresh-state": refresh.phase(),
                aria_label: labels.toggle,
                title: labels.toggle_title,
                aria_expanded: !shell.is_collapsed(), aria_controls: "app-nav-content",
                onclick: move |_| shell.toggle_collapsed(),
                svg { "data-part": "icon", width: "12", height: "20", view_box: "0 0 12 20", fill: "none", stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                    path { d: if shell.is_collapsed() { "m4 5 5 5-5 5" } else { "m8 5-5 5 5 5" } }
                }
                span { "data-alternative": "text", "data-part": "text", aria_hidden: "true", "{labels.toggle}" }
            }
            output { "data-slot": "manual-refresh-status", "data-state": refresh.phase(), role: "status", aria_live: "polite", "{refresh.label()}" }
        }
    }
}
