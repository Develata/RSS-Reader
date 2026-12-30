use super::{dialog::Dialog, icon::Icon};
use crate::ui::page_layout::Filters;
use dioxus::prelude::*;
use rssr_domain::{FeedSummary, ReadFilter, StarredFilter};
use std::{collections::BTreeSet, sync::Arc};

use rssr_presentation::article_list::{Selection, SourceFilterDraft, labels};

pub(crate) fn render_count(count: labels::CountLabel) -> Element {
    rsx! {
        if !count.prefix.is_empty() { span { "data-part": "label", "{count.prefix}" } }
        span { "data-part": "value", "{count.value}" }
        if !count.suffix.is_empty() { span { "data-part": "unit", "{count.suffix}" } }
    }
}

#[component]
pub fn EntryFilters(
    source_filter_open: Signal<bool>,
    filters: Filters,
    options: Element,
    read_filter: ReadFilter,
    starred_filter: StarredFilter,
    available_sources: Arc<Vec<FeedSummary>>,
    selected_feed_urls: Arc<Vec<String>>,
    on_toggle_read_filter: EventHandler<ReadFilter>,
    on_toggle_starred_filter: EventHandler<StarredFilter>,
    on_change_selected_feed_urls: EventHandler<Vec<String>>,
) -> Element {
    // Move each button into exactly one group. Both locations use the same
    // read/starred state and callbacks, independent of the source draft.
    let unread = rsx! {
        FilterButton { icon: "circle", label: "仅未读", action: "filter-unread", active: read_filter == ReadFilter::UnreadOnly,
            onclick: move |_| on_toggle_read_filter.call(ReadFilter::UnreadOnly) }
    };
    let starred = rsx! {
        FilterButton { icon: "star", filled: true, label: "仅收藏", action: "filter-starred", active: starred_filter == StarredFilter::StarredOnly,
            onclick: move |_| on_toggle_starred_filter.call(StarredFilter::StarredOnly) }
    };
    let (unread, starred, quick) = if filters.quick {
        let quick = rsx! {
            div { class: "entry-status-filters", "data-layout": "entry-quick-filters", role: "group", aria_label: "快捷筛选",
                {unread}
                {starred}
            }
        };
        (rsx! {}, rsx! {}, quick)
    } else {
        (unread, starred, rsx! {})
    };
    let status = rsx! {
        div { class: "entry-status-filters", "data-layout": "entry-status-filters", role: "group", aria_label: "文章状态筛选",
            FilterButton { icon: "check", label: "仅已读", action: "filter-read", active: read_filter == ReadFilter::ReadOnly,
                onclick: move |_| on_toggle_read_filter.call(ReadFilter::ReadOnly) }
            {unread}
            FilterButton { icon: "star", label: "仅未收藏", action: "filter-unstarred", active: starred_filter == StarredFilter::UnstarredOnly,
                onclick: move |_| on_toggle_starred_filter.call(StarredFilter::UnstarredOnly) }
            {starred}
        }
    };
    let (status, panel_status) = filters.place(status);
    rsx! {
        div { "data-layout": "entry-filters",
            SourceChooser {
                open: source_filter_open, filters, available_sources, selected_feed_urls,
                on_apply: on_change_selected_feed_urls, options,
                status: panel_status,
            }
            {status}
            {quick}
        }
    }
}

#[component]
fn FilterButton(
    action: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    #[props(default)] filled: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    rsx! { button { r#type: "button", class: "workspace-icon-button filter-icon", "data-action": action, title: label, aria_label: label, aria_pressed: active,
    onclick, Icon { name: icon, filled } span { class: "filter-label", "data-part": "text", aria_hidden: "true", "{label}" } } }
}

// Build the editable set only at draft boundaries. Closed filters and search
// keystrokes share the immutable feed snapshot with the page.
fn source_urls(sources: &[FeedSummary]) -> BTreeSet<String> {
    sources.iter().map(|source| source.url.clone()).collect()
}

#[component]
fn SourceChooser(
    mut open: Signal<bool>,
    filters: Filters,
    options: Element,
    status: Element,
    available_sources: Arc<Vec<FeedSummary>>,
    selected_feed_urls: Arc<Vec<String>>,
    on_apply: EventHandler<Vec<String>>,
) -> Element {
    let unified = filters.unified();
    let has_sources = !available_sources.is_empty();
    let title = if unified { "筛选文章" } else { "筛选来源" };
    let close_label = if unified { "关闭筛选" } else { "关闭来源筛选" };
    let mut draft = use_signal(SourceFilterDraft::default);
    crate::ui::use_reactive_side_effect(available_sources.clone(), move |sources| {
        if *open.peek() {
            draft.write().reconcile(source_urls(&sources));
        }
    });
    crate::ui::use_reactive_side_effect(unified || has_sources, move |available| {
        if !available && *open.peek() {
            open.set(false);
        }
    });
    // Closing via platform Back does not go through a button.
    crate::ui::use_reactive_side_effect(open(), move |visible| {
        if !visible {
            draft.write().clear();
        }
    });
    let caption = labels::source_caption(selected_feed_urls.len());
    let selection = draft.read().selection();
    let all_selected = selection == Selection::All;
    let open_sources = available_sources.clone();
    let applied_urls = selected_feed_urls.clone();
    let apply_sources = available_sources.clone();
    let selected_count = draft.read().selected_count();
    crate::ui::use_reactive_side_effect(
        (open(), selection, selected_count),
        move |(open, selection, _)| {
            if open {
                // `indeterminate` is a DOM property, not an HTML attribute. Rust
                // owns the selection; this adapter only projects its mixed state.
                let mixed = selection == Selection::Partial;
                let _ = document::eval(&format!(
                    "const checkbox = document.getElementById('source-filter-all'); if (checkbox) checkbox.indeterminate = {mixed};"
                ));
            }
        },
    );
    rsx! {
        if unified || has_sources {
            button { id: "source-filter-trigger", r#type: "button", class: "source-filter-trigger", aria_haspopup: if filters.is_inline() { "false" } else { "dialog" }, aria_expanded: open(),
                aria_label: if unified { title.to_owned() } else { labels::source_filter_name(&caption) },
                title, "data-active": !selected_feed_urls.is_empty(),
                "data-action": if unified { "toggle-entry-filters" } else { "open-source-filter" },
                onclick: move |_| {
                    if open() {
                        open.set(false);
                    } else {
                        draft.set(SourceFilterDraft::begin(source_urls(&open_sources), &applied_urls));
                        open.set(true);
                    }
                },
                span { "data-part": "text", "data-slot": "source-caption",
                    if unified { "筛选" }
                    else if let Some(parts) = labels::CountLabel::sources(selected_feed_urls.len()) {
                        {render_count(parts)}
                    } else { "{caption}" }
                }
                Icon { name: "chevron-down" }
            }
        }
        if open() && (unified || has_sources) {
            Dialog { id: "source-filter-dialog", label: title, presentation: filters.presentation(), anchor: Some("source-filter-trigger"), on_close: move |_| { open.set(false); },
                div { class: "workspace-dialog-heading", "data-layout": "dialog-heading",
                    h2 { "data-slot": "dialog-title", "{title}" }
                    button { class: "workspace-icon-button", "data-action": "close-source-filter", aria_label: close_label, onclick: move |_| { open.set(false); }, Icon { name: "close" } span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "{close_label}" } }
                }
                if unified {
                    div { "data-layout": "entry-filter-panel",
                        {status}
                        {options}
                    }
                }
                if has_sources {
                    input { class: "text-input", r#type: "search", "data-field": "source-search", aria_label: "搜索来源", placeholder: "搜索来源", value: draft.read().search().to_owned(), oninput: move |event| draft.write().set_search(event.value()) }
                    label { class: "source-choice source-choice-all",
                        input { id: "source-filter-all", "data-action": "toggle-all-sources", r#type: "checkbox", checked: all_selected,
                            aria_checked: selection.aria_checked(),
                            aria_label: "全部来源", onchange: move |_| draft.write().toggle_all() }
                        span { "data-part": "label", "全部来源" } small { "data-slot": "source-selection-count", {render_count(labels::CountLabel::selected(selected_count))} }
                    }
                    div { class: "source-choices", "data-layout": "source-choices",
                        for (index, source) in available_sources.iter().enumerate().filter(|(_, feed)| draft.read().matches(&feed.title, &feed.url)) {
                            { let FeedSummary {id, title, unread_count: unread, ..} = source;
                              let checked = draft.read().is_selected(&source.url);
                              let rows = available_sources.clone();
                              rsx! { label { key: "{id}", class: "source-choice", "data-layout": "entry-filters-source-chip",
                                input { r#type: "checkbox", checked, aria_label: "{title}", aria_describedby: "source-unread-{id}", "data-field": "entry-source-filter", "data-action": "toggle-source", onchange: move |event| draft.write().set_selected(&rows[index].url, event.checked()) }
                                span { "data-slot": "source-title", "data-part": "label", "{title}" }
                                small { id: "source-unread-{id}", "data-slot": "entry-filters-source-unread-count", aria_label: labels::unread_description(*unread), "·" span { "data-part": "value", " {unread}" } }
                              } }
                            }
                        }
                    }
                    div { class: "workspace-dialog-actions", "data-layout": "dialog-actions", "data-slot": "source-filter-actions",
                        button { class: "button", "data-variant": "secondary", "data-action": "cancel-source-filter", onclick: move |_| { open.set(false); }, Icon { name: "close", alternative: true } span { "data-part": "text", "取消" } }
                        button { class: "button", disabled: selected_count == 0, "data-action": "apply-source-filter", onclick: move |_| {
                            let value = {
                                let mut draft = draft.write();
                                draft.reconcile(source_urls(&apply_sources));
                                draft.apply_value()
                            };
                            if let Some(value) = value {
                                on_apply.call(value); open.set(false);
                            }
                        }, Icon { name: "check", alternative: true } span { "data-part": "text", "应用" } }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
