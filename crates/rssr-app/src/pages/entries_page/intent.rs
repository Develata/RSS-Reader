pub(crate) use rssr_presentation::commands::EntriesPageIntent;

#[cfg(test)]
use rssr_domain::{EntriesWorkspacePatch, ReadFilter, StarredFilter};

#[cfg(test)]
pub(super) fn set_read_filter(value: ReadFilter) -> EntriesPageIntent {
    EntriesPageIntent::EditWorkspace(EntriesWorkspacePatch {
        read_filter: Some(value),
        ..Default::default()
    })
}

#[cfg(test)]
pub(super) fn set_starred_filter(value: StarredFilter) -> EntriesPageIntent {
    EntriesPageIntent::EditWorkspace(EntriesWorkspacePatch {
        starred_filter: Some(value),
        ..Default::default()
    })
}
