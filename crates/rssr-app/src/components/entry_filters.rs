use super::{dialog::Dialog, icon::Icon};
use dioxus::prelude::*;
use rssr_domain::{ReadFilter, StarredFilter};
use std::collections::BTreeSet;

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
    read_filter: ReadFilter,
    starred_filter: StarredFilter,
    available_sources: Vec<(i64, String, String, u64)>,
    selected_feed_urls: Vec<String>,
    on_toggle_read_filter: EventHandler<ReadFilter>,
    on_toggle_starred_filter: EventHandler<StarredFilter>,
    on_change_selected_feed_urls: EventHandler<Vec<String>>,
) -> Element {
    rsx! {
        div { "data-layout": "entry-filters",
            if !available_sources.is_empty() {
                SourceChooser { open: source_filter_open, available_sources, selected_feed_urls, on_apply: on_change_selected_feed_urls }
            }
            div { class: "entry-status-filters", "data-layout": "entry-status-filters", role: "group", aria_label: "文章状态筛选",
                FilterButton { icon: "check", label: "仅已读", action: "filter-read", active: read_filter == ReadFilter::ReadOnly,
                    onclick: move |_| on_toggle_read_filter.call(ReadFilter::ReadOnly) }
                FilterButton { icon: "circle", label: "仅未读", action: "filter-unread", active: read_filter == ReadFilter::UnreadOnly,
                    onclick: move |_| on_toggle_read_filter.call(ReadFilter::UnreadOnly) }
                FilterButton { icon: "star", label: "仅未收藏", action: "filter-unstarred", active: starred_filter == StarredFilter::UnstarredOnly,
                    onclick: move |_| on_toggle_starred_filter.call(StarredFilter::UnstarredOnly) }
                FilterButton { icon: "star", filled: true, label: "仅收藏", action: "filter-starred", active: starred_filter == StarredFilter::StarredOnly,
                    onclick: move |_| on_toggle_starred_filter.call(StarredFilter::StarredOnly) }
            }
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

#[component]
fn SourceChooser(
    mut open: Signal<bool>,
    available_sources: Vec<(i64, String, String, u64)>,
    selected_feed_urls: Vec<String>,
    on_apply: EventHandler<Vec<String>>,
) -> Element {
    let mut draft = use_signal(SourceFilterDraft::default);
    let all_urls =
        available_sources.iter().map(|(_, _, url, _)| url.clone()).collect::<BTreeSet<_>>();
    crate::ui::use_reactive_side_effect(all_urls.clone(), move |urls| {
        if *open.peek() {
            draft.write().reconcile(urls);
        }
    });
    let caption = labels::source_caption(selected_feed_urls.len());
    let selection = draft.read().selection();
    let all_selected = selection == Selection::All;
    let open_urls = all_urls.clone();
    let applied_urls = selected_feed_urls.clone();
    let apply_urls = all_urls.clone();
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
        button { id: "source-filter-trigger", r#type: "button", class: "source-filter-trigger", aria_haspopup: "dialog", aria_expanded: open(),
            aria_label: labels::source_filter_name(&caption),
            title: "筛选来源", "data-active": !selected_feed_urls.is_empty(), "data-action": "open-source-filter",
            onclick: move |_| { draft.set(SourceFilterDraft::begin(open_urls.clone(), &applied_urls)); open.set(true); },
            span { "data-part": "text", "data-slot": "source-caption",
                if let Some(parts) = labels::CountLabel::sources(selected_feed_urls.len()) {
                    {render_count(parts)}
                } else { "{caption}" }
            }
            Icon { name: "chevron-down" }
        }
        if open() {
            Dialog { id: "source-filter-dialog", label: "筛选来源", presentation: "popover", anchor: Some("source-filter-trigger"), on_close: move |_| { draft.write().clear(); open.set(false); },
                div { class: "workspace-dialog-heading", "data-layout": "dialog-heading",
                    h2 { "data-slot": "dialog-title", "筛选来源" }
                    button { class: "workspace-icon-button", "data-action": "close-source-filter", aria_label: "关闭来源筛选", onclick: move |_| { draft.write().clear(); open.set(false); }, Icon { name: "close" } span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "关闭来源筛选" } }
                }
                input { class: "text-input", r#type: "search", "data-field": "source-search", aria_label: "搜索来源", placeholder: "搜索来源", value: draft.read().search().to_owned(), oninput: move |event| draft.write().set_search(event.value()) }
                label { class: "source-choice source-choice-all",
                    input { id: "source-filter-all", "data-action": "toggle-all-sources", r#type: "checkbox", checked: all_selected,
                        aria_checked: selection.aria_checked(),
                        aria_label: "全部来源", onchange: move |_| draft.write().toggle_all() }
                    span { "data-part": "label", "全部来源" } small { "data-slot": "source-selection-count", {render_count(labels::CountLabel::selected(selected_count))} }
                }
                div { class: "source-choices", "data-layout": "source-choices",
                    for (id, title, url, unread) in available_sources.iter().filter(|(_, title, url, _)| draft.read().matches(title, url)) {
                        { let url = url.clone(); let checked = draft.read().is_selected(&url);
                          rsx! { label { key: "{id}", class: "source-choice", "data-layout": "entry-filters-source-chip",
                            input { r#type: "checkbox", checked, aria_label: "{title}", aria_describedby: "source-unread-{id}", "data-field": "entry-source-filter", "data-action": "toggle-source", onchange: move |event| draft.write().set_selected(&url, event.checked()) }
                            span { "data-slot": "source-title", "data-part": "label", "{title}" }
                            small { id: "source-unread-{id}", "data-slot": "entry-filters-source-unread-count", aria_label: labels::unread_description(*unread), "· " span { "data-part": "value", "{unread}" } }
                          } }
                        }
                    }
                }
                div { class: "workspace-dialog-actions", "data-layout": "dialog-actions", "data-slot": "source-filter-actions",
                    button { class: "button", "data-variant": "secondary", "data-action": "cancel-source-filter", onclick: move |_| { draft.write().clear(); open.set(false); }, Icon { name: "close", alternative: true } span { "data-part": "text", "取消" } }
                    button { class: "button", disabled: selected_count == 0, "data-action": "apply-source-filter", onclick: move |_| {
                        let value = {
                            let mut draft = draft.write();
                            draft.reconcile(apply_urls.clone());
                            draft.apply_value()
                        };
                        if let Some(value) = value {
                            draft.write().clear(); on_apply.call(value); open.set(false);
                        }
                    }, Icon { name: "check", alternative: true } span { "data-part": "text", "应用" } }
                }
            }
        }
    }
}
