//! A host with just the default presentation features can build page and
//! directory labels without compiling the app or constructing a backend.
use rssr_domain::{EntryGroupingPreference, EntrySummary};
use rssr_presentation::{
    article_list::{labels::*, projection::*},
    article_writes::EntryWriteAvailability::{BlockedByBatch, Pending, Ready},
    datetime::format_timestamp,
    directory::{
        branch_toggle_label, compact_count, locate_label,
        window::{Part, Window},
    },
    pull_refresh::Phase,
};
use std::sync::Arc;
use time::{
    OffsetDateTime,
    macros::{datetime, offset},
};

fn entry(at: Option<OffsetDateTime>) -> Arc<EntrySummary> {
    Arc::new(EntrySummary {
        id: 42,
        feed_id: 8,
        feed_title: "甲".into(),
        title: "同一篇".into(),
        is_read: false,
        is_starred: false,
        published_at: at,
    })
}

fn project(cache: &mut EntriesDirectoryCache, article: &Arc<EntrySummary>) -> EntriesPagePresenter {
    EntriesPagePresenter::project(
        &EntriesPresenterInput {
            directory: DirectoryInput::new(
                &Arc::new(vec![article.clone()]),
                1,
                EntryGroupingPreference::Time,
            ),
            archived_count: 0,
            truncated: false,
            current_page: 1,
            feeds: Arc::default(),
            feed_id: None,
        },
        cache,
    )
}

#[test]
fn localized_cards_groups_and_directory_share_a_day_and_invalidate_on_offset_change() {
    let mut cache = EntriesDirectoryCache::default();
    let instant = datetime!(2026-04-01 00:15 UTC);
    let mut previous = None;
    for (at, day, month) in [
        (Some(instant.to_offset(offset!(-3:30))), "2026-03-31", "2026 年 03 月"),
        (Some(instant.to_offset(offset!(+5:30))), "2026-04-01", "2026 年 04 月"),
        (None, "未标注日期", "未标注日期"),
    ] {
        let item = entry(at);
        let page = project(&mut cache, &item);
        let directory = &page.directory_page.directory;
        if let Some(old) = previous {
            assert!(!Arc::ptr_eq(&old, directory));
        }
        let card = CardLabels::for_entry(&item, Ready);
        assert_eq!(card.date.as_deref(), at.map(|_| day));
        assert_eq!(page.time_grouped_entries[0].title, month);
        let group = &page.time_grouped_entries[0];
        assert_eq!(CountLabel::group(group.article_count()).to_string(), group.subtitle);
        assert_eq!(group.dates[0].article_count(), 1);
        assert_eq!(page.time_grouped_entries[0].dates[0].title, day);
        assert_eq!(directory.months[0].dates[0].title, day);
        assert_eq!(compact_count(&directory.months[0].subtitle), "1");
        assert_eq!(directory.months[0].dates[0].entry_cards[0].id, 42);
        if let Some(at) = at {
            assert!(format_timestamp(at).unwrap().starts_with(day));
        }
        previous = Some(directory.clone());
    }
}

#[test]
fn current_card_labels_change_without_rebuilding_the_directory() {
    let mut article = entry(None);
    let mut cache = EntriesDirectoryCache::default();
    let original = project(&mut cache, &article);
    let before = CardLabels::for_entry(&article, Ready);
    assert_eq!(
        (before.read, before.star, before.disabled, before.busy),
        ("标为已读", "收藏文章", false, false)
    );
    let row = Arc::make_mut(&mut article);
    row.title = "改题".into();
    row.is_read = true;
    row.is_starred = true;
    let after = project(&mut cache, &article);
    assert!(Arc::ptr_eq(&original.directory_page.directory, &after.directory_page.directory));
    for (availability, busy) in [(Pending, true), (BlockedByBatch, false)] {
        let labels = CardLabels::for_entry(&article, availability);
        assert_eq!(labels.select, "选择文章：改题");
        assert_eq!(
            (labels.read, labels.star, labels.disabled, labels.busy),
            ("标为未读", "取消收藏", true, busy)
        );
    }
    assert_eq!(locate_label(&article.title), "定位文章：改题");
    assert_eq!(branch_toggle_label(false, "甲"), "展开甲的文章");
    assert_eq!(branch_toggle_label(true, "甲"), "收起甲的文章");
}

#[test]
fn feedback_distinguishes_the_current_selection_and_announcement_visibility() {
    assert_eq!(CountLabel::sources(0), None);
    assert_eq!(CountLabel::sources(5).unwrap().value, 5);
    assert_eq!(CountLabel::list(2, 13).prefix, "已选 ");
    assert_eq!(CountLabel::list(0, 13).suffix, " 篇");
    assert_eq!(CountLabel::archived(0).to_string(), archived_message(0));
    assert_eq!(selected_count_label(0), "已选 0");
    assert_eq!(selected_count_label(2), "已选 2");
    assert_eq!(count_label(0, 13), "13 篇");
    assert_eq!(count_label(2, 13), "已选 2");
    assert_eq!(source_filter_name(&source_caption(0)), "筛选来源：全部来源");
    assert_eq!(source_filter_name(&source_caption(1)), "筛选来源：已选 1 个");
    assert_eq!(unread_description(3), "未读 3 篇");
    assert_eq!(page_summary(11, 13, 13), "第 11-13 篇，共 13 篇");
    assert_eq!(loaded_status(13, None), ("共 13 篇文章。".into(), "info"));
    assert_eq!(
        loaded_status(2, Some(("断开", "unknown"))),
        ("断开；文章偏好暂不保存，共 2 篇文章。".into(), "unknown")
    );
    assert!(announcement_only(true, "info"));
    for tone in ["error", "success", "unknown"] {
        assert!(!announcement_only(true, tone));
    }
    assert!(!announcement_only(false, "info"));
    assert_eq!(Phase::Idle.announcement(), None);
    assert_eq!(Phase::Pulling.announcement(), Some("继续下拉刷新"));
    assert_eq!(Phase::Armed.announcement(), Some("松开刷新"));
}

#[test]
fn offscreen_focus_stays_mounted_when_the_host_supplies_new_geometry() {
    let mut w = Window::new(600);
    w.measure(0., 100., 390., 0., &[(0, 77.)], Some(599));
    assert!(w.view().parts.contains(&Part::Row(599)));
    assert!(w.reveal(600, false).is_none());
    assert!(w.reveal(599, true).unwrap() > 0.);
    assert!(w.view().parts.contains(&Part::Row(599)));
}
