//! Per-list admission and ordered completion of article writes.
use rssr_domain::{EntryBatchAction, EntryBatchRequest};
use std::{collections::BTreeSet, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryWriteAvailability {
    Ready,
    Pending,
    BlockedByBatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchPhase {
    Preview,
    Writing,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArticleWrites {
    pending: Arc<BTreeSet<i64>>,
    batch: Option<BatchPhase>,
    generation: u64,
}

impl ArticleWrites {
    pub fn availability(&self, id: i64) -> EntryWriteAvailability {
        if self.pending.contains(&id) {
            EntryWriteAvailability::Pending
        } else if self.batch_busy() {
            EntryWriteAvailability::BlockedByBatch
        } else {
            EntryWriteAvailability::Ready
        }
    }

    pub fn start_entry(&mut self, id: i64) -> Option<EntryWrite> {
        if self.availability(id) != EntryWriteAvailability::Ready {
            return None;
        }
        Arc::make_mut(&mut self.pending).insert(id);
        Some(EntryWrite(id))
    }

    pub fn finish_entry(&mut self, id: i64) {
        Arc::make_mut(&mut self.pending).remove(&id);
    }

    pub fn batch_busy(&self) -> bool {
        self.batch.is_some()
    }

    pub fn can_start_batch(&self, selected: &BTreeSet<i64>) -> bool {
        !selected.is_empty() && !self.batch_busy() && self.pending.is_empty()
    }

    /// Admit and freeze the selected IDs in the same transition.
    pub fn start_batch(
        &mut self,
        selected: &BTreeSet<i64>,
        action: EntryBatchAction,
        phase: BatchPhase,
    ) -> Option<(BatchWrite, EntryBatchRequest)> {
        if !self.can_start_batch(selected) {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        self.batch = Some(phase);
        let request = EntryBatchRequest { entry_ids: selected.iter().copied().collect(), action };
        Some((BatchWrite(self.generation), request))
    }

    pub fn cancel_preview(&mut self) {
        if self.batch != Some(BatchPhase::Writing) {
            self.generation = self.generation.wrapping_add(1);
            self.batch = None;
        }
    }

    pub fn finish_batch(&mut self) {
        self.batch = None;
    }
}

/// T is the host's result payload. Publishing it preserves its position relative
/// to the row unlock and to any follow-up read.
#[derive(Debug, PartialEq, Eq)]
pub enum WriteEffect<T> {
    Publish(T),
    FinishEntry(i64),
    Reread,
}

pub struct EntryWrite(i64);

impl EntryWrite {
    pub fn complete<T>(
        self,
        receipts: impl IntoIterator<Item = T>,
        changes_read: impl Fn(&T) -> bool,
    ) -> impl Iterator<Item = WriteEffect<T>> {
        let mut receipts = receipts.into_iter().fuse();
        let mut finish = Some(self.0);
        let mut reread = false;
        std::iter::from_fn(move || {
            if let Some(receipt) = receipts.next() {
                reread |= changes_read(&receipt);
                return Some(WriteEffect::Publish(receipt));
            }
            if let Some(id) = finish.take() {
                return Some(WriteEffect::FinishEntry(id));
            }
            std::mem::take(&mut reread).then_some(WriteEffect::Reread)
        })
    }
}

pub struct BatchWrite(u64);

impl BatchWrite {
    /// Check the generation before touching an obsolete reply's payload.
    pub fn complete<T, I: IntoIterator<Item = T>, F: Fn(&T) -> bool>(
        self,
        writes: &ArticleWrites,
        receipts: I,
        applied: F,
    ) -> impl Iterator<Item = WriteEffect<T>> + use<T, I, F> {
        let accepted = (self.0 == writes.generation).then_some(receipts);
        accepted.into_iter().flatten().flat_map(move |receipt| {
            let reread = applied(&receipt);
            [Some(WriteEffect::Publish(receipt)), reread.then_some(WriteEffect::Reread)]
                .into_iter()
                .flatten()
        })
    }
}

pub fn selection_applied_message(action: EntryBatchAction, count: u64) -> String {
    let verb = match action {
        EntryBatchAction::MarkRead => "标为已读",
        EntryBatchAction::Archive => "归档",
    };
    format!("已{verb} {count} 篇所选文章。")
}
