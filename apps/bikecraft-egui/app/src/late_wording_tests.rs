//! A refusal that comes before its wording (the drawings module still loading, or
//! its download failed) is worded in full once that arrives, on the same panel
//! and with no new tap. An edit or a closed panel drops it.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{MODULE, Status, TEXTS};
use crate::forms::{self, Kind};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type State = Option<BikeCraftApp>;

const PROJECTS: [&str; 4] = [
    include_str!("../../../../examples/gravel-mass.json"),
    include_str!("../../../../examples/gravel-seating.json"),
    include_str!("../../../../examples/albarda-custom-assembly.json"),
    include_str!("../../../../examples/gravel-drivetrain.json"),
];

fn harness(size: egui::Vec2, project: &str) -> Harness<'static, State> {
    TEXTS.set(Status::Ready);
    let mut h = Harness::builder().with_size(size).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false)).ui(ui)
        },
        None,
    );
    h.step();
    assert!(app(&mut h).load(serde_json::from_str(project).unwrap(), None, "opened", true));
    h
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

/// Types `text` into the panel's first numeric field and applies; false when the
/// panel has none.
fn refuse(h: &mut Harness<'static, State>, cmd: &'static str, text: &str) -> bool {
    app(h).close_panel();
    app(h).open_command(cmd);
    h.run_steps(4);
    if app(h).panel().is_none_or(|p| p.cmd != cmd) {
        return false;
    }
    let found = app(h).form().and_then(|form| form.fields.iter().position(|f| matches!(f.kind, Kind::Number { .. }) && f.enabled));
    let Some(index) = found else { return false };
    app(h).panel_mut().unwrap().draft[index] = text.into();
    h.run_steps(2);
    let accepted = app(h).apply_panel();
    h.run_steps(4);
    !accepted
}

fn error(h: &mut Harness<'static, State>) -> Option<String> {
    app(h).panel().and_then(|p| p.error.clone())
}

/// The general sentence is on screen and the engine's refusal waits for its words.
fn waits(h: &mut Harness<'static, State>) -> bool {
    app(h).panel().is_some_and(|p| p.wording_due()) && error(h).as_deref() == Some(Lang::It.t("refusal.fallback"))
}

/// Worded in full: said, announced once, and its field marked and in view.
fn assert_worded(h: &mut Harness<'static, State>, at: &str) {
    let said = error(h).unwrap_or_default();
    assert!(!said.is_empty() && said != Lang::It.t("refusal.fallback"), "{at}: {said:?}");
    assert!(app(h).engine.failure(said.clone()).core.is_none(), "{at}: engine text: {said}");
    // Once for the attempt: the general sentence if it was spoken before these words came.
    let general = Lang::It.t("refusal.fallback");
    let alerts = h.query_all_by(|n| n.role() == Role::Alert && n.label().is_some_and(|l| l == said || l == general)).count();
    assert_eq!(alerts, 1, "{at}: announced once: {said}");
    let visible = app(h).probe.window.or_else(|| app(h).probe.layout.and_then(|l| l.params)).expect("a panel");
    let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert_eq!(marked.len(), 1, "{at}: one marked field: {marked:?}");
    assert!(visible.contains_rect(marked[0].shrink(1.0)), "{at}: field {:?} outside {visible:?}", marked[0]);
}

fn has_retry(h: &Harness<'static, State>) -> bool {
    h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(Lang::It.t("diagram.retry"))).count() > 0
}

/// Every panel the sweep refuses before its words are here; one going missing fails.
const LATE: [&str; 21] = ["assisted_fit", "bags", "bottles", "chainline", "chainstays", "cranks", "fenders", "fork", "fork_travel", "lean", "pedals", "posture", "power_unit", "pump", "rack", "saddle", "seatpost", "seatstays", "steering", "stem", "uci"];

/// Every panel that can refuse before the wording is here, on a desktop and a phone.
#[test]
fn a_refusal_is_worded_when_its_wording_arrives() {
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(390.0, 844.0)] {
        let mut late = std::collections::BTreeSet::new();
        for project in PROJECTS {
            let mut h = harness(size, project);
            let mut commands = forms::commands();
            commands.sort_unstable();
            for cmd in commands {
                TEXTS.set(Status::Loading);
                if !refuse(&mut h, cmd, "9999999") || !waits(&mut h) {
                    continue;
                }
                TEXTS.set(Status::Ready);
                h.run_steps(8);
                assert_worded(&mut h, &format!("{size} {cmd}"));
                late.insert(cmd);
            }
        }
        assert_eq!(late.into_iter().collect::<Vec<_>>(), LATE, "{size}");
    }
}

/// After a failed download the general sentence stays with a Retry beside it.
#[test]
fn a_failed_download_offers_retry_and_the_refusal_is_worded_after_it() {
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(390.0, 844.0)] {
        let mut without = std::collections::BTreeSet::new();
        for project in PROJECTS {
            let mut h = harness(size, project);
            let mut commands = forms::commands();
            commands.sort_unstable();
            for cmd in commands {
                TEXTS.set(Status::Failed);
                if !refuse(&mut h, cmd, "9999999") || !waits(&mut h) {
                    continue;
                }
                // A phone's folded drawing opens first.
                let folded = (!has_retry(&h)).then(|| h.query_all_by_label(Lang::It.t("diagram.show")).next()).flatten();
                if let Some(fold) = folded {
                    fold.click();
                    h.run_steps(6);
                }
                if !has_retry(&h) {
                    without.insert(cmd);
                }
                // The Retry's load comes through.
                TEXTS.set(Status::Ready);
                h.run_steps(8);
                assert_worded(&mut h, &format!("{size} {cmd}"));
            }
        }
        assert_eq!(without.into_iter().collect::<Vec<_>>(), NO_RETRY, "{size}");
    }
}

const NO_RETRY: &[&str] = &[];

/// The general sentence shows at once, yet is spoken only if its rule's own has
/// not come within a few seconds: a screen reader gets one alert, not two.
#[test]
fn the_general_sentence_is_not_spoken_while_the_precise_one_is_on_its_way() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[2]);
    let general = Lang::It.t("refusal.fallback");
    let alerts = |h: &Harness<'static, State>| h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(general)).count();
    TEXTS.set(Status::Loading);
    assert!(refuse(&mut h, "fork", "9999999") && waits(&mut h));
    assert_eq!(h.query_all_by_label(general).count(), 1, "on screen at once, and only there");
    assert_eq!(alerts(&h), 0, "not spoken yet");
    h.run_steps(16);
    assert_eq!(alerts(&h), 1, "spoken when nothing better came");
    TEXTS.set(Status::Ready);
}

/// The materials' refusal goes the same way: its rule's data, then every language.
#[test]
fn a_material_for_an_absent_tube_is_refused_in_every_language() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    let document = app(&mut h).doc().document.clone();
    let payload = serde_json::json!({"document": document, "member_materials": {"steering_column": "steel"}});
    let message = app(&mut h).engine.operation("project.geometry", payload).expect_err("no such tube");
    let mut seen = std::collections::BTreeSet::new();
    for lang in Lang::ALL {
        app(&mut h).settings.lang = lang;
        let fail = app(&mut h).engine.failure(message.clone());
        let (field, said) = forms::localize_refusal(app(&mut h), &fail);
        assert!(field.is_none() && said != message && said != lang.t("refusal.fallback"), "{lang:?}: {said}");
        seen.insert(said);
    }
    assert_eq!(seen.len(), Lang::ALL.len());
}

#[test]
fn a_refusal_corrected_or_closed_before_its_wording_does_not_come_back() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[2]);
    for way in ["corrected", "closed"] {
        TEXTS.set(Status::Loading);
        assert!(refuse(&mut h, "fork", "9999999") && waits(&mut h), "{way}");
        let before = app(&mut h).panel().unwrap().draft_base.clone();
        if way == "corrected" {
            app(&mut h).typed(before);
        } else {
            app(&mut h).close_panel();
            app(&mut h).open_command("fork");
        }
        h.run_steps(2);
        TEXTS.set(Status::Ready);
        h.run_steps(8);
        let said = error(&mut h);
        assert!(said.is_none_or(|said| said == Lang::It.t("refusal.fallback")), "{way}");
        assert!(!app(&mut h).panel().unwrap().wording_due(), "{way}");
    }
}

/// The steering envelope's From is judged against To: a new To takes the refusal
/// with it, another box leaves it.
#[test]
fn a_refusal_goes_when_the_other_input_of_its_rule_changes() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    let changes = serde_json::json!({"suspension": {"travel_mm": 120.0, "compression_mm": 23.5}});
    let request = serde_json::json!({"document": app(&mut h).doc().document.clone(), "changes": changes});
    let suspended = app(&mut h).engine.operation("assembly.front_end", request).unwrap();
    assert!(app(&mut h).load(suspended, None, "opened", true));
    app(&mut h).open_command("fork_travel");
    app(&mut h).panel_mut().unwrap().sel.insert("domain".into(), "domain".into());
    app(&mut h).reset_draft();
    let index = |h: &mut Harness<'static, State>, key: &str| app(h).panel().unwrap().draft_keys.iter().position(|k| k == key).unwrap();
    let edit = |h: &mut Harness<'static, State>, key: &str, value: &str| {
        let i = index(h, key);
        let mut draft = app(h).panel().unwrap().draft.clone();
        draft[i] = value.into();
        app(h).typed(draft);
        h.run_steps(2);
    };
    edit(&mut h, "from_deg", "40");
    edit(&mut h, "to_deg", "30");
    app(&mut h).form_action("run");
    h.run_steps(4);
    let refused = error(&mut h).expect("From is not below To");
    edit(&mut h, "max_step_mm", "9");
    assert_eq!(error(&mut h), Some(refused), "an unrelated box");
    edit(&mut h, "to_deg", "50");
    assert_eq!(error(&mut h), None, "the limit came from To");
}

/// The words may come after the general sentence has been spoken, or after a
/// failed download: the screen takes them up, and the attempt keeps its one alert.
#[test]
fn a_wording_later_than_the_alert_is_shown_and_not_spoken_again() {
    let general = Lang::It.t("refusal.fallback");
    for first in [Status::Loading, Status::Failed] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[2]);
        TEXTS.set(first);
        assert!(refuse(&mut h, "fork", "9999999") && waits(&mut h));
        h.run_steps(16);
        let alert = |h: &Harness<'static, State>, text: &str| h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(text)).count();
        assert_eq!(alert(&h, general), 1);
        TEXTS.set(Status::Ready);
        h.run_steps(8);
        let said = error(&mut h).unwrap();
        assert_ne!(said, general, "the screen has the rule's own sentence");
        assert_eq!(alert(&h, &said), 0, "not a second alert");
        // Another Apply is another attempt, and is spoken.
        assert!(!app(&mut h).apply_panel());
        h.run_steps(8);
        assert_eq!(alert(&h, &said) + alert(&h, &format!("{said}\u{200b}")), 1);
    }
}

/// An edit the refusal does not depend on keeps it, and its wording still arrives.
#[test]
fn an_unrelated_edit_keeps_the_refusal_and_its_late_wording() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[2]);
    TEXTS.set(Status::Loading);
    assert!(refuse(&mut h, "fork", "9999999") && waits(&mut h));
    let mut draft = app(&mut h).panel().unwrap().draft.clone();
    let marked = app(&mut h).panel().unwrap().error_field.unwrap();
    let fields = app(&mut h).form().unwrap().fields;
    let other = fields.iter().enumerate().position(|(i, f)| i != marked && f.enabled && matches!(f.kind, Kind::Number { .. })).unwrap();
    draft[other] = "1".into();
    app(&mut h).typed(draft);
    h.run_steps(2);
    assert!(waits(&mut h), "kept");
    TEXTS.set(Status::Ready);
    h.run_steps(8);
    assert_worded(&mut h, "after an unrelated edit");
}

/// The six main dimensions solve together: another of them takes the refusal with it.
#[test]
fn a_refused_main_dimension_goes_when_another_is_changed() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command("primary");
    h.run_steps(4);
    let mut draft = app(&mut h).panel().unwrap().draft.clone();
    draft[0] = "9999999".into();
    app(&mut h).typed(draft.clone());
    assert!(!app(&mut h).apply_panel());
    h.run_steps(4);
    assert!(error(&mut h).is_some());
    draft[1] = format!("{}0", draft[1]);
    app(&mut h).typed(draft);
    h.run_steps(2);
    assert_eq!(error(&mut h), None);
}

/// A `.bcad` file the core refuses before the dialog's module is here: the general
/// sentence until then, the field and its limits when the dialog is drawn.
#[test]
fn a_bcad_refusal_gets_its_field_and_limits_when_the_dialog_arrives() {
    let text = include_str!("../../../../crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")
        .replace("FCD textfield\">380<", "FCD textfield\">99999<");
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    MODULE.set(Status::Loading);
    let preset = app(&mut h).default_bcad_preset();
    app(&mut h).review_bcad("refused.bcad".into(), text, preset);
    h.run_steps(4);
    let said = |h: &mut Harness<'static, State>| app(h).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    assert_eq!(said(&mut h), Lang::It.t("refusal.project"));
    MODULE.set(Status::Ready);
    h.run_steps(8);
    let worded = said(&mut h);
    assert_ne!(worded, Lang::It.t("refusal.project"));
    assert!(worded.contains("700 mm"), "{worded}");
    h.get_by_label(&worded);
}
