//! Page coordinates shared by the list and its directory.
use std::ops::Range;

pub const FIRST_PAGE_NUMBER: u32 = 1;

/// Directory references carry a zero-based index in the entire result.
pub fn page_for_index(index: usize, page_size: usize) -> u32 {
    let zero_based = index / page_size.max(1);
    u32::try_from(zero_based).unwrap_or(u32::MAX).saturating_add(1)
}

pub fn page_count(entry_count: usize, page_size: usize) -> u32 {
    entry_count.checked_sub(1).map_or(0, |last| page_for_index(last, page_size))
}

pub fn clamp_page(page: u32, total_pages: u32) -> u32 {
    page.clamp(FIRST_PAGE_NUMBER, total_pages.max(FIRST_PAGE_NUMBER))
}

/// A page past the end has no selectable rows. Navigation clamps its target first.
pub fn page_range(page: u32, page_size: usize, entry_count: usize) -> Range<usize> {
    let size = page_size.max(1);
    let page_index = page.saturating_sub(FIRST_PAGE_NUMBER) as usize;
    let start = page_index.saturating_mul(size).min(entry_count);
    start..start.saturating_add(size).min(entry_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_numbers_and_ranges_agree_at_the_ends_of_the_list() {
        for (entries, size, requested, total, page, range) in [
            (0, 2, 9, 0, 1, 0..0),
            (3, 0, 0, 3, 1, 0..1),
            (4, 2, 2, 2, 2, 2..4),
            (5, 2, u32::MAX, 3, 3, 4..5),
        ] {
            assert_eq!(page_count(entries, size), total);
            assert_eq!(clamp_page(requested, total), page);
            assert_eq!(page_range(page, size, entries), range);
            assert!(range.into_iter().all(|index| page_for_index(index, size) == page));
        }
        assert_eq!(page_range(4, 2, 5), 5..5);
        assert_eq!(page_range(u32::MAX, usize::MAX, 5), 5..5);
    }
}
