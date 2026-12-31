//! Page projection and full-directory reuse for one result set.
use crate::pagination::{clamp_page, page_count, page_range};
use std::{collections::BTreeSet, ops::Range, sync::Arc};

use crate::directory::{DirectoryPage, EntriesDirectory};
use rssr_domain::{EntrySummary, FeedSummary};

use super::groups::{
    EntryGroupKey, EntryMonthGroup, EntrySourceGroup, build_directory_months,
    build_directory_sources, build_group_nav_items, build_month_nav_items,
    find_active_source_anchors, find_active_time_anchors, group_entries_by_source_tree,
    group_entries_by_time_tree,
};
use rssr_domain::EntryGroupingPreference as EntryGroupingMode;

/// The cache may outlive a change to a title or flags. Expose only grouping
/// keys so a caller cannot read stale article state through this projection.
#[derive(Clone)]
struct GroupingEntries(Arc<Vec<Arc<EntrySummary>>>);

impl GroupingEntries {
    /// 只做 `Arc` 指针拷贝。
    fn new(entries: &Arc<Vec<Arc<EntrySummary>>>) -> Self {
        Self(Arc::clone(entries))
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    /// 借出分组键。下标是**完整可见列表**中的绝对下标。
    fn grouping_keys(&self, range: Range<usize>) -> impl Iterator<Item = EntryGroupKey<'_>> {
        let start = range.start;
        self.0[range].iter().enumerate().map(move |(offset, entry)| EntryGroupKey {
            index: start + offset,
            id: entry.id,
            feed_id: entry.feed_id,
            feed_title: entry.feed_title.as_str(),
            published_at: entry.published_at,
        })
    }
}

impl PartialEq for GroupingEntries {
    // OffsetDateTime compares instants. Also compare offsets, since two
    // representations of one instant can place a card on different days.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.0.len() == other.0.len()
                && self.0.iter().zip(other.0.iter()).all(|(left, right)| {
                    // 没被改动的条目共享同一个 Arc，指针相等即可短路。
                    Arc::ptr_eq(left, right)
                        || (left.id == right.id
                            && left.feed_id == right.feed_id
                            && left.published_at == right.published_at
                            && left.published_at.map(|at| at.offset())
                                == right.published_at.map(|at| at.offset())
                            && left.feed_title == right.feed_title)
                }))
    }
}

/// Narrow projection of one page. Snapshots share the list's existing Arcs.
/// On a single-feed route the source filter is always absent.
#[derive(Clone, PartialEq)]
pub struct EntriesPresenterInput {
    pub directory: DirectoryInput,
    pub archived_count: usize,
    pub truncated: bool,
    pub current_page: u32,
    pub feeds: Arc<Vec<FeedSummary>>,
    pub feed_id: Option<i64>,
}

impl EntriesPresenterInput {
    fn has_source_filter(&self) -> bool {
        self.feed_id.is_none()
    }

    /// Hosts which can display the feed snapshot directly can separate it
    /// from the list projection. The returned input won't copy filter labels
    /// during pagination. A single-feed route never offers a source filter.
    pub fn split_sources(mut self) -> (Self, Arc<Vec<FeedSummary>>) {
        let feeds = std::mem::take(&mut self.feeds);
        let choices = if self.has_source_filter() { feeds } else { Arc::default() };
        (self, choices)
    }
}

#[derive(Clone, PartialEq)]
pub struct DirectoryInput {
    entries: GroupingEntries,
    page_size: usize,
    mode: EntryGroupingMode,
}

impl DirectoryInput {
    /// Use the localized article list in its existing reading order.
    pub fn new(
        entries: &Arc<Vec<Arc<EntrySummary>>>,
        page_size: usize,
        mode: EntryGroupingMode,
    ) -> Self {
        Self { entries: GroupingEntries::new(entries), page_size: page_size.max(1), mode }
    }

    fn build(&self) -> EntriesDirectory {
        let keys = self.entries.grouping_keys(0..self.entries.len());
        match self.mode {
            EntryGroupingMode::Time => {
                let months = build_directory_months(keys, self.page_size);
                EntriesDirectory {
                    nav_items: build_month_nav_items(&months),
                    months,
                    ..Default::default()
                }
            }
            EntryGroupingMode::Source => {
                let groups = group_entries_by_source_tree(keys, self.page_size);
                EntriesDirectory {
                    nav_items: build_group_nav_items(&groups),
                    sources: build_directory_sources(groups),
                    ..Default::default()
                }
            }
        }
    }
}

/// One directory per mounted page instance, shared by successive pagination results.
#[derive(Default)]
pub struct EntriesDirectoryCache(Option<(DirectoryInput, Arc<EntriesDirectory>)>);

impl EntriesDirectoryCache {
    /// A reader needs the full directory and one current path. Projecting list
    /// cards, selection, source choices or a second page is unnecessary.
    pub fn reader_model(
        &mut self,
        listing: &super::reader_directory::ReaderListing,
        entries: &Arc<Vec<Arc<EntrySummary>>>,
        entry_id: i64,
    ) -> crate::directory::DirectoryModel {
        let input = DirectoryInput::new(entries, listing.page_size, listing.grouping);
        crate::directory::DirectoryModel::in_reader(
            self.resolve(&input),
            Arc::clone(entries),
            input.page_size,
            entry_id,
        )
    }

    fn resolve(&mut self, input: &DirectoryInput) -> Arc<EntriesDirectory> {
        if let Some((previous, directory)) = &self.0
            && previous == input
        {
            return Arc::clone(directory);
        }
        let directory = Arc::new(input.build());
        self.0 = Some((input.clone(), Arc::clone(&directory)));
        directory
    }
}

#[derive(Clone, PartialEq)]
pub struct EntriesPagePresenter {
    pub archived_count: usize,
    /// 透传，同 `archived_count`。
    pub truncated: bool,
    pub visible_entries_len: usize,
    pub total_pages: u32,
    pub source_filter_options: Vec<(i64, String, String, u64)>,
    pub source_grouped_entries: Vec<EntrySourceGroup>,
    pub time_grouped_entries: Vec<EntryMonthGroup>,
    pub default_expanded_directory_sections: BTreeSet<String>,
    pub directory_page: Arc<DirectoryPage>,
}

impl EntriesPagePresenter {
    /// A one-off projection. Retain a cache for repeated calls to `project`.
    pub fn from_input(input: &EntriesPresenterInput) -> Self {
        Self::project(input, &mut EntriesDirectoryCache::default())
    }

    /// Project the current page and reuse its full directory. The host looks
    /// up each card's latest title and flags by absolute index and article ID.
    pub fn project(input: &EntriesPresenterInput, cache: &mut EntriesDirectoryCache) -> Self {
        let archived_count = input.archived_count;

        let visible_entries_len = input.directory.entries.len();
        let page_size = input.directory.page_size;
        let total_pages = page_count(visible_entries_len, page_size);
        let current_page = clamp_page(input.current_page, total_pages);
        let range = page_range(current_page, page_size, visible_entries_len);
        let page_start = if range.is_empty() { 0 } else { range.start + 1 };
        let page_end = range.end;
        // 按订阅浏览时没有来源筛选项——这条不变量在使用点强制执行。
        let source_filter_options = if input.has_source_filter() {
            input
                .feeds
                .iter()
                .map(|feed| (feed.id, feed.title.clone(), feed.url.clone(), feed.unread_count))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };

        let directory = cache.resolve(&input.directory);
        let current_entry = range.clone().next();
        let paged_keys = input.directory.entries.grouping_keys(range);
        let grouping = match input.directory.mode {
            EntryGroupingMode::Time => GroupingOutcome::by_time(
                group_entries_by_time_tree(paged_keys, page_size),
                current_entry,
            ),
            EntryGroupingMode::Source => GroupingOutcome::by_source(
                group_entries_by_source_tree(paged_keys, page_size),
                current_entry,
            ),
        };

        Self {
            archived_count,
            truncated: input.truncated,
            visible_entries_len,
            total_pages,
            source_filter_options,
            source_grouped_entries: grouping.source_grouped_entries,
            time_grouped_entries: grouping.time_grouped_entries,
            default_expanded_directory_sections: grouping.default_expanded_directory_sections,
            directory_page: Arc::new(DirectoryPage {
                current_page,
                page_size,
                page_start,
                page_end,
                active_group_anchor: grouping.active_group_anchor,
                active_directory_anchor: grouping.active_directory_anchor,
                directory,
            }),
        }
    }
}

/// 当页卡片、默认展开节和首条文章所在的目录路径。
struct GroupingOutcome {
    time_grouped_entries: Vec<EntryMonthGroup>,
    source_grouped_entries: Vec<EntrySourceGroup>,
    default_expanded_directory_sections: BTreeSet<String>,
    active_group_anchor: Option<String>,
    active_directory_anchor: Option<String>,
}

impl GroupingOutcome {
    fn by_time(paged_groups: Vec<EntryMonthGroup>, current_entry: Option<usize>) -> Self {
        let default_expanded_directory_sections =
            paged_groups.iter().map(|group| group.anchor_id.clone()).collect();
        let (active_group_anchor, active_directory_anchor) =
            find_active_time_anchors(&paged_groups, current_entry);

        Self {
            time_grouped_entries: paged_groups,
            source_grouped_entries: Vec::new(),
            default_expanded_directory_sections,
            active_group_anchor,
            active_directory_anchor,
        }
    }

    fn by_source(paged_groups: Vec<EntrySourceGroup>, current_entry: Option<usize>) -> Self {
        let default_expanded_directory_sections =
            paged_groups.iter().map(|group| group.anchor_id.clone()).collect();
        let (active_group_anchor, active_directory_anchor) =
            find_active_source_anchors(&paged_groups, current_entry);

        Self {
            time_grouped_entries: Vec::new(),
            source_grouped_entries: paged_groups,
            default_expanded_directory_sections,
            active_group_anchor,
            active_directory_anchor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A CPU probe for the source tree alone, excluding key construction.
    #[test]
    #[ignore = "manual performance measurement"]
    fn measure_source_tree() {
        use std::{hint::black_box, time::Instant};
        let start_at = time::macros::datetime!(2026-09-01 08:00 UTC);
        let names: Vec<_> = (0..40).map(|i| format!("来源 {i}")).collect();
        for count in [800, 2000, 5000] {
            let keys: Vec<_> = (0..count)
                .map(|i| EntryGroupKey {
                    index: i,
                    id: i as i64,
                    feed_id: (i % 40) as i64,
                    feed_title: &names[i % 40],
                    published_at: Some(start_at - time::Duration::hours(i as i64 * 7)),
                })
                .collect();
            let start = Instant::now();
            for _ in 0..300 {
                black_box(group_entries_by_source_tree(black_box(&keys).iter().copied(), 50));
            }
            println!("entries={count} source_tree_ns={}", start.elapsed().as_nanos() / 300);
        }
    }
}
