use dioxus::prelude::*;
use rssr_domain::{
    DEFAULT_ENTRIES_PAGE_SIZE, MAX_ARCHIVE_AFTER_MONTHS, MAX_ENTRIES_PAGE_SIZE,
    MAX_REFRESH_INTERVAL_MINUTES, StartupView, ThemeMode,
    validation::{MAX_READER_FONT_SCALE, MIN_READER_FONT_SCALE},
};

use super::facade::SettingsPageFacade;
use rssr_presentation::settings::NumericField;

#[component]
pub(crate) fn ReadingPreferencesSection(facade: SettingsPageFacade) -> Element {
    let draft = facade.draft();
    let theme_facade = facade.clone();
    let startup_facade = facade.clone();
    let numeric_facade = facade.clone();
    let edit_numeric = use_callback(move |(field, text): (NumericField, String)| {
        numeric_facade.edit_numeric(field, &text)
    });

    let refresh_interval_minutes_error =
        facade.invalid_numeric_input(NumericField::RefreshInterval);
    let archive_after_months_error = facade.invalid_numeric_input(NumericField::ArchiveAfterMonths);
    let entries_page_size_error = facade.invalid_numeric_input(NumericField::EntriesPageSize);
    let reader_font_scale_error = facade.invalid_numeric_input(NumericField::ReaderFontScale);
    rsx! {
        div { "data-layout": "settings-card-section", "data-section": "reading-preferences",
            div { "data-slot": "settings-card-section-header",
                h3 { "data-slot": "settings-card-section-title", "阅读节奏" }
            }
            div { "data-layout": "settings-form-grid",
                div { "data-slot": "settings-form-grid-item", "data-for": "theme-mode",
                    label { class: "field-label", "data-part": "label", r#for: "settings-theme-mode", "外观" }
                    select {
                        id: "settings-theme-mode",
                        name: "theme_mode",
                        class: "select-input",
                        "data-field": "theme-mode",
                        value: "{theme_value(draft.theme)}",
                        onchange: move |event| {
                            theme_facade.update_draft(|next| {
                                next.theme = parse_theme_mode(&event.value());
                            });
                        },
                        option { value: "system", "跟随系统" }
                        option { value: "light", "浅色" }
                        option { value: "dark", "深色" }
                    }
                }
                div { "data-slot": "settings-form-grid-item", "data-for": "startup-view",
                    label { class: "field-label", "data-part": "label", r#for: "settings-startup-view", "启动视图" }
                    select {
                        id: "settings-startup-view",
                        name: "startup_view",
                        class: "select-input",
                        "data-field": "startup-view",
                        value: "{startup_value(draft.startup_view)}",
                        onchange: move |event| {
                            startup_facade.update_draft(|next| {
                                next.startup_view = parse_startup_view(&event.value());
                            });
                        },
                        option { value: "all", "全部文章" }
                        option { value: "last_feed", "上次订阅" }
                    }
                }
                div { "data-slot": "settings-form-grid-item", "data-for": "refresh-interval",
                    label { class: "field-label", "data-part": "label", r#for: "settings-refresh-interval", "刷新间隔" span { "data-part": "unit", "（分钟）" } }
                    input {
                        id: "settings-refresh-interval",
                        name: "refresh_interval_minutes",
                        class: "text-input",
                        r#type: "number",
                        min: "1",
                        max: "{MAX_REFRESH_INTERVAL_MINUTES}",
                        step: "1",
                        "data-field": "refresh-interval",
                        aria_invalid: refresh_interval_minutes_error.is_some(),
                        aria_describedby: refresh_interval_minutes_error.as_ref().map(|_| "refresh-interval-error"),
                        value: refresh_interval_minutes_error.as_deref().map_or_else(|| draft.refresh_interval_minutes.to_string(), str::to_owned),
                        oninput: move |event| edit_numeric.call((NumericField::RefreshInterval, event.value())),
                    }
                    if refresh_interval_minutes_error.is_some() {
                        NumericError { id: "refresh-interval-error" }
                    }
                }
                div { "data-slot": "settings-form-grid-item", "data-for": "archive-after-months",
                    label { class: "field-label", "data-part": "label", r#for: "settings-archive-after-months", "自动归档阈值" span { "data-part": "unit", "（月）" } }
                    input {
                        id: "settings-archive-after-months",
                        name: "archive_after_months",
                        class: "text-input",
                        r#type: "number",
                        min: "1",
                        max: "{MAX_ARCHIVE_AFTER_MONTHS}",
                        step: "1",
                        "data-field": "archive-after-months",
                        aria_invalid: archive_after_months_error.is_some(),
                        aria_describedby: archive_after_months_error.as_ref().map(|_| "archive-after-months-error"),
                        value: archive_after_months_error.as_deref().map_or_else(|| draft.archive_after_months.to_string(), str::to_owned),
                        oninput: move |event| edit_numeric.call((NumericField::ArchiveAfterMonths, event.value())),
                    }
                    if archive_after_months_error.is_some() {
                        NumericError { id: "archive-after-months-error" }
                    }
                }
                div { "data-slot": "settings-form-grid-item", "data-for": "entries-page-size",
                    label { class: "field-label", "data-part": "label", r#for: "settings-entries-page-size", "文章页每页数量" }
                    input {
                        id: "settings-entries-page-size",
                        name: "entries_page_size",
                        class: "text-input",
                        r#type: "number",
                        min: "0",
                        max: "{MAX_ENTRIES_PAGE_SIZE}",
                        step: "1",
                        "data-field": "entries-page-size",
                        aria_invalid: entries_page_size_error.is_some(),
                        aria_describedby: if entries_page_size_error.is_some() { "entries-page-size-error entries-page-size-help" } else { "entries-page-size-help" },
                        value: entries_page_size_error.as_deref().map_or_else(|| draft.entries_page_size.to_string(), str::to_owned),
                        oninput: move |event| edit_numeric.call((NumericField::EntriesPageSize, event.value())),
                    }
                    if entries_page_size_error.is_some() {
                        NumericError { id: "entries-page-size-error" }
                    }
                    p { id: "entries-page-size-help", "data-part": "help", "data-slot": "page-intro",
                        "建议设置为 80 到 100；输入 0 时保存会自动回退到默认值 {DEFAULT_ENTRIES_PAGE_SIZE}。"
                    }
                }
                div { "data-slot": "settings-form-grid-item", "data-for": "reader-font-scale",
                    label { class: "field-label", "data-part": "label", r#for: "settings-reader-font-scale", "阅读字号缩放" }
                    input {
                        id: "settings-reader-font-scale",
                        name: "reader_font_scale",
                        class: "text-input",
                        r#type: "number",
                        min: format!("{MIN_READER_FONT_SCALE}"),
                        max: format!("{MAX_READER_FONT_SCALE}"),
                        step: "0.05",
                        "data-field": "reader-font-scale",
                        aria_invalid: reader_font_scale_error.is_some(),
                        aria_describedby: reader_font_scale_error.as_ref().map(|_| "reader-font-scale-error"),
                        value: reader_font_scale_error.as_deref().map_or_else(|| draft.reader_font_scale.to_string(), str::to_owned),
                        oninput: move |event| edit_numeric.call((NumericField::ReaderFontScale, event.value())),
                    }
                    if reader_font_scale_error.is_some() {
                        NumericError { id: "reader-font-scale-error" }
                    }
                }
            }
        }
    }
}

/// 只在输入无法解析时出现，复用 `page-intro` 槽位，不引入新的样式面。
#[component]
fn NumericError(id: &'static str) -> Element {
    rsx! {
        p {
            id, role: "status", "data-slot": "page-intro", "data-part": "error", "data-state": "invalid",
            onmounted: move |_| {
                let viewport = crate::ui::READABLE_VIEWPORT;
                let _ = document::eval(&format!(r#"
                    {viewport}
                    requestAnimationFrame(() => {{
                        const hint = document.getElementById({id:?});
                        const input = document.activeElement;
                        if (!hint?.parentElement.contains(input)) return;
                        const page = hint.closest('[data-page="settings"]');
                        const footer = page.querySelector('[data-layout="settings-save-region"]');
                        const nav = page.querySelector('[data-layout="app-nav-shell"]');
                        const view = readableViewport(nav, footer);
                        const note = hint.getBoundingClientRect(), field = input.getBoundingClientRect();
                        const overlap = note.bottom - view(note).bottom + 8;
                        const spaceAbove = field.top - view(field).top - 8;
                        const distance = Math.min(overlap, spaceAbove);
                        if (distance > 0) window.scrollBy({{top: distance, behavior: 'instant'}});
                    }});
                "#));
            },
            "{NUMERIC_INPUT_HINT}"
        }
    }
}

const NUMERIC_INPUT_HINT: &str = "当前输入不是有效数字，尚未记入草稿；保存时会沿用上一次的有效值。";

fn theme_value(value: ThemeMode) -> &'static str {
    match value {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
        ThemeMode::System => "system",
    }
}

fn parse_theme_mode(raw: &str) -> ThemeMode {
    match raw {
        "light" => ThemeMode::Light,
        "dark" => ThemeMode::Dark,
        _ => ThemeMode::System,
    }
}

fn startup_value(value: StartupView) -> &'static str {
    match value {
        StartupView::All => "all",
        StartupView::LastFeed => "last_feed",
    }
}

fn parse_startup_view(raw: &str) -> StartupView {
    match raw {
        "last_feed" => StartupView::LastFeed,
        _ => StartupView::All,
    }
}
