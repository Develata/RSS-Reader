use rssr_presentation::{
    navigation::{Destination, NavLabels, NavMode},
    reader::{EntryNavigation, ReaderLoad, ToolbarLabels},
    settings::{SettingsSession, webdav::Edit},
};

#[test]
fn refresh_feedback_follows_the_visible_navigation_control() {
    let open = NavLabels::new(Destination::Entries, NavMode::Normal, "刷新中");
    assert_eq!(open.home, "Read / 刷新全部订阅");
    assert_eq!(open.home_title, "Read / 刷新全部订阅；刷新中");
    assert_eq!(open.toggle_title, "向左收起导航");
    let closed = NavLabels::new(Destination::Feeds, NavMode::Collapsed, "刷新中");
    assert_eq!(closed.home, "Read / 首页");
    assert_eq!(closed.toggle, "向右展开导航");
    assert_eq!(closed.toggle_title, "向右展开导航；刷新中");
    let idle = NavLabels::new(Destination::Feeds, NavMode::Collapsed, "");
    assert_eq!((idle.home, idle.toggle), (idle.home_title.as_str(), idle.toggle_title.as_str()));
}

#[test]
fn reader_distinguishes_accessible_name_state_and_next_action() {
    assert_eq!(ReaderLoad::Failed.title("旧标题"), "无法打开这篇文章");
    let navigation = EntryNavigation { previous_unread_entry_id: Some(7), ..Default::default() };
    let read = ToolbarLabels::new(true, &navigation);
    assert_eq!(read.previous_title, "上一篇未读文章（K 或 ←）");
    assert_eq!(read.next_title, "此方向没有未读文章");
    assert_eq!(read.read_title, "标为未读（M）");
    assert_eq!(read.read, ToolbarLabels::READ_NAME);
    let unread = ToolbarLabels::new(false, &EntryNavigation::default());
    assert_eq!(unread.previous_title, read.next_title);
    assert_eq!(
        (ToolbarLabels::READ_NAME, unread.read, unread.read_title),
        ("已读", "未读", "标为已读（M）")
    );
    assert_eq!(ToolbarLabels::STAR, "收藏");
}

#[test]
fn password_label_describes_the_next_action() {
    let mut form = SettingsSession::new(Default::default(), Default::default());
    assert_eq!(form.webdav().password_toggle_label(), "显示密码");
    form.edit_webdav(Edit::TogglePassword);
    assert_eq!(form.webdav().password_toggle_label(), "隐藏密码");
    form.edit_webdav(Edit::TogglePassword);
    assert_eq!(form.webdav().password_toggle_label(), "显示密码");
}
