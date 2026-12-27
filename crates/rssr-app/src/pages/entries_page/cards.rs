use rssr_presentation::article_list::reader_directory::ReaderListing;
use std::sync::Arc;

use dioxus::prelude::*;
use rssr_domain::EntrySummary;
use rssr_presentation::article_writes::EntryWriteAvailability;

use crate::{components::icon::Icon, router::AppRoute};
use rssr_presentation::article_list::labels::CardLabels;

use super::{facade::EntriesPageFacade, groups::EntryCardRef, session::EntriesPageSession};

/// 按分组树里的引用渲染一张卡片。
///
/// 条目在渲染时才从最新状态解析，因此分组树只需要携带 `(下标, id)`，不必携带
/// `title` / `is_read` / `is_starred`——这也是切换已读/收藏不再重建分组树的原因。
pub(super) fn render_entry_card_at(
    facade: &EntriesPageFacade,
    card: EntryCardRef,
    position: usize,
    total: usize,
) -> Element {
    let Some(entry) = facade.entry_at(card) else {
        // 条目已不在当前列表里（罕见，见 `entry_at`）：少渲染一张卡片，不要让整页 panic。
        return rsx! {};
    };

    let selected = facade.is_selected(entry.id);
    let availability = facade.entry_write_availability(entry.id);
    render_entry_card(
        facade.reader_link(entry.id),
        entry,
        facade.session(),
        list_edge_state(position, total),
        selected,
        facade.bulk_busy(),
        availability,
    )
}

fn render_entry_card(
    (route, listing): (
        AppRoute,
        Option<ReaderListing>,
    ),
    entry: Arc<EntrySummary>,
    session: EntriesPageSession,
    list_edge: &'static str,
    selected: bool,
    bulk_busy: bool,
    availability: EntryWriteAvailability,
) -> Element {
    let read_entry = Arc::clone(&entry);
    let starred_entry = Arc::clone(&entry);
    let id = entry.id;
    let read_icon = if entry.is_read { "check" } else { "circle" };
    let labels = CardLabels::for_entry(&entry, availability);
    let space = if labels.date.is_some() { " " } else { "" };

    rsx! {
        li {
            key: "{entry.id}",
            id: super::groups::entry_anchor_id(entry.id),
            "data-layout": "entry-card",
            "data-position-entry": "{entry.id}",
            "data-variant": "reading",
            "data-list-edge": "{list_edge}",
            "data-selected": selected,
            "data-read": entry.is_read, "data-starred": entry.is_starred,
            label { class: "entry-select-hit", "data-slot": "entry-select-hit", title: "选择文章",
                input { r#type: "checkbox", class: "entry-select-box", aria_label: labels.select,
                    "data-action": "select-entry", checked: selected, disabled: bulk_busy,
                    onchange: move |_| session.dispatch(super::intent::EntriesPageIntent::ToggleSelected(id)),
                }
            }
            div { class: "entry-card-copy", "data-layout": "entry-card-copy",
              Link {
                "data-slot": "entry-card-title", "data-nav": "reader",
                to: route,
                // Link handles modifiers and new tabs itself. The activation
                // callback runs in the same turn as its normal router push.
                onclick: move |_| {
                    if let Some(listing) = &listing {
                        session.stage_reader(id, listing.clone());
                    }
                },
                "{entry.title}"
              }
            div { "data-slot": "entry-card-meta",
                span { "data-slot": "entry-card-source", "{entry.feed_title}{space}" }
                if let Some(date) = labels.date {
                    span {  "data-slot": "entry-card-separator", "·" }
                    span { "data-slot": "entry-card-date", " {date}" }
                }
              }
            }
            div { "data-layout": "entry-card-actions", aria_busy: labels.busy,
                button {
                    class: "workspace-icon-button",
                    "data-variant": "secondary",
                    "data-slot": "entry-card-action",
                    "data-action": "mark-read",
                    aria_label: labels.read,
                    title: labels.read,
                    aria_pressed: entry.is_read,
                    disabled: labels.disabled,
                    onclick: move |_| {
                        session.toggle_read(id, read_entry.title.clone(), read_entry.is_read);
                    },
                    Icon { name: read_icon }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "{labels.read}" }
                }
                button {
                    class: "workspace-icon-button",
                    "data-variant": "secondary",
                    "data-slot": "entry-card-action",
                    "data-action": "toggle-starred",
                    aria_label: labels.star,
                    title: labels.star,
                    aria_pressed: entry.is_starred,
                    disabled: labels.disabled,
                    onclick: move |_| {
                        session.toggle_starred(
                            id,
                            starred_entry.title.clone(),
                            starred_entry.is_starred,
                        );
                    },
                    Icon { name: "star", filled: entry.is_starred }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "{labels.star}" }
                }
            }
        }
    }
}

fn list_edge_state(position: usize, total: usize) -> &'static str {
    match (position, total) {
        (_, 0) => "single",
        (0, 1) => "single",
        (0, _) => "start",
        (index, len) if index + 1 == len => "end",
        _ => "middle",
    }
}

#[cfg(test)]
mod tests {
    use super::list_edge_state;

    #[test]
    fn marks_list_edges_by_position() {
        assert_eq!(list_edge_state(0, 0), "single");
        assert_eq!(list_edge_state(0, 1), "single");
        assert_eq!(list_edge_state(0, 3), "start");
        assert_eq!(list_edge_state(1, 3), "middle");
        assert_eq!(list_edge_state(2, 3), "end");
    }
}
