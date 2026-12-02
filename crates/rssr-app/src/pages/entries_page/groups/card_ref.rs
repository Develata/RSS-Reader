use rssr_domain::EntrySummary;
use std::sync::Arc;

/// 分组叶子指向完整可见列表中的文章。缓存的下标可能过期，文章 ID 决定卡片身份。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EntryCardRef {
    pub(crate) index: usize,
    pub(crate) id: i64,
}

impl EntryCardRef {
    pub(crate) fn resolve(self, entries: &[Arc<EntrySummary>]) -> Option<&Arc<EntrySummary>> {
        entries
            .get(self.index)
            .filter(|entry| entry.id == self.id)
            .or_else(|| entries.iter().find(|entry| entry.id == self.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64) -> Arc<EntrySummary> {
        Arc::new(EntrySummary {
            id,
            feed_id: 1,
            title: format!("Entry {id}"),
            feed_title: "Feed".into(),
            published_at: None,
            is_read: false,
            is_starred: false,
        })
    }

    #[test]
    fn cached_card_resolves_against_the_latest_snapshot_by_id() {
        let mut snapshot = [entry(1), entry(2)];
        let card = EntryCardRef { index: 0, id: 1 };
        assert!(Arc::ptr_eq(card.resolve(&snapshot).unwrap(), &snapshot[0]));
        snapshot.swap(0, 1);
        assert!(Arc::ptr_eq(card.resolve(&snapshot).unwrap(), &snapshot[1]));
        let out_of_bounds = EntryCardRef { index: usize::MAX, ..card };
        assert!(Arc::ptr_eq(out_of_bounds.resolve(&snapshot).unwrap(), &snapshot[1]));
        assert!(card.resolve(&snapshot[..1]).is_none());
    }
}
