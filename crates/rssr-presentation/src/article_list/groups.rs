//! Time and source trees. Only result groups and stable card anchors are public.
pub use crate::directory::{
    EntryCardRef, EntryDirectoryDate, EntryDirectoryMonth, EntryDirectorySource,
    EntryDirectorySourceMonth, EntryGroupNavItem,
};
use std::collections::BTreeMap;
use time::OffsetDateTime;

use crate::datetime::format_date;
use crate::pagination::page_for_index;

/// 分组键：条目在**完整可见列表**中的下标，加上分组真正依赖的那几个字段。
///
/// 刻意不含 `title` / `is_read` / `is_starred`：分组结构与它们无关，把它们挡在类型之外，
/// 分组树在结构上就无法携带会过期的字段——叶子只保留 [`EntryCardRef`]，卡片渲染时再解析
/// （见 `EntriesPageFacade::entry_at`）。这是标记切换不必重建分组树的前提。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EntryGroupKey<'a> {
    /// 在完整可见列表中的下标。当前页使用相同的绝对下标。
    pub(super) index: usize,
    pub(super) id: i64,
    pub(super) feed_id: i64,
    pub(super) feed_title: &'a str,
    /// UI-local timestamp: month, date buckets and cards must use its retained offset.
    pub(super) published_at: Option<OffsetDateTime>,
}

impl<'a> EntryGroupKey<'a> {
    // A directory day concatenates its pages. Equal source names still have distinct IDs.
    fn segment(&self, page_size: usize) -> (u32, &'a str, i64) {
        (page_for_index(self.index, page_size), self.feed_title, self.feed_id)
    }

    fn card_ref(&self) -> EntryCardRef {
        EntryCardRef { index: self.index, id: self.id }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryMonthGroup {
    pub anchor_id: String,
    pub title: String,
    pub subtitle: String,
    pub target_page: u32,
    pub dates: Vec<EntryDateGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntrySourceGroup {
    pub anchor_id: String,
    pub title: String,
    pub subtitle: String,
    pub target_page: u32,
    pub months: Vec<EntrySourceMonthGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntrySourceMonthGroup {
    pub anchor_id: String,
    pub title: String,
    pub subtitle: String,
    pub target_page: u32,
    /// 指向条目的引用，按完整可见列表中的下标升序。
    pub entry_cards: Vec<EntryCardRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDateGroup {
    pub anchor_id: String,
    pub title: String,
    pub subtitle: String,
    pub target_page: u32,
    /// Page-local source segments, in page then source order. A full-scope tree
    /// can contain the same source on several pages; a rendered page cannot.
    pub sources: Vec<EntryDateSourceGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDateSourceGroup {
    pub anchor_id: String,
    pub title: String,
    pub subtitle: String,
    pub target_page: u32,
    /// 指向条目的引用，按完整可见列表中的下标升序。
    pub entry_cards: Vec<EntryCardRef>,
}

impl EntryMonthGroup {
    pub fn article_count(&self) -> usize {
        self.dates.iter().map(EntryDateGroup::article_count).sum()
    }
}

impl EntryDateGroup {
    pub fn article_count(&self) -> usize {
        self.sources.iter().map(EntryDateSourceGroup::article_count).sum()
    }
}

impl EntryDateSourceGroup {
    pub fn article_count(&self) -> usize {
        self.entry_cards.len()
    }
}

impl EntrySourceGroup {
    pub fn article_count(&self) -> usize {
        self.months.iter().map(EntrySourceMonthGroup::article_count).sum()
    }
}

impl EntrySourceMonthGroup {
    pub fn article_count(&self) -> usize {
        self.entry_cards.len()
    }

    fn into_directory_month(mut self) -> EntryDirectorySourceMonth {
        // The full directory survives page changes. Release builder slack before caching.
        self.anchor_id.shrink_to_fit();
        self.title.shrink_to_fit();
        self.subtitle.shrink_to_fit();
        EntryDirectorySourceMonth {
            anchor_id: self.anchor_id,
            title: self.title,
            subtitle: self.subtitle,
            target_page: self.target_page,
            entry_cards: self.entry_cards,
        }
    }
}

type Month = Option<(i32, u8)>;

fn month_of(at: Option<OffsetDateTime>) -> Month {
    at.map(|date| (date.year(), date.month() as u8))
}

fn month_title(month: Month) -> String {
    match month {
        Some((year, month)) => format!("{year} 年 {month:02} 月"),
        None => "未标注日期".into(),
    }
}

struct TimeMonth<'a> {
    first_page: u32,
    count: usize,
    days: BTreeMap<Option<time::Date>, Vec<EntryGroupKey<'a>>>,
}

fn time_months<'a>(
    entries: impl Iterator<Item = EntryGroupKey<'a>>,
    page_size: usize,
) -> impl Iterator<Item = (EntryGroupNavItem, TimeMonth<'a>)> {
    let mut months = BTreeMap::new();
    for entry in entries {
        let month = months.entry(month_of(entry.published_at)).or_insert_with(|| TimeMonth {
            first_page: page_for_index(entry.index, page_size),
            count: 0,
            days: BTreeMap::new(),
        });
        month.count += 1;
        let date = entry.published_at.map(|at| at.date());
        month.days.entry(date).or_default().push(entry);
    }
    // Option orders missing dates below all known dates, so reverse also puts them last.
    months.into_iter().rev().map(|(key, month)| {
        let heading = time_heading(month_title(key), month.count, month.first_page);
        (heading, month)
    })
}

fn time_heading(title: String, count: usize, target_page: u32) -> EntryGroupNavItem {
    EntryGroupNavItem {
        anchor_id: group_anchor_id(&title),
        title,
        subtitle: format!("{count} 篇文章"),
        target_page,
    }
}

impl<'a> TimeMonth<'a> {
    fn dates(
        self,
        page_size: usize,
    ) -> impl Iterator<Item = (EntryGroupNavItem, Vec<EntryGroupKey<'a>>)> {
        self.days.into_values().rev().map(move |mut items| {
            let first = items[0];
            let title = format_date(first.published_at).unwrap_or_else(|| "未标注日期".into());
            let heading = time_heading(title, items.len(), page_for_index(first.index, page_size));
            // Keep the input target above. Stable sorting preserves reading order
            // within each source and lets the directory skip source labels entirely.
            items.sort_by_key(|entry| entry.segment(page_size));
            (heading, items)
        })
    }
}

pub(super) fn group_entries_by_time_tree<'a>(
    entries: impl Iterator<Item = EntryGroupKey<'a>>,
    page_size: usize,
) -> Vec<EntryMonthGroup> {
    time_months(entries, page_size)
        .map(|(heading, month)| EntryMonthGroup {
            anchor_id: heading.anchor_id,
            title: heading.title,
            subtitle: heading.subtitle,
            target_page: heading.target_page,
            dates: month
                .dates(page_size)
                .map(|(day, entries)| EntryDateGroup {
                    anchor_id: day.anchor_id,
                    title: day.title,
                    subtitle: day.subtitle,
                    target_page: day.target_page,
                    sources: group_date_sources(&entries, page_size),
                })
                .collect(),
        })
        .collect()
}

// Only the page displays source segments under a date.
fn group_date_sources(
    entries: &[EntryGroupKey<'_>],
    page_size: usize,
) -> Vec<EntryDateSourceGroup> {
    entries
        .chunk_by(|a, b| a.segment(page_size) == b.segment(page_size))
        .map(|items| {
            let first = items[0];
            EntryDateSourceGroup {
                anchor_id: format!("entry-date-source-{}-{}", first.feed_id, first.id),
                title: first.feed_title.to_owned(),
                subtitle: format!("{} 篇文章", items.len()),
                target_page: page_for_index(first.index, page_size),
                entry_cards: items.iter().map(EntryGroupKey::card_ref).collect(),
            }
        })
        .collect()
}

struct SourceBucket<'a> {
    title: &'a str,
    first_page: u32,
    latest: Option<OffsetDateTime>,
    cards: Vec<(Month, EntryCardRef)>,
}

pub(super) fn group_entries_by_source_tree<'a>(
    entries: impl Iterator<Item = EntryGroupKey<'a>>,
    page_size: usize,
) -> Vec<EntrySourceGroup> {
    // Retain only card coordinates while collecting each source. The first
    // article determines its title and target, the latest determines its rank.
    let mut groups = BTreeMap::new();
    for entry in entries {
        let group = groups.entry(entry.feed_id).or_insert_with(|| SourceBucket {
            title: entry.feed_title,
            first_page: page_for_index(entry.index, page_size),
            latest: None,
            cards: Vec::new(),
        });
        group.latest = group.latest.max(entry.published_at);
        group.cards.push((month_of(entry.published_at), entry.card_ref()));
    }

    // Stable sorting retains the feed ID order from the map when time and title tie.
    let mut grouped = groups
        .into_iter()
        .map(|(feed_id, source)| {
            (
                source.latest,
                EntrySourceGroup {
                    anchor_id: format!("entry-source-{feed_id}"),
                    title: source.title.to_owned(),
                    subtitle: format!("{} 篇文章", source.cards.len()),
                    target_page: source.first_page,
                    months: group_source_months(feed_id, source.cards, page_size),
                },
            )
        })
        .collect::<Vec<_>>();

    grouped.sort_by(|(left_latest, left_group), (right_latest, right_group)| {
        right_latest.cmp(left_latest).then_with(|| left_group.title.cmp(&right_group.title))
    });

    grouped.into_iter().map(|(_, group)| group).collect()
}

/// 找出当前页首条所在的月 / 日锚点。
///
/// `current_entry_index` 是**完整可见列表**中的下标，与叶子里存的下标同一套。
pub(super) fn find_active_time_anchors(
    groups: &[EntryMonthGroup],
    current_entry_index: Option<usize>,
) -> (Option<String>, Option<String>) {
    let Some(current_entry_index) = current_entry_index else {
        return (None, None);
    };

    for month in groups {
        for date in &month.dates {
            for source in &date.sources {
                if source.entry_cards.iter().any(|card| card.index == current_entry_index) {
                    return (Some(month.anchor_id.clone()), Some(date.anchor_id.clone()));
                }
            }
        }
    }

    (None, None)
}

/// 找出当前页首条所在的来源 / 月锚点。下标语义同 [`find_active_time_anchors`]。
pub(super) fn find_active_source_anchors(
    groups: &[EntrySourceGroup],
    current_entry_index: Option<usize>,
) -> (Option<String>, Option<String>) {
    let Some(current_entry_index) = current_entry_index else {
        return (None, None);
    };

    for source in groups {
        for month in &source.months {
            if month.entry_cards.iter().any(|card| card.index == current_entry_index) {
                return (Some(source.anchor_id.clone()), Some(month.anchor_id.clone()));
            }
        }
    }

    (None, None)
}

pub(super) fn build_directory_months<'a>(
    entries: impl Iterator<Item = EntryGroupKey<'a>>,
    page_size: usize,
) -> Vec<EntryDirectoryMonth> {
    time_months(entries, page_size)
        .map(|(heading, month)| EntryDirectoryMonth {
            anchor_id: heading.anchor_id,
            title: heading.title,
            subtitle: heading.subtitle,
            target_page: heading.target_page,
            dates: month
                .dates(page_size)
                .map(|(day, entries)| EntryDirectoryDate {
                    anchor_id: day.anchor_id,
                    title: day.title,
                    subtitle: day.subtitle,
                    target_page: day.target_page,
                    entry_cards: entries.iter().map(EntryGroupKey::card_ref).collect(),
                })
                .collect(),
        })
        .collect()
}

pub(super) fn build_month_nav_items(groups: &[EntryDirectoryMonth]) -> Vec<EntryGroupNavItem> {
    groups
        .iter()
        .map(|group| EntryGroupNavItem {
            anchor_id: group.anchor_id.clone(),
            title: group.title.clone(),
            subtitle: group.subtitle.clone(),
            target_page: group.target_page,
        })
        .collect()
}

pub(super) fn build_directory_sources(groups: Vec<EntrySourceGroup>) -> Vec<EntryDirectorySource> {
    groups
        .into_iter()
        .map(|group| EntryDirectorySource {
            anchor_id: group.anchor_id,
            title: group.title,
            subtitle: group.subtitle,
            target_page: group.target_page,
            months: group
                .months
                .into_iter()
                .map(EntrySourceMonthGroup::into_directory_month)
                .collect(),
        })
        .collect()
}

pub fn entry_anchor_id(id: i64) -> String {
    format!("entry-card-{id}")
}

pub(super) fn build_group_nav_items(groups: &[EntrySourceGroup]) -> Vec<EntryGroupNavItem> {
    groups
        .iter()
        .map(|group| EntryGroupNavItem {
            anchor_id: group.anchor_id.clone(),
            title: group.title.clone(),
            subtitle: group.subtitle.clone(),
            target_page: group.target_page,
        })
        .collect()
}

fn group_anchor_id(title: &str) -> String {
    let slug = title
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else if ch.is_whitespace() || matches!(ch, '-' | '_' | '/' | '.') {
                '-'
            } else {
                ch
            }
        })
        .collect::<String>();
    format!("entry-group-{}", slug.trim_matches('-'))
}

fn group_source_months(
    feed_id: i64,
    mut cards: Vec<(Month, EntryCardRef)>,
    page_size: usize,
) -> Vec<EntrySourceMonthGroup> {
    // Preserve article order within each month, including the undated group.
    cards.sort_by_key(|(month, _)| std::cmp::Reverse(*month));
    let mut months: Vec<_> = cards
        .chunk_by(|a, b| a.0 == b.0)
        .map(|items| {
            let (month, first) = items[0];
            let anchor_id = match month {
                Some((year, month)) => format!("entry-source-{feed_id}-month-{year}-{month:02}"),
                None => format!("entry-source-{feed_id}-month-undated"),
            };
            EntrySourceMonthGroup {
                anchor_id,
                title: month_title(month),
                subtitle: format!("{} 篇文章", items.len()),
                target_page: page_for_index(first.index, page_size),
                entry_cards: items.iter().map(|(_, card)| *card).collect(),
            }
        })
        .collect();
    months.shrink_to_fit();
    months
}

#[cfg(test)]
mod tests {
    use super::{
        EntryCardRef, EntryGroupKey, build_directory_months, build_group_nav_items,
        build_month_nav_items, find_active_source_anchors, find_active_time_anchors,
        group_entries_by_source_tree, group_entries_by_time_tree,
    };
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};

    fn key<'a>(
        index: usize,
        id: i64,
        feed_title: &'a str,
        published_at: Option<&str>,
    ) -> EntryGroupKey<'a> {
        EntryGroupKey {
            index,
            id,
            feed_id: ["Alpha", "Beta", "Zulu", "未标日期", "来源 甲", "来源 乙"]
                .iter()
                .position(|title| *title == feed_title)
                .expect("known fixture feed") as i64
                + 1,
            feed_title,
            published_at: published_at
                .map(|value| OffsetDateTime::parse(value, &Rfc3339).expect("parse published_at")),
        }
    }

    /// 把叶子拍平成 `(下标, id)`，方便一次断言两者。
    fn cards(entry_cards: &[EntryCardRef]) -> Vec<(usize, i64)> {
        entry_cards.iter().map(|card| (card.index, card.id)).collect()
    }

    #[test]
    fn groups_entries_by_time_in_descending_month_order() {
        let entries = [
            key(0, 4, "Beta", Some("2026-04-02T09:00:00Z")),
            key(1, 2, "Beta", Some("2026-04-02T08:00:00Z")),
            key(2, 1, "Alpha", Some("2026-03-21T08:00:00Z")),
            key(3, 3, "Beta", None),
        ];

        let groups = group_entries_by_time_tree(entries.iter().copied(), 100);

        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].title, "2026 年 04 月");
        assert_eq!(groups[0].dates[0].title, "2026-04-02");
        assert_eq!(groups[0].dates[0].sources[0].title, "Beta");
        assert_eq!(cards(&groups[0].dates[0].sources[0].entry_cards), vec![(0, 4), (1, 2)]);
        assert_eq!(groups[0].target_page, 1);
        assert_eq!(groups[2].title, "未标注日期");
        assert_eq!(cards(&groups[2].dates[0].sources[0].entry_cards), vec![(3, 3)]);
    }

    /// 叶子里存的必须是传入键携带的下标与 id，而不是在切片里的位置——
    /// 分页树是全量键的子切片，若改用切片位置，卡片会解析到别的条目上。
    #[test]
    fn leaf_refs_come_from_the_key_not_the_slice_position() {
        let entries = [
            key(7, 1, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(8, 2, "Alpha", Some("2026-04-02T08:00:00Z")),
        ];

        let time_groups = group_entries_by_time_tree(entries.iter().copied(), 100);
        assert_eq!(cards(&time_groups[0].dates[0].sources[0].entry_cards), vec![(7, 1)]);
        assert_eq!(cards(&time_groups[0].dates[1].sources[0].entry_cards), vec![(8, 2)]);

        let source_groups = group_entries_by_source_tree(entries.iter().copied(), 100);
        assert_eq!(cards(&source_groups[0].months[0].entry_cards), vec![(7, 1), (8, 2)]);
    }

    #[test]
    fn source_directory_keeps_article_refs_across_pages_including_undated_entries() {
        let entries = [
            key(0, 21, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(50, 22, "Alpha", Some("2026-04-02T08:00:00Z")),
            key(100, 23, "Alpha", None),
        ];
        let groups = group_entries_by_source_tree(entries.iter().copied(), 50);
        let directory = super::build_directory_sources(groups);
        assert_eq!(cards(&directory[0].months[0].entry_cards), vec![(0, 21), (50, 22)]);
        assert_eq!(cards(&directory[0].months[1].entry_cards), vec![(100, 23)]);
        assert_eq!(directory[0].months[1].target_page, 3);
        assert_eq!(super::entry_anchor_id(23), "entry-card-23");
    }

    #[test]
    fn source_groups_keep_first_entry_target_page() {
        let entries = [
            key(0, 1, "Beta", Some("2026-04-05T08:00:00Z")),
            key(1, 2, "Alpha", Some("2026-04-04T08:00:00Z")),
            key(2, 3, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(3, 4, "Beta", Some("2026-04-02T08:00:00Z")),
        ];

        let groups = group_entries_by_source_tree(entries.iter().copied(), 2);

        assert_eq!(groups[0].title, "Beta");
        assert_eq!(groups[0].target_page, 1);
        assert_eq!(groups[1].title, "Alpha");
        assert_eq!(groups[1].target_page, 1);
    }

    #[test]
    fn source_buckets_preserve_latest_sort_ties_missing_dates_and_leaf_order() {
        let entries = [
            key(7, 1, "Zulu", Some("2026-04-03T08:00:00Z")),
            key(8, 2, "Alpha", Some("2026-04-01T08:00:00Z")),
            key(9, 3, "Beta", None),
            key(10, 4, "Alpha", Some("2026-04-03T10:00:00+02:00")),
            key(11, 5, "Beta", Some("2026-03-01T08:00:00Z")),
            key(12, 6, "未标日期", None),
        ];
        let groups = group_entries_by_source_tree(entries.iter().copied(), 4);

        assert_eq!(
            groups.iter().map(|group| group.title.as_str()).collect::<Vec<_>>(),
            vec!["Alpha", "Zulu", "Beta", "未标日期"]
        );
        assert_eq!(groups[0].target_page, 3);
        assert_eq!(groups[0].months[0].subtitle, "2 篇文章");
        assert_eq!(cards(&groups[0].months[0].entry_cards), vec![(8, 2), (10, 4)]);
        assert_eq!(groups[2].months[0].title, "2026 年 03 月");
        assert_eq!(cards(&groups[2].months[0].entry_cards), vec![(11, 5)]);
        assert_eq!(groups[2].months[1].title, "未标注日期");
        assert_eq!(cards(&groups[2].months[1].entry_cards), vec![(9, 3)]);
        assert_eq!(groups[3].months[0].target_page, 4);
    }

    #[test]
    fn date_source_leaves_preserve_local_day_and_absolute_indices() {
        let entries = [
            key(13, 21, "来源 甲", Some("2026-04-02T00:30:00+02:00")),
            key(14, 22, "来源 甲", Some("2026-04-02T01:00:00+02:00")),
            key(15, 23, "来源 乙", Some("2026-04-02T01:30:00+02:00")),
        ];
        let groups = group_entries_by_time_tree(entries.iter().copied(), 4);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].dates.len(), 1);
        let date = &groups[0].dates[0];
        assert_eq!(date.title, "2026-04-02");
        assert_eq!(Some(date.title.clone()), crate::datetime::format_date(entries[0].published_at));
        assert_eq!(date.subtitle, "3 篇文章");
        let source = date.sources.iter().find(|source| source.title == "来源 甲").unwrap();
        assert_eq!(source.target_page, 4);
        assert_eq!(source.subtitle, "2 篇文章");
        assert_eq!(cards(&source.entry_cards), vec![(13, 21), (14, 22)]);
    }

    #[test]
    fn finds_active_time_anchors_for_current_page_entry() {
        let entries = [
            key(0, 1, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(1, 2, "Alpha", Some("2026-04-02T08:00:00Z")),
        ];
        let groups = group_entries_by_time_tree(entries.iter().copied(), 100);

        let (group_anchor, directory_anchor) = find_active_time_anchors(&groups, Some(1));

        assert_eq!(group_anchor.as_deref(), Some(groups[0].anchor_id.as_str()));
        assert_eq!(directory_anchor.as_deref(), Some(groups[0].dates[1].anchor_id.as_str()));
    }

    #[test]
    fn time_directory_follows_each_pages_reading_order_across_sources() {
        let entries: Vec<_> = (0..12)
            .map(|index| {
                key(
                    index,
                    100 - index as i64,
                    if index % 2 == 0 { "Beta" } else { "Alpha" },
                    Some("2026-09-02T12:00:00Z"),
                )
            })
            .collect();
        let groups = group_entries_by_time_tree(entries.iter().copied(), 4);
        let directory = build_directory_months(entries.iter().copied(), 4);
        let actual = cards(&directory[0].dates[0].entry_cards);
        assert_eq!(
            groups[0].dates[0].sources.iter().map(|source| source.target_page).collect::<Vec<_>>(),
            vec![1, 1, 2, 2, 3, 3],
            "page identity belongs to the shared grouping model, not a directory-only sort"
        );
        assert_eq!(
            actual,
            vec![
                (1, 99),
                (3, 97),
                (0, 100),
                (2, 98),
                (5, 95),
                (7, 93),
                (4, 96),
                (6, 94),
                (9, 91),
                (11, 89),
                (8, 92),
                (10, 90),
            ],
            "crossing sources in one page must not skip articles from other pages"
        );
        for (page, page_entries) in entries.chunks(4).enumerate() {
            let main = group_entries_by_time_tree(page_entries.iter().copied(), 4);
            let expected: Vec<_> = main[0].dates[0]
                .sources
                .iter()
                .flat_map(|source| cards(&source.entry_cards))
                .collect();
            assert_eq!(&actual[page * 4..(page + 1) * 4], expected.as_slice());
        }
        let resized = build_directory_months(entries.iter().copied(), 5);
        assert_eq!(
            cards(&resized[0].dates[0].entry_cards),
            vec![
                (1, 99),
                (3, 97),
                (0, 100),
                (2, 98),
                (4, 96),
                (5, 95),
                (7, 93),
                (9, 91),
                (6, 94),
                (8, 92),
                (11, 89),
                (10, 90)
            ]
        );
    }

    #[test]
    fn equal_display_names_keep_source_identity_and_stable_page_order() {
        let at = Some("2026-02-01T00:30:00+08:00");
        let article = |index, id, feed_id| EntryGroupKey { feed_id, ..key(index, id, "Alpha", at) };
        let entries = [
            article(0, 91, 5),
            article(1, 93, 3),
            article(2, 94, 5),
            article(3, 92, 3),
            article(4, 90, 3),
        ];
        let time = build_directory_months(entries.into_iter(), 4);
        let day = &time[0].dates[0];
        assert_eq!(day.title, "2026-02-01");
        assert_eq!(cards(&day.entry_cards), [(1, 93), (3, 92), (0, 91), (2, 94), (4, 90)]);
        let sources = group_entries_by_source_tree(entries.into_iter(), 4);
        assert_eq!(sources[0].anchor_id, "entry-source-3");
        assert_eq!(cards(&sources[0].months[0].entry_cards), [(1, 93), (3, 92), (4, 90)]);
        assert_eq!(cards(&sources[1].months[0].entry_cards), [(0, 91), (2, 94)]);
    }

    #[test]
    fn sorting_the_calendar_keeps_the_first_input_page_as_the_month_target() {
        let entries = [
            key(3, 80, "Alpha", Some("2026-04-01T09:00:00Z")),
            key(4, 81, "Alpha", Some("2026-04-30T09:00:00Z")),
        ];
        let months = build_directory_months(entries.into_iter(), 4);
        assert_eq!(months[0].target_page, 1);
        assert_eq!(months[0].dates[0].title, "2026-04-30");
        assert_eq!(months[0].dates[0].target_page, 2);
        assert_eq!(months[0].dates[1].target_page, 1);
    }

    #[test]
    fn undated_directory_keeps_global_refs_and_clamps_zero_page_size() {
        let entries = [
            key(7, 93, "Beta", None),
            key(8, 92, "Alpha", None),
            key(9, 91, "Beta", None),
            key(10, 90, "Alpha", None),
        ];
        let directory = build_directory_months(entries.iter().copied(), 3);
        assert_eq!(directory[0].dates[0].title, "未标注日期");
        assert_eq!(
            cards(&directory[0].dates[0].entry_cards),
            vec![(8, 92), (7, 93), (10, 90), (9, 91)]
        );
        let directory = build_directory_months(entries.iter().copied(), 0);
        assert_eq!(
            cards(&directory[0].dates[0].entry_cards),
            vec![(7, 93), (8, 92), (9, 91), (10, 90)]
        );
    }

    #[test]
    fn active_time_path_resolves_in_the_complete_directory_and_navigation() {
        let entries = [
            key(0, 1, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(1, 2, "Alpha", Some("2026-03-02T08:00:00Z")),
        ];
        let groups = group_entries_by_time_tree(entries.iter().copied(), 100);
        let directory = build_directory_months(entries.iter().copied(), 100);
        let nav = build_month_nav_items(&directory);
        let (month, date) = find_active_time_anchors(&groups, Some(0));
        assert_eq!(month.as_ref(), Some(&nav[0].anchor_id));
        assert_eq!(month.as_ref(), Some(&directory[0].anchor_id));
        assert_eq!(date.as_ref(), Some(&directory[0].dates[0].anchor_id));
    }

    #[test]
    fn active_source_path_resolves_in_the_complete_navigation() {
        let entries = [
            key(0, 1, "Alpha", Some("2026-04-03T08:00:00Z")),
            key(1, 2, "Beta", Some("2026-04-02T08:00:00Z")),
        ];
        let groups = group_entries_by_source_tree(entries.iter().copied(), 100);
        let (group_anchor, _) = find_active_source_anchors(&groups, Some(0));
        let nav = build_group_nav_items(&groups);
        assert_eq!(group_anchor.as_ref(), Some(&nav[0].anchor_id));
    }
}
