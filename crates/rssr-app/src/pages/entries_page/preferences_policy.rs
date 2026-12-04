//! Reconcile the transaction receipt with choices the page still shows locally.
use rssr_domain::{EntriesWorkspacePatch, EntriesWorkspaceState};

pub(super) fn reconcile(
    stored: &EntriesWorkspaceState,
    edits: &mut EntriesWorkspacePatch,
) -> EntriesWorkspaceState {
    fn acknowledge<T: PartialEq>(edit: &mut Option<T>, stored: &T) {
        if edit.as_ref() == Some(stored) {
            *edit = None;
        }
    }
    acknowledge(&mut edits.grouping_mode, &stored.grouping_mode);
    acknowledge(&mut edits.show_archived, &stored.show_archived);
    acknowledge(&mut edits.read_filter, &stored.read_filter);
    acknowledge(&mut edits.starred_filter, &stored.starred_filter);
    acknowledge(&mut edits.selected_feed_urls, &stored.selected_feed_urls);
    let mut visible = stored.clone();
    edits.clone().apply_to(&mut visible);
    visible
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_domain::ReadFilter;

    #[test]
    fn receipt_adopts_remote_fields_and_keeps_later_local_choices() {
        let stored = EntriesWorkspaceState {
            show_archived: true,
            selected_feed_urls: vec!["new".into()],
            ..Default::default()
        };
        let mut edits = EntriesWorkspacePatch {
            read_filter: Some(ReadFilter::UnreadOnly),
            show_archived: Some(true),
            ..Default::default()
        };
        let visible = reconcile(&stored, &mut edits);
        assert_eq!(visible.selected_feed_urls, ["new"]);
        assert!(visible.show_archived);
        assert_eq!(visible.read_filter, ReadFilter::UnreadOnly);
        assert_eq!(
            edits,
            EntriesWorkspacePatch {
                read_filter: Some(ReadFilter::UnreadOnly),
                ..Default::default()
            }
        );
    }
}
