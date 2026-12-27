//! The controls, inline hints and page notices describe the same operation
//! but use different wording. Hosts choose where to render each one.
use super::{
    Discovery, FeedEditState, FeedSummary, RefreshSummary,
    exchange::{Confirmation, Exchange, Format},
};

pub const EMPTY: &str = "还没有订阅，先添加一个 feed URL。";
pub const CHOOSE_FEED: &str = "发现多个订阅，请选择一个地址。";
pub const SOURCE_UPDATED: &str = "来源已更新。";
pub const SOURCE_SAVED: &str = "来源已保存。";
pub const LOADING_SOURCE: &str = "正在读取来源…";
pub const REMOVE_CANCELLED: &str = "已取消删除订阅。";
pub const CONFIG_PROMPT: &str =
    "导入配置会按配置包覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击才会执行。";
pub const CONFIG_HINT: &str = "导入配置会按配置包覆盖当前订阅集合，并清理缺失订阅的本地文章；再次点击「确认覆盖导入」才会执行。";
pub const CONFIG_PENDING: &str = "正在导入配置包…";
pub const NEEDS_SNAPSHOT: &str = "订阅列表尚未载入，载入后再导入配置。";
pub const SNAPSHOT_CHANGED: &str = "订阅或设置已变化，请重新确认。";

pub fn removal_prompt(title: &str) -> String {
    format!("再次点击即可删除订阅：{title}")
}

pub fn refresh_all(refreshing: bool) -> &'static str {
    if refreshing { "正在刷新…" } else { "刷新全部" }
}

impl<C> Discovery<C> {
    pub fn add_label(&self) -> &'static str {
        if self.pending_token().is_some() { "正在添加…" } else { "添加订阅" }
    }
}

impl FeedEditState {
    pub fn save_label(&self) -> &'static str {
        if self.is_saving() { "正在保存…" } else { "保存" }
    }

    pub fn title_placeholder(&self) -> &str {
        self.details().and_then(|d| d.original_title.as_deref()).unwrap_or("使用来源原名")
    }

    pub fn original_title_value(&self) -> &str {
        self.details().and_then(|d| d.original_title.as_deref()).unwrap_or("尚未获取")
    }

    pub fn original_title_label(&self) -> String {
        format!("原始名称：{}", self.original_title_value())
    }
}

pub struct RowLabels {
    pub counts: String,
    pub failure: Option<String>,
    pub edit_name: String,
    pub refresh_name: String,
    pub refresh_title: String,
    pub remove: &'static str,
    pub remove_name: String,
    pub confirmation: Option<RemovalLabels>,
}

pub struct RemovalLabels {
    pub hint: String,
    pub cancel_name: String,
}

impl Exchange {
    pub fn config_import_label(&self) -> &'static str {
        if self.importing(Format::Config) {
            "正在导入…"
        } else if self.confirmation() == Some(Confirmation::ImportConfig) {
            "确认覆盖导入"
        } else {
            "导入配置"
        }
    }

    pub fn remove_label(&self, feed_id: i64) -> &'static str {
        if self.removing() == Some(feed_id) {
            "正在删除…"
        } else if self.confirmation() == Some(Confirmation::Remove(feed_id)) {
            "确认删除"
        } else {
            "删除订阅"
        }
    }

    pub fn row_labels(&self, feed: &FeedSummary, refresh: &RefreshSummary) -> RowLabels {
        let title = &feed.title;
        let remove = self.remove_label(feed.id);
        RowLabels {
            counts: format!("本地文章 {} · 未读 {}", feed.entry_count, feed.unread_count),
            failure: feed.fetch_error.as_ref().map(|error| format!("最近失败：{error}")),
            edit_name: format!("编辑来源：{title}"),
            refresh_name: format!("刷新来源：{title}"),
            refresh_title: format!("刷新来源 · {}", refresh.label),
            remove,
            remove_name: format!("{remove}：{title}"),
            confirmation: (self.confirmation() == Some(Confirmation::Remove(feed.id))).then(|| {
                RemovalLabels {
                    hint: format!("将删除「{title}」及其本地文章。"),
                    cancel_name: format!("取消删除：{title}"),
                }
            }),
        }
    }
}
