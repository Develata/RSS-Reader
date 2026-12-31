//! Source-filter editing policy; no UI, storage, or host dependencies.
use std::collections::{BTreeMap, BTreeSet};

use super::Selection;

#[derive(Default)]
pub struct SourceFilterDraft {
    // Each available URL has exactly one flag. The count is the number of
    // true flags, so testing "all" does not have to compare two sets.
    choices: BTreeMap<String, bool>,
    selected: usize,
    search: String,
    query: String,
}

impl SourceFilterDraft {
    pub fn begin(available: BTreeSet<String>, applied: &[String]) -> Self {
        let all = applied.is_empty();
        let mut draft = Self {
            selected: if all { available.len() } else { 0 },
            choices: available.into_iter().map(|url| (url, all)).collect(),
            ..Self::default()
        };
        for url in applied {
            draft.set_selected(url, true);
        }
        draft
    }

    pub fn reconcile(&mut self, available: BTreeSet<String>) {
        // New sources stay unchecked while editing; removed sources cannot
        // keep the count/apply button alive or leak into an applied filter.
        if self.choices.keys().eq(available.iter()) {
            return;
        }
        self.choices = available
            .into_iter()
            .map(|url| {
                let selected = self.is_selected(&url);
                (url, selected)
            })
            .collect();
        self.selected = self.choices.values().filter(|&&selected| selected).count();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn selected_count(&self) -> usize {
        self.selected
    }

    pub fn selection(&self) -> Selection {
        if self.selected == 0 {
            Selection::Empty
        } else if self.selected == self.choices.len() {
            Selection::All
        } else {
            Selection::Partial
        }
    }

    pub fn is_selected(&self, url: &str) -> bool {
        self.choices.get(url).copied().unwrap_or(false)
    }

    pub fn set_selected(&mut self, url: &str, selected: bool) {
        let Some(flag) = self.choices.get_mut(url) else { return };
        if *flag == selected {
            return;
        }
        *flag = selected;
        if selected {
            self.selected += 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn toggle_all(&mut self) {
        let select = self.selection() != Selection::All;
        for flag in self.choices.values_mut() {
            *flag = select;
        }
        self.selected = if select { self.choices.len() } else { 0 };
    }

    /// None means no valid choice. Some([]) preserves the existing "all" wire
    /// representation; an empty draft must never silently become "all".
    pub fn apply_value(&self) -> Option<Vec<String>> {
        match self.selection() {
            Selection::Empty => None,
            Selection::All => Some(Vec::new()),
            Selection::Partial => {
                let mut urls = Vec::with_capacity(self.selected);
                urls.extend(self.choices.iter().filter(|(_, on)| **on).map(|(url, _)| url.clone()));
                Some(urls)
            }
        }
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn set_search(&mut self, search: String) {
        self.query = search.trim().to_lowercase();
        self.search = search;
    }

    pub fn matches(&self, title: &str, url: &str) -> bool {
        self.query.is_empty()
            || title.to_lowercase().contains(&self.query)
            || url.to_lowercase().contains(&self.query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sources(urls: &[&str]) -> BTreeSet<String> {
        urls.iter().map(|url| (*url).to_owned()).collect()
    }

    #[test]
    fn opening_all_and_subset_preserves_the_existing_filter_encoding() {
        let all = SourceFilterDraft::begin(sources(&["a", "b", "c"]), &[]);
        assert_eq!(all.selection(), Selection::All);
        assert_eq!(all.selected_count(), 3);
        assert_eq!(all.apply_value(), Some(vec![]));
        let partial = SourceFilterDraft::begin(
            sources(&["a", "b", "c"]),
            &["c".into(), "a".into(), "missing".into(), "a".into()],
        );
        assert_eq!(partial.selection(), Selection::Partial);
        assert_eq!(partial.apply_value(), Some(vec!["a".into(), "c".into()]));
    }

    #[test]
    fn empty_selection_and_no_available_sources_cannot_apply_as_all() {
        for (available, applied) in
            [(sources(&[]), vec![]), (sources(&["a"]), vec!["removed".into()])]
        {
            let mut draft = SourceFilterDraft::begin(available, &applied);
            assert_eq!(draft.selection(), Selection::Empty);
            assert_eq!(draft.apply_value(), None);
            draft.set_selected("unknown", true);
            assert_eq!(draft.apply_value(), None);
        }
    }

    #[test]
    fn toggle_all_uses_all_sources_even_when_search_hides_some() {
        let mut draft = SourceFilterDraft::begin(sources(&["a", "b", "c"]), &[]);
        draft.set_search("a".into());
        draft.toggle_all();
        assert_eq!(draft.selection(), Selection::Empty);
        assert_eq!(draft.apply_value(), None);
        draft.set_selected("b", true);
        assert_eq!(draft.selection(), Selection::Partial);
        draft.toggle_all();
        assert_eq!(draft.selected_count(), 3);
        assert_eq!(draft.selection(), Selection::All);
    }

    #[test]
    fn search_matches_name_or_url_without_changing_selection() {
        let mut draft = SourceFilterDraft::begin(sources(&["https://A/feed", "b"]), &[]);
        draft.set_search("  TECH  ".into());
        assert_eq!(draft.search(), "  TECH  ");
        assert!(draft.matches("技术 Tech", "https://a/feed"));
        assert!(!draft.matches("其他", "https://a/feed"));
        draft.set_search("HTTPS://a".into());
        assert!(draft.matches("其他", "https://A/feed"));
        draft.set_search("技术".into());
        assert!(draft.matches("技术周刊", "b"));
        assert_eq!(draft.selected_count(), 2);
        assert_eq!(draft.apply_value(), Some(vec![]));
    }

    #[test]
    fn edits_and_cancel_do_not_mutate_the_applied_filter() {
        let applied = vec!["a".to_string()];
        let mut draft = SourceFilterDraft::begin(sources(&["a", "b"]), &applied);
        draft.set_selected("b", true);
        draft.set_search("query".into());
        draft.clear();
        assert_eq!(applied, vec!["a"]);
        assert_eq!(draft.apply_value(), None);
        let reopened = SourceFilterDraft::begin(sources(&["a", "b"]), &applied);
        assert_eq!(reopened.apply_value(), Some(vec!["a".into()]));
        assert_eq!(reopened.search(), "");
    }

    #[test]
    fn source_updates_keep_surviving_choices_but_do_not_select_new_sources() {
        let mut draft = SourceFilterDraft::begin(sources(&["a", "b"]), &[]);
        draft.set_search("query".into());
        draft.reconcile(sources(&["b", "c"]));
        assert!(!draft.is_selected("a"));
        assert!(draft.is_selected("b"));
        assert!(!draft.is_selected("c"));
        assert_eq!(draft.selected_count(), 1);
        assert_eq!(draft.apply_value(), Some(vec!["b".into()]));
        assert_eq!(draft.search(), "query");
        draft.reconcile(sources(&["c"]));
        assert_eq!(draft.selection(), Selection::Empty);
        assert_eq!(draft.apply_value(), None);
    }

    #[test]
    fn removing_unselected_sources_can_make_the_remaining_choice_all() {
        let mut draft = SourceFilterDraft::begin(sources(&["a", "b"]), &["a".into()]);
        draft.reconcile(sources(&["a"]));
        assert_eq!(draft.selection(), Selection::All);
        assert_eq!(draft.apply_value(), Some(vec![]));
        draft.reconcile(sources(&[]));
        assert_eq!(draft.apply_value(), None);
    }

    #[test]
    fn draft_matches_a_set_model_across_every_three_source_transition() {
        // Exhaust all initial sets, applied selections and subsequent changes.
        // Checking after each step also catches counters drifting on repeated input.
        let subset = |mask: usize| -> BTreeSet<String> {
            ["a", "b", "c"]
                .into_iter()
                .enumerate()
                .filter(|(bit, _)| mask & (1 << bit) != 0)
                .map(|(_, url)| url.to_owned())
                .collect()
        };
        let check = |draft: &SourceFilterDraft,
                     available: &BTreeSet<String>,
                     selected: &BTreeSet<String>| {
            let (state, value) = if selected.is_empty() {
                (Selection::Empty, None)
            } else if selected == available {
                (Selection::All, Some(vec![]))
            } else {
                (Selection::Partial, Some(selected.iter().cloned().collect()))
            };
            assert_eq!(draft.selection(), state);
            assert_eq!(draft.apply_value(), value);
            assert_eq!(draft.selected_count(), selected.len());
            for url in ["a", "b", "c", "absent"] {
                assert_eq!(draft.is_selected(url), selected.contains(url));
            }
        };
        for initial in (0..8).map(subset) {
            for applied in (0..8).map(subset) {
                for next in (0..8).map(subset) {
                    let mut draft = SourceFilterDraft::begin(
                        initial.clone(),
                        &applied.iter().cloned().collect::<Vec<_>>(),
                    );
                    let mut selected =
                        if applied.is_empty() { initial.clone() } else { &initial & &applied };
                    check(&draft, &initial, &selected);
                    draft.reconcile(next.clone());
                    selected = &selected & &next;
                    check(&draft, &next, &selected);
                    for url in ["absent", "a", "b", "c"] {
                        for on in [true, true, false, false] {
                            draft.set_selected(url, on);
                            if on && next.contains(url) {
                                selected.insert(url.to_owned());
                            } else {
                                selected.remove(url);
                            }
                            check(&draft, &next, &selected);
                        }
                    }
                    draft.toggle_all();
                    check(&draft, &next, &next);
                    draft.toggle_all();
                    check(&draft, &next, &BTreeSet::new());
                }
            }
        }
    }
}
