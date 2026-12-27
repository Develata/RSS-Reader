use super::{facade::EntriesPageFacade, intent::EntriesPageIntent, state::EntryGroupingMode};
use crate::components::status_banner::StatusBanner;
use crate::components::{
    entry_filters::{EntryFilters, render_count},
    icon::Icon,
};
use dioxus::prelude::*;
use rssr_presentation::article_list::labels;

pub(super) fn render_entry_controls(
    facade: &EntriesPageFacade,
    filter_summary: Option<&str>,
    mut source_filter_open: Signal<bool>,
    filters: crate::ui::page_layout::Filters,
    directory_open: bool,
    on_open_directory: EventHandler,
) -> Element {
    let session = facade.session();
    let read = facade.clone();
    let starred = facade.clone();
    let sources = facade.clone();
    let source_mode = facade.clone();
    let time_mode = facade.clone();
    let archive = facade.clone();
    let clear = facade.clone();
    let unified = filters.unified();
    let options = rsx! {
        div { class: "entries-view-options-body", "data-layout": "entry-view-options-body",
            label { input { r#type: "checkbox", "data-action": "toggle-archived", checked: facade.show_archived(), onchange: move |event| archive.set_show_archived(event.checked()) } span { "data-part": "label", "显示已归档文章" } }
            button { class: "button", "data-variant": "secondary", "data-action": "clear-entry-filters", onclick: move |_| {
                clear.clear_filters();
                if unified { source_filter_open.set(false); }
            }, Icon { name: "close", alternative: true } span { "data-part": "text", "清除筛选" } }
        }
    };
    let (options, panel_options) = filters.place(options);
    let count_label =
        labels::CountLabel::list(facade.selected_count(), facade.visible_entries_len());
    rsx! {
        div { class: "entries-toolbar", "data-layout": "entries-toolbar",
            div { class: "entries-toolbar-title", "data-layout": "entries-toolbar-title",
                button { class: "entry-select-hit entry-select-all", role: "checkbox", aria_checked: facade.page_selection_state(), aria_label: "选择当前页", title: "选择当前页", disabled: facade.visible_entries_is_empty() || facade.bulk_busy(),
                    "data-action": "select-current-page", onclick: move |_| session.dispatch(EntriesPageIntent::TogglePageSelection),
                    span { class: "entry-select-box", "data-part": "icon", "data-checked": facade.page_selection_state(), aria_hidden: "true" }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "选择当前页" }
                }
                button {
                    r#type: "button", class: "button", "data-action": "toggle-entry-selection",
                    disabled: facade.bulk_busy() || (!facade.selection_mode() && facade.visible_entries_is_empty()),
                    aria_pressed: facade.selection_mode(), aria_label: "选择文章",
                    onclick: move |_| session.dispatch(EntriesPageIntent::ToggleSelectionMode),
                    Icon { name: "check" }
                    span { "data-part": "text", if facade.selection_mode() { "退出选择" } else { "选择" } }
                }
                h1 { "data-slot": "page-title", "文章" }
                span { class: "entries-count", "data-slot": "entry-count", aria_live: "polite", title: "{count_label}",
                    span { "data-slot": if facade.selected_count() > 0 { "entry-selected-count" } else { "entry-visible-count" },
                        {render_count(count_label)}
                    }
                }
            }
            EntryFilters {
                source_filter_open, filters,
                options: panel_options,
                read_filter: facade.read_filter(), starred_filter: facade.starred_filter(),
                available_sources: facade.source_filter_options().to_vec(), selected_feed_urls: facade.selected_feed_urls().to_vec(),
                on_toggle_read_filter: move |option| read.toggle_read_filter(option),
                on_toggle_starred_filter: move |option| starred.toggle_starred_filter(option),
                on_change_selected_feed_urls: move |value| sources.set_selected_feed_urls(value),
            }
            div { class: "entry-group-toggle", "data-layout": "entry-group-toggle", role: "group", aria_label: "文章分组方式",
                button { aria_pressed: facade.grouping_mode() == EntryGroupingMode::Source, "data-action": "group-by-source", onclick: move |_| source_mode.set_grouping_mode(EntryGroupingMode::Source), Icon { name: "directory", alternative: true } span { "data-part": "text", "来源" } }
                button { aria_pressed: facade.grouping_mode() == EntryGroupingMode::Time, "data-action": "group-by-time", onclick: move |_| time_mode.set_grouping_mode(EntryGroupingMode::Time), Icon { name: "calendar", alternative: true } span { "data-part": "text", "时间" } }
            }
            div { class: "entries-toolbar-actions", "data-layout": "entries-toolbar-actions",
                { super::bulk::render_bulk_controls(facade) }
                if !unified {
                  details { class: "entries-view-options", "data-layout": "entry-view-options",
                    onmounted: move |_| super::browser_interactions::bind_view_options(),
                    summary { class: "workspace-icon-button", "data-action": "toggle-entry-options", title: "列表选项", aria_label: "列表选项",
                        Icon { name: "more" }
                        span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "列表选项" }
                    }
                    {options}
                  }
                }
                button { id: "directory-trigger", class: "directory-open-button workspace-icon-button", "data-action": "open-directory", title: "打开目录", aria_label: "打开目录", aria_controls: "reading-directory", aria_expanded: directory_open, disabled: facade.group_nav_items().is_empty(),
                    onclick: move |_| on_open_directory.call(()), Icon { name: "directory" }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "打开目录" }
                }
            }
        }
        if facade.entries_truncated() {
            StatusBanner { message: facade.truncated_entries_message(), tone: "info".to_string() }
        }
        if facade.archived_entry_count() > 0 && !facade.show_archived() {
            p { class: "entry-archive-summary", "data-slot": "entry-archive-summary",
                {render_count(labels::CountLabel::archived(facade.archived_entry_count()))}
            }
        }
        if let Some(summary) = filter_summary {
            p { class: "entry-filter-summary", "data-layout": "entry-filter-summary", span { "data-slot": "entry-filter-summary-text", "{summary}" } }
        }
    }
}

pub(super) fn render_entry_pagination_controls(facade: &EntriesPageFacade) -> Element {
    if facade.total_pages() <= 1 {
        return rsx! {};
    }

    let previous_facade = facade.clone();
    let next_facade = facade.clone();

    rsx! {
        nav { "data-layout": "entry-pagination", "aria-label": "文章分页",
            div { class: "sr-only", "data-layout": "entry-pagination-summary",
                {labels::page_summary(facade.page_start(), facade.page_end(), facade.visible_entries_len())}
            }
            div { "data-layout": "entry-pagination-actions",
                button {
                    class: "button",
                    "data-variant": "secondary",
                    "data-action": "entry-page-previous",
                    aria_label: "上一页", title: "上一页",
                    disabled: !facade.can_go_previous_page(),
                    onclick: move |_| previous_facade.go_to_previous_page(),
                    span { "data-part": "icon", aria_hidden: "true", "‹" }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "上一页" }
                }
                span { "data-slot": "entry-pagination-status",
                    span { "data-slot": "entry-page-number", "{facade.current_page()} " }
                    "/"
                    span { "data-slot": "entry-page-count", " {facade.total_pages()}" }
                }
                button {
                    class: "button",
                    "data-variant": "secondary",
                    "data-action": "entry-page-next",
                    aria_label: "下一页", title: "下一页",
                    disabled: !facade.can_go_next_page(),
                    onclick: move |_| next_facade.go_to_next_page(),
                    span { "data-part": "icon", aria_hidden: "true", "›" }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "下一页" }
                }
            }
        }
    }
}
