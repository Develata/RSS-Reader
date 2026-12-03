//! Which browsing preferences to write. The session owns the queue and runs the writes.
use rssr_domain::EntriesWorkspaceState;

pub(super) fn can_schedule_save(captured_loaded: bool, currently_loaded: bool) -> bool {
    captured_loaded && currently_loaded
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum SaveAction {
    Skip,
    ReplacePending,
    Start,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct SavePlan {
    pub consume_recovered: bool,
    pub action: SaveAction,
}

/// Once preferences are ready, decide synchronously, before any write can yield.
pub(super) fn plan_choice(
    next: &EntriesWorkspaceState,
    saving: bool,
    stored: Option<&EntriesWorkspaceState>,
    recovered: Option<&EntriesWorkspaceState>,
) -> SavePlan {
    if saving {
        // Even returning to the stored value is a choice: the active write may change it.
        return SavePlan { consume_recovered: false, action: SaveAction::ReplacePending };
    }
    let action = if recovered == Some(next) || stored == Some(next) {
        SaveAction::Skip
    } else {
        SaveAction::Start
    };
    SavePlan { consume_recovered: recovered.is_some(), action }
}

/// Keep the writer's baseline across consecutive writes, including after its page unmounts.
pub(super) fn next_after_save(
    stored: &mut Option<EntriesWorkspaceState>,
    confirmed: Option<&EntriesWorkspaceState>,
    outcome_unknown: bool,
    pending: Option<EntriesWorkspaceState>,
) -> Option<EntriesWorkspaceState> {
    if outcome_unknown {
        *stored = None;
    } else if let Some(confirmed) = confirmed {
        *stored = Some(confirmed.clone());
    }
    pending.filter(|choice| Some(choice) != stored.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rssr_domain::ReadFilter;

    fn preferences(filter: ReadFilter) -> EntriesWorkspaceState {
        EntriesWorkspaceState { read_filter: filter, ..Default::default() }
    }

    #[test]
    fn scheduling_requires_both_captured_and_live_readiness() {
        for currently_loaded in [false, true] {
            assert!(!can_schedule_save(false, currently_loaded));
            assert_eq!(can_schedule_save(true, currently_loaded), currently_loaded);
        }
    }

    #[test]
    fn only_an_idle_writer_consumes_the_recovered_choice() {
        let stored = preferences(ReadFilter::All);
        let recovered = preferences(ReadFilter::UnreadOnly);
        let edited = preferences(ReadFilter::ReadOnly);
        for (choice, saving, action, consume_recovered) in [
            (&stored, true, SaveAction::ReplacePending, false),
            (&recovered, true, SaveAction::ReplacePending, false),
            (&recovered, false, SaveAction::Skip, true),
            (&stored, false, SaveAction::Skip, true),
            (&edited, false, SaveAction::Start, true),
        ] {
            assert_eq!(
                plan_choice(choice, saving, Some(&stored), Some(&recovered)),
                SavePlan { action, consume_recovered }
            );
        }
        assert_eq!(plan_choice(&recovered, false, Some(&stored), None).action, SaveAction::Start);
        assert_eq!(plan_choice(&stored, false, Some(&stored), None).action, SaveAction::Skip);
        assert_eq!(plan_choice(&stored, false, None, None).action, SaveAction::Start);
    }

    #[test]
    fn receipts_compare_the_waiting_choice_with_the_last_known_value() {
        let a = preferences(ReadFilter::All);
        let b = preferences(ReadFilter::UnreadOnly);
        let mut stored = Some(a.clone());
        assert_eq!(next_after_save(&mut stored, Some(&b), false, Some(b.clone())), None);
        assert_eq!(stored.as_ref(), Some(&b));
        // A definite failure keeps that baseline. Only a different waiting choice proceeds.
        assert_eq!(next_after_save(&mut stored, None, false, Some(b.clone())), None);
        assert_eq!(next_after_save(&mut stored, None, false, Some(a.clone())), Some(a));
        assert_eq!(stored, Some(b));
    }

    #[test]
    fn an_unknown_outcome_only_sends_an_explicitly_waiting_choice() {
        let a = preferences(ReadFilter::All);
        let mut stored = Some(a.clone());
        assert_eq!(next_after_save(&mut stored, None, true, None), None);
        assert_eq!(stored, None);
        let mut stored = Some(a.clone());
        assert_eq!(next_after_save(&mut stored, Some(&a), true, Some(a.clone())), Some(a));
        assert_eq!(stored, None);
    }
}
