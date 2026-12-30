use std::{cell::RefCell, rc::Rc, sync::Arc};

mod browser_interactions;
mod bulk;
mod cards;
mod controls;
#[cfg(test)]
mod directory_tests;
mod facade;
#[cfg(test)]
mod filter_feedback;
use rssr_presentation::article_list::groups;
pub(crate) mod intent;
mod presenter;
mod pull_refresh;
pub(crate) mod reducer;
#[cfg(test)]
mod request_lifecycle;
mod session;
pub(crate) mod state;
#[cfg(test)]
mod write_lifecycle;

use dioxus::prelude::*;
use rssr_presentation::{
    article_list::{EmptyEntriesReason, FilterFeedback, labels, query_title},
    navigation::back::ListOverlay,
};

use self::cards::render_entry_card_at;
use self::controls::{render_entry_controls, render_entry_pagination_controls};
use self::{
    facade::EntriesPageFacade,
    presenter::{EntriesDirectoryCache, EntriesPagePresenter},
    session::use_entries_page_session,
};
use super::{
    clock::{current_time_utc, use_sampled_clock},
    directory,
};
use crate::{
    app::AppNav,
    components::status_banner::StatusBanner,
    hooks::use_mobile_back_navigation::use_mobile_back_navigation,
    router::AppRoute,
    ui::{AppShellState, use_reactive_side_effect, use_reactive_task, use_startup_route_bus},
};

#[component]
pub fn StartupPage() -> Element {
    let navigator = use_navigator();
    let status = use_signal(|| "正在准备你的阅读入口…".to_string());
    let status_tone = use_signal(|| "info".to_string());

    use_startup_route_bus(navigator, status, status_tone);

    rsx! {
        section { "data-page": "entries", "data-startup": "true",
            AppNav {}
            h1 { "data-slot": "page-title", "文章" }
            StatusBanner { message: status(), tone: status_tone(), announce: true }
        }
    }
}

#[component]
pub fn EntriesPage() -> Element {
    entries_page_content(None)
}

#[component]
pub fn FeedEntriesPage(feed_id: i64) -> Element {
    entries_page_content(Some(feed_id))
}

fn entries_page_content(feed_id: Option<i64>) -> Element {
    let ui = use_context::<AppShellState>();
    let (facade, filters) = use_entries_page_workspace(feed_id, ui);
    let directory_state = use_signal(directory::DirectoryState::default);
    let (mut layout, mount_layout) = crate::ui::page_layout::use_page_layout();
    let placement = layout();
    let has_directory = !facade.group_nav_items().is_empty();
    // A partial query can have no matches, including during composition.
    // Its editor belongs to the open drawer, not to the result set.
    let hosts_drawer = has_directory || placement.joined;
    let drawer = placement.drawer_open() && hosts_drawer;
    crate::ui::use_reactive_side_effect(hosts_drawer, move |available| {
        if !available && layout.peek().drawer_open() {
            layout.write().dismiss_drawer();
        }
    });
    let joined = drawer && placement.joined;
    let source_filter_open = use_signal(|| false);
    // The only way a directory can open above an active filter is when the
    // latter is inline. Defer a new modal placement until the drawer closes.
    let filter_layout = if drawer && source_filter_open() {
        placement.filters.as_inline()
    } else {
        placement.filters
    };
    let exit_hint = use_mobile_back_navigation(move || {
        let mut source = source_filter_open;
        let mut panel = layout;
        let drawer = panel.peek().drawer_open();
        let top = ListOverlay::top(*source.peek() && !drawer, drawer);
        match top {
            Some(ListOverlay::SourceFilter) => source.set(false),
            Some(ListOverlay::Directory) => {
                panel.write().dismiss_top(ui);
            }
            None => return false,
        }
        true
    });
    directory::use_directory_store(directory_state, None);
    let controls = render_entry_controls(
        &facade,
        filters.summary.as_deref(),
        source_filter_open,
        filter_layout,
        placement.directory_open(),
        use_callback(move |_| layout.write().set_open(true)),
    );
    let pagination = render_entry_pagination_controls(&facade);
    let rail = rsx! {
        directory::DirectoryRail { model: facade.directory_model(), grouping_mode: facade.grouping_mode(), modal: drawer,
            on_close: move |_| layout.write().set_open(false)
        }
    };

    rsx! {
        section {
            onmounted: move |_| mount_layout.call(()),
            "data-page": "entries",
            "data-entry-scope": if feed_id.is_some() { "feed" } else { "all" },
            "data-position-key": facade.position_key(),
            "data-position-page": "{facade.current_page()}",
            "data-position-ready": if facade.positions_ready() { "true" } else { "false" },
            "data-has-selection": facade.selected_count() > 0,
            "data-selection-mode": facade.selection_mode(),
            "data-source-open": source_filter_open() && !facade.source_filter_options().is_empty(),
            "data-filter-placement": if filter_layout.unified() { filter_layout.presentation() } else { "split" },
            "data-filter-open": source_filter_open(),
            "data-directory-collapsed": placement.collapsed(),
            "data-mobile-directory-open": drawer,
            "data-directory-open": drawer || (placement.directory_open() && has_directory),
            "data-directory-placement": placement.placement(),
            "data-navigation": if placement.joined { "joined" } else { "separate" },
            directory::DirectoryBridge {
                model: facade.directory_model(),
                context_key: facade.position_key(),
                on_page: {
                    let session = facade.session();
                    move |page| session.dispatch(intent::EntriesPageIntent::SetCurrentPage(page))
                },
            }
            if !joined { AppNav { inline_search: placement.inline_search } }
            if feed_id.is_none() { pull_refresh::PullRefresh {} }
            div { "data-layout": "entries-layout",
                div { "data-layout": "entries-main",
                    { controls }
                    if feed_id.is_some() {
                        div { "data-layout": "entries-page-backlink",
                            Link {
                                class: "button",
                                "data-variant": "secondary",
                                "data-nav": "entries",
                                to: AppRoute::EntriesPage {},
                                crate::components::icon::Icon { name: "chevron-left", alternative: true }
                                span { "data-part": "text", "返回全部文章" }
                            }
                        }
                    }
                    StatusBanner {
                        message: facade.status_message().to_string(),
                        tone: facade.status_tone().to_string(),
                        announce: true,
                        visually_hidden: labels::announcement_only(facade.entries_loaded(), facade.status_tone()),
                    }
                    if facade.entries_is_empty() {
                        if facade.entries_loaded() {
                            div { "data-layout": "entries-page-state", "data-state": "empty",
                                StatusBanner {
                                    message: filters.empty_reason.message().to_string(),
                                    tone: "info".to_string()
                                }
                                if filters.summary.is_some() {
                                    button {
                                        class: "button", "data-variant": "secondary",
                                        "data-action": "clear-entry-filters", r#type: "button",
                                        onclick: {
                                            let facade = facade.clone();
                                            move |_| {
                                                facade.clear_filters();
                                                browser_interactions::focus_filter_control();
                                            }
                                        },
                                        crate::components::icon::Icon { name: "close", alternative: true }
                                        span { "data-part": "text", "清除筛选" }
                                    }
                                }
                            }
                        }
                    } else if facade.visible_entries_is_empty() {
                        div { "data-layout": "entries-page-state", "data-state": "archived",
                            StatusBanner {
                                message: EmptyEntriesReason::Archived.message().to_string(),
                                tone: "info".to_string()
                            }
                        }
                    } else {
                        div {
                            "data-layout": "entry-groups",
                            "data-state": "populated",
                            "data-grouping-mode": if facade.grouping_mode() == state::EntryGroupingMode::Time { "time" } else { "source" },
                            if facade.grouping_mode() == state::EntryGroupingMode::Time {
                                for month in facade.time_grouped_entries() {
                                    section { key: "{month.anchor_id}", id: "{month.anchor_id}", "data-layout": "entry-group", "data-grouping-mode": "time", "data-group-level": "month",
                                        div { "data-layout": "entry-group-header", "data-group-level": "primary",
                                            h2 { "data-slot": "entry-group-title", "{month.title}" }
                                            { group_count(month.article_count()) }
                                        }
                                        for date_group in &month.dates {
                                            section { key: "{date_group.anchor_id}", id: "{date_group.anchor_id}", "data-layout": "entry-date-group", "data-grouping-mode": "time",
                                                "data-entry-scroll-anchor": "{date_group.anchor_id}",
                                                "data-entry-scroll-group-anchor": "{month.anchor_id}",
                                                div { "data-layout": "entry-group-header", "data-group-level": "date",
                                                    h3 { "data-slot": "entry-group-title", "{date_group.title}" }
                                                    { group_count(date_group.article_count()) }
                                                }
                                                for source in &date_group.sources {
                                                    section { key: "{source.anchor_id}", id: "{source.anchor_id}", "data-layout": "entry-source-group", "data-grouping-mode": "time",
                                                        div { "data-layout": "entry-group-header", "data-group-level": "source",
                                                            h4 { "data-slot": "entry-group-title", "{source.title}" }
                                                            { group_count(source.article_count()) }
                                                        }
                                                        ul { "data-layout": "entry-list", "data-state": "populated",
                                                            for (position , card) in source.entry_cards.iter().copied().enumerate() {
                                                                { render_entry_card_at(&facade, card, position, source.entry_cards.len()) }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else {
                                for group in facade.source_grouped_entries() {
                                    section { key: "{group.anchor_id}", id: "{group.anchor_id}", "data-layout": "entry-group", "data-grouping-mode": "source", "data-group-level": "source",
                                        div { "data-layout": "entry-group-header", "data-group-level": "primary",
                                            h2 { "data-slot": "entry-group-title", "{group.title}" }
                                            { group_count(group.article_count()) }
                                        }
                                        for month in &group.months {
                                            section { key: "{month.anchor_id}", id: "{month.anchor_id}", "data-layout": "entry-date-group", "data-grouping-mode": "source",
                                                "data-entry-scroll-anchor": "{month.anchor_id}",
                                                "data-entry-scroll-group-anchor": "{group.anchor_id}",
                                                div { "data-layout": "entry-group-header", "data-group-level": "date",
                                                    h3 { "data-slot": "entry-group-title", "{month.title}" }
                                                    { group_count(month.article_count()) }
                                                }
                                                ul { "data-layout": "entry-list", "data-state": "populated",
                                                    for (position , card) in month.entry_cards.iter().copied().enumerate() {
                                                        { render_entry_card_at(&facade, card, position, month.entry_cards.len()) }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if has_directory || drawer {
                    if drawer {
                        crate::components::dialog::Dialog {
                            id: "directory-dialog", label: "文章目录", presentation: "drawer", opener: "directory-trigger",
                            on_close: move |_| { layout.write().dismiss_top(ui); },
                            if joined {
                                div { "data-layout": "workspace-navigation",
                                    AppNav { inline_search: placement.inline_search, in_drawer: true }
                                }
                            }
                            {rail}
                        }
                    } else { {rail} }
                }
            }
        }
        { pagination }
        // Android 首页按一次返回后的提示（use_mobile_back_navigation）；与翻页条一样放在页面
        // 面板之外。
        if exit_hint() {
            p { "data-layout": "exit-hint", role: "status", "再按一次返回键退出" }
        }
    }
}

fn group_count(count: usize) -> Element {
    rsx! { p { "data-slot": "entry-group-meta",
        {crate::components::entry_filters::render_count(labels::CountLabel::group(count))}
    } }
}

fn use_entries_page_workspace(
    feed_id: Option<i64>,
    ui: AppShellState,
) -> (EntriesPageFacade, FilterFeedback) {
    let session = use_entries_page_session(feed_id);
    let state_snapshot = Arc::new(session.snapshot());
    // memo 链：先把状态收窄成 presenter 真正依赖的投影，再由它推导 presenter。
    //
    // 信号订阅粒度是「整个信号」，所以第一个 memo 每次状态变化都会重算——但它很便宜
    // （只做 Arc 指针拷贝与少量标量）。关键在于它的值没变时，第二个 memo 不会重算，
    // 于是 `SetStatus`（每次切换已读/收藏都会发一条）、`ToggleSelected` 这类与分组
    // 无关的 intent 不再重建两棵分组树。
    let presenter_input =
        use_memo(move || session.with_state(|state| presenter::from_state(state, feed_id)));
    let directory_cache = use_hook(|| Rc::new(RefCell::new(EntriesDirectoryCache::default())));
    let projection = use_memo(move || {
        let (list, sources) = presenter_input.cloned().split_sources();
        let page = EntriesPagePresenter::project(&list, &mut directory_cache.borrow_mut());
        (Arc::new(page), sources)
    });
    // The page's read-only refresh follows the shell's (C4b item 2).
    let library_revision = ui.library_revision();
    let query_search = query_title(ui.entry_search());
    let entries_ready = state_snapshot.preferences_load.can_load_entries();
    let reload_revision = state_snapshot.reload_revision;
    let requery_revision = state_snapshot.requery_revision;
    // 归档分界的“现在”只在挂载、手动刷新完成与查询条件变化时采样；状态提示、查询结果这类
    // 普通重渲染不读时钟，否则 `EntryQuery` 每跨一秒就变化并重发查询（审计 A4）。
    let query_now = use_sampled_clock(
        state_snapshot.query_clock_trigger(feed_id, query_search.clone(), library_revision),
        current_time_utc,
    );
    let entry_query = state_snapshot.entry_query(feed_id, query_search.clone(), query_now);
    let filters = FilterFeedback::from_query(
        &entry_query,
        &state_snapshot.feeds,
        state_snapshot.browsing.selected_feed_urls.len(),
        state_snapshot.archived_count,
    );

    let selected_urls = Arc::new(state_snapshot.browsing.selected_feed_urls.clone());
    use_reactive_side_effect(
        (
            feed_id,
            query_search.clone(),
            state_snapshot.browsing.show_archived,
            state_snapshot.browsing.read_filter,
            state_snapshot.browsing.starred_filter,
            selected_urls.clone(),
        ),
        move |_| {
            session.dispatch(intent::EntriesPageIntent::CancelBulk);
        },
    );
    let (presenter, sources) = projection.cloned();
    let facade =
        EntriesPageFacade::new(ui, session, state_snapshot, presenter, sources, selected_urls);
    let mut previous_search = use_signal(|| (feed_id, query_search.clone()));
    use_reactive_side_effect((feed_id, query_search), move |next| {
        // 首次挂载不是筛选切换；异步加载可能先完成，不能随后把恢复页码重置为 1。
        if *previous_search.peek() != next {
            previous_search.set(next);
            session.dispatch(intent::EntriesPageIntent::SearchScopeChanged);
        }
    });

    use_reactive_task((feed_id, library_revision), move |_| session.bootstrap_or_reread());
    // Once per opened subscription, not per refresh.
    use_reactive_task(feed_id, move |feed_id| {
        if let Some(feed_id) = feed_id {
            session.remember_opened_feed(feed_id);
        }
    });

    use_reactive_task(
        (feed_id, entries_ready, entry_query, library_revision, reload_revision, requery_revision),
        move |(_, entries_ready, entry_query, _, _, _)| {
            if entries_ready {
                session.load_entries_query(entry_query);
            }
        },
    );

    (facade, filters)
}
