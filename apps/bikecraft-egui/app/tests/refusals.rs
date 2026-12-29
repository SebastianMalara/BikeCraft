//! Every panel's refusals (E1, E3): one reason in the panel's language on the
//! refused field, the typed text kept, the project untouched and, on a phone,
//! the field in view. The sweeps visit every numeric field of every panel.

use bikecraft_egui::app::{BikeCraftApp, ToastKind};
use bikecraft_egui::forms::{self, Behaviour, Kind};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::collections::BTreeSet;

const PROJECTS: [&str; 4] = [
    include_str!("../../../../examples/gravel-mass.json"),
    include_str!("../../../../examples/gravel-seating.json"),
    include_str!("../../../../examples/albarda-custom-assembly.json"),
    include_str!("../../../../examples/gravel-drivetrain.json"),
];
const LANGS: [Lang; 6] = [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt];
const BAD: [&str; 4] = ["9999999", "-9999999", "", "abc"];
/// Numeric fields of the panels, the six primary dimensions included. A new
/// field raises this: add it knowingly.
const FIELDS: usize = 431;

/// The core sets no limit on these, so an absurd number is saved as typed.
/// Readings of a built frame are also recorded however far out they are (E4).
fn unruled(cmd: &str, key: &str) -> bool {
    match cmd {
        "fenders" => matches!(key, "angle_deg" | "diameter_mm" | "eyelet_x_mm" | "eyelet_z_mm" | "eyelet_outboard_mm"),
        "inspection" => key.starts_with("m:"),
        "sleeves" => key.starts_with("gusset."),
        "wheels" => key == "rim_width_mm",
        _ => false,
    }
}

/// Accepted with nothing saved: the part is not fitted in this project, or the
/// number only drives the panel's own view or download.
fn idle(cmd: &str, key: &str) -> bool {
    match cmd {
        "derailleurs" => true,
        "sleeves" => key.starts_with("seat_"),
        _ => matches!((cmd, key), ("export_bom", "allowance") | ("export_png", "dpi") | ("gear_table", "cadence_rpm")),
    }
}

fn app(lang: Lang, project: &str) -> BikeCraftApp {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
    assert!(app.load(serde_json::from_str(project).unwrap(), None, "opened", true));
    app
}

/// One numeric field: the project, panel, selector choice and field.
#[derive(Clone)]
struct Target {
    project: &'static str,
    cmd: &'static str,
    variant: Option<(String, String)>,
    key: String,
    index: usize,
}

impl Target {
    fn name(&self) -> String {
        format!("{}.{} {:?}", self.cmd, self.key, self.variant)
    }
    fn open(&self, app: &mut BikeCraftApp) {
        app.close_panel();
        app.open_command(self.cmd);
        if let Some((key, value)) = &self.variant {
            app.choose_form_selector(key, value.clone());
        }
    }
}

/// Every numeric field, once: the first project and selector choice showing it.
fn targets() -> Vec<Target> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for project in PROJECTS {
        let mut app = app(Lang::It, project);
        let mut commands = forms::commands();
        commands.sort_unstable();
        for cmd in commands {
            let mut target = Target { project, cmd, variant: None, key: String::new(), index: 0 };
            target.open(&mut app);
            if !app.panel().is_some_and(|p| p.cmd == cmd) {
                continue;
            }
            let Some(form) = app.form() else { continue };
            let mut variants: Vec<Option<(String, String)>> = vec![None];
            for field in form.fields.iter().filter(|f| f.behaviour == Behaviour::Selector) {
                match &field.kind {
                    Kind::Choice(options) | Kind::Chips(options) => {
                        variants.extend(options.iter().map(|o| Some((field.key.clone(), o.0.clone()))));
                    }
                    Kind::Check => variants.push(Some((field.key.clone(), (field.value != "true").to_string()))),
                    _ => {}
                }
            }
            for variant in variants {
                target.variant = variant;
                target.open(&mut app);
                let Some(form) = app.form() else { continue };
                for (index, field) in form.fields.iter().enumerate() {
                    if matches!(field.kind, Kind::Number { .. }) && field.enabled && seen.insert((cmd, field.key.clone())) {
                        out.push(Target { key: field.key.clone(), index, ..target.clone() });
                    }
                }
            }
        }
    }
    // The primary dimensions have their own panel.
    for index in 0..6 {
        out.push(Target { project: PROJECTS[0], cmd: "primary", variant: None, key: format!("primary {index}"), index });
    }
    out
}

/// The reason is one of the panel's own sentences: not the engine's, not the
/// neutral fallback.
fn assert_worded(app: &BikeCraftApp, error: &str, at: &str) {
    assert!(!error.trim().is_empty(), "{at}: no reason");
    assert!(app.engine.failure(error.into()).core.is_none(), "{at}: engine text on screen: {error}");
    assert_ne!(error, app.lang().t("refusal.fallback"), "{at}: the rule's detail is lost");
    assert!(!error.contains("refusal.") && !error.contains(concat!("geometry", ".")) && !error.contains('{'), "{at}: missing text: {error}");
}

#[test]
fn every_numeric_field_refuses_bad_values_in_all_six_languages() {
    let targets = targets();
    assert_eq!(targets.len(), FIELDS);
    let mut tally = Vec::new();
    for lang in LANGS {
        let mut app = app(lang, PROJECTS[0]);
        let mut loaded = PROJECTS[0];
        let (mut refused, mut saved, mut kept) = (0, 0, 0);
        for target in &targets {
            for bad in BAD {
                if loaded != target.project {
                    app = self::app(lang, target.project);
                    loaded = target.project;
                }
                target.open(&mut app);
                let at = format!("{lang:?} {} {bad:?}", target.name());
                app.panel_mut().unwrap_or_else(|| panic!("{at}: no panel")).draft[target.index] = bad.into();
                let before = bikecraft_host::project::save(&app.doc().document);
                let steps = app.doc().history.steps().len();
                let accepted = app.apply_panel();
                let changed = app.doc().history.steps().len() != steps;
                if accepted {
                    if changed {
                        // An emptied optional value is cleared; anything else needs a reason here.
                        assert!(bad.is_empty() || unruled(target.cmd, &target.key), "{at}: saved");
                        saved += 1;
                        loaded = "";
                    } else {
                        assert!(bad.is_empty() || idle(target.cmd, &target.key), "{at}: silently dropped");
                        kept += 1;
                    }
                    continue;
                }
                refused += 1;
                assert!(!changed, "{at}: refused and yet committed");
                assert_eq!(bikecraft_host::project::save(&app.doc().document), before, "{at}: document");
                let panel = app.panel().unwrap_or_else(|| panic!("{at}: the panel closed"));
                assert_eq!(panel.draft[target.index], bad, "{at}: draft");
                assert_worded(&app, panel.error.as_deref().unwrap_or_default(), &at);
                if target.cmd == "primary" {
                    assert_eq!(panel.focus, Some(target.index), "{at}: field");
                } else {
                    // A note with no text is refused for the text, whatever else was typed.
                    let text = target.cmd == "add_note" && panel.error.as_deref() == Some(app.lang().t("annotation.errorText"));
                    // And some sentences are about no box at all: none is marked.
                    let none = ["inspection.empty", "p4.runInputs"].iter().any(|key| panel.error.as_deref() == Some(app.lang().t(key)));
                    let about = if text { panel.draft_keys.iter().position(|k| k == "label") } else { (!none).then_some(target.index) };
                    // "Fill the highlighted field" highlights the one still to fill.
                    let fill = panel.error.as_deref() == Some(app.lang().t("mass.invalid"))
                        && panel.error_field.is_some_and(|i| panel.draft[i].is_empty());
                    // A typed value the basis would leave out marks the basis to choose.
                    let basis = ["diagram.refusal.massCenter", "diagram.refusal.massVolume", "diagram.refusal.massValue"]
                        .iter()
                        .any(|key| panel.error.as_deref() == Some(app.lang().t(key)))
                        && panel.error_field.is_some_and(|i| panel.draft_keys[i].ends_with("basis"));
                    assert!(fill || basis || panel.error_field == about, "{at}: marked field {:?}, {about:?}", panel.error_field);
                }
            }
        }
        tally.push((refused, saved, kept));
    }
    assert_eq!(tally, [TALLY; 6]);
}

/// Project, panel, a choice to make first, the field and the value typed.
type Case = (&'static str, &'static str, Option<(&'static str, &'static str)>, &'static str, &'static str);

/// Limits reached only through another project or another choice on the panel.
#[test]
fn a_limit_of_a_fitted_part_is_said_on_its_field() {
    const MIXTE: &str = include_str!("../../../../examples/mixte-mounted-assembly-study.json");
    let drive = PROJECTS[3];
    let cases: [Case; 3] = [
        (MIXTE, "brakes", None, "rotor_diameter_mm", "9999999"),
        (drive, "derailleurs", Some(("family", "braze_on")), "mount_height_mm", "9999999"),
        (drive, "chainline", None, "chainrings", "9999999"),
    ];
    for lang in LANGS {
        for (project, cmd, choice, key, bad) in cases {
            let mut app = app(lang, project);
            app.open_command(cmd);
            let at = format!("{lang:?} {cmd}.{key}");
            let put = |app: &mut BikeCraftApp, key: &str, value: &str| {
                let panel = app.panel_mut().unwrap();
                let i = panel.draft_keys.iter().position(|k| k == key);
                let i = i.unwrap_or_else(|| panic!("{at}: no {key} in {:?}", panel.draft_keys));
                panel.draft[i] = value.into();
            };
            app.reset_draft();
            if let Some((key, value)) = choice {
                put(&mut app, key, value);
                app.form();
            }
            put(&mut app, key, bad);
            assert!(!app.apply_panel(), "{at}: accepted");
            let panel = app.panel().unwrap();
            let error = panel.error.clone().unwrap_or_default();
            assert_worded(&app, &error, &at);
            let marked = panel.error_field.map(|i| panel.draft_keys[i].as_str());
            assert_eq!(marked, Some(key), "{at}: marked field for {error:?}");
            assert!(error.contains(" mm"), "{at}: unit after a space: {error:?}");
        }
    }
}

/// Checks between two fields, and limits behind a choice or a tick box, which no
/// single bad value reaches.
#[test]
fn a_check_the_buttons_reach_by_another_road_is_worded() {
    type Road = (&'static str, &'static [(&'static str, &'static str)], &'static str);
    let roads: [Road; 3] = [
        ("fork_travel", &[("domain", "domain"), ("from_deg", "50"), ("to_deg", "30")], "run"),
        ("fork_travel", &[("domain", "domain"), ("from_deg", "-110"), ("to_deg", "110"), ("max_step_deg", "5")], "run"),
        (
            "steering",
            &[
                ("analysis", "mounted"),
                ("left:lever", "true"),
                ("left:start0", "0"),
                ("left:start1", "0"),
                ("left:start2", "0"),
                ("left:end0", "0"),
                ("left:end1", "100"),
                ("left:end2", "0"),
                ("left:radius", "9999999"),
            ],
            "pose",
        ),
    ];
    for lang in LANGS {
        for (cmd, typed, button) in roads {
            let mut app = app(lang, PROJECTS[3]);
            // The travel studies need a suspension fork.
            let changes = serde_json::json!({"suspension": {"travel_mm": 120.0, "compression_mm": 23.5}});
            let request = serde_json::json!({"document": app.doc().document.clone(), "changes": changes});
            let suspended = app.engine.operation("assembly.front_end", request).unwrap();
            assert!(app.load(suspended, None, "opened", true));
            app.open_command(cmd);
            app.reset_draft();
            let at = format!("{lang:?} {cmd} {typed:?}");
            for &(key, value) in typed {
                app.form();
                let panel = app.panel_mut().unwrap();
                let i = panel.draft_keys.iter().position(|k| k == key);
                let i = i.unwrap_or_else(|| panic!("{at}: no {key} in {:?}", panel.draft_keys));
                panel.draft[i] = value.into();
                if ["domain", "analysis"].contains(&key) {
                    panel.sel.insert(key.into(), value.into());
                    app.reset_draft();
                }
            }
            app.form_action(button);
            let error = app.panel().unwrap().error.clone().unwrap_or_default();
            assert_worded(&app, &error, &at);
            assert!(!error.contains('_') && (lang == Lang::En || !error.contains(" must ")), "{at}: {error:?}");
        }
    }
}

/// Outcomes per language: refused, saved, accepted without saving.
const TALLY: (usize, usize, usize) = (1493, 54, 177);

/// Engine text on screen: an identifier, the core's English, or the fallback.
fn leaked(app: &BikeCraftApp) -> Option<String> {
    let error = app.panel()?.error.clone()?;
    // The app's own English also says "must": only identifiers give the core away there.
    let english = app.lang() != Lang::En && (error.contains(" must ") || error.contains("out of"));
    // Word for word the last thing the engine said, in any language's window.
    let echoed = app.engine.failure(error.clone()).core.is_some();
    let raw = echoed || english || error.contains('_') || error.contains('{');
    // The prerequisite or the neutral sentence, where the core knows the limit.
    let general = [app.lang().t("refusal.fallback"), app.lang().t("p4.runInputs")].contains(&error.as_str());
    (raw || general).then_some(error)
}

/// Buttons that open the system's file dialog, which waits forever headless.
fn opens_dialog(key: &str) -> bool {
    ["download", "export", "import", "labels", "print", "save_rider", "load_rider"].iter().any(|word| key.contains(word))
}

/// The compute buttons too ("Ricalcola", "Calcola posa"), not only Apply.
#[test]
fn no_button_puts_the_engine_s_words_on_screen() {
    let mut leaks = BTreeSet::new();
    let (mut app, mut loaded) = (app(Lang::It, PROJECTS[0]), None);
    for (lang, target) in LANGS.into_iter().flat_map(|lang| targets().into_iter().map(move |target| (lang, target))) {
        if target.cmd == "primary" {
            continue;
        }
        for bad in ["9999999", "-9999999"] {
            if loaded != Some((lang, target.project)) {
                app = self::app(lang, target.project);
                loaded = Some((lang, target.project));
            }
            target.open(&mut app);
            let Some(form) = app.form() else { continue };
            let buttons: Vec<_> = form
                .fields
                .iter()
                .filter(|f| f.enabled && f.kind == Kind::Button && !opens_dialog(&f.key))
                .map(|f| f.key.clone())
                .collect();
            // Apply first (`None`), then each button on a fresh copy of the typed value.
            for button in std::iter::once(None).chain(buttons.iter().map(Some)) {
                target.open(&mut app);
                app.reset_draft();
                let Some(value) = app.panel_mut().and_then(|p| p.draft.get_mut(target.index)) else { break };
                *value = bad.into();
                let steps = app.doc().history.steps().len();
                match button {
                    Some(key) => app.form_action(key),
                    None => {
                        app.apply_panel();
                    }
                }
                if let Some(error) = leaked(&app) {
                    let button = button.map_or("apply", String::as_str);
                    leaks.insert(format!("{lang:?} {}.{} [{button}]: {error}", target.cmd, target.key));
                }
                if app.doc().history.steps().len() != steps {
                    loaded = None;
                    break;
                }
            }
        }
    }
    assert!(leaks.is_empty(), "{}:\n{}", leaks.len(), leaks.into_iter().collect::<Vec<_>>().join("\n"));
}

type State = Option<BikeCraftApp>;

#[test]
fn on_a_phone_the_refused_field_is_in_view_and_described_by_the_one_reason() {
    let targets = targets();
    let settings = Settings { lang: Lang::It, ..Settings::default() };
    let mut h: Harness<'_, State> =
        Harness::builder().with_size(egui::vec2(390.0, 844.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
            None,
        );
    h.step();
    let mut loaded = "";
    let mut checked = 0;
    for target in &targets {
        if loaded != target.project {
            let document = serde_json::from_str(target.project).unwrap();
            assert!(h.state_mut().as_mut().unwrap().load(document, None, "opened", true));
            loaded = target.project;
        }
        let at = target.name();
        target.open(h.state_mut().as_mut().unwrap());
        // A study window keeps what was typed when it closes: start clean.
        h.state_mut().as_mut().unwrap().reset_draft();
        h.run_steps(3);
        // A drawn panel may have gained a row since the list was made: find the field again.
        let app = h.state_mut().as_mut().unwrap();
        let index = app.form().and_then(|f| f.fields.iter().position(|f| f.key == target.key)).unwrap_or(target.index);
        app.panel_mut().unwrap().draft[index] = "abc".into();
        // As on screen: a frame between typing and Apply.
        h.run_steps(2);
        if h.state_mut().as_mut().unwrap().apply_panel() {
            assert!(idle(target.cmd, &target.key), "{at}: accepted");
            continue;
        }
        h.run_steps(8);
        let app = h.state().as_ref().unwrap();
        let error = app.panel().and_then(|p| p.error.clone()).unwrap_or_default();
        let visible = app.probe.window.or_else(|| app.probe.layout.and_then(|l| l.params)).unwrap_or_else(|| panic!("{at}: no panel"));
        let marked: Vec<_> = h
            .query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some())
            .map(|n| (n.rect(), n.accesskit_node().data().described_by().len()))
            .collect();
        assert_eq!(marked.len(), 1, "{at}: one marked field: {marked:?}");
        let (field, described) = marked[0];
        assert!(visible.contains_rect(field.shrink(1.0)), "{at}: field {field:?} outside {visible:?}");
        assert!(described >= 1, "{at}: the field is not described by the reason");
        // One visible copy of the reason, and one announcement of it.
        let said: Vec<_> = h
            .query_all_by_label(&error)
            .map(|n| (n.accesskit_node().role(), n.accesskit_node().bounding_box().is_some().then(|| n.rect())))
            .collect();
        let alerts = said.iter().filter(|(role, _)| matches!(role, egui::Role::Alert | egui::Role::Status)).count();
        assert_eq!(alerts, 1, "{at}: announced once {error:?}: {said:?}");
        let reasons: Vec<_> = said.iter().filter(|(role, _)| *role == egui::Role::Label).filter_map(|(_, rect)| *rect).collect();
        assert_eq!(reasons.len(), 1, "{at}: one visible reason {error:?}: {said:?}");
        assert!(visible.contains_rect(reasons[0].shrink(1.0)), "{at}: reason {:?} outside {visible:?}", reasons[0]);
        assert!(!reasons[0].shrink(1.0).intersects(field.shrink(1.0)), "{at}: the reason covers the field");
        // The reason adds a line to a panel that holds a drawing: it must still settle.
        let settles = (0..30).any(|_| {
            h.step();
            h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay != std::time::Duration::ZERO
        });
        assert!(settles, "{at}: never goes idle with the refusal shown");
        checked += 1;
    }
    assert_eq!(checked, IN_VIEW);
}

const IN_VIEW: usize = 428;

/// A newer part revision saved in another window brings fields the open panel
/// has not drawn yet: the refusal, its field and the typed text stay.
#[test]
fn new_fields_reaching_an_open_panel_keep_its_refusal() {
    let settings = Settings { lang: Lang::It, ..Settings::default() };
    let mut h: Harness<'_, State> =
        Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
            None,
        );
    h.step();
    let (mut loaded, mut seen, mut lost) = ("", BTreeSet::new(), Vec::new());
    for target in targets() {
        if target.cmd == "primary" || seen.contains(target.cmd) {
            continue;
        }
        if loaded != target.project {
            let document = serde_json::from_str(target.project).unwrap();
            assert!(h.state_mut().as_mut().unwrap().load(document, None, "opened", true));
            loaded = target.project;
        }
        target.open(h.state_mut().as_mut().unwrap());
        h.state_mut().as_mut().unwrap().reset_draft();
        h.run_steps(3);
        let app = h.state_mut().as_mut().unwrap();
        let Some(index) = app.form().and_then(|f| f.fields.iter().position(|f| f.key == target.key)) else { continue };
        app.panel_mut().unwrap().draft[index] = "abc".into();
        h.run_steps(2);
        if h.state_mut().as_mut().unwrap().apply_panel() {
            continue;
        }
        h.run_steps(3);
        seen.insert(target.cmd);
        let panel = h.state_mut().as_mut().unwrap().panel_mut().unwrap();
        let error = panel.error.clone();
        // As if the panel had been drawn before the last field existed.
        let gone = (0..panel.draft_keys.len()).rev().find(|i| panel.draft_keys[*i] != target.key).unwrap();
        panel.draft.remove(gone);
        panel.draft_keys.remove(gone);
        panel.draft_base.remove(gone);
        if let Some(i) = panel.error_field.as_mut().filter(|i| **i > gone) {
            *i -= 1;
        }
        h.run_steps(3);
        let panel = h.state().as_ref().unwrap().panel().unwrap();
        let at = panel.draft_keys.iter().position(|k| *k == target.key);
        if panel.error != error || panel.error_field != at || at.map(|i| panel.draft[i].as_str()) != Some("abc") {
            lost.push(format!("{}: {:?} -> {:?}, field {:?} at {at:?}", target.name(), error, panel.error, panel.error_field));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
    assert_eq!(seen.len(), REOPENED);
}

const REOPENED: usize = 45;

/// A wrong value, then a good one in another field, and Apply: the refused field
/// comes into view, not the one typed into last. Card, phone sheet and window.
#[test]
fn the_refused_field_comes_into_view_when_another_was_edited_last() {
    let mut wrong = Vec::new();
    let mut checked = Vec::new();
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(390.0, 844.0), egui::vec2(360.0, 740.0), egui::vec2(844.0, 390.0)] {
        let settings = Settings { lang: Lang::It, ..Settings::default() };
        let mut h: Harness<'_, State> = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
            None,
        );
        h.step();
        let (mut loaded, mut seen, mut count) = ("", BTreeSet::new(), 0);
        for target in targets() {
            if target.cmd == "primary" || seen.contains(target.cmd) {
                continue;
            }
            if loaded != target.project {
                let document = serde_json::from_str(target.project).unwrap();
                assert!(h.state_mut().as_mut().unwrap().load(document, None, "opened", true));
                loaded = target.project;
            }
            target.open(h.state_mut().as_mut().unwrap());
            h.state_mut().as_mut().unwrap().reset_draft();
            h.run_steps(3);
            // The first and the last number of the panel that holds one.
            let app = h.state_mut().as_mut().unwrap();
            let Some(form) = app.form() else { continue };
            let numbers: Vec<usize> =
                (0..form.fields.len()).filter(|i| matches!(form.fields[*i].kind, Kind::Number { .. }) && form.fields[*i].enabled).collect();
            let filled = |i: &&usize| !app.panel().unwrap().draft[**i].is_empty();
            let (Some(&bad), Some(&good)) = (numbers.iter().find(filled), numbers.iter().rev().find(filled)) else { continue };
            if bad == good {
                continue;
            }
            let key = form.fields[bad].key.clone();
            let panel = app.panel_mut().unwrap();
            panel.draft[bad] = "abc".into();
            h.run_steps(2);
            let panel = h.state_mut().as_mut().unwrap().panel_mut().unwrap();
            // The same number, written another way: an edit that is surely good.
            let text = &mut panel.draft[good];
            let tail = if text.contains([',', '.']) { "0" } else { ",0" };
            text.push_str(tail);
            panel.focus = Some(good);
            h.run_steps(3);
            if h.state_mut().as_mut().unwrap().apply_panel() {
                continue;
            }
            h.run_steps(8);
            seen.insert(target.cmd);
            count += 1;
            let app = h.state().as_ref().unwrap();
            let panel = app.panel().unwrap();
            let at = format!("{size:?} {}.{key}", target.cmd);
            if panel.error_field.and_then(|i| panel.draft_keys.get(i)) != Some(&key) {
                wrong.push(format!("{at}: marked {:?}, {:?}", panel.error_field.and_then(|i| panel.draft_keys.get(i)), panel.error));
                continue;
            }
            let visible = app.probe.window.or_else(|| app.probe.layout.and_then(|l| l.params)).unwrap();
            let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).map(|n| n.rect()).collect();
            let reason = h
                .query_all_by_label(panel.error.as_deref().unwrap())
                .filter(|n| n.accesskit_node().role() == egui::Role::Label && n.accesskit_node().bounding_box().is_some());
            let reason: Vec<_> = reason.map(|n| n.rect()).collect();
            let ok = marked.len() == 1
                && reason.len() == 1
                && visible.contains_rect(marked[0].shrink(1.0))
                && !reason[0].shrink(1.0).intersects(marked[0].shrink(1.0));
            if !ok {
                wrong.push(format!("{at}: field {marked:?} reason {reason:?} in {visible:?}"));
            }
        }
        checked.push(count);
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(checked, TWO_EDITS);
}

const TWO_EDITS: [usize; 4] = [35, 35, 35, 35];

/// A field's description is its refusal as shown, which it points to already;
/// «is not a number» is only for a typed text that is not one.
#[test]
fn only_text_that_is_not_a_number_is_described_as_not_a_number() {
    for lang in LANGS {
        for (cmd, key) in [("stem", "length_mm"), ("primary", "")] {
            let settings = Settings { lang, ..Settings::default() };
            let mut h: Harness<'_, State> = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_max_steps(12).build_ui_state(
                move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
                None,
            );
            h.step();
            assert!(h.state_mut().as_mut().unwrap().load(serde_json::from_str(PROJECTS[3]).unwrap(), None, "opened", true));
            for (typed, apply) in [("9999999", false), ("abc", false), ("", false), ("abc", true), ("9999999", true)] {
                let app = h.state_mut().as_mut().unwrap();
                app.close_panel();
                app.open_command(cmd);
                app.reset_draft();
                h.run_steps(3);
                let app = h.state_mut().as_mut().unwrap();
                let index = app.panel().unwrap().draft_keys.iter().position(|k| k == key).unwrap_or(0);
                app.panel_mut().unwrap().draft[index] = typed.into();
                h.run_steps(2);
                if apply {
                    assert!(!h.state_mut().as_mut().unwrap().apply_panel(), "{cmd} {typed}: accepted");
                    h.run_steps(8);
                }
                let at = format!("{lang:?} {cmd} {typed:?} apply={apply}");
                let described: Vec<_> = h
                    .query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some())
                    .map(|n| (n.accesskit_node().description(), n.accesskit_node().data().described_by().len()))
                    .collect();
                if !apply && typed != "abc" {
                    assert!(described.iter().all(|(text, _)| text.is_none()), "{at}: {described:?}");
                    continue;
                }
                assert_eq!(described.len(), 1, "{at}: {described:?}");
                let (text, by) = &described[0];
                if apply {
                    assert!(text.is_none() && *by >= 1, "{at}: {described:?}");
                } else {
                    assert!(text.as_deref().is_some_and(|text| text.contains("abc")), "{at}: {described:?}");
                }
            }
        }
    }
}

/// An empty box, or one holding only spaces, is asked for a number: no panel
/// quotes nothing back.
#[test]
fn an_empty_box_is_never_quoted() {
    let targets = targets();
    let mut quoted = BTreeSet::new();
    for lang in LANGS {
        // «» with its sentence, whatever the language's quotes and spacing.
        let nothing: String = lang.f("field_invalid", &[("field", ""), ("text", "0")]).replace(['0', ' '], "");
        let nothing = nothing.trim_start_matches(':');
        let mut app = app(lang, PROJECTS[0]);
        let mut loaded = PROJECTS[0];
        for target in &targets {
            for blank in ["", "  "] {
                if loaded != target.project {
                    app = self::app(lang, target.project);
                    loaded = target.project;
                }
                target.open(&mut app);
                app.panel_mut().unwrap().draft[target.index] = blank.into();
                let steps = app.doc().history.steps().len();
                if app.apply_panel() {
                    // A saved clearing changes the project: start the next one afresh.
                    if app.doc().history.steps().len() != steps {
                        loaded = "";
                    }
                    continue;
                }
                let error = app.panel().and_then(|p| p.error.clone()).unwrap_or_default();
                assert_worded(&app, &error, &format!("{lang:?} {} {blank:?}", target.name()));
                if error.replace(' ', "").contains(nothing) {
                    quoted.insert(format!("{lang:?} {} {error}", target.cmd));
                }
            }
        }
    }
    assert!(quoted.is_empty(), "{quoted:#?}");
}

/// A refusal is about a text: once that text has left the box, so has the refusal.
#[test]
fn a_refusal_goes_with_the_text_it_was_about() {
    use egui::{Event, Key, Modifiers};

    let settings = Settings { lang: Lang::It, ..Settings::default() };
    let mut h: Harness<'_, State> =
        Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
            move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
            None,
        );
    h.step();
    let targets = targets();
    let mut loaded = "";
    let (mut stale, mut checked) = (Vec::new(), 0);
    for target in &targets {
        for next in ["", "xyz", "1"] {
            if loaded != target.project {
                let document = serde_json::from_str(target.project).unwrap();
                assert!(h.state_mut().as_mut().unwrap().load(document, None, "opened", true));
                loaded = target.project;
            }
            target.open(h.state_mut().as_mut().unwrap());
            h.state_mut().as_mut().unwrap().reset_draft();
            h.run_steps(3);
            let app = h.state_mut().as_mut().unwrap();
            let index = app.form().and_then(|f| f.fields.iter().position(|f| f.key == target.key)).unwrap_or(target.index);
            app.panel_mut().unwrap().draft[index] = "abc".into();
            h.run_steps(2);
            if h.state_mut().as_mut().unwrap().apply_panel() {
                loaded = "";
                continue;
            }
            h.run_steps(8);
            let refusal = h.state().as_ref().unwrap().panel().and_then(|p| p.error.clone()).unwrap_or_default();
            // Typed as a person would: into the marked box, over what it holds.
            h.query_all_by(|n| n.data().invalid().is_some() && n.bounding_box().is_some()).next().unwrap().focus();
            h.run_steps(3);
            h.key_press_modifiers(Modifiers::COMMAND, Key::A);
            if next.is_empty() {
                h.key_press(Key::Backspace);
            } else {
                h.event(Event::Text(next.into()));
            }
            h.run_steps(3);
            let app = h.state().as_ref().unwrap();
            let Some(panel) = app.panel() else { continue };
            if panel.error.as_ref() == Some(&refusal) || h.query_all_by_label(&refusal).next().is_some() {
                stale.push(format!("{} {next:?}: {refusal}", target.name()));
            } else {
                assert_eq!(panel.draft[index], next, "{}: not typed", target.name());
            }
            checked += 1;
        }
    }
    assert!(stale.is_empty(), "{} of {checked} stale: {:#?}", stale.len(), &stale[..stale.len().min(12)]);
    assert!(checked > 1000, "{checked}");
}

/// Every panel with a grey button says why on the screen, a phone's too. A new
/// panel is visited with the rest. A tap says it again, not as a success.
#[test]
fn every_grey_button_says_why_on_a_phone() {
    for size in [egui::vec2(390.0, 844.0), egui::vec2(320.0, 568.0)] {
        let (mut silent, mut grey_panels) = (BTreeSet::new(), BTreeSet::new());
        for project in PROJECTS {
            let settings = Settings { lang: Lang::It, ..Settings::default() };
            let mut h: Harness<'_, State> =
                Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
                    move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
                    None,
                );
            h.step();
            assert!(h.state_mut().as_mut().unwrap().load(serde_json::from_str(project).unwrap(), None, "opened", true));
            let mut commands = forms::commands();
            commands.sort_unstable();
            for cmd in commands {
                let app = h.state_mut().as_mut().unwrap();
                app.close_panel();
                app.open_command(cmd);
                app.toasts.clear();
                h.run_steps(8);
                let grey: Vec<_> = h
                    .query_all_by(|n| n.role() == egui::Role::Button && n.is_disabled() && n.description().is_some())
                    .map(|n| (n.rect(), n.accesskit_node().description().unwrap()))
                    .collect();
                let Some((button, reason)) = grey.first() else { continue };
                grey_panels.insert(cmd);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let shown = h.query_all_by_label(reason).any(|n| {
                    n.accesskit_node().role() == egui::Role::Label
                        && n.accesskit_node().bounding_box().is_some()
                        && screen.contains_rect(n.rect())
                });
                if !shown {
                    silent.insert(cmd);
                }
                let pos = button.center();
                for pressed in [true, false] {
                    h.event(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                h.run_steps(4);
                let toasts = &h.state().as_ref().unwrap().toasts;
                let said = toasts.iter().find(|t| t.text == *reason);
                assert!(said.is_some_and(|t| t.kind != ToastKind::Success), "{size} {cmd}: {:?}", said.map(|t| t.kind));
            }
        }
        assert!(grey_panels.len() > 25, "{size}: {grey_panels:?}");
        assert!(silent.is_empty(), "{size}: a grey button with no reason on screen: {silent:?}");
    }
}

/// Undoing the edit that was refused is always a cure: no sentence or mark outlives it.
#[test]
fn a_refused_box_put_back_leaves_no_refusal() {
    let targets = targets();
    let mut app = app(Lang::It, PROJECTS[0]);
    let mut loaded = PROJECTS[0];
    let (mut refused, mut stuck) = (0, Vec::new());
    for target in &targets {
        if target.cmd == "primary" {
            continue;
        }
        if loaded != target.project {
            app = self::app(Lang::It, target.project);
            loaded = target.project;
        }
        for bad in ["9999999", "-9999999", "abc"] {
            target.open(&mut app);
            let was = app.panel().unwrap().draft.clone();
            let mut draft = was.clone();
            draft[target.index] = bad.into();
            app.panel_mut().unwrap().draft = draft;
            if app.apply_panel() {
                loaded = "";
                break;
            }
            refused += 1;
            app.typed(was);
            let panel = app.panel().unwrap();
            if panel.error.is_some() || panel.error_field.is_some() {
                stuck.push(format!("{} {bad}: {:?}", target.name(), panel.error));
            }
        }
    }
    assert!(refused > 500, "{refused}");
    assert!(stuck.is_empty(), "{}: {stuck:#?}", stuck.len());
}

#[test]
fn short_tube_stock_refusal_uses_localized_stock_message() {
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");

    for lang in [Lang::En, Lang::It, Lang::De] {
        let mut a = app(lang, ALBARDA);
        // Create nontrivial history with both undo and redo available.
        let step1 = a.engine.set_fields(&a.doc().document, &a.doc().drawing.scene, &[("reach", serde_json::json!(384.0))], false).unwrap();
        a.commit(step1, "edit", "reach 1");
        let step2 = a.engine.set_fields(&a.doc().document, &a.doc().drawing.scene, &[("reach", serde_json::json!(386.0))], false).unwrap();
        a.commit(step2, "edit", "reach 2");
        a.go_to(1);
        assert!(a.doc().history.can_undo() && a.doc().history.can_redo(), "{lang:?}: nontrivial history");

        let before = bikecraft_host::project::save(&a.doc().document);
        let steps = a.doc().history.steps().len();
        let current = a.doc().history.current();
        let revision = a.doc().history.revision().to_owned();
        let can_undo = a.doc().history.can_undo();
        let can_redo = a.doc().history.can_redo();
        a.open_command("longtail");
        let draft_before = a.panel().unwrap().draft.clone();
        a.form_action("apply_project");

        let panel = a.panel().expect("panel stays open on refusal");
        let error = panel.error.clone().expect("longtail apply refuses short stock");
        assert_eq!(bikecraft_host::project::save(&a.doc().document), before, "{lang:?}: document");
        assert_eq!(a.doc().history.steps().len(), steps, "{lang:?}: history len");
        assert_eq!(a.doc().history.current(), current, "{lang:?}: history cursor");
        assert_eq!(a.doc().history.revision(), revision, "{lang:?}: history revision");
        assert_eq!(a.doc().history.can_undo(), can_undo, "{lang:?}: can_undo");
        assert_eq!(a.doc().history.can_redo(), can_redo, "{lang:?}: can_redo");
        assert_eq!(panel.draft, draft_before, "{lang:?}: draft");

        let expected = match lang {
            Lang::En => "The tube ZONA12750 (Down tube) is too short. Stock is 750 mm. You need at least 762.3 mm including trim. To see other tubes, open Tubes › Tube catalog and choose another supplier.".to_owned(),
            Lang::It => "Il tubo ZONA12750 (Obliquo) è troppo corto. Hai 750 mm, ne servono almeno 762,3 mm con la rifilatura. Per vedere altri tubi, apri Tubi › Catalogo tubi e cambia fornitore.".to_owned(),
            Lang::De => "Das Rohr ZONA12750 (Unterrohr) ist zu kurz. Verfügbar sind 750 mm. Du brauchst mindestens 762,3 mm einschließlich Beschnitt. Weitere Rohre findest du unter Rohre › Rohrkatalog bei einem anderen Hersteller.".to_owned(),
            _ => unreachable!(),
        };
        assert_eq!(error, expected, "{lang:?}: actual refusal = {error:?}");
    }

    // Inside Tube catalog, the refusal names the tube of the draft being applied, not the saved doc.
    let mut a = app(Lang::It, ALBARDA);
    a.open_command("tube_catalog");
    let form = a.form().unwrap();
    let idx = form.fields.iter().position(|f| f.key == "down_tube").unwrap();
    let mut draft = a.panel().unwrap().draft.clone();
    // Pick a real shorter catalog tube from the app's loaded catalog (515 mm vs Albarda down tube).
    let short_code = "MTV317E104".to_string();
    draft[idx] = short_code.clone();
    a.panel_mut().unwrap().draft = draft;
    assert!(!a.apply_panel(), "shorter draft tube should be refused");
    let panel = a.panel().unwrap();
    let err = panel.error.clone().expect("catalog refusal");
    assert!(err.contains(&short_code) && !err.contains("ZONA12750"), "draft tube expected: {err}");
    assert!(err.ends_with("Per vedere altri tubi, cambia fornitore."), "{err}");
    assert_eq!(panel.error_field, None, "stock_short must not mark a catalogue box");
    assert_eq!(panel.focus, Some(idx), "keyboard focus stays on the edited catalogue box");

    // Two catalogue boxes edited: top_tube fits, down_tube is too short -> mark no box.
    let mut a = app(Lang::It, ALBARDA);
    a.open_command("tube_catalog");
    let form = a.form().unwrap();
    let top_idx = form.fields.iter().position(|f| f.key == "top_tube").unwrap();
    let down_idx = form.fields.iter().position(|f| f.key == "down_tube").unwrap();
    let mut draft = a.panel().unwrap().draft.clone();
    draft[top_idx] = "ZONA12670".to_string();
    draft[down_idx] = short_code.clone();
    a.panel_mut().unwrap().draft = draft;
    assert!(!a.apply_panel(), "shorter down tube with valid top tube edit should be refused");
    let panel = a.panel().unwrap();
    let err = panel.error.clone().expect("two-box catalog refusal");
    assert!(err.contains(&short_code), "short down tube expected: {err}");
    assert_eq!(panel.error_field, None, "stock_short must not blame the fitting top_tube box");
    assert!(panel.focus.is_some(), "keyboard focus stays on an edited box");

    // Geometry edit (primary panel) pushing down tube past ZONA12750 stock length -> mark no box.
    let mut geo: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    geo["reach"] = serde_json::json!(450.0);
    geo["stack"] = serde_json::json!(650.0);
    geo["head_angle"] = serde_json::json!(68.0);
    geo["chainstay"] = serde_json::json!(650.0);
    geo["bb_drop"] = serde_json::json!(45.0);
    geo["fork_length"] = serde_json::json!(440.0);
    geo["fork_offset"] = serde_json::json!(45.0);
    geo["front_bsd"] = serde_json::json!(559.0);
    geo["front_tire_height"] = serde_json::json!(50.0);
    geo["rear_bsd"] = serde_json::json!(406.0);
    geo["rear_tire_height"] = serde_json::json!(50.0);
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    assert!(a.load(bikecraft_core::documents::load_document(&geo).unwrap(), None, "opened", true));
    a.reference_frame = true;
    a.open_command("primary");
    let reach_idx = bikecraft_egui::app::PRIMARY.iter().position(|f| f.key == "reach").expect("primary reach field");
    a.panel_mut().unwrap().draft[reach_idx] = "480".to_string();
    assert!(!a.apply_panel(), "geometry edit exceeding stock should be refused");
    let panel = a.panel().unwrap();
    let err = panel.error.clone().expect("primary geometry refusal");
    assert!(err.contains("ZONA12750"), "stock_short expected on geometry edit: {err}");
    assert_eq!(panel.error_field, None, "stock_short must not mark the reach box");
    assert_eq!(panel.focus, Some(reach_idx), "keyboard focus stays on the edited reach box");

    // Structured refusal control stays unchanged through the same Longtail apply action.
    let mut locked_doc: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    locked_doc = bikecraft_core::documents::load_document(&locked_doc).unwrap();
    locked_doc["constraints"]["frame_locked"] = serde_json::json!(true);
    let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    assert!(a.load(locked_doc, None, "opened", true));
    a.open_command("longtail");
    a.form_action("apply_project");
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(Lang::It.t("extraTube.locked")));
}

#[test]
fn opening_short_tube_file_shows_diagnosis_only_even_with_active_frame_or_catalog_panel() {
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");
    let mut bad: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    bad["reach"] = serde_json::json!(480.0);
    bad["stack"] = serde_json::json!(650.0);
    bad["head_angle"] = serde_json::json!(68.0);
    bad["chainstay"] = serde_json::json!(650.0);
    bad["bb_drop"] = serde_json::json!(45.0);
    bad["fork_length"] = serde_json::json!(440.0);
    bad["fork_offset"] = serde_json::json!(45.0);
    bad["front_bsd"] = serde_json::json!(559.0);
    bad["front_tire_height"] = serde_json::json!(50.0);
    bad["rear_bsd"] = serde_json::json!(406.0);
    bad["rear_tire_height"] = serde_json::json!(50.0);
    let bad_doc = bikecraft_core::documents::load_document(&bad).unwrap();

    for with_catalog in [false, true] {
        let mut a = app(Lang::It, ALBARDA);
        if with_catalog {
            a.open_command("tube_catalog");
        }
        a.toasts.clear();
        assert!(!a.load(bad_doc.clone(), None, "opened", true), "short-stock file B must fail to open");
        let toast = a.toasts.last().expect("toast for refused open").text.clone();
        assert_eq!(
            toast,
            "Il tubo ZONA12750 (Obliquo) è troppo corto. Hai 750 mm, ne servono almeno 762,3 mm con la rifilatura.",
            "with_catalog={with_catalog}: {toast}"
        );
    }

    // Active frame edit still keeps its recovery advice.
    let mut a = app(Lang::It, ALBARDA);
    a.open_command("longtail");
    a.form_action("apply_project");
    let err = a.panel().unwrap().error.clone().expect("active frame refusal");
    assert!(err.ends_with("Per vedere altri tubi, apri Tubi › Catalogo tubi e cambia fornitore."), "{err}");
}

#[test]
fn stock_short_pair_never_prints_equal_or_non_finite_values() {
    use bikecraft_core::Refusal;
    use bikecraft_host::HostError;

    let err_for = |avail: f64, req: f64| HostError {
        key: "geometry_error".into(),
        message: "Tube stock is too short for this cut".into(),
        refusal: Some(Box::new(Refusal {
            rule: "stock_short",
            names: ["down_tube", "", ""],
            nums: [Some(avail), Some(req)],
            words: Some(Box::new(["ZONA12750".into(), "".into()])),
            unit: "mm",
            whole: false,
            sprocket: None,
        })),
    };

    let it = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    let en = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);

    // Sub-resolution shortfall (core rejects 1e-8 mm): must fall back instead of printing "750 mm" twice.
    assert_eq!(it.host_error(&err_for(749.99999997, 750.0)), Lang::It.t("tube.stockError"));
    assert_eq!(en.host_error(&err_for(749.99999997, 750.0)), "Tube stock is too short for this cut");

    // Overflow during decimal scaling: must fall back instead of printing inf/NaN or equal numbers.
    assert_eq!(it.host_error(&err_for(f64::MAX * 0.5, f64::MAX)), Lang::It.t("tube.stockError"));
    assert_eq!(en.host_error(&err_for(f64::MAX * 0.5, f64::MAX)), "Tube stock is too short for this cut");

    // French and Portuguese trim suffixes name the initial trim explicitly, and all 6 languages lead with article + tube + stock code + (place).
    assert!(Lang::Fr.t("tube.stockShort.withTrim").ends_with("en comptant la recoupe initiale."));
    assert!(Lang::Pt.t("tube.stockShort.withTrim").ends_with("incluindo o corte inicial."));
    for (lang, prefix) in [
        (Lang::En, "The tube {stock} ({tube}) is too short."),
        (Lang::It, "Il tubo {stock} ({tube}) è troppo corto."),
        (Lang::De, "Das Rohr {stock} ({tube}) ist zu kurz."),
        (Lang::Es, "El tubo {stock} ({tube}) es demasiado corto."),
        (Lang::Fr, "Le tube {stock} ({tube}) est trop court."),
        (Lang::Pt, "O tubo {stock} ({tube}) é demasiado curto."),
    ] {
        assert!(lang.t("tube.stockShort.withTrim").starts_with(prefix), "{lang:?} withTrim: {}", lang.t("tube.stockShort.withTrim"));
        assert!(lang.t("tube.stockShort.noTrim").starts_with(prefix), "{lang:?} noTrim: {}", lang.t("tube.stockShort.noTrim"));
    }
    // Refusal endings are natural sentences with no spliced capitalized field name.
    for (lang, change, open) in [
        (Lang::It, "Per vedere altri tubi, cambia fornitore.", "e cambia fornitore."),
        (Lang::En, "To see other tubes, choose another supplier.", "and choose another supplier."),
        (Lang::De, "Weitere Rohre findest du bei einem anderen Hersteller.", "bei einem anderen Hersteller."),
        (Lang::Es, "Para ver otros tubos, elige otro proveedor.", "y elige otro proveedor."),
        (Lang::Fr, "Pour voir d’autres tubes, choisissez un autre fournisseur.", "et choisissez un autre fournisseur."),
        (Lang::Pt, "Para ver outros tubos, escolha outro fornecedor.", "e escolha outro fornecedor."),
    ] {
        assert_eq!(lang.t("tube.stockShort.changeSupplier"), change, "{lang:?}");
        assert!(lang.t("tube.stockShort.openCatalog").ends_with(open), "{lang:?}: {}", lang.t("tube.stockShort.openCatalog"));
        assert!(!lang.t("tube.stockShort.openCatalog").contains("{supplier}"), "{lang:?}");
        assert!(!lang.t("tube.stockShort.changeSupplier").contains("{supplier}"), "{lang:?}");
    }
}

#[test]
fn stock_short_keeps_focused_second_input_and_clears_prior_mark() {
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");
    let mut geo: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    geo["reach"] = serde_json::json!(450.0);
    geo["stack"] = serde_json::json!(650.0);
    geo["head_angle"] = serde_json::json!(68.0);
    geo["chainstay"] = serde_json::json!(650.0);
    geo["bb_drop"] = serde_json::json!(45.0);
    geo["fork_length"] = serde_json::json!(440.0);
    geo["fork_offset"] = serde_json::json!(45.0);
    geo["front_bsd"] = serde_json::json!(559.0);
    geo["front_tire_height"] = serde_json::json!(50.0);
    geo["rear_bsd"] = serde_json::json!(406.0);
    geo["rear_tire_height"] = serde_json::json!(50.0);
    let doc = bikecraft_core::documents::load_document(&geo).unwrap();

    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        |ui, state: &mut Option<BikeCraftApp>| {
            let a = state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false));
            a.ui(ui);
        },
        None,
    );
    h.step();
    {
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(doc, None, "opened", true));
        a.reference_frame = true;
        a.open_command("primary");
    }
    for _ in 0..4 {
        h.step();
    }

    // 1. Trigger a prior marked refusal on box A (reach, index 0).
    let reach_idx = bikecraft_egui::app::PRIMARY.iter().position(|f| f.key == "reach").unwrap();
    let stack_idx = bikecraft_egui::app::PRIMARY.iter().position(|f| f.key == "stack").unwrap();
    {
        let a = h.state_mut().as_mut().unwrap();
        a.panel_mut().unwrap().draft[reach_idx] = "abc".to_owned();
        assert!(!a.apply_panel());
        assert_eq!(a.panel().unwrap().error_field, Some(reach_idx), "prior ordinary refusal marks reach");
    }
    for _ in 0..2 {
        h.step();
    }

    // 2. Edit box A (valid), then focus and edit box B (pushes down tube over 750 mm), apply from keyboard in B.
    let stack_id = egui::Id::NULL.with(("primary-field", "stack"));
    {
        let a = h.state_mut().as_mut().unwrap();
        a.panel_mut().unwrap().draft[reach_idx] = "460".to_owned();
        a.panel_mut().unwrap().draft[stack_idx] = "700".to_owned();
    }
    h.ctx.memory_mut(|m| m.request_focus(stack_id));
    for _ in 0..3 {
        h.step();
    }
    assert!(h.ctx.memory(|m| m.has_focus(stack_id)), "stack input holds keyboard focus before Enter");
    h.key_press(egui::Key::Enter);
    for _ in 0..4 {
        h.step();
    }
    let reach_id = egui::Id::NULL.with(("primary-field", "reach"));
    {
        let a = h.state().as_ref().unwrap();
        let panel = a.panel().expect("panel stays open");
        let err = panel.error.as_deref().expect("stock_short refusal");
        assert!(err.contains("ZONA12750"), "expected stock_short refusal: {err}");
        assert_eq!(panel.error_field, None, "prior mark on reach must be cleared by stock_short");
        assert_eq!(panel.draft[stack_idx], "700", "stack typed text preserved");
        assert_eq!(panel.draft[reach_idx], "460", "reach typed text preserved");
    }
    assert!(h.ctx.memory(|m| m.has_focus(stack_id)), "stack keeps real keyboard focus after stock_short");
    assert!(!h.ctx.memory(|m| m.has_focus(reach_id)), "reach must not steal focus after stock_short");

    // 3. A later ordinary refusal marks its own box again.
    {
        let a = h.state_mut().as_mut().unwrap();
        a.panel_mut().unwrap().draft[reach_idx] = "abc".to_owned();
        assert!(!a.apply_panel());
        assert_eq!(a.panel().unwrap().error_field, Some(reach_idx), "later ordinary refusal restores mark on reach");
    }
}

#[test]
fn ground_mode_short_tube_names_tube_and_never_blames_locked_dimensions() {
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");
    let mut geo: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    geo["down_tube"] = serde_json::json!({"code": "ZONM12650", "trim_start": 0.0, "reverse": false});
    let doc = bikecraft_core::documents::load_document(&geo).unwrap();

    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    assert!(app.load(doc, None, "opened", true));
    assert!(!app.reference_frame, "default must be ground (Suolo) mode");
    app.open_command("primary");
    let reach_idx = bikecraft_egui::app::PRIMARY.iter().position(|f| f.key == "reach").unwrap();
    app.panel_mut().unwrap().draft[reach_idx] = "420".to_owned();
    assert!(!app.apply_panel());
    let panel = app.panel().unwrap();
    let err = panel.error.as_deref().expect("stock_short refusal");
    assert!(err.contains("ZONM12650") && err.contains("650 mm"), "must name short tube ZONM12650: {err}");
    assert!(!err.contains("quote bloccate"), "must not blame locked dimensions: {err}");
    assert_eq!(panel.error_field, None, "must not mark Reach red on stock_short");
}

#[test]
fn generic_form_enter_in_second_input_keeps_focus_on_stock_short() {
    use egui_kittest::kittest::{NodeT, Queryable};
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");
    let mut geo: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    geo["down_tube"] = serde_json::json!({"code": "ZONA12750", "trim_start": 10.0, "reverse": false});
    let doc = bikecraft_core::documents::load_document(&geo).unwrap();

    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        |ui, state: &mut Option<BikeCraftApp>| {
            let a = state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, ..Settings::default() }, false));
            a.ui(ui);
        },
        None,
    );
    h.step();
    let (len_idx, off_idx) = {
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(doc, None, "opened", true));
        a.open_command("fork");
        let f = a.form().unwrap();
        (
            f.fields.iter().position(|f| f.key == "fork_length").unwrap(),
            f.fields.iter().position(|f| f.key == "fork_offset").unwrap(),
        )
    };
    for _ in 0..4 {
        h.step();
    }
    // Edit length (first input) and offset (second input), submit from keyboard Enter in offset.
    {
        let a = h.state_mut().as_mut().unwrap();
        a.panel_mut().unwrap().draft[len_idx] = "430".to_owned();
        a.panel_mut().unwrap().draft[off_idx] = "140".to_owned();
    }
    let off_label = {
        let a = h.state().as_ref().unwrap();
        a.form().unwrap().fields[off_idx].label.clone()
    };
    let len_label = {
        let a = h.state().as_ref().unwrap();
        a.form().unwrap().fields[len_idx].label.clone()
    };
    h.get_by_label(&off_label).focus();
    for _ in 0..2 {
        h.step();
    }
    h.key_press(egui::Key::Enter);
    for _ in 0..4 {
        h.step();
    }
    let a = h.state().as_ref().unwrap();
    let panel = a.panel().expect("fork panel open");
    let err = panel.error.as_deref().expect("stock_short refusal");
    assert!(err.contains("ZONA12750"), "expected stock_short: {err}");
    assert_eq!(panel.error_field, None, "no field marked red");
    assert_eq!(panel.draft[len_idx], "430");
    assert_eq!(panel.draft[off_idx], "140");
    assert!(h.get_by_label(&off_label).is_focused(), "submitting second generic input keeps keyboard focus");
    assert!(!h.get_by_label(&len_label).is_focused(), "first dirty input must not steal focus");
}

#[test]
fn button_and_press_sink_stock_short_use_first_edited_or_nothing() {
    const ALBARDA: &str = include_str!("../../../../examples/albarda-m.json");
    let mut geo: serde_json::Value = serde_json::from_str(ALBARDA).unwrap();
    geo["down_tube"] = serde_json::json!({"code": "ZONA12750", "trim_start": 10.0, "reverse": false});
    let doc = bikecraft_core::documents::load_document(&geo).unwrap();

    // Button submission (no submitting input) with typed edits focuses first edited.
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(doc.clone(), None, "opened", true));
    app.open_command("tube_catalog");
    let dt_idx = app.form().unwrap().fields.iter().position(|f| f.key == "down_tube").unwrap();
    app.panel_mut().unwrap().draft[dt_idx] = "ZONL11560".to_owned();
    assert!(!app.apply_panel());
    assert_eq!(app.panel().unwrap().error_field, None);
    assert_eq!(app.panel().unwrap().focus, Some(dt_idx));

    // Longtail material Apply (press sink, set_panel_error): with no edits focus stays None.
    assert!(app.load(doc.clone(), None, "opened", true));
    app.open_command("longtail");
    app.form_action("apply_project");
    let err = app.panel().unwrap().error.as_deref().expect("longtail stock_short");
    assert!(err.contains("ZONA12750"), "{err}");
    assert_eq!(app.panel().unwrap().error_field, None);
    assert_eq!(app.panel().unwrap().focus, None, "no edits means no forced focus");

    // Longtail material Apply with a typed edit focuses the first edited input.
    assert!(app.load(doc, None, "opened", true));
    app.open_command("longtail");
    let first_num = app.form().unwrap().fields.iter().position(|f| matches!(f.kind, bikecraft_egui::forms::Kind::Number { .. })).unwrap();
    let old = app.panel().unwrap().draft[first_num].clone();
    app.panel_mut().unwrap().draft[first_num] = if old == "450" { "451".into() } else { "450".into() };
    app.form_action("apply_project");
    let err = app.panel().unwrap().error.as_deref().expect("longtail stock_short");
    assert!(err.contains("ZONA12750"), "{err}");
    assert_eq!(app.panel().unwrap().error_field, None);
    assert_eq!(app.panel().unwrap().focus, Some(first_num), "press sink uses first edited input");
}
