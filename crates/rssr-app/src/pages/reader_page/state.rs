#[cfg(test)]
pub(crate) use rssr_presentation::commands::ReaderPageLoadedContent;
pub(crate) use rssr_presentation::reader::{ReaderFlag, ReaderPageState};

#[cfg(test)]
mod tests {
    use super::ReaderPageState;

    #[test]
    fn starting_a_visit_also_clears_the_previous_article_header() {
        use rssr_presentation::reader::ReaderMetadata;
        let mut state = ReaderPageState::new();
        for id in [1, 1, 2] {
            state.metadata = ReaderMetadata {
                title: "Story".into(),
                source: "Feed".into(),
                author: Some("Author".into()),
                original_url: Some("https://example.invalid/story".into()),
                published_at: "2026-09-02 12:00 UTC".into(),
            };
            state.begin_loading(id);
            assert_eq!(state.metadata, ReaderMetadata::loading());
        }
    }

    #[test]
    fn load_state_tracks_current_content_and_clears_failure_on_retry() {
        let mut state = ReaderPageState::new();
        assert_eq!(state.load_state(1), "pending");
        state.begin_loading(1);
        assert_eq!(state.load_state(1), "pending");
        state.content_loaded = true;
        assert_eq!(state.load_state(1), "loaded");
        assert_eq!(state.load_state(2), "pending");

        state.error = Some("load failed".into());
        assert_eq!(state.load_state(1), "error");
        assert_eq!(state.load_state(2), "pending");
        state.begin_loading(1);
        assert_eq!(state.load_state(1), "pending");
        state.content_loaded = true;
        assert_eq!(state.load_state(1), "loaded");
    }
}
