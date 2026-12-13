//! Exercise the public interface with no UI, async runtime or storage.
use rssr_presentation::subscriptions::{
    ConfigFingerprint, Delivery, Request,
    exchange::{Confirmation, Decision, Exchange, Format, Submission, Work},
};

fn submitted(decision: Decision) -> Submission {
    let Decision::Run(task) = decision else { panic!("expected an accepted transfer") };
    task
}

fn snapshot() -> ConfigFingerprint {
    ConfigFingerprint::compute(Vec::new(), &Default::default())
}

#[test]
fn destructive_confirmation_is_exclusive_and_bound_to_the_shown_snapshot() {
    let mut state = Exchange::default();
    assert_eq!(state.import_config(), Decision::NeedsSnapshot);
    assert_eq!(state.remove(5, "Same"), Decision::Confirm);
    assert_eq!(state.remove(6, "Same"), Decision::Confirm);
    assert!(!state.cancel_remove(5));
    assert_eq!(state.confirmation(), Some(Confirmation::Remove(6)));
    assert!(state.cancel_remove(6));
    assert!(!state.cancel_remove(6));
    assert!(!state.show_snapshot(snapshot()));
    assert_eq!(state.remove(6, "Same"), Decision::Confirm);
    assert_eq!(state.import_config(), Decision::Confirm);
    assert!(!state.cancel_remove(6));
    let mut settings = Default::default();
    assert!(!state.show_snapshot(ConfigFingerprint::compute(Vec::new(), &settings)));
    assert_eq!(state.confirmation(), Some(Confirmation::ImportConfig));
    settings.refresh_interval_minutes += 1;
    let updated = ConfigFingerprint::compute(vec![], &settings);
    assert!(state.show_snapshot(updated.clone()));
    assert_eq!(state.confirmation(), None);
    assert_eq!(state.import_config(), Decision::Confirm);
    let task = submitted(state.import_config());
    assert_eq!(task.into_work(), Work::ImportConfig { raw: String::new(), expected: updated });
}

#[test]
fn only_the_matching_delete_can_release_all_delete_buttons() {
    let mut state = Exchange::default();
    assert_eq!(state.remove(1, "One"), Decision::Confirm);
    let task = submitted(state.remove(1, "One"));
    assert!(!state.cancel_remove(1));
    state.change_text(Format::Opml, "next".into());
    assert_eq!(state.remove(1, "One"), Decision::Busy);
    assert_eq!(state.remove(2, "Two"), Decision::Busy);
    assert_eq!(state.removing(), Some(1));
    assert!(state.finish(task.ticket(), None));
    assert_eq!(state.remove(1, "One"), Decision::Confirm);
    let retry = submitted(state.remove(1, "One"));
    assert!(!state.finish(task.ticket(), None));
    assert_eq!(state.removing(), Some(1));
    assert!(state.finish(retry.ticket(), None));
    assert_eq!(state.removing(), None);
}

#[test]
fn confirmed_import_keeps_its_own_draft_and_does_not_cancel_a_new_prompt() {
    let mut state = Exchange::default();
    state.show_snapshot(snapshot());
    state.change_text(Format::Config, " submitted ".into());
    assert_eq!(state.import_config(), Decision::Confirm);
    state.change_text(Format::Opml, "<opml/>".into());
    assert_eq!(state.import_config(), Decision::Confirm);
    let task = submitted(state.import_config());
    let ticket = task.ticket();
    assert_eq!(
        task.into_work(),
        Work::ImportConfig { raw: " submitted ".into(), expected: snapshot() }
    );
    state.change_text(Format::Config, "next".into());
    assert_eq!(state.remove(2, "Two"), Decision::Confirm);
    assert_eq!(state.import_config(), Decision::Busy);
    assert!(state.finish(ticket, None));
    assert_eq!(state.text(Format::Config), "next");
    assert_eq!(state.confirmation(), Some(Confirmation::Remove(2)));
    assert_eq!(state.import_config(), Decision::Confirm);
    let retry = submitted(state.import_config());
    assert!(!state.finish(ticket, None));
    assert!(state.importing(Format::Config));
    assert!(state.finish(retry.ticket(), None));
}

#[test]
fn opml_import_is_immediate_and_a_retry_owns_its_receipt() {
    let mut state = Exchange::default();
    state.change_text(Format::Opml, " <opml/> ".into());
    assert_eq!(state.remove(5, "A"), Decision::Confirm);
    let task = state.import_opml().unwrap();
    let ticket = task.ticket();
    assert_eq!(task.into_work(), Work::ImportOpml { raw: " <opml/> ".into() });
    assert_eq!(state.confirmation(), None);
    state.change_text(Format::Opml, "next".into());
    assert!(state.import_opml().is_none());
    assert!(state.finish(ticket, None));
    let retry = state.import_opml().unwrap();
    assert!(!state.finish(ticket, None));
    assert!(state.importing(Format::Opml));
    assert!(state.finish(retry.ticket(), None));
    assert_eq!(state.text(Format::Opml), "next");
}

#[test]
fn editing_even_back_to_the_same_value_invalidates_the_export_batch() {
    for format in [Format::Config, Format::Opml] {
        let mut state = Exchange::default();
        state.change_text(format, "old".into());
        let first = state.export(format).unwrap().ticket();
        state.change_text(format, "edited".into());
        state.change_text(format, "old".into());
        assert!(state.export(format).is_none());
        assert!(!state.finish(first, Some("stale".into())));
        assert_eq!(state.text(format), "old");
        let next = state.export(format).unwrap().ticket();
        assert!(!state.finish(first, Some("duplicate".into())));
        assert!(state.exporting(format));
        assert!(state.finish(next, Some("export".into())));
        assert_eq!(state.text(format), "export");
        let failed = state.export(format).unwrap();
        assert!(state.finish(failed.ticket(), None));
        assert_eq!(state.text(format), "export");
        assert!(!state.exporting(format));
    }
}

#[test]
fn each_format_owns_its_text_and_only_config_import_outlives_the_page() {
    let mut state = Exchange::default();
    state.show_snapshot(snapshot());
    let json = state.export(Format::Config).unwrap().ticket();
    let xml = state.export(Format::Opml).unwrap().ticket();
    state.change_text(Format::Config, "new JSON".into());
    assert!(state.finish(xml, Some("exported XML".into())));
    assert!(!state.finish(json, Some("old JSON".into())));
    assert_eq!(state.text(Format::Config), "new JSON");
    assert_eq!(state.text(Format::Opml), "exported XML");
    let opml = state.import_opml().unwrap().ticket();
    assert_eq!(state.remove(1, "A"), Decision::Confirm);
    let remove = submitted(state.remove(1, "A")).ticket();
    for ticket in [remove, xml, json, opml] {
        assert_eq!(ticket.request(), Request::PageTask);
        assert_eq!(ticket.request().delivery(false, || panic!(), || panic!()), Delivery::Discard);
    }
    assert_eq!(state.import_config(), Decision::Confirm);
    let import = submitted(state.import_config()).ticket();
    assert_eq!(import.request(), Request::ImportConfig);
    assert_eq!(import.request().delivery(false, || panic!(), || panic!()), Delivery::Shell);
}
