//! A refusal that comes before its wording (the drawings module still loading, or
//! its download failed) is worded in full once that arrives, on the same panel
//! and with no new tap. An edit or a closed panel drops it.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{Status, TEXTS};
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
    app(h).panel().is_some_and(|p| p.late.is_some()) && error(h).as_deref() == Some(Lang::It.t("refusal.fallback"))
}

/// Worded in full: said, announced once, and its field marked and in view.
fn assert_worded(h: &mut Harness<'static, State>, at: &str) {
    let said = error(h).unwrap_or_default();
    assert!(!said.is_empty() && said != Lang::It.t("refusal.fallback"), "{at}: {said:?}");
    assert!(app(h).engine.refusal(&said).is_none(), "{at}: engine text: {said}");
    let alerts = h.query_all_by(|n| n.role() == Role::Alert && n.label().as_deref() == Some(said.as_str())).count();
    assert_eq!(alerts, 1, "{at}: announced once: {said}");
    let visible = app(h).probe.window.or_else(|| app(h).probe.layout.and_then(|l| l.params)).expect("a panel");
    let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).map(|n| n.rect()).collect();
    assert_eq!(marked.len(), 1, "{at}: one marked field: {marked:?}");
    assert!(visible.contains_rect(marked[0].shrink(1.0)), "{at}: field {:?} outside {visible:?}", marked[0]);
}

fn has_retry(h: &Harness<'static, State>) -> bool {
    h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(Lang::It.t("diagram.retry"))).count() > 0
}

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
        assert!(late.len() > 10 && late.contains("fork"), "{size}: {late:?}");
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
        let (field, said) = forms::localize_refusal(app(&mut h), message.clone());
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
            app(&mut h).panel_mut().unwrap().draft = before;
        } else {
            app(&mut h).close_panel();
            app(&mut h).open_command("fork");
        }
        h.run_steps(2);
        TEXTS.set(Status::Ready);
        h.run_steps(8);
        let said = error(&mut h);
        assert!(said.is_none_or(|said| said == Lang::It.t("refusal.fallback")), "{way}");
        assert!(app(&mut h).panel().unwrap().late.is_none(), "{way}");
    }
}
