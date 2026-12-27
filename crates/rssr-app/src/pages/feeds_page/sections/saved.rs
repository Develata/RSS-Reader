use dioxus::prelude::*;

use crate::{
    components::status_banner::StatusBanner, pages::feeds_page::facade::FeedsPageFacade,
    router::AppRoute,
};

use crate::components::icon::Icon;
use crate::datetime::local_timestamp;
use rssr_presentation::datetime::format_timestamp;
use rssr_presentation::subscriptions::{RefreshSummary, RefreshTimes, labels};

#[component]
pub(crate) fn SavedFeedsSection(facade: FeedsPageFacade) -> Element {
    let refresh_facade = facade.clone();
    let refreshing = facade.is_refreshing();

    rsx! {
        div { "data-layout": "exchange-header", "data-section": "saved-feeds",
            h2 { "data-slot": "card-title", "已保存订阅" }
            button {
                class: "button",
                "data-variant": "secondary",
                "data-action": "refresh-all",
                r#type: "button",
                disabled: refreshing,
                aria_busy: refreshing,
                onclick: move |_| refresh_facade.refresh_all(),
                Icon { name: "refresh", alternative: true }
                span { "data-part": "text", {labels::refresh_all(refreshing)} }
            }
        }
        if facade.feeds().is_empty() {
            div { "data-layout": "feed-list-state", "data-state": "{facade.feeds_list_state()}",
                StatusBanner { message: labels::EMPTY.to_string(), tone: "info".to_string() }
            }
        } else {
            ul { "data-layout": "feed-list", "data-state": "{facade.feeds_list_state()}",
                for feed in facade.feeds() {
                    { render_feed_card(feed, facade.clone()) }
                }
            }
        }
    }
}

fn render_feed_card(feed: &rssr_domain::FeedSummary, facade: FeedsPageFacade) -> Element {
    let feed_id = feed.id;
    let (refresh, times) =
        RefreshSummary::with_times(feed, |at| format_timestamp(local_timestamp(at)));
    let refresh_state = refresh.state.as_str();
    let refresh_feed_title = feed.title.clone();
    let delete_feed_title = feed.title.clone();
    let revision = feed.revision.clone();
    let refresh_facade = facade.clone();
    let edit_facade = facade.clone();
    let remove_facade = facade.clone();
    let cancel_facade = facade.clone();
    let row = facade.row_labels(feed, &refresh);
    let confirming = row.confirmation.is_some();
    let removing = facade.is_removing_feed(feed_id);

    rsx! {
        li {
            key: "{feed_id}",
            "data-layout": "feed-card",
            "data-state": "{facade.remove_feed_state(feed_id)}",
            "data-feed-id": "{feed.id}",
            "data-feed-title": "{feed.title}",
            "data-feed-url": "{feed.url}",
            "data-entry-count": "{feed.entry_count}",
            "data-unread-count": "{feed.unread_count}",
            "data-refresh-state": "{refresh_state}",
            "data-last-fetched-at": "{feed.last_fetched_at.map(|value| value.unix_timestamp_nanos()).unwrap_or_default()}",
            "data-last-success-at": "{feed.last_success_at.map(|value| value.unix_timestamp_nanos()).unwrap_or_default()}",
            "data-fetch-error": "{feed.fetch_error.clone().unwrap_or_default()}",
            Link {
                "data-slot": "feed-card-title",
                "data-nav": "feed-entries", "data-part": "text",
                to: AppRoute::FeedEntriesPage { feed_id },
                "{feed.title}"
            }
            p { "data-slot": "feed-card-url", "{feed.url}" }
            div { "data-layout": "feed-card-meta-group",
                p { "data-slot": "feed-card-meta", "data-meta": "counts",
                    span { "data-part": "label", "本地文章 " }
                    span { "data-part": "value", "data-slot": "feed-total", "{feed.entry_count}" }
                    " · "
                    span { "data-part": "label", "未读 " }
                    span { "data-part": "value", "data-slot": "feed-unread", "{feed.unread_count}" }
                }
                p { "data-slot": "feed-card-meta", "data-meta": "refresh",
                    if let Some(attempt) = &times.attempt {
                        span { "data-part": "label", {RefreshTimes::ATTEMPT} }
                        span { "data-part": "value", "data-time": "attempt", "{attempt}" }
                        if times.success.is_some() { " · " }
                    }
                    if let Some(success) = &times.success {
                        span { "data-part": "label", {RefreshTimes::SUCCESS} }
                        span { "data-part": "value", "data-time": "success", "{success}" }
                    } else if times.attempt.is_none() { {RefreshTimes::NEVER} }
                }
                if let Some(error) = &feed.fetch_error {
                    p { "data-slot": "feed-card-meta", "data-meta": "error", "data-state": "error",
                        span { "data-part": "label", "最近失败：" }
                        span { "data-part": "error", "{error}" }
                    }
                }
            }
            if let Some(confirmation) = &row.confirmation {
                p { id: "remove-feed-hint-{feed_id}", "data-slot": "confirm-hint", "{confirmation.hint}" }
            }
            div { "data-layout": "feed-card-actions", "data-state": "{facade.remove_feed_state(feed_id)}",
                button { class: "workspace-icon-button", "data-action": "edit-feed", aria_label: row.edit_name, title: "编辑来源", disabled: removing, onclick: move |_| edit_facade.edit_feed(feed_id), Icon { name: "edit" } span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "编辑来源" } }
                button {
                    class: "workspace-icon-button",
                    "data-variant": "secondary",
                    "data-slot": "entry-card-action",
                    "data-action": "refresh-feed",
                    aria_label: row.refresh_name, title: row.refresh_title,
                    disabled: removing,
                    onclick: move |_| refresh_facade.refresh_feed(feed_id, refresh_feed_title.clone()),
                    Icon { name: "refresh" }
                    span { "data-part": "text", "data-alternative": "text", aria_hidden: "true", "刷新来源" }
                }
                button {
                    class: if confirming || removing { "button" } else { "workspace-icon-button" },
                    "data-variant": "{facade.remove_feed_button_variant(feed_id)}",
                    "data-slot": "entry-card-action",
                    "data-state": "{facade.remove_feed_state(feed_id)}",
                    "data-action": "remove-feed",
                    aria_label: row.remove_name, title: row.remove,
                    aria_describedby: confirming.then(|| format!("remove-feed-hint-{feed_id}")),
                    aria_busy: removing,
                    disabled: facade.is_delete_busy(),
                    onclick: move |_| remove_facade.remove_feed(feed_id, delete_feed_title.clone(), revision.clone()),
                    Icon { name: "trash" }
                    span { "data-part": "text", "data-alternative": (!confirming && !removing).then_some("text"), {row.remove} }
                }
                if let Some(confirmation) = &row.confirmation {
                    button {
                        class: "button", "data-variant": "secondary", "data-action": "cancel-remove-feed",
                        r#type: "button", aria_label: "{confirmation.cancel_name}",
                        onclick: move |_| {
                            cancel_facade.cancel_remove_feed(feed_id);
                            document::eval(&format!("document.querySelector('[data-feed-id=\"{feed_id}\"] [data-action=remove-feed]')?.focus({{preventScroll:true}})"));
                        },
                        Icon { name: "close", alternative: true }
                        span { "data-part": "text", "取消" }
                    }
                }
            }
        }
    }
}
