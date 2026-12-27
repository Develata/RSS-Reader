mod directory;
pub(crate) mod facade;
mod image_viewer;
pub(crate) mod intent;
pub(crate) mod reducer;
mod result_lifecycle;
mod session;
mod shortcuts;
pub(crate) mod state;
mod webview;

use dioxus::prelude::*;
use rssr_presentation::reader::{ImageViewerState, ReaderAction, ReaderTarget, ToolbarLabels};

use crate::{
    app::AppNav,
    components::{icon::Icon, status_banner::StatusBanner},
    hooks::use_mobile_back_navigation::use_mobile_back_navigation,
    router::ReaderSources,
    ui::{AppShellState, use_reactive_side_effect, use_reactive_task},
};

pub(crate) use self::session::ReaderPageSession;

use self::facade::ReaderPageFacade;
use self::session::dispatch_reader_page_intent;
use self::shortcuts::use_reader_actions;
use self::state::ReaderFlag;

#[component]
pub fn ReaderPage(entry_id: i64) -> Element {
    rsx! { ReaderView { entry_id } }
}

#[component]
pub fn ScopedReaderPage(entry_id: i64, sources: ReaderSources) -> Element {
    // Dioxus diffs keys on a list of siblings, not a standalone component.
    // Remount the visit (including tasks and signals) when history changes
    // sources, while keeping ordinary article changes within the same scope.
    rsx! {
        for scope in [sources] {
            ReaderView { key: "{scope}", entry_id, sources: scope }
        }
    }
}

#[component]
fn ReaderView(entry_id: i64, sources: Option<ReaderSources>) -> Element {
    let (mut layout, mount_layout) = crate::ui::page_layout::use_page_layout();
    let placement = layout();
    let drawer = placement.drawer_open();
    let joined = drawer && placement.joined;
    let shell = use_context::<AppShellState>();
    let listing =
        use_hook(|| shell.take_reader_listing(entry_id, sources.as_ref().map(|ids| &*ids.0)));
    let sources = use_hook(move || sources.map(CopyValue::new));
    let state = use_signal(state::ReaderPageState::new);
    let mut viewer = image_viewer::use_reader_image_viewer(entry_id, state);
    let dismiss_image = move || {
        let mut viewer = viewer;
        viewer.write().close()
    };
    let dismiss_top = move || {
        if dismiss_image() {
            return true;
        }
        if layout.peek().drawer_open() {
            let mut panel = layout;
            return panel.write().dismiss_top(shell);
        }
        false
    };
    use_mobile_back_navigation(dismiss_top);

    let reading_controls = webview::use_reading_controls();
    let navigator = use_navigator();
    let mut session = ReaderPageSession::new(entry_id, state);
    session.sources = sources;
    let on_action = use_reader_page_workspace(entry_id, state, session);
    let snapshot = state.read();
    let facade = ReaderPageFacade::new(&snapshot);
    let status = facade.status();

    let open = use_callback(move |_| layout.write().set_open(true));
    let open_directory = (placement.directory != crate::ui::page_layout::DirectoryPlacement::Off
        && !placement.directory_open())
    .then_some(open);
    let open_article = use_callback(move |id: i64| {
        if layout.peek().drawer_open() {
            layout.write().dismiss_drawer();
        }
        if id != entry_id {
            navigator.push(session.route(id));
        }
    });
    let directory = placement.directory_open().then(|| rsx! {
        directory::ReaderDirectory {
            entry_id, reader: state, inherited: listing, sources: sources.map(|ids| ids.read().clone()),
            modal: drawer, on_close: move |_| layout.write().set_open(false), on_read: open_article,
        }
    });
    let read_icon = if facade.is_read() { "check" } else { "circle" };
    let title = facade.title(entry_id);
    let labels = ToolbarLabels::new(facade.is_read(), &snapshot.navigation_state);
    rsx! {
        article {
            class: "reader-page",
            onmounted: move |_| {
                mount_layout.call(());
                reading_controls.call(());
            },
            "data-page": "reader",
            "data-position-key": rssr_presentation::reading_position::reader_key(entry_id),
            "data-reader-generation": "{facade.load_generation()}",
            "data-position-ready": if facade.positions_ready(entry_id) { "true" } else { "false" },
            "data-layout": "reader-page",
            "data-state": facade.load_state(entry_id),
            aria_busy: facade.load_state(entry_id) == "pending",
            "data-directory-open": placement.directory_open(),
            "data-directory-placement": placement.placement(),
            "data-directory-collapsed": placement.collapsed(),
            "data-mobile-directory-open": drawer,
            "data-navigation": if placement.joined { "joined" } else { "separate" },
            if !joined {
                AppNav { inline_search: placement.inline_search, open_directory, consume_back: move |_| dismiss_top() }
            }
            if drawer {
                crate::components::dialog::Dialog {
                    id: "directory-dialog", label: "文章目录", presentation: "drawer", opener: "directory-trigger",
                    on_close: move |_| { layout.write().dismiss_top(shell); },
                    if joined {
                        div { "data-layout": "workspace-navigation",
                            AppNav { inline_search: placement.inline_search, in_drawer: true, consume_back: move |_| dismiss_top() }
                        }
                    }
                    {directory}
                }
            } else if placement.directory_open() {
                {directory}
            }
            // 快捷键监听整个页面（shortcuts.rs），输入框里的按键不算；阅读区
            // 仍可用 Tab 进入，读屏在这里读出快捷键说明。
            div {
                "data-layout": "reader-shortcut-scope",
                role: "region",
                aria_label: "文章阅读区",
                aria_describedby: "reader-shortcuts-help",
                tabindex: 0,
            p { id: "reader-shortcuts-help", "data-part": "help", class: "sr-only",
                "轻点正文可显示或隐藏工具栏，按 Tab 可显示工具栏并移动焦点。阅读页可用 J、K 或左右方向键切换未读文章，M 切换已读，F 切换收藏；在输入框里不生效。"
            }
            header { class: "reader-header", "data-layout": "reader-header",
                h1 { class: "reader-title", "data-slot": "reader-title", "{title}" }
            }
            if facade.positions_ready(entry_id) {
            div { class: "reader-meta-block", "data-layout": "reader-meta-block",
                p { class: "reader-meta", "data-slot": "reader-meta", "data-meta": "source",
                    span { "data-part": "label", "来源：" }
                    span { "data-part": "value", "{facade.source()}" }
                }
                if let Some(author) = facade.author() {
                    p { class: "reader-meta", "data-slot": "reader-meta", "data-meta": "author",
                    span { "data-part": "label", "作者：" }
                    span { "data-part": "value", "{author}" }
                }
                }
                p { class: "reader-meta", "data-slot": "reader-meta", "data-meta": "published",
                    span { "data-part": "label", "发布时间：" }
                    span { "data-part": "value", "{facade.published_at()}" }
                }
                if let Some(url) = facade.original_url() {
                    a {
                        "data-action": "open-original",
                        href: "{url}",
                        target: crate::bootstrap::external_link::TARGET,
                        rel: "noopener noreferrer",
                        Icon { name: "external", alternative: true }
                        span { "data-part": "text", "打开原文" }
                    }
                }
            }
            }
            StatusBanner {
                message: status.message.text.to_owned(),
                tone: status.message.tone.to_owned(),
                announce: true,
                visually_hidden: !status.visible(),
            }
            if status.show_content {
                div { class: "reader-body", "data-layout": "reader-body", "data-state": "{facade.body_state()}",
                    if let Some(html) = facade.body_html() {
                        div { class: "reader-html", "data-slot": "reader-body-html", dangerous_inner_html: "{html}" }
                    } else {
                        pre { "data-slot": "reader-body-text", "{facade.body_text()}" }
                    }
                }
                div { class: "reader-pagination reader-pagination--context inline-actions", "data-layout": "reader-pagination", "data-context": "feed",
                    if let Some(previous_feed_entry_id) = facade.target(ReaderTarget::PreviousInFeed) {
                        button {
                            class: "button inline-actions__item",
                            "data-variant": "secondary",
                            "data-nav": "previous-feed-entry",
                            onclick: move |_| { navigator.push(session.route(previous_feed_entry_id)); },
                            Icon { name: "chevron-left", alternative: true }
                        span { "data-part": "text", "上一篇同订阅文章" }
                        }
                    }
                    if let Some(next_feed_entry_id) = facade.target(ReaderTarget::NextInFeed) {
                        button {
                            class: "button inline-actions__item",
                            "data-variant": "secondary",
                            "data-nav": "next-feed-entry",
                            onclick: move |_| { navigator.push(session.route(next_feed_entry_id)); },
                            Icon { name: "chevron-right", alternative: true }
                        span { "data-part": "text", "下一篇同订阅文章" }
                        }
                    }
                }
            }
            }
        }
        // Keep viewport controls outside the themed article's containing block.
        if facade.error().is_none() {
            nav { class: "reader-bottom-bar", "data-layout": "reader-bottom-bar", "aria-label": "阅读快捷操作",
                button {
                    class: "reader-bottom-bar__button",
                    disabled: !facade.has_previous_entry_target(),
                    title: labels.previous_title,
                    "data-state": "{facade.previous_entry_state()}",
                    "data-nav": "previous-unread-entry",
                    onclick: move |_| {
                        on_action(ReaderAction::Navigate(ReaderTarget::PreviousUnread));
                    },
                    span { class: "reader-bottom-bar__icon", "data-slot": "reader-bottom-bar-icon", "data-part": "icon", aria_hidden: "true", Icon { wrapped: true, name: "chevron-left" } }
                    span { class: "reader-bottom-bar__label", "data-slot": "reader-bottom-bar-label", "data-part": "text",
                        "上一未读"
                        span { class: "reader-bottom-bar__shortcut", "data-slot": "reader-bottom-bar-shortcut", "data-part": "shortcut", "（K）" }
                    }
                }
                button {
                    class: "reader-bottom-bar__button",
                    disabled: !facade.can_write_flag(entry_id, ReaderFlag::Read),
                    aria_busy: facade.flag_write_pending(ReaderFlag::Read),
                    aria_pressed: facade.is_read(),
                    aria_label: ToolbarLabels::READ_NAME,
                    title: labels.read_title,
                    "data-state": "{facade.read_state()}",
                    "data-action": "mark-read",
                    onclick: move |_| {
                        on_action(ReaderAction::Toggle(ReaderFlag::Read));
                    },
                    span { class: "reader-bottom-bar__icon", "data-slot": "reader-bottom-bar-icon", "data-part": "icon", aria_hidden: "true", Icon { wrapped: true, name: read_icon } }
                    span { class: "reader-bottom-bar__label", "data-slot": "reader-bottom-bar-label", "data-part": "text",
                        "{labels.read}"
                        span { class: "reader-bottom-bar__shortcut", "data-slot": "reader-bottom-bar-shortcut", "data-part": "shortcut", "（M）" }
                    }
                }
                button {
                    class: "reader-bottom-bar__button",
                    disabled: !facade.can_write_flag(entry_id, ReaderFlag::Starred),
                    aria_busy: facade.flag_write_pending(ReaderFlag::Starred),
                    "data-state": "{facade.starred_state()}",
                    "data-action": "toggle-starred",
                    aria_pressed: facade.is_starred(),
                    onclick: move |_| {
                        on_action(ReaderAction::Toggle(ReaderFlag::Starred));
                    },
                    span { class: "reader-bottom-bar__icon", "data-slot": "reader-bottom-bar-icon", "data-part": "icon", aria_hidden: "true", Icon { wrapped: true, name: "star", filled: facade.is_starred() } }
                    span { class: "reader-bottom-bar__label", "data-slot": "reader-bottom-bar-label", "data-part": "text",
                        {ToolbarLabels::STAR}
                        span { class: "reader-bottom-bar__shortcut", "data-slot": "reader-bottom-bar-shortcut", "data-part": "shortcut", "（F）" }
                    }
                }
                button {
                    class: "reader-bottom-bar__button",
                    disabled: !facade.has_next_entry_target(),
                    title: labels.next_title,
                    "data-state": "{facade.next_entry_state()}",
                    "data-nav": "next-unread-entry",
                    onclick: move |_| {
                        on_action(ReaderAction::Navigate(ReaderTarget::NextUnread));
                    },
                    span { class: "reader-bottom-bar__icon", "data-slot": "reader-bottom-bar-icon", "data-part": "icon", aria_hidden: "true", Icon { wrapped: true, name: "chevron-right" } }
                    span { class: "reader-bottom-bar__label", "data-slot": "reader-bottom-bar-label", "data-part": "text",
                        "下一未读"
                        span { class: "reader-bottom-bar__shortcut", "data-slot": "reader-bottom-bar-shortcut", "data-part": "shortcut", "（J）" }
                    }
                }
            }
        }
        if let ImageViewerState::Open(image) = viewer() {
            image_viewer::ReaderImageViewer { image, on_close: move |_| { viewer.write().close(); } }
        }
    }
}

fn use_reader_page_workspace(
    entry_id: i64,
    state: Signal<state::ReaderPageState>,
    session: ReaderPageSession,
) -> impl Fn(ReaderAction) + Copy + 'static {
    let on_action = use_reader_actions(session);
    use_reactive_task(entry_id, move |_| {
        session.load();
    });
    // The read-only refresh, on every bump after the page opened (C4b item 2).
    let library_revision = use_context::<AppShellState>().library_revision();
    let opened_at = use_hook(|| library_revision);
    use_reactive_task(library_revision, move |revision| {
        if revision != opened_at {
            session.reread();
        }
    });

    let should_localize_assets = state.with(|snapshot| {
        snapshot
            .load(entry_id)
            .should_localize(snapshot.body_html.is_some(), snapshot.asset_localization_requested)
    });

    use_reactive_side_effect(
        (entry_id, should_localize_assets),
        move |(_, should_localize_assets)| {
            if should_localize_assets {
                dispatch_reader_page_intent(
                    state,
                    intent::ReaderPageIntent::SetAssetLocalizationRequested,
                );
                session.localize_entry_assets();
            }
        },
    );

    on_action
}
