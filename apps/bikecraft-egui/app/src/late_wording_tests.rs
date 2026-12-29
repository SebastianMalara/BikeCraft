//! A refusal that comes before its wording (the drawings module still loading, or
//! its download failed) is worded in full once that arrives, on the same panel
//! and with no new tap. An edit or a closed panel drops it.

use crate::app::BikeCraftApp;
use crate::forms::componenti::deferred::{MODULE, Status, TEXTS};
use crate::forms::{self, Kind, Unit};
use crate::i18n::Lang;
use crate::settings::Settings;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};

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
const LATE: [&str; 24] = ["assisted_fit", "bags", "bottles", "chainline", "chainstays", "cranks", "fenders", "fork", "fork_travel", "lean", "long_john", "longtail", "pedals", "posture", "power_unit", "pump", "rack", "saddle", "seatpost", "seatstays", "steering", "stem", "tandem", "uci"];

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
                // Retry is pressed, and its load comes through.
                if has_retry(&h) {
                    h.query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(Lang::It.t("diagram.retry"))).for_each(|retry| retry.click());
                    h.run_steps(2);
                }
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
/// failed download: the screen takes them up, and the reader hears them, once.
#[test]
fn a_wording_later_than_the_alert_is_shown_and_spoken_once() {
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
        assert_eq!(alert(&h, &said), 1, "heard, once");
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
    // On the dialog, and in the alert that speaks it.
    assert!(h.query_all_by(|n| n.role() != Role::Alert && (n.label().as_deref() == Some(&worded) || n.value().as_deref() == Some(&worded))).next().is_some());
    assert_eq!(alert(&h), worded);
}

// ----- the second review's sequences (R2-01 to R2-06) ---------------------------------

/// Types `values` into those boxes of the open panel, as a person would.
fn type_in(h: &mut Harness<'static, State>, values: &[(&str, &str)]) {
    let panel = app(h).panel().unwrap();
    let mut draft = panel.draft.clone();
    for (key, value) in values {
        // The main dimensions' boxes are not a form's: they are named by their list.
        let i = panel.draft_keys.iter().position(|k| k == key).or_else(|| crate::app::PRIMARY.iter().position(|f| f.key == *key));
        draft[i.unwrap_or_else(|| panic!("no {key} in {:?}", panel.draft_keys))] = (*value).into();
    }
    app(h).typed(draft);
    h.run_steps(3);
}

fn marked(h: &mut Harness<'static, State>) -> Option<String> {
    let panel = app(h).panel()?;
    panel.error_field.and_then(|i| panel.draft_keys.get(i).cloned())
}

/// The alert region's text. A repeat carries a zero-width mark, so a second
/// alert of the same sentence reads differently.
fn alert(h: &Harness<'static, State>) -> String {
    h.query_all_by(|n| n.role() == Role::Alert).filter_map(|n| n.accesskit_node().label()).collect()
}

fn suspended(h: &mut Harness<'static, State>) {
    let changes = serde_json::json!({"suspension": {"travel_mm": 120.0, "compression_mm": 23.5}});
    let request = serde_json::json!({"document": app(h).doc().document.clone(), "changes": changes});
    let next = app(h).engine.operation("assembly.front_end", request).unwrap();
    assert!(app(h).load(next, None, "opened", true));
}

#[test]
fn the_refused_sprocket_is_the_one_marked_and_named() {
    // Warm, then with the words still on their way: the same box from the first moment.
    for first in [Status::Ready, Status::Loading] {
        for (front, rear, bad) in [("149", "150", "cassette"), ("150", "149", "chainrings"), ("", "150", "cassette"), ("150", "", "chainrings")] {
            let at = format!("{first:?} {front} {rear}");
            let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
            app(&mut h).open_command("chainline");
            h.run_steps(3);
            let typed: Vec<_> = [("chainrings", front), ("cassette", rear)].into_iter().filter(|(_, v)| !v.is_empty()).collect();
            type_in(&mut h, &typed);
            TEXTS.set(first);
            assert!(!app(&mut h).apply_panel(), "{at}");
            h.run_steps(4);
            assert_eq!(marked(&mut h).as_deref(), Some(bad), "{at}: {:?}", error(&mut h));
            TEXTS.set(Status::Ready);
            h.run_steps(8);
            assert_eq!(marked(&mut h).as_deref(), Some(bad), "{at}: {:?}", error(&mut h));
            let label = app(&mut h).form().unwrap().field(bad).unwrap().label.to_lowercase();
            let said = error(&mut h).unwrap();
            assert!(said.to_lowercase().starts_with(&label) && said.contains("150"), "{at}: {said}");
        }
    }
}

/// The right box corrected before the words arrive: nothing is left behind, then or later.
#[test]
fn a_sprocket_corrected_before_its_wording_leaves_nothing() {
    for (front, rear, bad) in [("149", "150", "cassette"), ("150", "149", "chainrings")] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
        app(&mut h).open_command("chainline");
        h.run_steps(3);
        type_in(&mut h, &[("chainrings", front), ("cassette", rear)]);
        TEXTS.set(Status::Loading);
        assert!(!app(&mut h).apply_panel(), "{bad}");
        h.run_steps(4);
        type_in(&mut h, &[(bad, "149")]);
        assert_eq!((error(&mut h), marked(&mut h)), (None, None), "{bad}: corrected");
        TEXTS.set(Status::Ready);
        h.run_steps(8);
        assert_eq!((error(&mut h), marked(&mut h)), (None, None), "{bad}: after the words");
    }
}

/// Every limit the core works out from another input: refused, that input alone
/// is changed, and the sentence goes. `(panel, typed, other box, its new value)`.
#[test]
fn a_limit_that_another_box_sets_goes_when_that_box_changes() {
    type Row = (&'static str, &'static [(&'static str, &'static str)], &'static str, &'static str);
    const ROWS: [Row; 6] = [
        ("posture", &[("nominal_foot_mm", "270"), ("nominal_heel_to_pedal_mm", "280")], "nominal_foot_mm", "300"),
        ("posture", &[("nominal_foot_mm", "270"), ("ankle_from_heel_mm", "280")], "nominal_foot_mm", "300"),
        ("cranks", &[("q_factor_mm", "60"), ("crank_arm_thickness_mm", "35")], "crank_arm_thickness_mm", "25"),
        ("sections", &[("bb_od", "40"), ("bb_bore", "45")], "bb_od", "50"),
        ("sections", &[("head_od", "35"), ("head_id", "40")], "head_od", "50"),
        ("chainstays", &[("diameter_mm", "8"), ("wall_mm", "5")], "diameter_mm", "20"),
    ];
    for (cmd, typed, other, value) in ROWS {
        let at = format!("{cmd} {typed:?}");
        // Only the Albarda frame has a bottom bracket bore of its own.
        let project = PROJECTS[if typed.iter().any(|(key, _)| *key == "bb_bore") { 2 } else { 3 }];
        let mut h = harness(egui::vec2(1440.0, 900.0), project);
        app(&mut h).open_command(cmd);
        h.run_steps(3);
        type_in(&mut h, typed);
        assert!(!app(&mut h).apply_panel(), "{at}: accepted");
        h.run_steps(3);
        assert!(error(&mut h).is_some(), "{at}");
        type_in(&mut h, &[(other, value)]);
        assert_eq!(error(&mut h), None, "{at}: {other} = {value}");
    }
}

/// A rule added without naming the input behind its limit is caught here: every
/// box of every panel is refused, then each other box is moved; where that moves
/// the printed limit, typing in it must take the sentence away.
#[test]
fn no_refusal_keeps_a_limit_that_another_box_has_moved() {
    let mut seen = std::collections::BTreeSet::new();
    let mut kept = std::collections::BTreeSet::new();
    let mut moved = 0;
    // Rules that print no number: listed, so that a new one is looked at, not passed over.
    let mut unnumbered = std::collections::BTreeSet::new();
    // Refusals with no rule data at all: the walk cannot move a limit it cannot read.
    let mut nameless = std::collections::BTreeSet::new();
    for project in PROJECTS {
        let mut h = harness(egui::vec2(1440.0, 900.0), project);
        let mut commands = forms::commands();
        commands.sort_unstable();
        for cmd in commands {
            app(&mut h).close_panel();
            app(&mut h).open_command(cmd);
            h.run_steps(2);
            let Some(form) = app(&mut h).form().filter(|_| app(&mut h).panel().is_some_and(|p| p.cmd == cmd)) else { continue };
            let numbers: Vec<_> = form.fields.iter().enumerate().filter(|(_, f)| matches!(f.kind, Kind::Number { .. }) && f.enabled).map(|(i, _)| i).collect();
            for &index in &numbers {
                for bad in ["9999999", "-9999999"] {
                    // Refuses with `bad` in one box and, maybe, `also` in another.
                    let refused = |h: &mut Harness<'static, State>, also: Option<(usize, String)>| {
                        app(h).close_panel();
                        app(h).open_command(cmd);
                        let panel = app(h).panel_mut()?;
                        *panel.draft.get_mut(index)? = bad.into();
                        if let Some((other, text)) = also {
                            *panel.draft.get_mut(other)? = text;
                        }
                        if app(h).apply_panel() {
                            app(h).close_panel();
                            assert!(app(h).load(serde_json::from_str(project).unwrap(), None, "opened", true));
                            return None;
                        }
                        let panel = app(h).panel()?;
                        let rule = panel.failed.as_ref()?.core.clone()??;
                        Some((rule, panel.draft.clone(), panel.draft_keys.clone()))
                    };
                    let Some((rule, draft, keys)) = refused(&mut h, None) else {
                        let panel = app(&mut h).panel().filter(|p| p.error.is_some());
                        if panel.is_some_and(|p| p.failed.as_ref().is_some_and(|f| matches!(f.core, Some(None)))) {
                            nameless.insert(cmd);
                        }
                        continue;
                    };
                    if rule.nums == [None, None] {
                        unnumbered.insert((cmd, rule.rule));
                        continue;
                    }
                    if !seen.insert((cmd, rule.rule, rule.names[0], rule.words.clone())) {
                        continue;
                    }
                    for &other in numbers.iter().filter(|&&other| other != index) {
                        let Ok(now) = draft[other].replace(',', ".").parse::<f64>() else { continue };
                        let text = format!("{}", (now * 1.07 + 3.0).round());
                        let Some((again, ..)) = refused(&mut h, Some((other, text.clone()))) else { continue };
                        if again.rule != rule.rule || again.names[0] != rule.names[0] || again.nums == rule.nums {
                            continue;
                        }
                        moved += 1;
                        refused(&mut h, None);
                        let mut changed = app(&mut h).panel().unwrap().draft.clone();
                        changed[other] = text;
                        app(&mut h).typed(changed);
                        if app(&mut h).panel().unwrap().error.is_some() {
                            kept.insert(format!("{cmd}: {} keeps its limit after {}", keys[index], keys[other]));
                        }
                    }
                }
            }
        }
    }
    assert!(kept.is_empty(), "{kept:#?}");
    assert!(moved > 0, "no limit moved: the walk tried nothing");
    let listed: [(&str, &str); 0] = [];
    assert_eq!(unnumbered.into_iter().collect::<Vec<_>>(), listed);
    let listed: [&str; 0] = [];
    assert_eq!(nameless.into_iter().collect::<Vec<_>>(), listed);
}

/// The sentences heard while `press` and its frames run: one for each change of
/// the alert region, so two alerts in a row are two even with the same words.
fn heard(h: &mut Harness<'static, State>, press: impl FnOnce(&mut Harness<'static, State>)) -> Vec<String> {
    let mut last = alert(h);
    let mut out = Vec::new();
    press(h);
    for _ in 0..10 {
        h.step();
        let now = alert(h);
        if now != last {
            if !now.is_empty() {
                out.push(now.clone());
            }
            last = now;
        }
    }
    out
}

/// Each button that answers a press with a reason, pressed twice: one alert each time.
#[test]
fn every_button_that_refuses_speaks_once_for_each_press() {
    fn twice(h: &mut Harness<'static, State>, at: &str, press: impl Fn(&mut Harness<'static, State>)) {
        for time in 1..=2 {
            let said = heard(h, &press);
            assert_eq!(said.len(), 1, "{at}, press {time}: {said:?}");
        }
    }
    // Unlock catalogue with a diameter typed and not applied.
    let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/longtail-wizard-project.json"));
    let tube = serde_json::json!({"code":"ZON114OV425133","source":"columbus-2023-bent-stays p. 28","stock_length_mm":425.,
        "bends":[{"from_tip_mm":150.,"radius_mm":230.,"angle_deg":8.,"turn":1,"angle_label":"Y"}]});
    let doc = app(&mut h).doc();
    let (document, scene) = (doc.document.clone(), doc.drawing.scene.clone());
    let catalogued = app(&mut h)
        .engine
        .stay_edit(&document, &scene, "chainstay_drive", serde_json::json!({"set_catalog":{"tube":tube,"diameter_mm":24.,"wall_mm":0.6}}))
        .unwrap();
    app(&mut h).commit(catalogued, "test", "");
    app(&mut h).open_command("chainstays");
    h.run_steps(6);
    type_in(&mut h, &[("diameter_mm", "22")]);
    h.get_by_label(Lang::It.t("rear.catalog.unlock")).scroll_to_me();
    h.run_steps(4);
    twice(&mut h, "unlock catalogue", |h| h.get_by_label(Lang::It.t("rear.catalog.unlock")).click());
    // Per side, on the same panel with the diameter still typed.
    twice(&mut h, "per side", |h| app(h).form_instant("per_side", "true"));
    // The saddle's position mode with a number typed.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[1]);
    app(&mut h).open_command("saddle");
    h.run_steps(6);
    type_in(&mut h, &[("saddle_tilt_deg", "3")]);
    let field = app(&mut h).form().unwrap().field("position_control").unwrap().clone();
    let (Kind::Choice(options) | Kind::Chips(options)) = &field.kind else { panic!("position_control {:?}", field.value) };
    let other = options.iter().find(|(value, _)| *value != field.value).unwrap().0.clone();
    twice(&mut h, "saddle mode", |h| app(h).form_instant("position_control", &other));
    // Three buttons of an archive row whose revision cannot be read.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).store = Box::new(crate::store::Memory::default());
    app(&mut h).open_archive();
    h.run_steps(4);
    twice(&mut h, "archive open", |h| {
        app(h).open_archived("missing");
    });
    twice(&mut h, "archive share", |h| app(h).share_archived("missing"));
    twice(&mut h, "archive download", |h| app(h).download_archived("missing"));
    // Undo while a bend is only previewed.
    let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/longtail-wizard-project.json"));
    app(&mut h).open_command("chainstays");
    h.run_steps(6);
    app(&mut h).form_action("add_bend");
    h.run_steps(6);
    twice(&mut h, "history while staged", |h| app(h).go_to(0));
    // Another side of the derailleurs with a number typed and not applied.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command("derailleurs");
    app(&mut h).choose_form_selector("side", "rear_derailleur".into());
    h.run_steps(3);
    type_in(&mut h, &[("guide_teeth", "12")]);
    twice(&mut h, "side chip", |h| app(h).choose_form_selector("side", "front_derailleur".into()));
    // Apply in the question about unsaved values, the configurator refusing.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command(crate::app::DRIVE_CONFIG);
    h.run_steps(6);
    app(&mut h).panel_mut().unwrap().drive.as_mut().unwrap().state.cadence = 301.0;
    h.run_steps(4);
    twice(&mut h, "apply from the question", |h| {
        app(h).open_command("cranks");
        app(h).answer_pending(Some(true));
    });
    // Open an encrypted copy with a key that is not its own.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_share(None);
    app(&mut h).share_file("copy".into(), b"not a shared copy".to_vec());
    app(&mut h).share.as_mut().unwrap().key_in = "0".repeat(64);
    twice(&mut h, "open encrypted copy", |h| {
        app(h).share_import();
    });
}

#[test]
fn a_count_says_its_range_and_that_it_is_whole() {
    let whole = Lang::It.t("diagram.refusal.whole");
    for (cmd, key, typed, low, high) in [
        ("chain", "extra_pairs", "1.5", "-10", "10"),
        ("chain", "extra_pairs", "11", "-10", "10"),
        ("chainrings", "bolts/count", "4.5", "2", "8"),
        ("derailleurs", "guide_teeth", "11.5", "8", "30"),
        ("mass", "quantity", "1.5", "1", "1000"),
    ] {
        let at = format!("{cmd}.{key} {typed}");
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[if cmd == "mass" { 0 } else { 3 }]);
        app(&mut h).open_command(cmd);
        if cmd == "derailleurs" {
            app(&mut h).choose_form_selector("side", "rear_derailleur".into());
        }
        h.run_steps(3);
        type_in(&mut h, &[(key, typed)]);
        assert!(!app(&mut h).apply_panel(), "{at}: accepted");
        let said = error(&mut h).unwrap();
        assert!(said.contains(whole) && said.contains(low) && said.contains(high), "{at}: {said}");
    }
    for key in ["timing_captain_teeth", "rear_cog_teeth"] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command("tandem");
        h.run_steps(3);
        type_in(&mut h, &[(key, "42.5")]);
        app(&mut h).form_action("window.apply");
        h.run_steps(3);
        let said = error(&mut h).unwrap();
        assert!(said.contains(whole), "tandem.{key}: {said}");
    }
}

/// The Q factor limit comes from the arm thickness: a new thickness takes it away.
#[test]
fn a_refusal_goes_when_the_box_behind_its_limit_changes() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command("cranks");
    h.run_steps(3);
    type_in(&mut h, &[("q_factor_mm", "60"), ("crank_arm_thickness_mm", "35")]);
    assert!(!app(&mut h).apply_panel());
    h.run_steps(3);
    let refused = error(&mut h).unwrap();
    assert!(refused.contains("70 mm"), "{refused}");
    type_in(&mut h, &[("cadence_rpm", "91")]);
    assert_eq!(error(&mut h), Some(refused), "an unrelated box");
    type_in(&mut h, &[("crank_arm_thickness_mm", "40")]);
    assert_eq!(error(&mut h), None);
}

#[test]
fn late_wording_leaves_the_keyboard_where_the_person_put_it() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[2]);
    TEXTS.set(Status::Loading);
    assert!(refuse(&mut h, "fork", "9999999") && waits(&mut h));
    let refused = app(&mut h).panel().unwrap().error_field.unwrap();
    let boxes: Vec<_> = h.query_all_by(|n| n.role() == Role::TextInput && n.data().invalid().is_none()).map(|n| n.accesskit_node().id()).collect();
    assert!(boxes.len() > 1, "field {refused}");
    h.query_all_by(|n| n.role() == Role::TextInput && n.data().invalid().is_none() && n.bounding_box().is_some()).last().unwrap().focus();
    h.run_steps(4);
    let before = h.ctx.memory(|m| m.focused());
    assert!(before.is_some());
    TEXTS.set(Status::Ready);
    h.run_steps(8);
    assert_ne!(error(&mut h).unwrap(), Lang::It.t("refusal.fallback"));
    assert_eq!(h.ctx.memory(|m| m.focused()), before);
    assert!(marked(&mut h).is_some());
}

#[test]
fn configura_apply_speaks_once_for_each_press() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command(crate::app::DRIVE_CONFIG);
    h.run_steps(6);
    app(&mut h).panel_mut().unwrap().drive.as_mut().unwrap().state.cadence = 301.0;
    h.run_steps(4);
    for time in 1..=2 {
        let said = heard(&mut h, |h| h.get_by_label(Lang::It.t("apply")).click());
        assert!(app(&mut h).panel().unwrap().drive.as_ref().unwrap().error.is_some(), "refused");
        assert_eq!(said.len(), 1, "press {time}: {said:?}");
    }
}

#[test]
fn a_refused_bcad_file_is_spoken_once_and_a_second_one_again() {
    let text = include_str!("../../../../crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")
        .replace("FCD textfield\">380<", "FCD textfield\">99999<");
    for first in [Status::Ready, Status::Loading] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
        MODULE.set(first);
        let preset = app(&mut h).default_bcad_preset();
        for file in 1..=2 {
            let alerts = heard(&mut h, |h| {
                app(h).review_bcad("refused.bcad".into(), text.clone(), preset.clone());
                h.run_steps(1);
                MODULE.set(Status::Ready);
            });
            let said = app(&mut h).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
            assert!(said.contains("700 mm"), "{said}");
            assert_eq!(alerts.iter().map(|a| a.trim_end_matches('\u{200b}')).collect::<Vec<_>>(), [said.as_str()], "{first:?} file {file}");
        }
    }
}

/// The dialog's sentence follows the language and units of the moment.
#[test]
fn a_refused_bcad_file_is_worded_in_the_language_on_screen() {
    let text = include_str!("../../../../crates/bikecraft-host/tests/fixtures/bcad/level-fork.bcad")
        .replace("FCD textfield\">380<", "FCD textfield\">99999<");
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    let preset = app(&mut h).default_bcad_preset();
    app(&mut h).review_bcad("refused.bcad".into(), text, preset);
    h.run_steps(8);
    app(&mut h).settings.lang = Lang::En;
    app(&mut h).settings.units = crate::settings::Units::Inches;
    h.run_steps(8);
    let said = app(&mut h).import_review.as_ref().unwrap().result.as_ref().err().cloned().unwrap();
    assert!(said.contains("use a value above") && said.contains(" in"), "{said}");
}

/// A study refused, another refusal in between, then the same study again: the
/// kept result still has the data its words come from.
#[test]
fn a_cached_refusal_is_worded_as_the_first_time() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    suspended(&mut h);
    let envelope = |h: &mut Harness<'static, State>| {
        app(h).open_command("fork_travel");
        app(h).panel_mut().unwrap().sel.insert("domain".into(), "domain".into());
        app(h).reset_draft();
        h.run_steps(3);
        type_in(h, &[("from_deg", "40"), ("to_deg", "30")]);
        app(h).form_action("run");
        h.run_steps(4);
        error(h).unwrap()
    };
    let first = envelope(&mut h);
    app(&mut h).close_panel();
    app(&mut h).open_command("cranks");
    h.run_steps(3);
    type_in(&mut h, &[("cadence_rpm", "301")]);
    assert!(!app(&mut h).apply_panel());
    app(&mut h).close_panel();
    assert_eq!(envelope(&mut h), first);
    assert!(!first.contains("from_deg"), "{first}");
}

/// A refusal the form made about one box carries no rule data: it is about that
/// box only, and an edit elsewhere leaves it (R7-02).
#[test]
fn a_form_s_own_refusal_stays_until_its_box_changes() {
    for (cmd, typed, key, other, value) in [
        ("sections", vec![("seat_od", "26"), ("seat_wall", "14")], "seat_wall", "head_od", "50"),
        ("cranks", vec![("q_factor_mm", "abc")], "q_factor_mm", "cadence_rpm", "91"),
        ("primary", vec![("reach", "abc")], "reach", "stack", "600"),
        ("chain", vec![("mode", "belt"), ("belt_teeth", "1")], "belt_teeth", "belt_pitch_mm", "14"),
    ] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
        app(&mut h).open_command(cmd);
        h.run_steps(3);
        type_in(&mut h, &typed);
        assert!(!app(&mut h).apply_panel(), "{cmd}: accepted");
        h.run_steps(3);
        let said = error(&mut h).unwrap();
        let primary = crate::app::PRIMARY.iter().position(|f| f.key == key);
        match primary.filter(|_| cmd == "primary") {
            Some(i) => assert_eq!(app(&mut h).panel().unwrap().error_field, Some(i), "{cmd}: {said}"),
            None => assert_eq!(marked(&mut h).as_deref(), Some(key), "{cmd}: {said}"),
        }
        type_in(&mut h, &[(other, value)]);
        assert_eq!(error(&mut h), Some(said), "{cmd}: an unrelated box");
        type_in(&mut h, &[(key, "1.2")]);
        assert_eq!(error(&mut h), None, "{cmd}: its own box");
    }
}

#[test]
fn italian_inches_do_not_read_in_in() {
    for key in ["diagram.refusal.from", "diagram.refusal.atLeast"] {
        let said = Lang::It.f(key, &[("field", "X"), ("min", "0 in"), ("max", "5 in")]);
        assert!(!said.contains("in in"), "{said}");
    }
}

/// The studies and the two tube panels whose ranges only the core knows.
#[test]
fn a_range_only_the_core_knows_is_said_with_its_limits_and_stays_on_its_box() {
    const RANGES: [(&str, &str, &[&str]); 4] = [
        (
            "tandem",
            include_str!("../../../../examples/tandem-reference-frame.json"),
            &["boom_x_mm", "stoker_bb_z_mm", "stoker_seat_length_mm", "stoker_seat_angle_deg", "captain_saddle_rise_mm",
              "stoker_saddle_rise_mm", "stoker_bar_back_mm", "stoker_bar_rise_mm", "timing_captain_line_mm",
              "timing_stoker_line_mm", "drive_ring_line_mm", "rear_cog_line_mm", "chain_pitch_mm"],
        ),
        (
            "longtail",
            include_str!("../../../../examples/longtail-wizard-project.json"),
            &["deck_front_from_axle_mm", "deck_length_mm", "deck_width_mm", "deck_thickness_mm", "deck_top_from_axle_mm",
              "min_tire_clearance_mm", "load_height_mm", "load_width_mm"],
        ),
        (
            "long_john",
            PROJECTS[3],
            &["front_offset_x_mm", "front_offset_z_mm", "front_head_angle_deg", "front_head_length_mm", "fork_length_mm",
              "fork_offset_mm", "front_tire_radius_mm", "handlebar_arm_mm", "fork_arm_mm", "bucket_offset_x_mm",
              "bucket_offset_z_mm", "bucket_length_mm", "bucket_width_mm", "bucket_height_mm", "handlebar_deg"],
        ),
        ("rear_triangle", include_str!("../../../../examples/longtail-wizard-project.json"), &["left_reference_y_mm", "drive_reference_y_mm", "plate_length_mm", "plate_height_mm",
          "plate_thickness_mm", "axle_diameter_mm"]),
    ];
    let mut wrong = Vec::new();
    for (cmd, project, keys) in RANGES {
        let mut h = harness(egui::vec2(1440.0, 900.0), project);
        for key in keys {
            app(&mut h).close_panel();
            app(&mut h).open_command(cmd);
            h.run_steps(3);
            type_in(&mut h, &[(key, "9999999")]);
            let accepted = app(&mut h).apply_panel();
            h.run_steps(3);
            let said = error(&mut h).unwrap_or_default();
            if accepted || !said.contains("usa un valore") {
                wrong.push(format!("{cmd}.{key}: {accepted} {said:?}"));
                continue;
            }
            // Another box changes nothing; the refused one mends it.
            let other = keys.iter().find(|other| *other != key).unwrap();
            let value = app(&mut h).form().unwrap().field(other).unwrap().value.clone();
            type_in(&mut h, &[(other, &format!("{value}1"))]);
            if error(&mut h).as_deref() != Some(said.as_str()) || marked(&mut h).as_deref() != Some(*key) {
                wrong.push(format!("{cmd}.{key}: after {other} {:?} on {:?}", error(&mut h), marked(&mut h)));
            }
            type_in(&mut h, &[(key, "1")]);
            if error(&mut h).is_some() {
                wrong.push(format!("{cmd}.{key}: corrected, still {:?}", error(&mut h)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// A refusal corrected before its words arrive is not spoken when they do.
#[test]
fn a_refusal_that_is_gone_is_not_spoken_when_its_words_arrive() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).open_command("chainline");
    h.run_steps(3);
    type_in(&mut h, &[("chainrings", "149"), ("cassette", "150")]);
    TEXTS.set(Status::Loading);
    let said = heard(&mut h, |h| {
        assert!(!app(h).apply_panel());
        h.run_steps(2);
        type_in(h, &[("cassette", "149")]);
    });
    assert_eq!(said, Vec::<String>::new(), "held");
    let said = heard(&mut h, |_| TEXTS.set(Status::Ready));
    assert_eq!(said, Vec::<String>::new(), "after the words");
    assert_eq!(error(&mut h), None);
}

/// A store that can be told to refuse writes, or to hand back an altered record.
#[derive(Clone, Default)]
struct Flaky {
    records: std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<String, String>>>,
    full: std::rc::Rc<std::cell::Cell<bool>>,
}

impl crate::store::Store for Flaky {
    fn get(&self, key: &str) -> Result<Option<String>, crate::store::StoreError> {
        Ok(self.records.borrow().get(key).cloned())
    }
    fn set(&mut self, key: &str, value: &str) -> Result<(), crate::store::StoreError> {
        if self.full.get() {
            return Err(crate::store::StoreError::Full);
        }
        self.records.borrow_mut().insert(key.into(), value.into());
        Ok(())
    }
}

/// The other buttons that answer with a reason, pressed twice: one alert each time.
#[test]
fn every_other_button_that_refuses_speaks_once_for_each_press() {
    fn click(h: &mut Harness<'static, State>, key: &str) {
        h.get_by_label(Lang::It.t(key)).scroll_to_me();
        h.run_steps(4);
    }
    fn twice(h: &mut Harness<'static, State>, at: &str, press: impl Fn(&mut Harness<'static, State>)) {
        for time in 1..=2 {
            let said = heard(h, &press);
            assert_eq!(said.len(), 1, "{at}, press {time}: {said:?}");
        }
    }
    // Archive save with no room, and use as template on an altered revision.
    let store = Flaky::default();
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    app(&mut h).store = Box::new(store.clone());
    app(&mut h).open_archive();
    h.run_steps(4);
    click(&mut h, "archive.save");
    h.get_by_label(Lang::It.t("archive.save")).click();
    h.run_steps(6);
    for record in store.records.borrow_mut().values_mut() {
        *record = record.replace("Gravel", "Gravle");
    }
    app(&mut h).open_archive();
    h.run_steps(4);
    click(&mut h, "template_use_archive");
    twice(&mut h, "use as template", |h| h.get_by_label(Lang::It.t("template_use_archive")).click());
    store.full.set(true);
    // With nothing stored the save has to write, and cannot.
    store.records.borrow_mut().clear();
    app(&mut h).open_archive();
    h.run_steps(4);
    click(&mut h, "archive.save");
    twice(&mut h, "archive save", |h| h.get_by_label(Lang::It.t("archive.save")).click());
    // Encrypted export of a project too large to share.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
    let large = serde_json::json!({ "note": "x".repeat(crate::share::MAX_PLAINTEXT) });
    app(&mut h).open_share(Some((large, "large".into(), "0".into())));
    h.run_steps(4);
    click(&mut h, "share.export");
    twice(&mut h, "encrypted export", |h| h.get_by_label(Lang::It.t("share.export")).click());
    // Study source while a study's value waits.
    let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/longtail-wizard-project.json"));
    app(&mut h).open_command("longtail");
    h.run_steps(4);
    type_in(&mut h, &[("deck_length_mm", "700")]);
    let other = other_choice(&mut h, crate::forms::studi::SOURCE);
    twice(&mut h, "study source", |h| app(h).choose_form_selector(crate::forms::studi::SOURCE, other.clone()));
    // Routing: another item while the open one holds a value it cannot keep.
    let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/albarda-custom-assembly.json"));
    app(&mut h).open_command("routing");
    h.run_steps(4);
    for _ in 0..2 {
        app(&mut h).form_action("add_guide");
        h.run_steps(4);
        assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
        h.run_steps(4);
    }
    let form = app(&mut h).form().unwrap();
    let typed = form.fields.iter().find(|f| matches!(f.kind, Kind::Number { .. }) && f.enabled);
    let Some(typed) = typed.map(|f| f.key.clone()) else {
        panic!("routing: {:?}", form.fields.iter().map(|f| (&f.key, &f.value)).collect::<Vec<_>>())
    };
    type_in(&mut h, &[(&typed, "abc")]);
    let other = other_choice(&mut h, "item");
    twice(&mut h, "routing item", |h| app(h).choose_form_selector("item", other.clone()));
}

/// A value of selector `key` other than the chosen one.
fn other_choice(h: &mut Harness<'static, State>, key: &str) -> String {
    let form = app(h).form().unwrap();
    let field = form.field(key).unwrap_or_else(|| panic!("no {key}"));
    let values: Vec<String> = match &field.kind {
        Kind::Choice(options) | Kind::Chips(options) => options.iter().map(|o| o.0.clone()).collect(),
        Kind::Switch(options) => options.iter().map(|o| o.0.to_owned()).collect(),
        _ => panic!("{key} is no choice"),
    };
    values.into_iter().find(|value| *value != field.value).unwrap()
}

/// Refusals with no data: an edit to a box that played no part keeps them.
#[test]
fn an_edit_to_a_box_that_played_no_part_keeps_the_sentence() {
    const PANELS: [(&str, &str, &str); 8] = [
        ("features", "offset_mm", "angle_deg"),
        ("features", "angle_deg", "offset_mm"),
        ("features", "spacing_mm", "offset_mm"),
        ("rider_profile", "height_mm", "inseam_mm"),
        ("rider_profile", "torso_mm", "height_mm"),
        ("wheels", "rim_internal_width_mm", "hub_old_mm"),
        ("add_tube", "start_fraction", "diameter_mm"),
        ("chainrings", "teeth", "chainline_mm"),
    ];
    let mut wrong = Vec::new();
    for (cmd, refused, other) in PANELS {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
        app(&mut h).open_command(cmd);
        h.run_steps(3);
        if cmd == "features" {
            app(&mut h).form_select("preset", "bottle-bosses-m5-64".into());
            app(&mut h).form_action("add");
            h.run_steps(3);
        }
        type_in(&mut h, &[(refused, "9999999")]);
        let accepted = app(&mut h).apply_panel();
        h.run_steps(3);
        let said = error(&mut h);
        if accepted || said.is_none() || marked(&mut h).as_deref() != Some(refused) {
            wrong.push(format!("{cmd}.{refused}: {accepted} {said:?} on {:?}", marked(&mut h)));
            continue;
        }
        // Two keystrokes in the other box.
        for text in ["1", "12"] {
            type_in(&mut h, &[(other, text)]);
            if error(&mut h) != said || marked(&mut h).as_deref() != Some(refused) {
                wrong.push(format!("{cmd}.{refused}: {other}={text} {:?} on {:?}", error(&mut h), marked(&mut h)));
                break;
            }
        }
        type_in(&mut h, &[(refused, "1")]);
        if error(&mut h).is_some() {
            wrong.push(format!("{cmd}.{refused}: corrected, still {:?}", error(&mut h)));
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// The marked box is the one the sentence is about; with none to name, none.
#[test]
fn the_marked_box_is_the_one_the_sentence_is_about() {
    let mut wrong = Vec::new();
    // Panel, what is typed, the button, the box to mark.
    type Row = (&'static str, &'static [(&'static str, &'static str)], Option<&'static str>, Option<&'static str>);
    const ROWS: [Row; 6] = [
        ("add_note", &[("offset", "20")], Some("save"), Some("label")),
        ("add_note", &[("label", "x"), ("offset", "9999999")], Some("save"), Some("offset")),
        ("inspection", &[("t:reach", "9999999")], None, None),
        ("posture", &[("phase_deg", "1.5")], None, None),
        ("shoes", &[("mounting", "clipless"), ("fore_aft_mm", "9999999")], None, Some("fore_aft_mm")),
        ("shoes", &[("mounting", "clipless"), ("lateral_offset_mm", "9999999")], None, Some("lateral_offset_mm")),
    ];
    for (cmd, typed, button, expected) in ROWS {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command(cmd);
        h.run_steps(3);
        type_in(&mut h, typed);
        match button {
            Some(action) => app(&mut h).choose_form_action(action),
            None => drop(app(&mut h).apply_panel()),
        }
        h.run_steps(3);
        if error(&mut h).is_none() || marked(&mut h).as_deref() != expected {
            wrong.push(format!("{cmd} {typed:?}: {:?} on {:?}", error(&mut h), marked(&mut h)));
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// Mass, saved decals and support tolerances name the box and its limits.
#[test]
fn a_plain_range_names_its_box_and_limits() {
    const ROWS: [(&str, &str); 11] = [
        ("mass", "mass_g"),
        ("mass", "mass_uncertainty_g"),
        ("mass", "center_x"),
        ("mass", "center_z"),
        ("mass", "uncertainty_x"),
        ("mass", "uncertainty_z"),
        ("tolerances", "front_x"),
        ("tolerances", "rear_radius"),
        ("decals", "name:station_pct"),
        ("decals", "name:offset_mm"),
        ("decals", "name:size_mm"),
    ];
    let appearance: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/appearance-study.json")).unwrap();
    let mut wrong = Vec::new();
    for units in [crate::settings::Units::Millimetres, crate::settings::Units::Inches] {
        for (cmd, key) in ROWS {
            let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
            app(&mut h).settings.units = units;
            app(&mut h).doc_mut().document["frame"]["appearance"] = appearance.clone();
            app(&mut h).open_command(cmd);
            h.run_steps(3);
            if cmd == "mass" {
                app(&mut h).choose_form_selector("item", "load:rider-demo".into());
                h.run_steps(3);
            }
            let label = app(&mut h).form().unwrap().field(key).unwrap_or_else(|| panic!("no {cmd}.{key}")).label.clone();
            type_in(&mut h, &[(key, "99999999")]);
            let accepted = app(&mut h).apply_panel();
            h.run_steps(3);
            let said = error(&mut h).unwrap_or_default();
            let inches = units == crate::settings::Units::Inches && said.contains(" mm");
            if accepted || !said.contains(&label) || !said.contains("usa un valore") || inches || marked(&mut h).as_deref() != Some(key) {
                wrong.push(format!("{units:?} {cmd}.{key}: {accepted} {said:?} on {:?}", marked(&mut h)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// A main dimension's refusal names the box that was changed.
#[test]
fn a_main_dimension_is_refused_by_its_box_s_name() {
    for (key, name) in [("stack", "Stack"), ("reach", "Reach"), ("chainstay", "Foderi bassi")] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command("primary");
        h.run_steps(3);
        type_in(&mut h, &[(key, "9999999")]);
        let accepted = app(&mut h).apply_panel();
        h.run_steps(3);
        let said = error(&mut h).unwrap_or_default();
        assert!(!accepted && said.starts_with(name), "{key}: {said:?}");
    }
}

/// "Fill the highlighted field": the one highlighted is the one to fill.
#[test]
fn a_mass_record_with_something_missing_marks_that_box() {
    // A record that needs everything, then one thing taken away or spoiled.
    const FULL: [(&str, &str); 12] = [
        ("label", "Zaino"),
        ("category", "cargo"),
        ("source", "Bilancia"),
        ("center_basis", "measured"),
        ("center_source", "Metro"),
        ("qualified", "true"),
        ("volume_mm3", "1000"),
        ("volume_source", "CAD"),
        ("material_name", "Acciaio"),
        ("material_source", "Scheda"),
        ("density_g_cm3", "7.8"),
        ("center_x", "100"),
    ];
    const ROWS: [(&str, &str, &str); 9] = [
        ("measured", "basis", ""),
        ("measured", "source", ""),
        ("measured", "quantity", "2.5"),
        ("measured", "center_source", ""),
        ("calculated", "volume_source", ""),
        ("calculated", "material_name", ""),
        ("calculated", "material_source", ""),
        ("measured", "label", ""),
        ("measured", "category", ""),
    ];
    let mut wrong = Vec::new();
    for (basis, key, value) in ROWS {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command("mass");
        h.run_steps(3);
        let mut typed = vec![("basis", basis), ("mass_g", if basis == "calculated" { "" } else { "100" })];
        typed.extend(FULL);
        typed.retain(|(k, _)| *k != key);
        typed.push((key, value));
        // Volume and material are typed only where the basis keeps them.
        typed.retain(|(k, _)| basis == "calculated" || !["volume_", "material_", "density_"].iter().any(|p| k.starts_with(p)));
        type_in(&mut h, &typed);
        let accepted = app(&mut h).apply_panel();
        h.run_steps(3);
        let said = error(&mut h);
        // A quantity has a range of its own to say.
        let expected = key == "quantity" || said.as_deref() == Some(Lang::It.t("mass.invalid"));
        if accepted || !expected || marked(&mut h).as_deref() != Some(key) {
            wrong.push(format!("{basis} {key}={value:?}: {accepted} {said:?} on {:?}", marked(&mut h)));
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

// ----- R12b: core limits that were only words ----------------------------------------

/// A box, the value typed in it and the limits the core holds; `set` is chosen first.
struct Limit {
    cmd: &'static str,
    /// Choices made before typing, as (field, value).
    choose: Vec<(&'static str, &'static str)>,
    typed: Vec<(&'static str, String)>,
    key: String,
    lo: f64,
    hi: f64,
    unit: Unit,
    /// The heading that tells twin boxes apart.
    group: Option<&'static str>,
}

/// Presses the panel's button for each case and reads what is said and marked.
fn refused_on_its_box(cases: Vec<Limit>) {
    let mut wrong = Vec::new();
    let mut h = None;
    for lang in [Lang::It, Lang::De] {
        for case in &cases {
            let h = h.insert(harness(egui::vec2(1440.0, 900.0), PROJECTS[0]));
            app(h).settings.lang = lang;
            app(h).open_command(case.cmd);
            h.run_steps(3);
            for (key, value) in &case.choose {
                if key.ends_with("method") {
                    app(h).form_instant(key, value);
                } else {
                    app(h).choose_form_selector(key, (*value).into());
                }
                h.run_steps(3);
            }
            // The boss study needs a bottle mount to study.
            if case.cmd == "routing" {
                app(h).choose_form_action("add_bottle_mount");
                h.run_steps(5);
            }
            let typed: Vec<_> = case.typed.iter().map(|(k, v)| (*k, v.as_str())).collect();
            type_in(h, &typed);
            if case.cmd == "routing" {
                app(h).choose_form_action("run_boss");
            } else {
                let apply = lang.t("apply");
                h.get_by_role_and_label(Role::Button, apply).click();
            }
            h.run_steps(4);
            let form = app(h).form().unwrap();
            let label = |key: &str| form.field(key).map(|f| f.label.clone()).unwrap_or_default();
            let mut name = label(&case.key);
            if let Some(group) = case.group {
                name = format!("{} · {name}", label(group));
            }
            let units = app(h).settings.units;
            let bound = |v: f64, upper: bool| crate::forms::limit_text(lang, units, case.unit, v, upper);
            let range = lang.f("geometry.range.closed", &[("field", &name), ("min", &bound(case.lo, false)), ("max", &bound(case.hi, true))]);
            let said = error(h);
            if said.as_deref() != Some(range.as_str()) || marked(h).as_deref() != Some(case.key.as_str()) {
                wrong.push(format!("{lang:?} {} {:?}: {said:?} on {:?}, expected {range:?}", case.key, case.typed, marked(h)));
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

fn limit(cmd: &'static str, typed: &[(&'static str, &str)], key: &str, lo: f64, hi: f64, unit: Unit) -> Limit {
    let typed = typed.iter().map(|(k, v)| (*k, (*v).to_owned())).collect();
    Limit { cmd, choose: Vec::new(), typed, key: key.into(), lo, hi, unit, group: None }
}

#[test]
fn a_gusset_seat_sleeve_or_slot_limit_names_its_box() {
    let mut cases = Vec::new();
    // Several gussets: the refused one is the marked one.
    let gusset = |key: &'static str, on: &'static str, lo, hi| {
        limit("sleeves", &[("gusset.top_head.on", "true"), (on, "true"), (key, "9999999")], key, lo, hi, Unit::Mm)
    };
    cases.push(gusset("gusset.top_head.length_mm", "gusset.top_head.on", 10., 250.));
    cases.push(gusset("gusset.down_head.height_mm", "gusset.down_head.on", 10., 250.));
    cases.push(gusset("gusset.down_bb.thickness_mm", "gusset.down_bb.on", 0.5, 6.));
    let sleeve = |on: &'static str, key: &'static str, lo, hi| limit("sleeves", &[(on, "true"), (key, "9999999")], key, lo, hi, Unit::Mm);
    cases.push(sleeve("seat_sleeve.on", "seat_sleeve.length_mm", 5., 300.));
    cases.push(sleeve("seat_sleeve.on", "seat_sleeve.wall_mm", 0.2, 10.));
    cases.push(sleeve("seat_sleeve.on", "seat_sleeve.setback_mm", 0., 300.));
    cases.push(sleeve("seat_sleeve_lower.on", "seat_sleeve_lower.radial_gap_mm", 0., 5.));
    cases.push(sleeve("seat_slot.on", "seat_slot.length_mm", 10., 150.));
    cases.push(sleeve("seat_slot.on", "seat_slot.width_mm", 0.5, 8.));
    cases.push(limit("sleeves", &[("seat_slot.on", "true"), ("seat_slot.angle_deg", "9999999")], "seat_slot.angle_deg", -180., 180., Unit::Deg));
    refused_on_its_box(cases);
}

#[test]
fn a_joint_limit_names_its_box_and_group() {
    use bikecraft_core::joining::NUMBERS;
    let mut cases = Vec::new();
    for &(method, key, _, lo, hi) in NUMBERS {
        for (choice, prefix, group) in [("frame_method", "d.", "frame_heading"), ("joint_method", "j.", "joint_heading")] {
            let key = format!("{prefix}{key}");
            cases.push(Limit {
                cmd: "joints",
                choose: vec![(choice, method.id())],
                typed: vec![(Box::leak(key.clone().into_boxed_str()) as &'static str, "9999999".to_owned())],
                key,
                lo,
                hi,
                unit: Unit::Mm,
                group: Some(group),
            });
        }
    }
    refused_on_its_box(cases);
}

#[test]
fn a_mass_uncertainty_above_its_value_names_both() {
    const RECORD: [(&str, &str); 6] = [("label", "Zaino"), ("category", "cargo"), ("source", "Bilancia"), ("basis", "measured"), ("mass_g", "100"), ("quantity", "1")];
    const SOLID: [(&str, &str); 8] = [
        ("basis", "calculated"),
        ("mass_g", ""),
        ("qualified", "true"),
        ("volume_mm3", "1000"),
        ("volume_source", "CAD"),
        ("material_name", "Acciaio"),
        ("material_source", "Scheda"),
        ("density_g_cm3", "7.8"),
    ];
    let case = |extra: &[(&'static str, &str)], key: &'static str, hi: f64| {
        let mut typed = RECORD.to_vec();
        typed.retain(|(k, _)| !extra.iter().any(|(other, _)| other == k));
        typed.extend_from_slice(extra);
        limit("mass", &typed, key, 0., hi, Unit::Plain)
    };
    let solid = |key: &'static str, typed: &'static str, hi: f64| {
        let mut extra = SOLID.to_vec();
        extra.push((key, typed));
        case(&extra, key, hi)
    };
    refused_on_its_box(vec![
        case(&[("mass_uncertainty_g", "200")], "mass_uncertainty_g", 100.),
        solid("volume_uncertainty_mm3", "2000", 1000.),
        solid("density_uncertainty_g_cm3", "8", 7.8),
    ]);
}

#[test]
fn a_boss_access_limit_names_its_box() {
    let case = |key: &'static str, lo, hi| {
        let mut c = limit("routing", &[(key, "9999999")], key, lo, hi, Unit::Mm);
        c.choose = vec![("view", "boss")];
        c
    };
    refused_on_its_box(vec![case("b.tool_radius_mm", 1., 30.), case("b.approach_length_mm", 5., 300.)]);
}

// ----- round 14: what a rebuild or a save must not drop, and three late sites -----------

/// Types into a box by its place in the form, as the form stands now.
fn put(h: &mut Harness<'static, State>, key: &str, text: &str) {
    let form = app(h).form().unwrap();
    let i = form.fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no {key}"));
    let mut draft = app(h).panel().unwrap().draft.clone();
    draft[i] = text.into();
    app(h).typed(draft);
    h.run_steps(3);
}

fn holds(h: &mut Harness<'static, State>, key: &str) -> Option<String> {
    let form = app(h).form()?;
    let i = form.fields.iter().position(|f| f.key == key)?;
    app(h).panel()?.draft.get(i).cloned()
}

fn late_rebuild(h: &mut Harness<'static, State>) {
    app(h).refresh_late();
    h.run_steps(3);
}

#[test]
fn a_pending_row_survives_a_late_panel_rebuild() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("decals");
    h.run_steps(3);
    app(&mut h).form_action("appearance.addText");
    h.run_steps(3);
    put(&mut h, "decal-1:station_pct", "60");
    late_rebuild(&mut h);
    assert_eq!(holds(&mut h, "decal-1:station_pct").as_deref(), Some("60"), "decal position");
    assert_eq!(holds(&mut h, "decal-1:include").as_deref(), Some("true"), "decal tick");
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    assert_eq!(app(&mut h).doc().document["frame"]["appearance"]["marks"][0]["station_pct"].as_f64(), Some(60.0));

    // The same for rows added by the shared rebuild: a tube's bend.
    app(&mut h).close_panel();
    app(&mut h).open_command("profile");
    h.run_steps(3);
    app(&mut h).form_action("add_bend");
    h.run_steps(3);
    put(&mut h, "nb0.radius_mm", "77");
    late_rebuild(&mut h);
    assert_eq!(holds(&mut h, "nb0.radius_mm").as_deref(), Some("77"), "bend radius");
}

fn refused_with(h: &mut Harness<'static, State>, box_key: &str, sentence: &str) {
    let history = app(h).doc().history.current();
    assert!(!app(h).apply_panel(), "saved instead of refusing: {sentence}");
    h.run_steps(3);
    assert_eq!((error(h).as_deref(), marked(h).as_deref()), (Some(sentence), Some(box_key)));
    assert_eq!(app(h).doc().history.current(), history);
}

#[test]
fn a_typed_mass_value_the_basis_would_drop_is_refused() {
    for lang in [Lang::It, Lang::De] {
        for item in ["new", "load:rider-demo"] {
            let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
            app(&mut h).settings.lang = lang;
            let open = |h: &mut Harness<'static, State>| {
                app(h).close_panel();
                app(h).open_command("mass");
                h.run_steps(3);
                app(h).choose_form_selector("item", item.into());
                h.run_steps(3);
                if item == "new" {
                    put(h, "label", "Zaino");
                    put(h, "source", "Bilancia");
                }
            };
            for (typed, text) in [("center_x", "120"), ("uncertainty_z", "3"), ("center_source", "Stima")] {
                open(&mut h);
                put(&mut h, "center_basis", "");
                put(&mut h, typed, text);
                refused_with(&mut h, "center_basis", lang.t("diagram.refusal.massCenter"));
            }
            for (typed, text) in
                [("volume_mm3", "1000"), ("volume_uncertainty_mm3", "5"), ("volume_source", "CAD"), ("density_g_cm3", "2.7")]
            {
                open(&mut h);
                put(&mut h, typed, text);
                refused_with(&mut h, "basis", lang.t("diagram.refusal.massVolume"));
            }
            for typed in ["mass_g", "mass_uncertainty_g"] {
                open(&mut h);
                put(&mut h, "basis", "calculated");
                put(&mut h, typed, "5");
                refused_with(&mut h, "basis", lang.t("diagram.refusal.massValue"));
            }
        }
    }
    // Choosing "unknown" over a saved centre nobody typed still removes it.
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("mass");
    app(&mut h).choose_form_selector("item", "load:rider-demo".into());
    h.run_steps(3);
    put(&mut h, "center_basis", "");
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
}

#[test]
fn the_seat_slot_warning_names_the_sleeve() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("sleeves");
    h.run_steps(3);
    for (view, check) in [("seat_sleeve", "seat_sleeve.on"), ("seat_slot", "seat_slot.on")] {
        app(&mut h).choose_form_selector("view", view.into());
        h.run_steps(3);
        put(&mut h, check, "true");
        assert!(app(&mut h).apply_panel(), "{view}: {:?}", error(&mut h));
        h.run_steps(3);
    }
    let notes = app(&mut h).form().unwrap().notes.join(" ");
    assert!(notes.contains("manicotto superiore") && !notes.contains("seat_sleeve"), "{notes}");
}

#[test]
fn a_size_run_or_steering_limit_names_its_box() {
    use egui_kittest::kittest::Queryable as _;
    for (lang, sentences) in [
        (
            Lang::It,
            [
                "Statura: usa un valore maggiore di 0 mm.",
                "Passo: usa un valore maggiore di 0 mm.",
                "Margine: usa un valore di almeno 0 mm.",
            ],
        ),
    ] {
        for ((name, letter, text), sentence) in
            [("run.height", "A", "-5"), ("run.interval", "B", "0"), ("run.room", "C", "-5")].into_iter().zip(sentences)
        {
            let mut h = harness(egui::vec2(1440.0, 1800.0), PROJECTS[0]);
            app(&mut h).settings.lang = lang;
            app(&mut h).new_from_starter("metal_endurance_road_l");
            h.run_steps(5);
            app(&mut h).run_command("size_run", &egui::Context::default());
            h.run_steps(8);
            h.get_by_label(lang.t("run.targets")).click_accesskit();
            h.run_steps(8);
            let label = format!("{letter} {}", lang.t(name));
            h.get_by_role_and_label(egui::Role::CheckBox, &label).click_accesskit();
            h.run_steps(8);
            h.get_by_role_and_label(egui::Role::CheckBox, &label).focus();
            h.run_steps(3);
            h.key_press(egui::Key::Tab);
            h.run_steps(3);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(text.into()));
            h.run_steps(3);
            h.key_press(egui::Key::Tab);
            let sentence = sentence.to_string();
            let shown = |h: &Harness<'static, State>| {
                h.query_all_by_role(egui::Role::Label).filter_map(|n| n.accesskit_node().value().map(|v| v.to_string())).collect::<Vec<_>>()
            };
            for _ in 0..40 {
                h.run_steps(8);
                if shown(&h).contains(&sentence) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            assert!(shown(&h).contains(&sentence), "{sentence}: {:?}", shown(&h));
        }
    }
    for lang in [Lang::It, Lang::De] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[3]);
        app(&mut h).settings.lang = lang;
        app(&mut h).open_command("routing");
        h.run_steps(3);
        app(&mut h).form_action("add_steering_route");
        h.run_steps(5);
        app(&mut h).choose_form_selector("view", "steering".into());
        h.run_steps(5);
        for (key, text, limits) in [("s.from_deg", "-80", ("-70°", "70°")), ("s.to_deg", "80", ("-70°", "70°")), ("s.step_deg", "99", ("1°", "35°"))] {
            app(&mut h).reset_draft();
            put(&mut h, key, text);
            app(&mut h).choose_form_action("run_steering");
            h.run_steps(5);
            let label = app(&mut h).form().unwrap().field(key).unwrap().label.clone();
            let sentence = lang.f("geometry.range.closed", &[("field", &label), ("min", limits.0), ("max", limits.1)]);
            assert_eq!((error(&mut h), marked(&mut h).as_deref()), (Some(sentence), Some(key)), "{key}");
        }
        app(&mut h).reset_draft();
        put(&mut h, "s.from_deg", "7mm");
        app(&mut h).choose_form_action("run_steering");
        h.run_steps(5);
        let label = app(&mut h).form().unwrap().field("s.from_deg").unwrap().label.clone();
        let sentence = lang.f("field_invalid", &[("field", &label), ("text", "7mm")]);
        assert_eq!((error(&mut h), marked(&mut h).as_deref()), (Some(sentence), Some("s.from_deg")));
    }
}

// ----- round 15: the size run window ------------------------------------------------------

fn sizes(lang: Lang) -> Harness<'static, State> {
    sizes_at(lang, egui::vec2(1440.0, 2600.0))
}

fn sizes_at(lang: Lang, size: egui::Vec2) -> Harness<'static, State> {
    let mut h = harness(size, PROJECTS[0]);
    app(&mut h).settings.lang = lang;
    app(&mut h).new_from_starter("metal_endurance_road_l");
    h.run_steps(5);
    app(&mut h).run_command("size_run", &egui::Context::default());
    h.run_steps(8);
    h
}

/// Every text on screen that a person can read.
fn read(h: &Harness<'static, State>) -> Vec<String> {
    h.query_all_by_role(egui::Role::Label).filter_map(|n| n.accesskit_node().value().map(|v| v.to_string())).collect()
}

fn settle(h: &mut Harness<'static, State>, done: impl Fn(&Harness<'static, State>) -> bool) {
    for _ in 0..40 {
        h.run_steps(8);
        if done(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn retype(h: &mut Harness<'static, State>, text: &str) {
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(3);
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
}

/// Ticks the optional box whose checkbox starts with `name` and types into it.
fn optional(h: &mut Harness<'static, State>, name: &str, text: &str) {
    let find = |h: &Harness<'static, State>| {
        h.query_all_by_role(egui::Role::CheckBox)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l == name || l.starts_with(&format!("{name} · "))))
            .map(|n| n.accesskit_node().label().unwrap().to_string())
    };
    settle(h, |h| find(h).is_some());
    let label = find(h).unwrap_or_else(|| panic!("no box {name}"));
    h.get_by_role_and_label(egui::Role::CheckBox, &label).click_accesskit();
    h.run_steps(8);
    let label = find(h).unwrap();
    h.get_by_role_and_label(egui::Role::CheckBox, &label).focus();
    h.run_steps(3);
    h.key_press(egui::Key::Tab);
    retype(h, text);
}

fn invalid(h: &Harness<'static, State>) -> Vec<bool> {
    [egui::Role::SpinButton, egui::Role::TextInput]
        .into_iter()
        .flat_map(|role| h.query_all_by_role(role).collect::<Vec<_>>())
        .filter(|n| n.accesskit_node().data().invalid() == Some(egui::accesskit::Invalid::True))
        .map(|n| n.accesskit_node().is_focused())
        .collect()
}

/// The window says `sentence`, marks and focuses one box, and will not create sizes.
fn size_refusal(h: &mut Harness<'static, State>, lang: Lang, sentence: &str) {
    settle(h, |h| read(h).iter().any(|t| t == sentence) && invalid(h) == [true]);
    assert!(read(h).iter().any(|t| t == sentence), "{sentence}: {:?}", read(h));
    assert_eq!(invalid(h), [true], "{sentence}: one marked, focused box");
    let history = app(h).doc().history.current();
    let buttons = create_buttons(h, lang);
    assert_eq!(buttons.len(), 1, "{sentence}: {buttons:?}");
    assert!(buttons[0].1, "{sentence}: create enabled");
    h.get_by_role_and_label(egui::Role::Button, &buttons[0].0).click();
    h.run_steps(8);
    assert_eq!(app(h).doc().history.current(), history);
}

fn closed(lang: Lang, field: &str, lo: &str, hi: &str) -> String {
    lang.f("geometry.range.closed", &[("field", field), ("min", lo), ("max", hi)])
}

/// The first size's label, as the comparison shows it.
const FIRST: &str = "S";

#[test]
fn a_size_count_out_of_range_is_refused_not_replaced() {
    for lang in [Lang::It, Lang::De] {
        for (typed, sentence) in [
            ("99", closed(lang, lang.t("run.sizeRun.larger"), "0", "12")),
            ("-3", closed(lang, lang.t("run.sizeRun.larger"), "0", "12")),
            ("2,5", format!("{}: {}", lang.t("run.sizeRun.larger"), lang.t("diagram.refusal.whole"))),
        ] {
            let mut h = sizes(lang);
            h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
            retype(&mut h, typed);
            size_refusal(&mut h, lang, &sentence);
            assert_eq!(invalid(&h).len(), 1);
            h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
            retype(&mut h, "2");
            settle(&mut h, |h| invalid(h).is_empty() && !read(h).contains(&sentence));
            assert!(invalid(&h).is_empty() && !read(&h).contains(&sentence), "{typed} then 2");
        }
    }
}

#[test]
fn a_size_row_override_out_of_range_names_the_size_and_its_box() {
    for lang in [Lang::It, Lang::De] {
        for (name, letter, typed, open, lo, hi) in [
            (lang.t("riderProfile.field.inseam_mm"), "A", "5000", false, "450 mm", "1100 mm"),
            (lang.t("run.seat"), "C", "50", true, "200 mm", "800 mm"),
            (lang.t("riderProfile.field.arm_mm"), "B", "5000", false, "450 mm", "950 mm"),
            (lang.t("riderProfile.field.torso_mm"), "C", "5000", false, "350 mm", "850 mm"),
            (lang.t("riderProfile.field.foot_mm"), "D", "5000", false, "150 mm", "350 mm"),
            (lang.t("run.lower"), "E", "5000", false, "900 mm", "2300 mm"),
            (lang.t("run.upper"), "F", "5000", false, "900 mm", "2300 mm"),
        ] {
            let mut h = sizes(lang);
            settle(&mut h, |h| h.query_by_label(lang.t("run.details")).is_some());
            h.get_by_label(lang.t("run.details")).click_accesskit();
            h.run_steps(8);
            optional(&mut h, &format!("{letter} {name}"), typed);
            let field = format!("{FIRST} · {name}");
            let id = if open { "geometry.range.open" } else { "geometry.range.closed" };
            size_refusal(&mut h, lang, &lang.f(id, &[("field", &field), ("min", lo), ("max", hi)]));
        }
    }
}

#[test]
fn a_size_that_cannot_be_solved_or_a_contact_out_of_range_is_said_in_the_language() {
    let raw = |h: &Harness<'static, State>| {
        read(h).into_iter().filter(|t| ["Cannot ", "Invalid ", "payload", "validation_error", "Valore non valido"].iter().any(|r| t.contains(r))).collect::<Vec<_>>()
    };
    for lang in [Lang::It, Lang::De] {
        let mut h = sizes(lang);
        settle(&mut h, |h| h.query_by_label(lang.t("run.details")).is_some());
        h.get_by_label(lang.t("run.details")).click_accesskit();
        h.run_steps(8);
        optional(&mut h, "A Stack", "999");
        let said = |h: &Harness<'static, State>| {
            ["run.sizeRun.rowGround", "run.sizeRun.rowFrame", "run.sizeRun.rowOther"]
                .iter()
                .any(|id| lang.has(id) && read(h).contains(&lang.f(id, &[("size", FIRST)])))
        };
        settle(&mut h, said);
        assert!(said(&h), "{:?}", read(&h));
        assert!(raw(&h).is_empty(), "{:?}", raw(&h));

        let mut h = sizes(lang);
        settle(&mut h, |h| h.query_by_label(lang.t("run.details")).is_some());
        h.get_by_label(lang.t("run.details")).click_accesskit();
        h.run_steps(8);
        settle(&mut h, |h| h.query_by_label(lang.t("run.contacts")).is_some());
        h.get_by_label(lang.t("run.contacts")).click_accesskit();
        h.run_steps(8);
        let name = lang.t("fit.input.saddle_height");
        optional(&mut h, &format!("A {name}"), "99999");
        size_refusal(&mut h, lang, &closed(lang, &format!("{FIRST} · {name}"), "-10000 mm", "10000 mm"));
        assert!(raw(&h).is_empty(), "{:?}", raw(&h));
    }
}

#[test]
fn a_size_run_limit_marks_its_box() {
    for lang in [Lang::It, Lang::De] {
        for (header, name, letter, typed, id, limit) in [
            ("run.targets", "run.height", "A", "-5", "diagram.refusal.above", "0 mm"),
            ("run.targets", "run.room", "C", "-5", "diagram.refusal.atLeast", "0 mm"),
            ("run.angleLimits", "run.ha", "A", "-5", "diagram.refusal.atLeast", "0°"),
        ] {
            let mut h = sizes(lang);
            h.get_by_label(lang.t(header)).click_accesskit();
            h.run_steps(8);
            optional(&mut h, &format!("{letter} {}", lang.t(name)), typed);
            size_refusal(&mut h, lang, &lang.f(id, &[("field", lang.t(name)), ("limit", limit), ("min", limit)]));
        }
    }
}

#[test]
fn a_refusal_goes_when_the_edit_it_asks_to_undo_is_undone() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("mass");
    h.run_steps(3);
    type_in(
        &mut h,
        &[("label", "Zaino"), ("source", "Bilancia"), ("basis", "calculated"), ("volume_mm3", "1000"), ("volume_source", "CAD"),
          ("material_name", "Acciaio"), ("material_source", "Scheda"), ("density_g_cm3", "7.8"), ("qualified", "true")],
    );
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    app(&mut h).close_panel();
    app(&mut h).open_command("mass");
    h.run_steps(3);
    let item = app(&mut h).form().unwrap().fields.iter().find(|f| f.key == "item").and_then(|f| match &f.kind {
        crate::forms::Kind::Choice(c) => c.iter().rev().map(|c| c.0.clone()).find(|id| id.starts_with("load:")),
        _ => None,
    });
    app(&mut h).choose_form_selector("item", item.expect("the saved load"));
    h.run_steps(3);
    // With and without another edit that stays in the panel.
    for other in [false, true] {
        for (key, typed, under) in [("mass_g", "5", None), ("center_x", "7", Some(""))] {
            app(&mut h).reset_draft();
            h.run_steps(3);
            if other {
                put(&mut h, "label", "Borsa");
            }
            if let Some(basis) = under {
                put(&mut h, "center_basis", basis);
            }
            let was = holds(&mut h, key).unwrap();
            put(&mut h, key, typed);
            assert!(!app(&mut h).apply_panel(), "{key}: saved");
            h.run_steps(3);
            assert!(error(&mut h).is_some() && marked(&mut h).is_some(), "{key}");
            put(&mut h, key, &was);
            assert_eq!((error(&mut h), marked(&mut h)), (None, None), "{key} put back, other edit {other}");
        }
    }
}

/// The footer's create button, with or without a number, as (label, disabled).
fn create_buttons(h: &Harness<'static, State>, lang: Lang) -> Vec<(String, bool)> {
    let bare = lang.t("cmd.size_run").trim_end_matches('\u{2026}');
    let counted: Vec<String> = (2..=24).map(|n| lang.f("run.create", &[("n", &n.to_string())])).collect();
    h.query_all_by_role(egui::Role::Button)
        .filter_map(|n| {
            let label = n.accesskit_node().label()?.to_string();
            (label == bare || label == lang.t("run.one") || counted.contains(&label))
                .then(|| (label, n.accesskit_node().data().is_disabled()))
        })
        .collect()
}

/// The sentence stands right under the marked box, on screen.
fn assert_under(h: &mut Harness<'static, State>, size: egui::Vec2, sentence: &str) {
    settle(h, |h| read(h).iter().any(|t| t == sentence) && invalid(h) == [true]);
    h.run_steps(8);
    let boxes: Vec<egui::Rect> = [egui::Role::SpinButton, egui::Role::TextInput]
        .into_iter()
        .flat_map(|role| h.query_all_by_role(role).collect::<Vec<_>>())
        .filter(|n| n.accesskit_node().data().invalid() == Some(egui::accesskit::Invalid::True))
        .map(|n| n.rect())
        .collect();
    let said: Vec<egui::Rect> = h
        .query_all_by_role(egui::Role::Label)
        .filter(|n| n.accesskit_node().value().is_some_and(|v| v == sentence))
        .map(|n| n.rect())
        .collect();
    assert_eq!((boxes.len(), said.len()), (1, 1), "{size:?} {sentence}: {boxes:?} {said:?}");
    let gap = said[0].top() - boxes[0].bottom();
    assert!((-1.0..=48.0).contains(&gap), "{size:?} {sentence}: box {:?}, sentence {:?}", boxes[0], said[0]);
    assert!(said[0].top() >= 0.0 && said[0].bottom() <= size.y, "{size:?} {sentence}: off screen {:?}", said[0]);
    assert_eq!(invalid(h), [true], "{sentence}: the focus stays on the box");
}

fn open_header(h: &mut Harness<'static, State>, name: &str) {
    settle(h, |h| h.query_by_label(name).is_some());
    h.get_by_label(name).click_accesskit();
    h.run_steps(8);
}

#[test]
fn a_size_run_sentence_stands_under_its_box() {
    let lang = Lang::It;
    for size in [egui::vec2(390., 844.), egui::vec2(844., 390.), egui::vec2(1700., 1000.)] {
        let mut h = sizes_at(lang, size);
        settle(&mut h, |h| h.query_all_by_role(egui::Role::SpinButton).count() >= 2);
        h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
        retype(&mut h, "99");
        assert_under(&mut h, size, &closed(lang, lang.t("run.sizeRun.larger"), "0", "12"));

        let mut h = sizes_at(lang, size);
        open_header(&mut h, lang.t("run.targets"));
        tick_and_type(&mut h, &format!("A {}", lang.t("run.height")), "-5");
        let height = [("field", lang.t("run.height")), ("limit", "0 mm"), ("min", "0 mm")];
        assert_under(&mut h, size, &lang.f("diagram.refusal.above", &height));

        let mut h = sizes_at(lang, size);
        open_header(&mut h, lang.t("run.details"));
        tick_and_type(&mut h, &format!("C {}", lang.t("run.seat")), "5000");
        let field = format!("{FIRST} \u{b7} {}", lang.t("run.seat"));
        assert_under(&mut h, size, &lang.f("geometry.range.open", &[("field", &field), ("min", "200 mm"), ("max", "800 mm")]));

        // A repeated label: its sentence belongs to the label's box.
        let mut h = sizes_at(lang, size);
        open_header(&mut h, lang.t("run.details"));
        let name = lang.t("run.size");
        settle(&mut h, |h| h.query_by_role_and_label(egui::Role::TextInput, name).is_some());
        h.get_by_role_and_label(egui::Role::TextInput, name).focus();
        h.run_steps(3);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("L".into()));
        assert_under(&mut h, size, lang.t("run.invalidLabel"));
    }
}

/// R19-01: with the marked box scrolled away, the reason stands by the grey button.
#[test]
fn a_refusal_out_of_sight_is_said_by_the_create_button() {
    let lang = Lang::It;
    for size in [egui::vec2(1440., 600.), egui::vec2(390., 844.)] {
        let mut h = sizes_at(lang, size);
        open_header(&mut h, lang.t("run.details"));
        tick_and_type(&mut h, &format!("A {}", lang.t("riderProfile.field.inseam_mm")), "100");
        let field = format!("{FIRST} \u{b7} {}", lang.t("riderProfile.field.inseam_mm"));
        let said = closed(lang, &field, "450 mm", "1100 mm");
        // Where the sentence stands; a copy that was not laid out has no place.
        let places = |h: &Harness<'static, State>| -> Vec<(f32, f32)> {
            h.query_all_by_role(egui::Role::Label)
                .filter(|n| n.accesskit_node().value().is_some_and(|v| v == said))
                .filter_map(|n| n.accesskit_node().bounding_box().map(|r| (r.y0 as f32, r.y1 as f32)))
                .collect()
        };
        settle(&mut h, |h| !places(h).is_empty());
        // To the top of the window's content, away from the box.
        let over = egui::pos2(h.query_all_by_role(egui::Role::SpinButton).next().unwrap().rect().center().x, places(&h)[0].0 - 20.);
        for _ in 0..12 {
            h.hover_at(over);
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., 600.),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run_steps(4);
        }
        h.run_steps(8);
        let button = create_buttons(&h, lang)[0].clone();
        assert!(button.1, "{size:?}: create enabled");
        let top = h.get_by_role_and_label(egui::Role::Button, &button.0).rect().top();
        let by_button = places(&h).iter().filter(|(_, bottom)| *bottom <= top + 1. && *bottom > top - 40.).count();
        assert_eq!(by_button, 1, "{size:?} scrolled away: button at {top}, sentences at {:?}", places(&h));
    }
}

/// T20-05: the reason by the grey Create button has its own strip: at every phone size and
/// text size, wherever the fields are scrolled, nothing else is painted under it.
#[test]
fn the_reason_by_create_covers_nothing() {
    use egui::{Rect, Shape, epaint::ClippedShape, vec2};
    let lang = Lang::It;
    let field = format!("{FIRST} \u{b7} {}", lang.t("riderProfile.field.inseam_mm"));
    let said = closed(lang, &field, "450 mm", "1100 mm");
    fn flat<'a>(shape: &'a Shape, clip: Rect, out: &mut Vec<(&'a Shape, Rect)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| flat(s, clip, out)),
            Shape::Noop => {}
            s => out.push((s, s.visual_bounding_rect().intersect(clip))),
        }
    }
    let (mut wrong, mut seen) = (Vec::new(), 0);
    for size in [vec2(320., 568.), vec2(390., 844.), vec2(844., 390.)] {
        for scale in [1.0, 1.25, 1.5] {
            let mut h = sizes_at(lang, vec2(1440., 900.));
            open_header(&mut h, lang.t("run.details"));
            tick_and_type(&mut h, &format!("A {}", lang.t("riderProfile.field.inseam_mm")), "5000");
            settle(&mut h, |h| read(h).contains(&said));
            app(&mut h).settings.ui_scale = scale;
            h.run_steps(8);
            h.set_size(size / scale);
            h.run_steps(16);
            for (at, wheel) in [("as typed", 0.), ("scrolled up", 3000.), ("scrolled down", -6000.)] {
                let screen = h.ctx.content_rect();
                for _ in 0..if wheel == 0. { 0 } else { 4 } {
                    h.hover_at(egui::pos2(screen.center().x.max(screen.right() - 120.), screen.center().y));
                    h.event(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0., wheel),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                    });
                    h.run_steps(4);
                }
                // The pointer that scrolled would leave a tooltip over the line.
                h.event(egui::Event::PointerGone);
                h.run_steps(8);
                let shapes: Vec<ClippedShape> = h.output().shapes.clone();
                let mut all = Vec::new();
                let mut shapes_clip = Vec::new();
                for c in &shapes {
                    flat(&c.shape, c.clip_rect, &mut all);
                    shapes_clip.resize(all.len(), c.clip_rect);
                }
                for (i, (shape, rect)) in all.iter().enumerate() {
                    let ink = rect.shrink(1.);
                    if !matches!(shape, Shape::Text(t) if t.galley.job.text == said) || !ink.is_positive() {
                        continue;
                    }
                    seen += 1;
                    let button = create_buttons(&h, lang)[0].0.clone();
                    let button = h.get_by_role_and_label(egui::Role::Button, &button).rect().center();
                    // The card the line and the button stand on hides what was painted before it.
                    let card = all[..i]
                        .iter()
                        .rposition(|(s, r)| matches!(s, Shape::Rect(_)) && r.contains_rect(ink) && r.contains(button))
                        .expect("the line stands on a card");
                    for (j, (other, under)) in all.iter().enumerate().skip(card + 1) {
                        let empty = matches!(other, Shape::Text(t) if t.galley.job.text.is_empty());
                        if i != j && !empty && under.is_positive() && under.intersects(ink) {
                            let what = match other {
                                Shape::Text(t) => t.galley.job.text.clone(),
                                _ => format!("{other:?}").chars().take(60).collect(),
                            };
                            wrong.push(format!("{size:?} at {scale} {at}: {ink:?} (cut at {:?}) over {what:?} {under:?} (cut at {:?})", shapes_clip[i], shapes_clip[j]));
                        }
                    }
                }
            }
        }
    }
    assert!(seen >= 9, "the reason was seen {seen} times");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_emptied_size_count_is_asked_for_not_replaced() {
    for lang in [Lang::It, Lang::De] {
        let name = lang.t("run.sizeRun.larger");
        let empty = lang.f("field_invalid", &[("field", name), ("text", "")]);
        for first in ["2,5", "3"] {
            let mut h = sizes(lang);
            h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
            retype(&mut h, first);
            h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
            h.run_steps(3);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.key_press(egui::Key::Backspace);
            h.run_steps(3);
            h.key_press(egui::Key::Enter);
            size_refusal(&mut h, lang, &empty);
            let whole = format!("{name}: {}", lang.t("diagram.refusal.whole"));
            assert!(!read(&h).contains(&whole), "{:?}", read(&h));
            let shown = h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().accesskit_node().value();
            assert!(shown.as_deref().is_none_or(str::is_empty), "{first}: the box shows {shown:?}");
            h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
            retype(&mut h, "3");
            settle(&mut h, |h| create_buttons(h, lang) == [(lang.f("run.create", &[("n", "5")]), false)]);
            assert_eq!(create_buttons(&h, lang), [(lang.f("run.create", &[("n", "5")]), false)], "{first} emptied then 3");
            assert!(invalid(&h).is_empty() && !read(&h).contains(&empty));
        }
    }
}

#[test]
fn a_refused_size_count_leaves_the_button_without_a_number() {
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let mut h = sizes(lang);
        settle(&mut h, |h| h.query_all_by_role(egui::Role::SpinButton).count() >= 2);
        h.query_all_by_role(egui::Role::SpinButton).nth(1).unwrap().focus();
        retype(&mut h, "99");
        let bare = [(lang.t("cmd.size_run").trim_end_matches('\u{2026}').to_owned(), true)];
        settle(&mut h, |h| create_buttons(h, lang) == bare);
        assert_eq!(create_buttons(&h, lang), bare);
    }
}

/// As [`optional`], reaching the value box by its name: on a small screen Tab goes elsewhere.
fn tick_and_type(h: &mut Harness<'static, State>, name: &str, text: &str) {
    settle(h, |h| h.query_by_role_and_label(egui::Role::CheckBox, name).is_some());
    h.get_by_role_and_label(egui::Role::CheckBox, name).click_accesskit();
    h.run_steps(8);
    // Focus brings the box into view, where a click then lands on it.
    h.get_by_role_and_label(egui::Role::SpinButton, name).focus();
    h.run_steps(3);
    h.get_by_role_and_label(egui::Role::SpinButton, name).click();
    retype(h, text);
}

/// The window opened on the starter with `change` made to the saved project first.
fn sizes_with(lang: Lang, change: impl Fn(&mut serde_json::Value)) -> Harness<'static, State> {
    let mut h = harness(egui::vec2(1440.0, 2600.0), PROJECTS[0]);
    app(&mut h).settings.lang = lang;
    app(&mut h).new_from_starter("metal_endurance_road_l");
    h.run_steps(5);
    let mut doc = app(&mut h).doc().document.clone();
    change(&mut doc);
    assert!(app(&mut h).load(doc, None, "changed", true));
    h.run_steps(5);
    app(&mut h).run_command("size_run", &egui::Context::default());
    h.run_steps(8);
    h
}

/// The first size is named in one of the window's own sentences, and nothing is created.
fn size_cannot_be_made(h: &mut Harness<'static, State>, lang: Lang, id: &str) {
    let said = lang.f(id, &[("size", FIRST)]);
    settle(h, |h| read(h).contains(&said));
    assert!(read(h).contains(&said), "{said}: {:?}", read(h));
    let raw: Vec<_> = read(h)
        .into_iter()
        .filter(|t| ["Cannot ", "Invalid ", "Review ", "Locked", "Unmet", "payload", "validation_error"].iter().any(|r| t.contains(r)))
        .collect();
    assert!(raw.is_empty(), "{raw:?}");
    let buttons = create_buttons(h, lang);
    assert!(buttons.len() == 1 && buttons[0].1, "{said}: {buttons:?}");
}

#[test]
fn a_solve_mode_or_a_frame_lock_that_stops_a_size_is_said() {
    for lang in [Lang::It, Lang::De] {
        for (key, value) in [("frame_locked", serde_json::json!(true)), ("mode", serde_json::json!("effective_top_tube_stack")), ("locked_fields", serde_json::json!(["stack"]))] {
            let mut h = sizes_with(lang, |doc| doc["constraints"][key] = value.clone());
            open_header(&mut h, lang.t("run.details"));
            size_cannot_be_made(&mut h, lang, "run.sizeRun.rowGround");
        }
    }
}

#[test]
fn catalogue_steps_that_cannot_be_made_are_said() {
    for lang in [Lang::It, Lang::De] {
        let mut h = sizes(lang);
        settle(&mut h, |h| h.query_by_role_and_label(egui::Role::TextInput, "A Stack mm").is_some());
        h.get_by_role_and_label(egui::Role::TextInput, "A Stack mm").focus();
        // Two steps of 200 mm take the smallest size's stack below anything buildable.
        retype(&mut h, "200");
        open_header(&mut h, lang.t("run.details"));
        size_cannot_be_made(&mut h, lang, "run.sizeRun.rowGround");
    }
}

#[test]
fn a_repeated_size_label_is_said_and_stops_create() {
    for lang in [Lang::It, Lang::De] {
        let mut h = sizes(lang);
        open_header(&mut h, lang.t("run.details"));
        let name = lang.t("run.size");
        settle(&mut h, |h| h.query_by_role_and_label(egui::Role::TextInput, name).is_some());
        h.get_by_role_and_label(egui::Role::TextInput, name).focus();
        retype(&mut h, "L");
        let said = lang.t("run.invalidLabel");
        settle(&mut h, |h| read(h).iter().any(|t| t == said));
        assert_eq!(invalid(&h).len(), 1, "{:?}", read(&h));
        assert_eq!(read(&h).iter().filter(|t| *t == said).count(), 1);
        let buttons = create_buttons(&h, lang);
        assert!(buttons.len() == 1 && buttons[0].1, "{buttons:?}");
    }
}

#[test]
fn creating_saves_exactly_the_sizes_asked_for() {
    let lang = Lang::It;
    for (smaller, larger, ids) in [("2", "2", [-2, -1, 0, 1, 2]), ("1", "3", [-1, 0, 1, 2, 3])] {
        let mut h = sizes(lang);
        for (box_index, count) in [(0, smaller), (1, larger)] {
            settle(&mut h, |h| h.query_all_by_role(egui::Role::SpinButton).count() >= 2);
            h.query_all_by_role(egui::Role::SpinButton).nth(box_index).unwrap().focus();
            retype(&mut h, count);
        }
        let ready = [(lang.f("run.create", &[("n", "4")]), false)];
        settle(&mut h, |h| create_buttons(h, lang) == ready);
        assert_eq!(create_buttons(&h, lang), ready);
        h.get_by_role_and_label(egui::Role::Button, &ready[0].0).click();
        settle(&mut h, |_| false);
        let saved = bikecraft_host::project::save(&app(&mut h).doc().document);
        let saved: serde_json::Value = serde_json::from_slice(&saved).unwrap();
        let members = crate::engine::frame(&saved)["size_family"]["members"].as_array().unwrap();
        let mut made: Vec<i64> = members.iter().map(|m| m["id"].as_i64().unwrap()).collect();
        made.sort_unstable();
        assert_eq!(made, ids, "{smaller} smaller, {larger} larger");
    }
}

// ----- round 15d: typing never loses a digit in the size run window --------------------------

/// The number boxes of the size run, all headers open and all optional boxes ticked, as
/// (role, name).
fn every_size_box(h: &mut Harness<'static, State>, lang: Lang) -> Vec<(egui::Role, String)> {
    for header in ["run.angleLimits", "run.targets", "run.details", "run.contacts"] {
        open_header(h, lang.t(header));
    }
    let optional = |h: &Harness<'static, State>| {
        h.query_all_by_role(egui::Role::CheckBox)
            .filter(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::False))
            .filter_map(|n| n.accesskit_node().label().map(|l| l.to_string()))
            .find(|l| l.len() > 2 && l.as_bytes()[1] == b' ' && (b'A'..=b'H').contains(&l.as_bytes()[0]))
    };
    for _ in 0..40 {
        let Some(name) = optional(h) else { break };
        h.get_by_role_and_label(egui::Role::CheckBox, &name).click_accesskit();
        quiet(h, lang);
    }
    [egui::Role::SpinButton, egui::Role::TextInput]
        .into_iter()
        .flat_map(|role| h.query_all_by_role(role).filter_map(move |n| Some((role, n.accesskit_node().label()?.to_string()))).collect::<Vec<_>>())
        // The two labels are text boxes too.
        .filter(|(_, name)| name != lang.t("run.sizeRun.base") && name != lang.t("run.size") && name != lang.t("search"))
        .collect()
}

/// Runs until the preview has answered.
fn quiet(h: &mut Harness<'static, State>, lang: Lang) {
    h.run_steps(4);
    settle(h, |h| !read(h).iter().any(|t| t == lang.t("run.loading")));
}

fn focused(h: &Harness<'static, State>) -> Option<(String, egui::Rect)> {
    let n = h.query_all_by(|n| n.is_focused()).next()?;
    Some((n.accesskit_node().value().unwrap_or_default().to_string(), n.rect()))
}

/// Types `text` over the box's content one key at a time, the preview answering in between.
/// Returns what went wrong, if anything did.
fn type_slowly(h: &mut Harness<'static, State>, lang: Lang, role: egui::Role, name: &str, text: &str) -> Option<String> {
    let node = h.query_all_by_role(role).find(|n| n.accesskit_node().label().is_some_and(|l| l == name));
    let Some(node) = node else { return Some(format!("{name}: no box for {text:?}; {:?}", read(h))) };
    node.focus();
    quiet(h, lang);
    let Some((_, start)) = focused(h) else { return Some(format!("{name}: not focused")) };
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.step();
    let mut typed = String::new();
    let mut bad = None;
    for c in text.chars() {
        typed.push(c);
        h.event(egui::Event::Text(c.to_string()));
        quiet(h, lang);
        match focused(h) {
            Some((value, at)) if value == typed && (at.top() - start.top()).abs() < 1.0 => {}
            other => {
                bad = Some(format!("{name}: typed {typed:?}, box began at {} and has {other:?}", start.top()));
                break;
            }
        }
    }
    h.key_press(egui::Key::Tab);
    quiet(h, lang);
    bad
}

#[test]
fn typing_in_the_size_run_never_loses_a_digit_or_moves_the_box() {
    let lang = Lang::It;
    for size in [egui::vec2(1700., 1000.), egui::vec2(390., 844.)] {
        let mut h = sizes_at(lang, size);
        let boxes = every_size_box(&mut h, lang);
        assert!(boxes.len() >= 25, "{boxes:?}");
        let mut bad = Vec::new();
        for (role, name) in &boxes {
            // Refused at the first digit, unsolvable on the way, long, and with decimals.
            for text in ["5000", "569,99", "1234,5"] {
                let was = h.query_all_by_role(*role)
                    .find(|n| n.accesskit_node().label().is_some_and(|l| l == *name))
                    .and_then(|n| n.accesskit_node().value().map(|v| v.to_string()));
                let wrong = type_slowly(&mut h, lang, *role, name, text);
                // The box goes back to what it held, for the next one; after a loss, start over.
                // A count typed digit by digit passes through fewer sizes, and the window
                // moves to another one: the next box starts from a new window too.
                let count = name.contains(lang.t("run.sizeRun.count"));
                match was.filter(|_| wrong.is_none() && !count) {
                    Some(was) => {
                        let _ = type_slowly(&mut h, lang, *role, name, if was.is_empty() { "0" } else { &was });
                    }
                    None => {
                        h = sizes_at(lang, size);
                        every_size_box(&mut h, lang);
                    }
                }
                bad.extend(wrong);
            }
        }
        assert!(bad.is_empty(), "{size:?}: {} of {}\n{}", bad.len(), boxes.len() * 3, bad.join("\n"));
    }
}

#[test]
fn what_is_typed_one_digit_at_a_time_is_what_the_size_is_made_with() {
    let lang = Lang::It;
    for size in [egui::vec2(1700., 1000.), egui::vec2(390., 844.)] {
        let mut h = sizes_at(lang, size);
        let boxes = every_size_box(&mut h, lang);
        let named = |start: &str| boxes.iter().find(|(_, name)| name.starts_with(start)).unwrap_or_else(|| panic!("no {start}: {boxes:?}"));
        let typed = [
            ("A Stack", "stack", "569,99", 569.99),
            ("B Reach", "reach", "375,25", 375.25),
            ("C Piantone", "seat_length", "455,5", 455.5),
            ("A Cavallo", "inseam", "780,5", 780.5),
        ];
        for (start, _, text, _) in typed {
            let (role, name) = named(start);
            // The step box of the same name ends in its unit.
            let (role, name) = if *role == egui::Role::SpinButton { (*role, name.clone()) } else { (egui::Role::SpinButton, start.to_owned()) };
            assert_eq!(type_slowly(&mut h, lang, role, &name, text), None);
        }
        let ready = [(lang.f("run.create", &[("n", "4")]), false)];
        settle(&mut h, |h| create_buttons(h, lang) == ready);
        assert_eq!(create_buttons(&h, lang), ready, "{size:?}: {:?}", read(&h));
        h.get_by_role_and_label(egui::Role::Button, &ready[0].0).click_accesskit();
        settle(&mut h, |_| false);
        let saved = app(&mut h).doc().document.clone();
        let row = &crate::engine::frame(&saved)["size_family"]["rules"]["rows"]["-2"];
        for (_, key, _, value) in typed {
            assert_eq!(row[key].as_f64(), Some(value), "{size:?} {key}: {row}");
        }
        let made = bikecraft_core::size_run::activate(&saved, -2).unwrap();
        for (_, key, _, value) in &typed[..3] {
            let got = crate::engine::frame(&made)["geometry"][key].as_f64().unwrap();
            assert!((got - value).abs() < 0.001, "{size:?} {key}: {got} for {value}");
        }
    }
}

/// Studies the leverage curve while it is typed in: a study that cannot be solved takes its
/// slider away above the fields.
#[test]
fn typing_in_the_kinematics_view_never_loses_a_digit() {
    for size in [egui::vec2(1700., 1000.), egui::vec2(390., 844.)] {
        let open = || {
            let mut h = harness(size, PROJECTS[0]);
            app(&mut h).open_command("kinematics");
            h.run_steps(8);
            h
        };
        let boxes: Vec<(egui::Role, String)> = {
            let h = open();
            [egui::Role::SpinButton]
                .into_iter()
                .flat_map(|role| h.query_all_by_role(role).filter_map(move |n| Some((role, n.accesskit_node().label()?.to_string()))).collect::<Vec<_>>())
                .collect()
        };
        assert!(boxes.len() >= 3, "{boxes:?}");
        let mut bad = Vec::new();
        for (role, name) in &boxes {
            let mut h = open();
            h.query_all_by_role(*role).find(|n| n.accesskit_node().label().is_some_and(|l| l == *name)).unwrap().focus();
            h.run_steps(4);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.step();
            let mut typed = String::new();
            for c in "123456".chars() {
                typed.push(c);
                h.event(egui::Event::Text(c.to_string()));
                h.run_steps(4);
                if focused(&h).is_none_or(|(value, _)| value != typed) {
                    bad.push(format!("{name}: typed {typed:?} has {:?}", focused(&h)));
                    break;
                }
            }
        }
        assert!(bad.is_empty(), "{size:?}: {bad:?}");
    }
}

// ----- round 16: the last review's six ------------------------------------------------------

/// Point 3: the other input of the slot's relief rule was saved before the press.
#[test]
fn correcting_only_the_slot_width_takes_the_relief_refusal_away() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("sleeves");
    h.run_steps(3);
    type_in(&mut h, &[("seat_slot.on", "true"), ("seat_slot.width_mm", "5"), ("seat_slot.relief_diameter_mm", "6")]);
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    app(&mut h).close_panel();
    app(&mut h).open_command("sleeves");
    h.run_steps(3);
    put(&mut h, "seat_slot.relief_diameter_mm", "4");
    assert!(!app(&mut h).apply_panel(), "saved");
    settle(&mut h, |h| read(h).iter().any(|t| t.contains("12 mm")));
    let said = error(&mut h).unwrap();
    let lang = Lang::It;
    for part in [lang.t("slot.relief"), lang.t("slot.width").trim_end_matches(" (mm)"), "0", "12 mm"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    put(&mut h, "seat_slot.width_mm", "3");
    assert_eq!((error(&mut h), marked(&mut h)), (None, None));
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
}

/// Point 3, the switches: a refusal goes with its switch, and is back at the next press
/// only when what was refused is still read.
#[test]
#[allow(clippy::type_complexity)]
fn a_switch_takes_a_refusal_away_and_the_next_press_says_what_is_still_true() {
    // (command, switch(es) on, measure, bad text, switch, the next press accepts)
    let cases: [(&'static str, &str, &str, &str, bool); 16] = [
        ("sleeves", "seat_slot.on", "seat_slot.relief_diameter_mm", "1", true),
        ("sleeves", "seat_slot.on", "seat_slot.relief_diameter_mm", "abc", false),
        ("sleeves", "seat_slot.on", "seat_slot.length_mm", "abc", false),
        ("sleeves", "seat_sleeve.on", "seat_sleeve.length_mm", "abc", false),
        ("sleeves", "seat_sleeve_lower.on", "seat_sleeve_lower.wall_mm", "abc", false),
        ("sleeves", "gusset.top_head.on", "gusset.top_head.length_mm", "abc", false),
        ("sleeves", "gusset.down_head.on", "gusset.down_head.length_mm", "abc", false),
        ("sleeves", "gusset.down_bb.on", "gusset.down_bb.length_mm", "abc", false),
        ("fenders", "with_stays", "diameter_mm", "abc", false),
        ("chainrings", "bolts", "bolts/count", "abc", false),
        ("chainrings", "bolts", "bolts/count", "5000", false),
        ("sleeves", "seat_sleeve.on", "seat_sleeve.length_mm", "5000", true),
        ("sleeves", "gusset.top_head.on", "gusset.top_head.length_mm", "5000", true),
        ("fenders", "with_stays", "diameter_mm", "5000", true),
        ("steering", "left:lever", "left:radius", "abc", false),
        ("steering", "right:lever", "right:radius", "abc", false),
    ];
    let mut wrong = Vec::new();
    for (cmd, switch, measure, bad, goes) in cases {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command(cmd);
        h.run_steps(5);
        if cmd == "steering" {
            app(&mut h).choose_form_selector("analysis", "mounted".into());
            h.run_steps(5);
        }
        let keys: Vec<String> = app(&mut h).form().unwrap().fields.iter().map(|f| f.key.clone()).collect();
        if !keys.iter().any(|k| k == measure) || !keys.iter().any(|k| k == switch) {
            wrong.push(format!("{cmd}: no {measure} or {switch} in {keys:?}"));
            continue;
        }
        let press = |h: &mut Harness<'static, State>| {
            let done = if cmd == "steering" {
                app(h).choose_form_action("sweep");
                h.run_steps(8);
                error(h).is_none()
            } else {
                app(h).apply_panel()
            };
            h.run_steps(5);
            done
        };
        put(&mut h, switch, "true");
        put(&mut h, measure, bad);
        if press(&mut h) {
            wrong.push(format!("{cmd} {measure}={bad}: accepted"));
            continue;
        }
        let Some(said) = error(&mut h) else {
            wrong.push(format!("{cmd} {measure}={bad}: nothing refused"));
            continue;
        };
        put(&mut h, switch, "false");
        let gone = error(&mut h).is_none();
        let accepted = press(&mut h);
        let again = error(&mut h);
        if !gone || accepted != goes || !goes && again.as_deref() != Some(said.as_str()) {
            wrong.push(format!("{cmd} {measure}={bad}, {switch} off: gone {gone}, next press accepted {accepted} (\"{said}\" then {again:?})"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// T20-02/03: every checkbox and list of every form, against every number box. After it
/// changes, the refusal is gone, unjudged: the next press says it again if it is still true.
#[test]
fn after_a_switch_or_a_list_the_refusal_is_gone_until_the_next_press() {
    let (mut wrong, mut rows) = (Vec::new(), 0);
    let mut seen = std::collections::BTreeSet::new();
    // The panels a row was run on: the windows that act by their own button must be among them.
    let mut covered = std::collections::BTreeSet::new();
    // A mounted study saved with a hand and a lever, which no sample project has.
    let mut lever = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut lever).open_command("steering");
    lever.run_steps(5);
    app(&mut lever).choose_form_selector("analysis", "mounted".into());
    lever.run_steps(5);
    put(&mut lever, "left:hand", "40");
    put(&mut lever, "left:lever", "true");
    put(&mut lever, "left:radius", "10");
    for (key, value) in [("start0", "0"), ("start1", "20"), ("start2", "0"), ("end0", "60"), ("end1", "20"), ("end2", "0")] {
        put(&mut lever, &format!("left:{key}"), value);
    }
    app(&mut lever).choose_form_action("pose");
    lever.run_steps(8);
    assert_eq!(error(&mut lever), None, "the study with a lever");
    let lever = app(&mut lever).doc().document.to_string();
    // A double-tube step-through, so that the panel holds the bridge.
    let mut open_front = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    for (key, value) in [("preset", "step-through"), ("st.bridge", "true")] {
        app(&mut open_front).open_command("topology");
        open_front.run_steps(5);
        put(&mut open_front, key, value);
        assert!(app(&mut open_front).apply_panel(), "{key}: {:?}", error(&mut open_front));
        open_front.run_steps(8);
    }
    let open_front = app(&mut open_front).doc().document.to_string();
    for project in [open_front.as_str(), &lever, PROJECTS[3], PROJECTS[0]] {
        let mut h = harness(egui::vec2(1440.0, 900.0), project);
        let original = app(&mut h).doc().document.clone();
        for cmd in forms::commands() {
            // The selectors that change which boxes the form has, one at a time.
            let open = |h: &mut Harness<'static, State>, selector: &Option<(String, String)>| {
                app(h).close_panel();
                // An accepted press changed the project: each row starts from the sample.
                if app(h).doc().document != original {
                    app(h).commit(original.clone(), "test", "");
                }
                app(h).open_command(cmd);
                h.run_steps(2);
                if let Some((key, value)) = selector {
                    app(h).choose_form_selector(key, value.clone());
                    h.run_steps(2);
                }
                app(h).panel().is_some_and(|p| p.cmd == cmd)
            };
            if !open(&mut h, &None) {
                continue;
            }
            let mut selectors = vec![None];
            for f in app(&mut h).form().map(|f| f.fields.clone()).unwrap_or_default() {
                if let (Kind::Choice(options), forms::Behaviour::Selector) = (&f.kind, f.behaviour) {
                    selectors.extend(options.iter().filter(|(v, _)| *v != f.value).map(|(v, _)| Some((f.key.clone(), v.clone()))));
                }
            }
            for selector in selectors {
                if !open(&mut h, &selector) {
                    continue;
                }
                let Some(form) = app(&mut h).form() else { continue };
                let draft = |f: &forms::Field| f.behaviour == forms::Behaviour::Draft && f.enabled;
                let numbers: Vec<String> =
                    form.fields.iter().filter(|f| draft(f) && matches!(f.kind, Kind::Number { .. })).map(|f| f.key.clone()).collect();
                let mut switches = Vec::new();
                let pick = |f: &forms::Field| f.behaviour == forms::Behaviour::Selector && f.enabled && selector.is_none();
                for f in form.fields.iter().filter(|f| draft(f) || pick(f)) {
                    match &f.kind {
                        Kind::Check if draft(f) => switches.extend([(f.key.clone(), "true".to_owned(), "false".to_owned()), (f.key.clone(), "false".to_owned(), "true".to_owned())]),
                        // Two other rows of a list, and "none": long catalogue lists repeat themselves.
                        Kind::Choice(options) => {
                            let others = options.iter().filter(|(v, _)| *v != f.value);
                            for (value, _) in others.enumerate().filter(|(i, (v, _))| *i < 2 || v == "none").map(|(_, o)| o) {
                                if f.behaviour == forms::Behaviour::Draft {
                                    switches.push((f.key.clone(), value.clone(), f.value.clone()));
                                }
                                switches.push((f.key.clone(), f.value.clone(), value.clone()));
                            }
                        }
                        _ => {}
                    }
                }
                for (switch, from, to) in switches {
                    for number in &numbers {
                        for bad in ["5000", "abc"] {
                            let row = format!("{cmd} {selector:?} | {switch} {from}>{to} | {number}={bad}");
                            // Numbered rows (stations, rings) are one row of the table.
                            let plain = |k: &str| k.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
                            let kind = format!("{cmd} {} {from}>{to} {} {bad}", plain(&switch), plain(number));
                            if seen.contains(&kind) || !open(&mut h, &selector) {
                                continue;
                            }
                            let keys: Vec<String> = app(&mut h).form().map(|f| f.fields.iter().map(|f| f.key.clone()).collect()).unwrap_or_default();
                            if !keys.contains(&switch) || !keys.contains(number) {
                                continue;
                            }
                            seen.insert(kind);
                            // A study of hands and levers needs one hand to be a study at all.
                            if keys.iter().any(|k| k == "left:hand") && number != "left:hand" {
                                put(&mut h, "left:hand", "40");
                            }
                            let list = app(&mut h).form().unwrap().field(&switch).unwrap().behaviour == forms::Behaviour::Selector;
                            if !list {
                                put(&mut h, &switch, &from);
                            }
                            put(&mut h, number, bad);
                            // The steering study is pressed by its own button.
                            // Its step is read by the other button, which is what Apply runs.
                            let pose = keys.iter().any(|k| k == "left:hand") && number != "step_deg";
                            let press = |h: &mut Harness<'static, State>| {
                                if cmd == "special" {
                                    h.step();
                                    h.input_mut().time = Some(h.ctx.input(|input| input.time) + 0.301);
                                    h.step();
                                }
                                let done = if pose {
                                    app(h).choose_form_action("pose");
                                    h.run_steps(5);
                                    error(h).is_none()
                                } else {
                                    app(h).apply_panel()
                                };
                                h.run_steps(3);
                                done
                            };
                            if press(&mut h) || app(&mut h).panel().is_none_or(|p| p.cmd != cmd) {
                                continue;
                            }
                            let Some(said) = error(&mut h) else { continue };
                            if app(&mut h).form().is_none_or(|f| f.field(&switch).is_none()) {
                                continue;
                            }
                            if list {
                                app(&mut h).choose_form_selector(&switch, to.clone());
                            } else {
                                let at = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == switch).unwrap();
                                let mut draft = app(&mut h).panel().unwrap().draft.clone();
                                draft[at] = to.clone();
                                let before = traces(&mut h);
                                app(&mut h).typed(draft);
                                assert_eq!(traces(&mut h), before, "{row}: the choice moved something");
                            }
                            h.run_steps(3);
                            // A list that keeps unapplied typing does not move: that is no row.
                            let landed = if list {
                                app(&mut h).form().and_then(|f| f.field(&switch).map(|f| f.value == to)).unwrap_or(true)
                            } else {
                                holds(&mut h, &switch).is_none_or(|value| value == to)
                            };
                            if !landed {
                                continue;
                            }
                            covered.insert(cmd);
                            let stays = error(&mut h);
                            let accepted = press(&mut h);
                            let next = error(&mut h);
                            rows += 1;
                            let line = format!("{row} | \"{said}\" | {} | next {}", if stays.is_some() { "stays" } else { "goes" }, if accepted { "accepts".to_owned() } else { format!("refuses {next:?}") });
                            println!("ROW {line}");
                            // Gone at the change; a press that refuses says why.
                            if stays.is_some() || !accepted && next.is_none() {
                                wrong.push(line);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(rows > 100, "{rows} rows");
    for cmd in ["longtail", "power_unit", "cut_list", "tube_stock"] {
        assert!(covered.contains(cmd), "no row for {cmd}: {covered:?}");
    }
    assert!(wrong.is_empty(), "{} of {rows}:\n{}", wrong.len(), wrong.join("\n"));
}

/// A reason under a box is the engine's: a range only when the size failed for that range.
#[test]
fn a_size_names_no_range_the_engine_did_not() {
    let lang = Lang::It;
    for (what, box_name, typed) in [
        ("reach locked", "B Reach".to_string(), "800"),
        ("frame locked", "B Reach".to_string(), "800"),
        ("bent seat tube", format!("C {}", lang.t("run.seat")), "250"),
    ] {
        let mut h = harness(egui::vec2(1440.0, 2600.0), PROJECTS[0]);
        app(&mut h).settings.lang = lang;
        app(&mut h).new_from_starter("metal_endurance_road_l");
        h.run_steps(5);
        let mut doc = app(&mut h).doc().document.clone();
        let frame = if doc["frame"].is_object() { &mut doc["frame"] } else { &mut doc };
        match what {
            "reach locked" => frame["constraints"]["locked_fields"] = serde_json::json!(["reach"]),
            "frame locked" => frame["constraints"]["frame_locked"] = serde_json::json!(true),
            _ => frame["geometry"]["seat_bend_height"] = serde_json::json!(180.0),
        }
        app(&mut h).commit(doc, "test", "");
        app(&mut h).run_command("size_run", &egui::Context::default());
        h.run_steps(8);
        open_header(&mut h, lang.t("run.details"));
        optional(&mut h, &box_name, typed);
        let general = |h: &Harness<'static, State>| {
            ["run.sizeRun.rowGround", "run.sizeRun.rowFrame", "run.sizeRun.rowOther"]
                .iter()
                .any(|id| read(h).contains(&lang.f(id, &[("size", FIRST)])))
        };
        settle(&mut h, general);
        assert!(general(&h), "{what}: {:?}", read(&h));
        let range = format!("{FIRST} \u{b7} ");
        assert!(!read(&h).iter().any(|t| t.starts_with(&range)), "{what}: {:?}", read(&h));
        assert!(invalid(&h).is_empty(), "{what}");
    }
}

/// A contact that is out of range on a size left out of the project's family: the size has
/// its row and its boxes when the window opens again, and can be corrected there.
#[test]
fn a_contact_saved_on_a_size_left_out_can_be_reached_and_corrected() {
    use egui_kittest::kittest::Queryable as _;
    let lang = Lang::It;
    for base_bad in [false, true] {
        let mut h = harness(egui::vec2(1440.0, 2600.0), PROJECTS[0]);
        app(&mut h).settings.lang = lang;
        app(&mut h).new_from_starter("metal_endurance_road_l");
        h.run_steps(5);
        let mut request = serde_json::json!({"document": app(&mut h).doc().document, "action": "preview", "selected": [1],
            "rules": {"base":"L","smaller":1,"larger":1,"down":[10,5,10],"up":[10,5,10],"rows":{"-1":{"fit":{"saddle_x":20000.0}}}}});
        let res = app(&mut h).engine.resources();
        let preview = bikecraft_core::size_run::run(&request, res).unwrap();
        request["expected"] = preview["expected"].clone();
        request["action"] = "apply".into();
        let mut doc = bikecraft_core::size_run::run(&request, app(&mut h).engine.resources()).unwrap()["document"].take();
        if base_bad {
            // A base contact fails the whole preview: the rows must be there all the same.
            let frame = if doc["frame"].is_object() { &mut doc["frame"] } else { &mut doc };
            frame["size_family"]["rules"]["rows"]["0"]["fit"]["saddle_z"] = serde_json::json!(20000.0);
        }
        app(&mut h).commit(doc, "test", "");
        app(&mut h).run_command("size_run", &egui::Context::default());
        h.run_steps(8);
        let size = "M";
        settle(&mut h, |h| h.query_by_role_and_label(egui::Role::Button, size).is_some());
        h.get_by_role_and_label(egui::Role::Button, size).click_accesskit();
        h.run_steps(8);
        open_header(&mut h, lang.t("run.details"));
        open_header(&mut h, lang.t("run.contacts"));
        let name = lang.t("fit.input.saddle_x");
        let found = |h: &Harness<'static, State>| {
            h.query_all_by_role(egui::Role::CheckBox).any(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(&format!("B {name}"))))
        };
        settle(&mut h, found);
        assert!(found(&h), "base {base_bad}: no contact box: {:?}", read(&h));
    }
}

/// A rider measure on a size the count no longer reaches: the sentence says how to get to it.
#[test]
fn a_refusal_about_a_size_beyond_the_count_says_how_to_reach_it() {
    use egui_kittest::kittest::Queryable as _;
    let lang = Lang::It;
    let mut h = sizes(lang);
    let small = |h: &Harness<'static, State>| h.query_by_role_and_label(egui::Role::Button, "M").is_some();
    settle(&mut h, small);
    h.get_by_role_and_label(egui::Role::Button, FIRST).click_accesskit();
    h.run_steps(8);
    open_header(&mut h, lang.t("run.details"));
    let name = lang.t("riderProfile.field.inseam_mm");
    optional(&mut h, &format!("A {name}"), "100");
    h.query_all_by_role(egui::Role::SpinButton).next().unwrap().focus();
    retype(&mut h, "1");
    let field = format!("S \u{b7} {name}");
    let said = lang.f("geometry.range.closed", &[("field", &field), ("min", "450 mm"), ("max", "1100 mm")]);
    let how = [("field", lang.t("run.sizeRun.smaller")), ("n", "2")];
    settle(&mut h, |h| read(h).iter().any(|t| t.starts_with(&said) && t.len() > said.len()));
    assert!(read(&h).contains(&format!("{said} {}", lang.f("diagram.refusal.beyond", &how))), "{:?}", read(&h));
    assert!(h.query_by_role_and_label(egui::Role::Button, FIRST).is_none(), "a size beyond the count has no row");
    h.query_all_by_role(egui::Role::SpinButton).next().unwrap().focus();
    retype(&mut h, "2");
    settle(&mut h, |h| h.query_by_role_and_label(egui::Role::Button, FIRST).is_some());
    h.get_by_role_and_label(egui::Role::Button, FIRST).click_accesskit();
    h.run_steps(8);
}

/// Point 6: the same instant choice refused twice is spoken twice.
#[test]
fn a_support_refused_twice_is_spoken_twice() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("power_unit");
    h.run_steps(8);
    let keys: Vec<String> = app(&mut h).form().unwrap().fields.iter().map(|f| f.key.clone()).collect();
    let motor = keys.iter().find(|k| k.ends_with("housing_length_mm")).unwrap_or_else(|| panic!("{keys:?}")).clone();
    put(&mut h, &motor, "abc");
    app(&mut h).form_instant("battery_mount", "downtube_inner");
    h.run_steps(5);
    let first = alert(&h);
    assert!(error(&mut h).is_some() && !first.is_empty(), "{first:?}");
    app(&mut h).form_instant("battery_mount", "downtube_inner");
    h.run_steps(5);
    assert!(!alert(&h).is_empty() && alert(&h) != first, "not spoken again: {first:?}");
    assert_eq!(marked(&mut h).as_deref(), Some(motor.as_str()));
}

/// R4-10: the window's refusal is worded when it is drawn, so it follows the language.
#[test]
fn a_size_run_refusal_follows_the_language() {
    let mut h = sizes(Lang::En);
    open_header(&mut h, Lang::En.t("run.targets"));
    tick_and_type(&mut h, &format!("A {}", Lang::En.t("run.height")), "-5");
    let said = |lang: Lang| lang.f("diagram.refusal.above", &[("field", lang.t("run.height")), ("limit", "0 mm"), ("min", "0 mm")]);
    settle(&mut h, |h| read(h).contains(&said(Lang::En)));
    assert!(read(&h).contains(&said(Lang::En)), "{:?}", read(&h));
    app(&mut h).settings.lang = Lang::It;
    settle(&mut h, |h| read(h).contains(&said(Lang::It)));
    assert!(read(&h).contains(&said(Lang::It)) && !read(&h).contains(&said(Lang::En)), "{:?}", read(&h));
}

#[test]
fn a_disabled_battery_length_does_not_refuse_and_never_shows_english() {
    for lang in [Lang::It, Lang::De] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).settings.lang = lang;
        app(&mut h).open_command("power_unit");
        h.run_steps(8);
        app(&mut h).form_instant("battery_mount", "downtube_inner");
        h.run_steps(5);
        put(&mut h, "battery_length_mm", "5000");
        assert!(!app(&mut h).apply_panel(), "{lang:?}: 5000 on downtube_inner must refuse");
        h.run_steps(5);
        let notes = app(&mut h).form().map(|f| f.notes.clone()).unwrap_or_default();
        let err = error(&mut h).unwrap_or_default();
        assert!(
            !err.contains("must be between") && !notes.iter().any(|n| n.contains("must be between")),
            "{lang:?}: raw English leaked: err={err:?} notes={notes:?}"
        );
        app(&mut h).form_instant("battery_mount", "none");
        h.run_steps(5);
        assert!(app(&mut h).apply_panel(), "{lang:?}: none must accept: {:?} {:?}", error(&mut h), app(&mut h).form().map(|f| f.notes));
        h.run_steps(5);
        let notes = app(&mut h).form().map(|f| f.notes.clone()).unwrap_or_default();
        assert!(
            error(&mut h).is_none() && !notes.iter().any(|n| n.contains("must be between")),
            "{lang:?}: residual error/English after none: {:?} {notes:?}",
            error(&mut h)
        );
    }
}

#[test]
fn steering_lever_parser_refusal_marks_only_the_lever_radius() {
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(390.0, 844.0)] {
        let mut h = harness(size, PROJECTS[0]);
        app(&mut h).open_command("steering");
        h.run_steps(5);
        app(&mut h).choose_form_selector("analysis", "mounted".into());
        h.run_steps(5);
        put(&mut h, "left:hand", "30");
        put(&mut h, "left:lever", "true");
        put(&mut h, "left:radius", "abc");
        app(&mut h).choose_form_action("pose");
        h.run_steps(6);
        let radius_invalid: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some()).map(|n| n.accesskit_node().label().unwrap_or_default()).collect();
        assert_eq!(marked(&mut h).as_deref(), Some("left:radius"), "{size:?}: marked {:?}", marked(&mut h));
        assert_eq!(radius_invalid.len(), 1, "{size:?}: expected only lever radius invalid, got {radius_invalid:?}");
        put(&mut h, "left:lever", "false");
        h.run_steps(4);
        app(&mut h).choose_form_action("pose");
        h.run_steps(6);
        let radius_invalid: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some()).map(|n| n.accesskit_node().label().unwrap_or_default()).collect();
        assert_eq!(marked(&mut h).as_deref(), Some("left:radius"), "{size:?} after off: marked {:?}", marked(&mut h));
        assert_eq!(radius_invalid.len(), 1, "{size:?} after off: expected only lever radius invalid, got {radius_invalid:?}");
    }
}

/// One copy of the sentence in every frame that is shown, painted and read out, while the
/// fields scroll either way past its box; and both placements are met on the way.
#[test]
fn a_partly_visible_size_run_reason_shows_once() {
    let lang = Lang::It;
    let field = format!("{FIRST} \u{b7} {}", lang.t("riderProfile.field.inseam_mm"));
    let said = closed(lang, &field, "450 mm", "1100 mm");
    let contact = |h: &mut Harness<'static, State>| {
        open_header(h, lang.t("run.details"));
        tick_and_type(h, &format!("A {}", lang.t("riderProfile.field.inseam_mm")), "5000");
    };
    size_run_reason_shows_once(&said, contact);
}

/// A count and a step both wrong: one of the two is said at a time, the same one by
/// paint, by the tree and by the refused box's description.
#[test]
fn a_wrong_count_and_a_wrong_step_say_one_reason() {
    let lang = Lang::It;
    let said = closed(lang, lang.t("run.sizeRun.smaller"), "0", "12");
    let both = |h: &mut Harness<'static, State>| {
        settle(h, |h| h.query_all_by_role(egui::Role::SpinButton).count() >= 2);
        h.get_by_role_and_label(egui::Role::TextInput, "A Stack mm").focus();
        retype(h, "abc");
        h.query_all_by_role(egui::Role::SpinButton).next().unwrap().focus();
        retype(h, "99");
        assert_eq!(h.get_by_role_and_label(egui::Role::TextInput, "A Stack mm").accesskit_node().value().as_deref(), Some("abc"));
        assert_eq!(h.query_all_by_role(egui::Role::SpinButton).next().unwrap().accesskit_node().data().numeric_value(), Some(99.));
    };
    size_run_reason_shows_once(&said, both);
}

/// At each size, scrolled both ways: the reason is painted once and read once wherever
/// it stands, the refused box is described by it, and no other reason is said.
fn size_run_reason_shows_once(said: &str, setup: impl Fn(&mut Harness<'static, State>)) {
    use egui::{Rect, Shape, epaint::ClippedShape, vec2};
    let lang = Lang::It;
    fn flat<'a>(shape: &'a Shape, clip: Rect, out: &mut Vec<(&'a Shape, Rect)>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| flat(s, clip, out)),
            Shape::Noop => {}
            s => out.push((s, s.visual_bounding_rect().intersect(clip))),
        }
    }
    let mut wrong = Vec::new();
    for (size, scale) in [(vec2(390., 844.), 1.5), (vec2(844., 700.), 1.0), (vec2(1440., 600.), 1.5)] {
        let (mut inline, mut by_create) = (0, 0);
        let mut h = sizes_at(lang, vec2(1440., 900.));
        setup(&mut h);
        settle(&mut h, |h| read(h).iter().any(|t| t == said));
        app(&mut h).settings.ui_scale = scale;
        h.run_steps(8);
        h.set_size(size / scale);
        h.run_steps(16);
        h.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        h.run_steps(4);
        // The wheel goes over the window itself, or it scrolls nothing.
        let screen = h.ctx.content_rect();
        let point = app(&mut h).probe.window.map_or(screen.center(), |r| r.center());
        h.hover_at(point);
        h.run_steps(2);
        for (pass, delta) in [6000.].into_iter().chain([-32.; 90]).chain([32.; 90]).enumerate() {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., delta),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            // Every frame counts: a wrong one shown for an instant is shown all the same.
            for frame in 0..3 {
                h.step();
                let shapes: Vec<ClippedShape> = h.output().shapes.clone();
                let mut all = Vec::new();
                for c in &shapes {
                    flat(&c.shape, c.clip_rect, &mut all);
                }
                let painted: Vec<_> = all
                    .iter()
                    .filter(|(shape, rect)| matches!(shape, Shape::Text(t) if t.galley.job.text == said) && rect.shrink(1.).is_positive())
                    .map(|(shape, rect)| (shape.visual_bounding_rect(), *rect))
                    .collect();
                // The live regions are counted elsewhere: these are the sentences in the tree.
                let read_out = read(&h).iter().filter(|text| *text == said).count();
                let reason = h.query_all_by_role(egui::Role::Label).find(|n| n.accesskit_node().value().is_some_and(|v| v == said));
                let refused: Vec<_> = h.query_all_by_role(egui::Role::SpinButton).filter(|n| n.accesskit_node().data().invalid().is_some()).collect();
                let described = refused.len() == 1
                    && refused.iter().all(|n| reason.as_ref().is_some_and(|r| n.accesskit_node().data().described_by().contains(&r.accesskit_node().locate().0)));
                // Neither as a sentence of the tree nor as the description of a box.
                let other = read(&h).iter().any(|text| text == lang.t("run.sizeRun.number"))
                    || h.query_all_by(|n| n.data().description() == Some(lang.t("run.sizeRun.number"))).next().is_some();
                if pass > 0 && (!described || other) {
                    wrong.push(format!("{size:?} at {scale} step {pass}.{frame}: described {described}, other reason {other}"));
                }
                let whole = painted.iter().all(|(full, shown)| full.height() - shown.height() <= 2.);
                if pass > 0 && (painted.len() != 1 || !whole || read_out != 1) {
                    wrong.push(format!("{size:?} at {scale} step {pass}.{frame}: painted {painted:?}, read {read_out}"));
                }
                match h.ctx.data(|d| d.get_temp::<bool>(egui::Id::NULL.with("size-run-unseen"))) {
                    Some(true) => by_create += 1,
                    _ => inline += 1,
                }
            }
        }
        assert!(inline > 0 && by_create > 0, "{size:?}: inline {inline}, by Create {by_create}");
    }
    assert!(wrong.is_empty(), "{} frames:\n{}", wrong.len(), wrong[..wrong.len().min(30)].join("\n"));
}

// ----- the motor without a battery, and what the independent review found --------------

fn power(lang: Lang) -> Harness<'static, State> {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).settings.lang = lang;
    app(&mut h).open_command("power_unit");
    h.run_steps(8);
    app(&mut h).form_instant("battery_mount", "downtube_inner");
    h.run_steps(5);
    h
}

fn saved_battery(h: &mut Harness<'static, State>) -> serde_json::Value {
    crate::forms::studi::saved_power(&app(h).doc().document).expect("a saved motor")["configuration"].clone()
}

/// The sentence of a refusal is made from the boxes being built: building them again
/// for it would build the window inside itself until the stack ends.
#[test]
fn a_support_refused_before_saving_does_not_build_the_window_inside_itself() {
    let lang = Lang::It;
    let mut h = power(lang);
    put(&mut h, "battery_length_mm", "5000");
    app(&mut h).form_instant("battery_mount", "downtube_outer");
    h.run_steps(8);
    let said = error(&mut h).expect("5000 is refused on the other support");
    let label = app(&mut h).form().unwrap().field("battery_length_mm").unwrap().label.clone();
    assert!(said.to_lowercase().contains(&label.to_lowercase()), "{said} / {label}");
    // And with no refusal up, the window itself words what the support in hand refuses.
    app(&mut h).panel_mut().unwrap().error = None;
    h.run_steps(4);
    let notes = app(&mut h).form().unwrap().notes;
    assert!(notes.iter().any(|n| n.to_lowercase().contains(&label.to_lowercase())), "{notes:?}");
}

/// With "no battery" the battery boxes are not read: nothing typed in them refuses,
/// and the project keeps the last good values, which come back with the support.
#[test]
fn choosing_no_battery_does_not_read_the_battery_boxes() {
    for bad in ["abc", "", "5000"] {
        for refused_first in [false, true] {
            for save_first in [false, true] {
                let at = format!("{bad:?} refused_first {refused_first} save_first {save_first}");
                let mut h = power(Lang::It);
                let good = if save_first {
                    put(&mut h, "battery_length_mm", "400");
                    assert!(app(&mut h).apply_panel(), "{at}: {:?}", error(&mut h));
                    h.run_steps(5);
                    400.0
                } else {
                    310.0
                };
                put(&mut h, "battery_length_mm", bad);
                if refused_first {
                    app(&mut h).form_instant("battery_mount", "downtube_outer");
                    h.run_steps(5);
                    assert!(error(&mut h).is_some(), "{at}: the outer support refuses");
                }
                app(&mut h).form_instant("battery_mount", "none");
                h.run_steps(5);
                assert_eq!(error(&mut h), None, "{at}");
                assert_eq!(app(&mut h).form().unwrap().field("battery_mount").unwrap().value, "none", "{at}");
                assert!(app(&mut h).apply_panel(), "{at}: {:?}", error(&mut h));
                h.run_steps(5);
                let saved = saved_battery(&mut h);
                assert_eq!((saved["battery_mount"].as_str(), saved["battery_length_mm"].as_f64()), (Some("none"), Some(good)), "{at}");
                app(&mut h).form_instant("battery_mount", "downtube_inner");
                h.run_steps(5);
                assert_eq!(error(&mut h), None, "{at}: the support again");
                let shown = app(&mut h).form().unwrap().field("battery_length_mm").unwrap().value.clone();
                assert_eq!(shown, format!("{good}"), "{at}");
            }
        }
    }
}

/// Everything a changed choice must leave alone: the project, its undo steps, the
/// drawing and the keyboard.
fn traces(h: &mut Harness<'static, State>) -> (Option<egui::Id>, String) {
    let focused = h.ctx.memory(|m| m.focused());
    let a = app(h);
    let document_trace = format!(
        "{}|{}|{:?}|{}|{}",
        a.doc().history.current(),
        a.doc().history.steps().len(),
        a.panel().and_then(|p| p.focus),
        a.doc().document,
        a.doc().drawing.scene,
    );
    (focused, document_trace)
}

/// In a window with its own button, a changed list takes the refusal away and looks at
/// nothing: the next press says it again if it is still true.
#[test]
fn a_changed_list_takes_an_own_button_refusal_away_and_touches_nothing() {
    // (panel, the box refused, its value, a list, a box put right with the change)
    for (cmd, key, bad, list, fixed) in [
        ("longtail", "deck_length_mm", "5000", "rear_bsd", None),
        ("power_unit", "housing_length_mm", "5000", "kind", None),
        ("cut_list", "lower", "999", "origin", None),
        ("cut_list", "lower", "999", "origin", Some("0")),
    ] {
        let at = format!("{cmd} {list} {fixed:?}");
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command(cmd);
        h.run_steps(8);
        put(&mut h, key, bad);
        assert!(!app(&mut h).apply_panel(), "{at}: accepted");
        h.run_steps(5);
        let said = error(&mut h).unwrap_or_else(|| panic!("{at}: nothing refused"));
        let other = other_choice(&mut h, list);
        let panel = app(&mut h).panel().unwrap();
        let place = |k: &str| panel.draft_keys.iter().position(|name| name == k).unwrap();
        let mut draft = panel.draft.clone();
        draft[place(list)] = other;
        if let Some(value) = fixed {
            draft[place(key)] = value.into();
        }
        let before = traces(&mut h);
        app(&mut h).typed(draft.clone());
        assert_eq!(traces(&mut h), before, "{at}");
        assert_eq!(error(&mut h), None, "{at}");
        h.run_steps(3);
        assert_eq!(holds(&mut h, list), Some(draft[app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == list).unwrap()].clone()), "{at}: the choice landed");
        let accepted = app(&mut h).apply_panel();
        assert_eq!(accepted, fixed.is_some(), "{at}: {:?}", error(&mut h));
        if fixed.is_none() {
            assert_eq!(error(&mut h), Some(said), "{at}: the next press says the same");
        }
    }
}

/// The motor support that acts at once and is refused says what Apply would say, marks
/// the same box, and is worded again once the late words arrive.
#[test]
fn an_instant_support_refusal_is_the_one_apply_gives() {
    for late in [false, true] {
        let mut h = power(Lang::It);
        put(&mut h, "battery_length_mm", "5000");
        TEXTS.set(if late { Status::Loading } else { Status::Ready });
        app(&mut h).form_instant("battery_mount", "downtube_outer");
        h.run_steps(5);
        assert_eq!(marked(&mut h).as_deref(), Some("battery_length_mm"), "late {late}: {:?}", error(&mut h));
        if late {
            assert!(waits(&mut h), "{:?}", error(&mut h));
            TEXTS.set(Status::Ready);
            h.run_steps(8);
        }
        let said = error(&mut h).expect("refused");
        let label = app(&mut h).form().unwrap().field("battery_length_mm").unwrap().label.clone();
        assert!(said.to_lowercase().contains(&label.to_lowercase()), "late {late}: {said}");
        assert!(!app(&mut h).apply_panel(), "late {late}");
        h.run_steps(5);
        assert_eq!((error(&mut h).as_deref(), marked(&mut h).as_deref()), (Some(said.as_str()), Some("battery_length_mm")));
        // A choice in the window takes it away, as for a refusal from the button.
        let other = other_choice(&mut h, "kind");
        put(&mut h, "kind", &other);
        assert_eq!(error(&mut h), None, "late {late}");
    }
}

/// With no shape at all, the sentence is about the hands and levers together.
#[test]
fn a_verdict_is_not_shown_beside_a_refused_value() {
    let lang = Lang::It;
    // (project, panel, a box, a value the panel refuses, the verdict)
    for (cmd, key, bad, verdict) in [("seatpost", "insertion_mm", "99999", "seat.fits"), ("uci", "", "abc", "uci.state.within_limits")] {
        // The seating project gives a depth for the post to fit in.
        let mut h = harness(egui::vec2(1440.0, 2000.0), PROJECTS[1]);
        app(&mut h).open_command(cmd);
        h.run_steps(8);
        let key = if key.is_empty() {
            app(&mut h).form().unwrap().fields.iter().find(|f| matches!(f.kind, Kind::Number { .. })).unwrap().key.clone()
        } else {
            key.to_owned()
        };
        let shown = |h: &mut Harness<'static, State>| {
            let form = app(h).form().unwrap();
            let want = lang.t(verdict);
            form.notes.iter().any(|n| n == want)
                || form.fields.iter().any(|f| matches!(&f.kind, Kind::Table { rows, .. } if rows.iter().any(|r| r.iter().any(|c| c == want))))
        };
        if cmd == "seatpost" {
            // A depth for the post to fit in.
            put(&mut h, "free_insertion_depth_mm", "200");
            assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
            h.run_steps(5);
        }
        if cmd == "uci" {
            // A measurement the rules allow, so that a row has a verdict.
            put(&mut h, &key, "270");
            app(&mut h).choose_form_action("run");
            h.run_steps(5);
        }
        if cmd == "seatpost" {
            assert_eq!(holds(&mut h, "free_insertion_depth_mm").as_deref(), Some("200"));
        }
        assert!(shown(&mut h), "{cmd}: no verdict to start with");
        put(&mut h, &key, bad);
        assert_eq!(holds(&mut h, &key).as_deref(), Some(bad), "{cmd}");
        assert!(!app(&mut h).apply_panel(), "{cmd}: accepted");
        h.run_steps(5);
        assert_eq!(marked(&mut h).as_deref(), Some(key.as_str()), "{cmd}: {:?}", error(&mut h));
        assert!(!shown(&mut h), "{cmd}: {:?}", error(&mut h));
    }
}

/// A study of hands and levers on a frame with no handlebar says what to fit first.
#[test]
fn a_steering_study_without_a_cockpit_says_to_fit_one() {
    for (lang, late) in Lang::ALL.into_iter().flat_map(|lang| [(lang, false), (lang, true)]) {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).settings.lang = lang;
        app(&mut h).new_from_starter("gravel");
        h.run_steps(5);
        app(&mut h).open_command("steering");
        h.run_steps(5);
        app(&mut h).choose_form_selector("analysis", "mounted".into());
        h.run_steps(5);
        // The drawings' texts may still be on their way: these sentences do not wait.
        TEXTS.set(if late { Status::Loading } else { Status::Ready });
        put(&mut h, "left:hand", "500");
        app(&mut h).choose_form_action("pose");
        h.run_steps(8);
        assert_eq!(error(&mut h).as_deref(), Some(lang.t("steering.needCockpit")), "{lang:?} late {late}");
        assert_eq!(marked(&mut h), None, "{lang:?}");
        // A size no lever can have, in a lever that is not ticked, with no shape at all.
        put(&mut h, "left:hand", "");
        put(&mut h, "left:radius", "99999");
        app(&mut h).choose_form_action("pose");
        h.run_steps(8);
        let label = app(&mut h).form().unwrap().field("left:radius").unwrap().label.clone();
        let said = lang.f("steering.strayLever", &[("field", &label)]);
        assert_eq!(error(&mut h), Some(said), "{lang:?} late {late}");
        assert_eq!(marked(&mut h).as_deref(), Some("left:radius"), "{lang:?}");
    }
}

/// When the next press would say something else, the sentence on screen goes.
#[test]
fn a_refusal_that_would_now_read_differently_goes() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("power_unit");
    h.run_steps(8);
    put(&mut h, "housing_length_mm", "5000");
    put(&mut h, "housing_width_mm", "5000");
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    let said = error(&mut h).expect("the first is refused");
    let other = other_choice(&mut h, "kind");
    let panel = app(&mut h).panel().unwrap();
    let place = |k: &str| panel.draft_keys.iter().position(|name| name == k).unwrap();
    let mut draft = panel.draft.clone();
    draft[place("kind")] = other;
    draft[place("housing_length_mm")] = "200".into();
    app(&mut h).typed(draft);
    assert_eq!(error(&mut h), None);
    h.run_steps(3);
    assert!(!app(&mut h).apply_panel());
    let next = error(&mut h).expect("the second is refused");
    assert_ne!(next, said);
}

/// A list that only picks what the window shows rebuilds it: the refusal goes, and
/// the next press says it again.
#[test]
fn a_list_that_changes_what_the_window_shows_takes_the_refusal_away() {
    for (cmd, key, bad, list) in [
        ("longtail", "deck_length_mm", "5000", crate::forms::studi::SOURCE),
        ("cut_list", "lower", "999", "view"),
        ("tube_stock", "inventory.qty", "5000", "inventory.row"),
        ("tube_stock", "inventory.qty", "5000", "view"),
    ] {
        let at = format!("{cmd} {list}");
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command(cmd);
        h.run_steps(8);
        if cmd == "tube_stock" {
            // A piece in stock, so that the list of pieces has a row to pick.
            for (key, value) in [("inventory.spec", "31.8 x 0.9"), ("inventory.mm", "600"), ("inventory.qty", "1")] {
                put(&mut h, key, value);
            }
            app(&mut h).choose_form_action("inventory.save");
            h.run_steps(5);
        }
        put(&mut h, key, bad);
        assert!(!app(&mut h).apply_panel(), "{at}: accepted");
        h.run_steps(5);
        let said = error(&mut h).unwrap_or_else(|| panic!("{at}: nothing refused"));
        let other = other_choice(&mut h, list);
        let shown = |h: &mut Harness<'static, State>| app(h).form().unwrap().field(list).unwrap().value.clone();
        app(&mut h).choose_form_selector(list, other.clone());
        h.run_steps(5);
        // Unapplied typing is kept until the person gives it up.
        if let Some(discard) = h.query_by_role_and_label(Role::Button, Lang::It.t("discard")) {
            discard.click();
            h.run_steps(5);
        }
        if list == crate::forms::studi::SOURCE {
            // The guard: this list keeps unapplied typing, says so and does not move.
            let notice = app(&mut h).lang().t("diagram.studies.pending");
            assert_eq!(error(&mut h).as_deref(), Some(notice), "{at}");
            assert_ne!(shown(&mut h), other, "{at}: moved");
            assert_eq!(holds(&mut h, key).as_deref(), Some(bad), "{at}: typing kept");
            assert!(!app(&mut h).apply_panel(), "{at}");
            assert_eq!(error(&mut h), Some(said), "{at}: the next press says it again");
        } else {
            assert_eq!(error(&mut h), None, "{at}");
            assert_eq!(shown(&mut h), other, "{at}: the choice did not land");
            // An answered refusal is not left for a screen reader to find.
            assert_eq!(app(&mut h).announcements.heard(), "", "{at}");
        }
    }
}

/// Each refusal of the steering panel marks the box that is wrong; a rule about a
/// group marks none, not the box that happened to be edited.
#[test]
fn a_steering_refusal_marks_only_its_own_box() {
    let lever = [("left:hand", "40"), ("left:lever", "true"), ("left:radius", "10"), ("left:start0", "0"), ("left:start1", "20"),
        ("left:start2", "0"), ("left:end0", "60"), ("left:end1", "20"), ("left:end2", "0")];
    let lang = Lang::It;
    // (mounted, what is typed over a good lever study, the press, the box marked)
    type Case<'a> = (bool, &'a [(&'a str, &'a str)], &'a str, Option<&'a str>);
    let cases: &[Case] = &[
        (false, &[("angle_deg", "20"), ("step_deg", "")], "sweep", Some("step_deg")),
        (false, &[("angle_deg", "20"), ("step_deg", "")], "apply", Some("step_deg")),
        (false, &[("angle_deg", "500")], "sweep", Some("angle_deg")),
        (false, &[("angle_deg", "20"), ("step_deg", "99")], "sweep", Some("step_deg")),
        // Sizes left in a lever that is not ticked are what "a hand or a lever" is about.
        // Valid sizes left in a lever that is not ticked: no box is wrong.
        (true, &[("angle_deg", "20"), ("left:hand", ""), ("left:lever", "false")], "pose", None),
        (true, &[("angle_deg", "20"), ("left:hand", ""), ("left:lever", "false")], "apply", None),
        // A size no lever can have is wrong whether or not the lever is ticked.
        (true, &[("angle_deg", "20"), ("left:hand", ""), ("left:lever", "false"), ("left:radius", "99999")], "pose", Some("left:radius")),
        (true, &[("angle_deg", "20"), ("left:hand", ""), ("left:lever", "false"), ("left:end1", "-9999999")], "pose", Some("left:end1")),
        (true, &[("angle_deg", "20"), ("left:hand", ""), ("left:lever", "false"), ("left:radius", ""), ("left:start0", ""),
            ("left:start1", ""), ("left:start2", ""), ("left:end0", ""), ("left:end1", ""), ("left:end2", "")], "pose", None),
        (true, &[("angle_deg", "20"), ("left:hand", "500")], "pose", Some("left:hand")),
        (true, &[("angle_deg", "20"), ("left:radius", "99")], "pose", Some("left:radius")),
        (true, &[("angle_deg", "20"), ("left:start0", "999")], "pose", Some("left:start0")),
        (true, &[("angle_deg", "20"), ("left:radius", "")], "pose", Some("left:radius")),
        (true, &[("angle_deg", "20"), ("left:start1", "")], "pose", Some("left:start1")),
        (true, &[("angle_deg", "20"), ("left:end2", "abc")], "pose", Some("left:end2")),
        (true, &[("left:hand", "30"), ("left:end0", "0")], "pose", None),
        (true, &[("left:hand", "30"), ("left:end0", "0")], "apply", None),
    ];
    for (mounted, typed, press, mark) in cases {
        let at = format!("{typed:?} {press}");
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        app(&mut h).open_command("steering");
        h.run_steps(5);
        if *mounted {
            app(&mut h).choose_form_selector("analysis", "mounted".into());
            h.run_steps(5);
            for (key, value) in lever {
                put(&mut h, key, value);
            }
        }
        for (key, value) in *typed {
            put(&mut h, key, value);
        }
        let done = if *press == "apply" {
            app(&mut h).apply_panel()
        } else {
            app(&mut h).choose_form_action(press);
            h.run_steps(8);
            error(&mut h).is_none()
        };
        h.run_steps(5);
        assert!(!done, "{at}: accepted");
        let said = error(&mut h).unwrap_or_else(|| panic!("{at}: nothing refused"));
        assert_ne!(said, lang.t("refusal.fallback"), "{at}");
        assert_eq!(marked(&mut h).as_deref(), *mark, "{at}: {said}");
        let invalid = h.query_all_by(|n| n.data().invalid().is_some()).count();
        assert_eq!(invalid, usize::from(mark.is_some()), "{at}: {said}");
        // A rule about the two ends of a lever goes when one of them is put right.
        if typed.contains(&("left:end0", "0")) {
            put(&mut h, "left:end0", "60");
            assert_eq!(error(&mut h), None, "{at}");
        }
    }
}

/// The next press after a choice marks the box that is wrong, not the list just touched.
#[test]
fn a_workshop_setup_refusal_marks_its_box_after_the_origin_changes() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("cut_list");
    h.run_steps(5);
    put(&mut h, "lower", "999");
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    assert_eq!(marked(&mut h).as_deref(), Some("lower"));
    // Origine is a field of the form, so picking another value edits it as typing does.
    let other = other_choice(&mut h, "origin");
    put(&mut h, "origin", &other);
    h.run_steps(8);
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    assert_eq!(marked(&mut h).as_deref(), Some("lower"));
}

/// S4: a refusal of Features whose sentence has its own words keeps the core's
/// sentence until they are here; while they do not come, the general one stays.
#[test]
fn a_features_refusal_is_kept_until_its_words_arrive() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("features");
    app(&mut h).form_select("preset", "bottle-bosses-m5-64".into());
    app(&mut h).form_action("add");
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    h.run_steps(4);
    let found = app(&mut h).form().and_then(|form| form.fields.iter().position(|f| f.key == "offset_mm"));
    TEXTS.set(Status::Loading);
    app(&mut h).panel_mut().unwrap().draft[found.expect("the offset box")] = "1900".into();
    h.run_steps(2);
    assert!(!app(&mut h).apply_panel());
    h.run_steps(4);
    let general = Lang::It.t("refusal.fallback");
    assert_eq!(error(&mut h).as_deref(), Some(general));
    TEXTS.set(Status::Failed);
    h.run_steps(8);
    assert_eq!(error(&mut h).as_deref(), Some(general), "never arriving");
    TEXTS.set(Status::Ready);
    h.run_steps(8);
    let said = error(&mut h).unwrap_or_default();
    assert!(said != general && said.contains("Attacco 1"), "{said}");
}

/// The same for the two other sentences whose words come late: the joint gap
/// and a route's free waypoints.
#[test]
fn a_late_cable_sentence_keeps_what_the_core_said() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    for message in [
        "Joint seat_top is 120 mm from the down_tube centreline.",
        "Cable route linea-1 requires distinct one-based indices of free waypoints.",
        // A mount dragged past its tube, and the port's tool.
        "Accessory attacco-1 exceeds the usable tube length.",
        "The port tool misses the tube wall.",
        "diagram.refusal.massValue",
    ] {
        TEXTS.set(Status::Loading);
        let app = app(&mut h);
        let said = crate::forms::tubi::cable_error(app, &app.doc().document, message);
        assert_eq!(said, Lang::It.t("refusal.fallback"), "{message}");
        assert_eq!(app.engine.failure(said).raw.as_deref(), Some(message));
        TEXTS.set(Status::Ready);
        let said = crate::forms::tubi::cable_error(app, &app.doc().document, message);
        assert_ne!(said, Lang::It.t("refusal.fallback"), "{message}");
    }
}

/// S4: the sentence names the record in the box, not the saved one.
#[test]
fn a_refused_guide_is_named_by_what_its_box_says() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    let app = app(&mut h);
    app.open_command("features");
    let panel = app.panel_mut().unwrap();
    panel.draft_keys = vec!["item".into(), "g.kind".into()];
    panel.draft = vec!["g:x".into(), "clip".into()];
    let message = "Cable guide x exceeds the usable tube length.";
    let said = crate::forms::tubi::cable_error(app, &app.doc().document, message);
    assert!(said.contains(Lang::It.t("cables.kind.clip")), "{said}");
}


/// Round 20, S11: a refused fitting is named by the record Apply sent, kind and
/// name both: a generated guide changed into a port is the port it would be, and
/// a port changed into a guide no longer wears its saved fitting.
#[test]
fn a_refused_fitting_is_named_by_the_rejected_record() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    let app = app(&mut h);
    let guide = |id: &str, kind: &str, fitting: Option<&str>| {
        let mut g = serde_json::json!({"id":id,"kind":kind,"tube":"down_tube","length_mm":20,"width_mm":8,"channels":1,"stand_off_mm":0,
            "reference":"start","distance_mm":100,"clock_deg":180});
        if let Some(fitting) = fitting {
            g["fitting"] = serde_json::json!(fitting);
        }
        g
    };
    let saved = |app: &BikeCraftApp, guides: Vec<serde_json::Value>| {
        let mut document = app.doc().document.clone();
        document["cables"] = serde_json::json!({"guides":guides,"routes":[]});
        document
    };
    app.open_command("features");
    for (id, before, after) in [("guida-1", ("guide", None), "port"), ("mio", ("port", Some("drain")), "guide")] {
        let document = saved(app, vec![guide(id, before.0, before.1)]);
        let wanted = saved(app, vec![guide(id, after, None)]);
        let panel = app.panel_mut().unwrap();
        panel.draft_keys = vec!["item".into(), "g.kind".into()];
        panel.draft = vec![format!("g:{id}"), after.into()];
        let kind = format!("cables.kind.{after}");
        let name = crate::forms::tubi::item_name(Lang::It, &app.tubes(), &wanted, &kind, id);
        let message = format!("Cable guide {id} exceeds the usable tube length.");
        let said = crate::forms::tubi::cable_error(app, &document, &message);
        assert_eq!(said, Lang::It.f("cables.error.guideTubeLength", &[("id", &name)]), "{id} {before:?} -> {after}");
    }
}

// ----- review 3: a refused candidate, a cold cache, one reason by the step boxes ----------

/// Where `said` still stands: the form's notes, and any node of the tree but the live
/// regions, which keep the last thing they announced.
fn still_said(h: &mut Harness<'static, State>, said: &str) -> Vec<String> {
    h.run_steps(5);
    let mut at: Vec<String> = app(h).form().unwrap().notes.into_iter().filter(|note| note.contains(said)).map(|n| format!("note: {n}")).collect();
    let holds = |text: Option<&str>| text.is_some_and(|t| t.contains(said));
    at.extend(
        h.query_all_by(|n| n.role() != Role::Alert && (holds(n.label().as_deref()) || holds(n.value().as_deref())))
            .map(|n| format!("tree: {:?}", n.accesskit_node().role())),
    );
    at
}

/// A support picked in the window and refused is not kept: its sentence is the refusal's
/// alone, so nothing says it once the refusal is answered, however the window goes on.
#[test]
fn a_refused_motor_support_leaves_its_sentence_nowhere() {
    for way in ["kind", "corrected", "language", "undo", "reopen"] {
        let mut h = power(Lang::It);
        // A saved study, so that there is a step to undo.
        put(&mut h, "battery_length_mm", "360");
        assert!(app(&mut h).apply_panel(), "{way}: {:?}", error(&mut h));
        h.run_steps(5);
        let notes = app(&mut h).form().unwrap().notes;
        put(&mut h, "battery_length_mm", "5000");
        app(&mut h).form_instant("battery_mount", "downtube_outer");
        h.run_steps(5);
        let said = error(&mut h).unwrap_or_else(|| panic!("{way}: nothing refused"));
        let label = app(&mut h).form().unwrap().field("battery_length_mm").unwrap().label.clone();
        assert!(said.contains(&label) && said.contains("650"), "{way}: {said}");
        assert_eq!(marked(&mut h).as_deref(), Some("battery_length_mm"), "{way}");
        match way {
            "kind" => {
                let other = other_choice(&mut h, "kind");
                put(&mut h, "kind", &other);
            }
            "corrected" => put(&mut h, "battery_length_mm", "350"),
            "language" => app(&mut h).settings.lang = Lang::En,
            "undo" => {
                let at = app(&mut h).doc().history.current();
                app(&mut h).go_to(at - 1);
            }
            _ => {
                app(&mut h).close_panel();
                app(&mut h).open_command("power_unit");
            }
        }
        h.run_steps(5);
        // Whatever took the refusal away, its sentence went with it, in any language.
        if error(&mut h).is_none() {
            let now = app(&mut h).form().unwrap().notes;
            assert!(now.iter().all(|note| !note.contains("650")), "{way}: {now:?}");
        }
        if matches!(way, "kind" | "corrected" | "reopen") {
            assert_eq!(error(&mut h), None, "{way}");
            assert_eq!(still_said(&mut h, &said), Vec::<String>::new(), "{way}");
            assert_eq!(app(&mut h).form().unwrap().notes, notes, "{way}");
        }
        // The change of language and the undo keep or drop the refusal as the panel does;
        // once a choice has answered it, the sentence is nowhere.
        if matches!(way, "language" | "undo") {
            let other = other_choice(&mut h, "kind");
            put(&mut h, "kind", &other);
            assert_eq!(error(&mut h), None, "{way}");
            let now = app(&mut h).form().unwrap().notes;
            assert!(now.iter().all(|note| !note.contains("650")), "{way}: {now:?}");
        }
        // Undo puts the saved values back in the boxes: nothing wrong is left to press.
        if way == "undo" {
            assert_ne!(holds(&mut h, "battery_length_mm").as_deref(), Some("5000"));
        }
        // Still wrong, it is refused again.
        if matches!(way, "kind" | "language") {
            assert!(!app(&mut h).apply_panel(), "{way}: accepted");
            assert!(error(&mut h).is_some_and(|again| again.contains("650")), "{way}: {:?}", error(&mut h));
        }
        if way == "corrected" {
            assert!(app(&mut h).apply_panel(), "{way}: {:?}", error(&mut h));
        }
    }
}

/// A choice the refusal is not about takes it away too, and the next press says it again.
#[test]
fn a_filler_change_takes_a_joint_refusal_away_until_the_next_press() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("joints");
    h.run_steps(5);
    app(&mut h).form_instant("frame_method", "tig");
    h.run_steps(5);
    put(&mut h, "d.fillet_radius_mm", "9999999");
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    let said = error(&mut h).expect("refused");
    let filler = other_choice(&mut h, "d.filler_alloy");
    let before = traces(&mut h);
    put(&mut h, "d.filler_alloy", &filler);
    assert_eq!((error(&mut h), marked(&mut h), app(&mut h).announcements.heard()), (None, None, String::new().as_str()));
    assert_eq!(traces(&mut h), before);
    assert!(!app(&mut h).apply_panel());
    assert_eq!(error(&mut h), Some(said));
}

/// A paper picked with a scale refused publishes nothing: the page, the sheet's options
/// and its refresh flag move at Apply only.
#[test]
fn a_paper_picked_with_a_refusal_up_publishes_nothing_before_apply() {
    let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
    app(&mut h).open_command("paper");
    put(&mut h, "paper", "a4");
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    h.run_steps(5);
    put(&mut h, "scale", "0");
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    let said = error(&mut h).expect("refused");
    let published = |h: &mut Harness<'static, State>| {
        let a = app(h);
        let page = crate::sheet::current_page(a).unwrap().page_mm;
        let options = format!("{:?}", crate::sheet::Options::for_app(a));
        (page, options, a.doc().sheet.refresh_draft.get())
    };
    let before = published(&mut h);
    // The paper and a scale that fits it, in one change.
    let panel = app(&mut h).panel().unwrap();
    let mut draft = panel.draft.clone();
    for (key, value) in [("paper", "a3"), ("scale", "10")] {
        draft[panel.draft_keys.iter().position(|k| k == key).unwrap()] = value.into();
    }
    app(&mut h).typed(draft);
    assert_eq!(published(&mut h), before);
    assert_eq!(error(&mut h), None, "{said}");
    h.run_steps(5);
    assert_eq!(published(&mut h), before);
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    h.run_steps(5);
    assert_eq!(published(&mut h).0, [420.0, 297.0]);
}

/// The sentences the motor window has for a support whose host is missing.
fn host_notes(h: &mut Harness<'static, State>) -> Vec<String> {
    h.run_steps(5);
    let lang = app(h).lang();
    let said = ["diagram.pu.repairMount", "power.noDownTube", "special.power.rackError"].map(|key| lang.t(key));
    app(h).form().unwrap().notes.into_iter().filter(|note| said.contains(&note.as_str())).collect()
}

/// Picks the rear rack on a frame with none, then answers its refusal with another list.
fn answer_a_refused_rack(h: &mut Harness<'static, State>) {
    app(h).form_instant("battery_mount", "rear_rack");
    h.run_steps(5);
    assert_eq!(error(h).as_deref(), Some(app(h).lang().t("special.power.rackError")));
    let other = other_choice(h, "kind");
    put(h, "kind", &other);
    assert_eq!(error(h), None);
}

/// Once the refusal of a support that was not kept is answered, the window speaks of the
/// support the project keeps: a good one has nothing to repair.
#[test]
fn a_kept_support_is_not_called_unavailable_for_a_refused_one() {
    let mut h = power(Lang::It);
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    h.run_steps(5);
    answer_a_refused_rack(&mut h);
    assert_eq!(host_notes(&mut h), Vec::<String>::new());
    assert_eq!(still_said(&mut h, Lang::It.t("special.power.rackError")), Vec::<String>::new());
    // The candidate is still the choice in hand, refused again at the press.
    assert_eq!(holds(&mut h, "battery_mount").as_deref(), Some("rear_rack"));
    assert!(!app(&mut h).apply_panel());
    assert_eq!(error(&mut h).as_deref(), Some(Lang::It.t("special.power.rackError")));
}

/// Before the first Save there is no saved support to miss, with a down tube or without.
#[test]
fn a_motor_never_saved_is_not_told_its_support_is_unavailable() {
    for omit_down_tube in [false, true] {
        let mut h = harness(egui::vec2(1440.0, 900.0), PROJECTS[0]);
        if omit_down_tube {
            let mut document = app(&mut h).doc().document.clone();
            let frame = if document["frame"].is_object() { &mut document["frame"] } else { &mut document };
            frame["geometry"]["topology"] = serde_json::json!({"omit_down_tube": true});
            app(&mut h).commit(document, "test", "");
        }
        assert!(crate::forms::studi::saved_power(&app(&mut h).doc().document).is_none());
        app(&mut h).open_command("power_unit");
        h.run_steps(8);
        answer_a_refused_rack(&mut h);
        assert_eq!(host_notes(&mut h), Vec::<String>::new(), "omit_down_tube {omit_down_tube}");
    }
}

/// A kept support whose host has gone still says so, and stays in the list to repair.
#[test]
fn a_kept_support_without_its_host_still_says_so() {
    let mut h = power(Lang::It);
    assert!(app(&mut h).apply_panel(), "{:?}", error(&mut h));
    h.run_steps(5);
    app(&mut h).close_panel();
    let mut document = app(&mut h).doc().document.clone();
    let frame = if document["frame"].is_object() { &mut document["frame"] } else { &mut document };
    frame["geometry"]["topology"] = serde_json::json!({"omit_down_tube": true});
    app(&mut h).commit(document, "test", "");
    app(&mut h).open_command("power_unit");
    h.run_steps(8);
    let gone = host_notes(&mut h);
    assert!(gone.iter().any(|n| n == Lang::It.t("power.noDownTube")), "{gone:?}");
    // Listed with the two that the frame still offers.
    let offered = |h: &mut Harness<'static, State>| match &app(h).form().unwrap().field("battery_mount").unwrap().kind {
        Kind::Choice(options) => options.iter().map(|o| o.0.clone()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert!(offered(&mut h).iter().any(|v| v == "downtube_inner"), "{:?}", offered(&mut h));
    answer_a_refused_rack(&mut h);
    assert_eq!(host_notes(&mut h), gone);
}

/// The tube editor marks a section out of its limits while it is typed, with the reason
/// beside the box. So a list takes the refusal away and leaves the box its own mark,
/// also after rows were added without a new draft.
#[test]
fn a_tube_box_keeps_only_its_live_mark_after_a_list() {
    let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/gravel-mass.json"));
    app(&mut h).open_command("profile");
    h.run_steps(5);
    app(&mut h).form_action("add_station");
    h.run_steps(5);
    let form = app(&mut h).form().unwrap();
    assert_eq!(app(&mut h).panel().unwrap().picks, crate::app::picks(&form.fields), "after rows were added");
    let other = match &form.field("material").unwrap().kind {
        Kind::Choice(options) => options.iter().find(|o| o.0 != form.field("material").unwrap().value).unwrap().0.clone(),
        _ => panic!("material is no list"),
    };
    let mut draft = app(&mut h).panel().unwrap().draft.clone();
    for (i, field) in form.fields.iter().enumerate() {
        if field.key.ends_with(".height_mm") {
            draft[i] = "99999".into();
        }
    }
    app(&mut h).typed(draft);
    h.run_steps(5);
    // The reason is the line under the box, and the box's own description.
    let box_says = |h: &Harness<'static, State>| {
        let node = h
            .query_all_by_role(egui::Role::TextInput)
            .find(|n| n.accesskit_node().value().is_some_and(|v| v == "99999"))
            .expect("the height box");
        let data = node.accesskit_node();
        let lines: Vec<String> = data.data().described_by().iter().filter_map(|id| {
            h.query_all_by_role(egui::Role::Label).find(|l| l.accesskit_node().locate().0 == *id).and_then(|l| l.accesskit_node().value())
        }).collect();
        (data.data().invalid().is_some(), lines)
    };
    let typed = box_says(&h);
    assert!(typed.0 && typed.1.len() == 1, "before Apply: {typed:?}");
    assert!(!app(&mut h).apply_panel());
    h.run_steps(5);
    assert_eq!(error(&mut h).as_deref(), Some(typed.1[0].as_str()), "Apply says the line's own sentence");
    let mut draft = app(&mut h).panel().unwrap().draft.clone();
    let at = app(&mut h).panel().unwrap().draft_keys.iter().position(|k| k == "material").unwrap();
    draft[at] = other;
    app(&mut h).typed(draft);
    h.run_steps(5);
    assert_eq!(error(&mut h), None);
    // The focused box now shows its hint too.
    let after = box_says(&h);
    assert!(after.0 && after.1.contains(&typed.1[0]), "after the list: {after:?}");
    assert_eq!(app(&mut h).announcements.heard(), "");
}

/// The panels with their own selector handling drop a refusal with the form it judged.
#[test]
fn a_selector_takes_a_refusal_away_in_the_panels_that_rebuild_on_it() {
    for cmd in ["special", "from_catalog", "chainstays"] {
        let mut h = harness(egui::vec2(1440.0, 900.0), include_str!("../../../../examples/gravel-mass.json"));
        app(&mut h).open_command(cmd);
        h.run_steps(5);
        let (key, value) = app(&mut h)
            .form()
            .unwrap()
            .fields
            .iter()
            .filter(|f| f.behaviour == crate::forms::Behaviour::Selector)
            .find_map(|f| match &f.kind {
                Kind::Choice(options) | Kind::Chips(options) => {
                    options.iter().find(|o| o.0 != f.value).map(|o| (f.key.clone(), o.0.clone()))
                }
                Kind::Switch(options) => options.iter().find(|o| o.0 != f.value).map(|o| (f.key.clone(), o.0.to_owned())),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{cmd}: no selector"));
        app(&mut h).panel_mut().unwrap().error = Some("refused".into());
        app(&mut h).choose_form_selector(&key, value);
        h.run_steps(5);
        assert_eq!(error(&mut h), None, "{cmd} {key}");
    }
}

/// With the count wrong the step box says nothing of its own; once the count is right it
/// has its flag and its sentence. In either order of correction.
#[test]
fn a_step_box_waits_for_the_count_to_be_right() {
    let lang = Lang::It;
    let count_said = closed(lang, lang.t("run.sizeRun.smaller"), "0", "12");
    let step_said = lang.t("run.sizeRun.number");
    for step_first in [false, true] {
        let mut h = sizes_at(lang, egui::vec2(1440., 2600.));
        settle(&mut h, |h| h.query_all_by_role(Role::SpinButton).count() >= 2);
        let type_step = |h: &mut Harness<'static, State>, text: &str| {
            h.get_by_role_and_label(Role::TextInput, "A Stack mm").focus();
            retype(h, text);
        };
        let type_count = |h: &mut Harness<'static, State>, text: &str| {
            h.query_all_by_role(Role::SpinButton).next().unwrap().focus();
            retype(h, text);
        };
        let step = |h: &Harness<'static, State>| {
            let node = h.get_by_role_and_label(Role::TextInput, "A Stack mm");
            let data = node.accesskit_node();
            (data.value(), data.data().invalid().is_some(), data.data().description().map(str::to_owned))
        };
        let count = |h: &Harness<'static, State>| {
            let node = h.query_all_by_role(Role::SpinButton).next().unwrap();
            node.accesskit_node().data().invalid().is_some()
        };
        let good = step(&h).0;
        type_step(&mut h, "abc");
        type_count(&mut h, "99");
        settle(&mut h, |h| read(h).contains(&count_said));
        assert_eq!(step(&h).0.as_deref(), Some("abc"));
        assert!(count(&h), "the count is not marked");
        assert_eq!(app(&mut h).announcements.heard().trim_end_matches('\u{200b}'), count_said);
        assert_eq!((step(&h).1, step(&h).2), (false, None), "step_first {step_first}: beside the count's reason");
        if step_first {
            type_step(&mut h, good.as_deref().unwrap());
            h.run_steps(8);
            assert!(count(&h));
            assert_eq!(app(&mut h).announcements.heard().trim_end_matches('\u{200b}'), count_said);
            type_step(&mut h, "abc");
            h.run_steps(8);
            assert_eq!((step(&h).1, step(&h).2), (false, None), "typed again beside the count's reason");
        }
        type_count(&mut h, "2");
        settle(&mut h, |h| read(h).iter().any(|t| t == step_said));
        assert!(!count(&h), "the count is still marked");
        assert_eq!((step(&h).1, step(&h).2.as_deref()), (true, Some(step_said)), "step_first {step_first}");
        assert_eq!(app(&mut h).announcements.heard().trim_end_matches('\u{200b}'), step_said);
    }
}
