//! K1 P2: the suspension kinematics study in the real app frame. The command is
//! found and opened from the keyboard, Apply goes through the core transaction
//! as one undo step, a refused Apply keeps the project bytes, and the study
//! survives a save and a reopen. With `BIKECRAFT_SHOTS=<dir>`,
//! `kinematics_screenshots` writes the light and dark proof shots (needs a GPU).

use std::path::PathBuf;

use bikecraft_egui::app::{BikeCraftApp, KINEMATICS};
use bikecraft_egui::commands::{self, Hit};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::{Key, Modifiers, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use serde_json::{json, Value};

type State = Option<BikeCraftApp>;

const SIZE: Vec2 = Vec2::new(1650.0, 962.0);

fn harness(settings: Settings, render: bool) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(SIZE).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

fn english() -> Settings {
    Settings { lang: Lang::En, ..Settings::default() }
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn bytes(a: &BikeCraftApp) -> Vec<u8> {
    bikecraft_host::project::save(a.doc().history.document())
}

fn steps(a: &BikeCraftApp) -> usize {
    a.doc().history.steps().len()
}

fn study_open(a: &BikeCraftApp) -> bool {
    a.panel().is_some_and(|p| p.cmd == KINEMATICS && p.study.is_some())
}

/// Search, then Enter: what the user does with the keyboard (S, type, Enter).
/// S arrives with its text, as a browser sends it; the text must not reach the field.
fn run_from_search(h: &mut Harness<'static, State>, query: &str) {
    h.key_press(Key::S);
    h.event(egui::Event::Text("s".into()));
    settle(h);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with("command-search"))), "S focuses the command search");
    assert_eq!(app(h).search, "", "S only focuses the search");
    for c in query.chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.step();
    }
    assert_eq!(app(h).search, query);
    h.key_press(Key::Enter);
    settle(h);
}

#[test]
fn the_command_is_registered_in_studies_and_found_in_every_language() {
    let c = commands::find(KINEMATICS).expect("registered");
    assert_eq!((c.env, c.tab, c.group), (commands::Env::Progetto, "studi", "altri"));
    assert_eq!(c.phase(), "", "the study is live");
    for (lang, query) in [
        (Lang::En, "suspension kin"),
        (Lang::It, "cinematica"),
        (Lang::De, "hinterbau"),
        (Lang::Es, "cinemática"),
        (Lang::Fr, "cinématique"),
        (Lang::Pt, "cinemática"),
        (Lang::It, "kinematics"),
    ] {
        let hits = commands::search(query, lang, 5);
        assert!(hits.iter().any(|h| matches!(h, Hit::Command(c) if c.id == KINEMATICS)), "{query} in {lang:?}: {hits:?}");
    }
}

#[test]
fn the_keyboard_finds_opens_operates_and_closes_the_study() {
    let mut h = harness(english(), false);
    run_from_search(&mut h, "suspension");
    assert!(study_open(app(&mut h)), "Enter opens the study window");
    let window = app(&mut h).probe.window.expect("the study window is drawn");
    let a = app(&mut h);
    assert_eq!(a.workspace, 0, "Progetto");
    assert_eq!(commands::tabs(commands::Env::Progetto)[a.tabs[0]], "studi", "the ribbon shows Studies");

    // Tab walks into the window; the travel slider takes the arrow keys.
    let slider = h.get_by_role_and_label(egui::Role::Slider, "Wheel travel");
    assert!(window.contains_rect(slider.rect()), "{window:?} {:?}", slider.rect());
    let mut reached = false;
    for _ in 0..12 {
        h.key_press(Key::Tab);
        h.step();
        if h.get_by_role_and_label(egui::Role::Slider, "Wheel travel").is_focused() {
            reached = true;
            break;
        }
        let focused = h.ctx.memory(|m| m.focused());
        assert!(focused.is_some(), "Tab keeps the focus in the window");
    }
    assert!(reached, "Tab reaches the travel slider");
    let travel = |h: &Harness<'static, State>| {
        h.get_by_role_and_label(egui::Role::Slider, "Wheel travel").accesskit_node().numeric_value().expect("slider value")
    };
    let top_out = travel(&h);
    let mut seen = vec![top_out];
    for _ in 0..3 {
        h.key_press(Key::ArrowRight);
        settle(&mut h);
        seen.push(travel(&h));
    }
    assert!(seen.windows(2).all(|w| w[1] > w[0]), "each arrow press walks one solved pose: {seen:?}");
    let revision = app(&mut h).doc().history.revision().to_owned();
    h.key_press(Key::End);
    settle(&mut h);
    assert!(travel(&h) > top_out + 50.0, "End jumps to the end of travel: {top_out} → {}", travel(&h));
    assert_eq!(app(&mut h).doc().history.revision(), revision, "scrubbing is no edit");
    assert!(!app(&mut h).panel_pending(), "scrubbing leaves no pending change");

    // Esc without edits closes at once.
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).panel().is_none(), "Esc closes the study");
    assert_eq!(app(&mut h).doc().history.revision(), revision);
}

#[test]
fn one_apply_is_one_undo_step_and_undo_redo_reopen_the_window() {
    let mut h = harness(english(), false);
    let original = app(&mut h).doc().document.clone();
    assert!(original.get("suspension_kinematics").is_none());
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    assert_eq!(steps(app(&mut h)), 1);

    // An unattached preset is a valid draft: Apply attaches it, one step.
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(steps(a), 2);
    let first = a.doc().document["suspension_kinematics"].clone();
    assert_eq!(first["version"], 1);
    assert_eq!(first["end_angle_deg"], -19.0);
    assert!(study_open(a), "the window stays open after Apply");
    assert!(!a.panel_pending());
    assert_eq!(a.doc().history.steps()[1].kind, KINEMATICS);

    // An edit is a draft until Apply.
    h.get_by_label("Driver sweep angle").set_value_accesskit(-22.0);
    settle(&mut h);
    assert!(app(&mut h).panel_pending());
    assert_eq!(steps(app(&mut h)), 2);
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(steps(a), 3);
    assert_eq!(a.doc().document["suspension_kinematics"]["end_angle_deg"], -22.0);
    let second = a.doc().document.clone();
    // Nothing left to apply: a second click adds no step.
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    assert_eq!(steps(app(&mut h)), 3);

    // ⌘Z and ⇧⌘Z walk one Apply at a time; the open window follows the saved study.
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().document["suspension_kinematics"], first);
    assert!(study_open(a));
    assert_eq!(a.panel().unwrap().study.as_ref().unwrap().saved, first);
    assert!(!a.panel_pending());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document, original);
    for _ in 0..2 {
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        settle(&mut h);
    }
    assert_eq!(app(&mut h).doc().document, second);
    assert_eq!(app(&mut h).doc().history.current(), 2);
}

fn sample(a: &BikeCraftApp) -> usize {
    a.panel().and_then(|p| p.study.as_ref()).map(|s| s.window.sample()).expect("study window")
}

/// #218: Apply keeps the travel sample the user scrubbed to.
#[test]
fn apply_keeps_the_selected_travel_sample() {
    let mut h = harness(english(), false);
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Slider, "Wheel travel").set_value_accesskit(68.6);
    settle(&mut h);
    let scrubbed = sample(app(&mut h));
    assert!(scrubbed > 0);
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(steps(a), 2);
    assert!(study_open(a));
    assert_eq!(sample(a), scrubbed, "the travel sample survives Apply");
}

/// #217: an attached study can be detached later, one undoable step; the
/// draft stays open as an unattached study.
#[test]
fn a_saved_study_can_be_detached_with_undo() {
    let mut h = harness(english(), false);
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    assert!(h.query_by_label("Detach from project").is_none(), "nothing to detach yet");
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    // An unrelated edit (Reach), then the window again.
    app(&mut h).close_panel();
    app(&mut h).open_command("primary");
    let reach = app(&mut h).field_text(&bikecraft_egui::app::PRIMARY[0]);
    let longer = format!("{:.1}", reach.parse::<f64>().unwrap() + 5.0);
    app(&mut h).panel_mut().unwrap().draft[0] = longer.clone();
    assert!(app(&mut h).apply_panel());
    app(&mut h).close_panel();
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    assert_eq!(steps(app(&mut h)), 3);
    h.get_by_role_and_label(egui::Role::Slider, "Wheel travel").set_value_accesskit(68.6);
    settle(&mut h);
    let scrubbed = sample(app(&mut h));
    assert!(scrubbed > 0);
    h.get_by_label("Detach from project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(steps(a), 4);
    assert!(a.doc().document.get("suspension_kinematics").is_none());
    assert_eq!(a.field_text(&bikecraft_egui::app::PRIMARY[0]), longer, "the unrelated edit stays");
    assert!(study_open(a));
    assert!(!a.panel_pending(), "the detached draft is not a pending edit");
    assert!(h.query_by_label("Detach from project").is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["suspension_kinematics"]["version"], 1);
    assert!(h.query_by_label("Detach from project").is_some());
    assert_eq!(sample(app(&mut h)), scrubbed, "undo keeps the travel sample");
}

#[test]
fn unapplied_edits_ask_before_the_window_closes() {
    let mut h = harness(english(), false);
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    h.get_by_label("Driver sweep angle").set_value_accesskit(-21.0);
    settle(&mut h);
    let revision = app(&mut h).doc().history.revision().to_owned();
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(study_open(app(&mut h)), "Cancel asks first");
    assert!(app(&mut h).pending_cmd.is_some());
    // Cancel in the question keeps the draft.
    h.get_all_by_label("Cancel").last().unwrap().click();
    settle(&mut h);
    assert!(app(&mut h).pending_cmd.is_none());
    assert!(app(&mut h).panel_pending(), "the draft is kept");
    // Esc inside the card asks too; Discard closes without an edit.
    h.get_by_role_and_label(egui::Role::Button, "Move panel").focus();
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).pending_cmd.is_some(), "Esc asks first");
    h.get_by_label("Discard").click();
    settle(&mut h);
    assert!(app(&mut h).panel().is_none());
    assert_eq!(app(&mut h).doc().history.revision(), revision);
    // Opening another command with edits asks, and Apply in the question attaches them.
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    h.get_by_label("Driver sweep angle").set_value_accesskit(-21.0);
    settle(&mut h);
    app(&mut h).open_command("primary");
    settle(&mut h);
    assert_eq!(app(&mut h).pending_cmd, Some("primary"));
    h.get_all_by_label("Apply").last().unwrap().click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().document["suspension_kinematics"]["end_angle_deg"], -21.0);
    assert_eq!(steps(a), 2);
    assert_eq!(a.panel().map(|p| p.cmd), Some("primary"));
}

#[test]
fn a_refused_apply_keeps_the_project_bytes_and_the_draft() {
    let mut h = harness(english(), false);
    // The core refuses a study on an applied special frame (no ordinary assembly).
    let configuration: Value = serde_json::from_str(
        &std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/bakfiets-long-john-study.json"))
            .unwrap(),
    )
    .unwrap();
    let a = app(&mut h);
    let document = a
        .engine
        .operation("project.special_frame.apply", json!({"family":"long_john", "variant":"diamond", "configuration":configuration}))
        .unwrap();
    assert!(a.load(document, None, "opened", true));
    a.open_command(KINEMATICS);
    settle(&mut h);
    let before = bytes(app(&mut h));
    let revision = app(&mut h).doc().history.revision().to_owned();
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(bytes(a), before, "a refused Apply leaves the project bytes unchanged");
    assert_eq!(a.doc().history.revision(), revision);
    assert_eq!(steps(a), 1);
    assert!(study_open(a), "the window stays open with its draft");
    assert!(a.panel().unwrap().study.as_ref().unwrap().window.pending_study().is_some(), "the draft is kept");
    assert!(h.query_by_label_contains("special frame").is_some(), "the core's reason shows in the window");
    // The direct call agrees and still does not touch the document.
    assert!(!app(&mut h).apply_kinematics());
    assert_eq!(bytes(app(&mut h)), before);
}

#[test]
fn save_and_reopen_keep_the_study() {
    let mut h = harness(english(), false);
    app(&mut h).open_command(KINEMATICS);
    settle(&mut h);
    h.get_by_label("Driver sweep angle").set_value_accesskit(-20.5);
    settle(&mut h);
    h.get_by_label("Apply to project").click();
    settle(&mut h);
    let study = app(&mut h).doc().document["suspension_kinematics"].clone();
    assert_eq!(study["end_angle_deg"], -20.5);

    // ⌘S through the shell while the window is open, to a project file.
    let dir = std::env::temp_dir().join(format!("bikecraft-k1p2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("study.bikecraft.json");
    app(&mut h).doc_mut().path = Some(path.clone());
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    settle(&mut h);
    assert!(study_open(app(&mut h)), "saving keeps the window open");
    assert!(!app(&mut h).doc().dirty(), "the save finished");
    let saved = std::fs::read(&path).unwrap();
    assert_eq!(saved, bytes(app(&mut h)));

    // Reopen in a fresh app: the study, its tree row and the window come back.
    let mut fresh = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(1.0)
        .with_max_steps(12)
        .build_ui_state(move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), english(), false)).ui(ui), None);
    fresh.step();
    let a = app(&mut fresh);
    let reopened = bikecraft_host::project::open(&saved, a.engine.resources()).unwrap();
    assert!(a.load(reopened, Some(path.clone()), "opened", true));
    assert_eq!(a.doc().document["suspension_kinematics"], study);
    settle(&mut fresh);
    // The Studies group is last in the tree: scroll it into view, then click.
    fresh.get_by_label("Suspension kinematics Single pivot").scroll_to_me();
    settle(&mut fresh);
    fresh.get_by_label("Suspension kinematics Single pivot").click();
    settle(&mut fresh);
    let a = app(&mut fresh);
    assert!(study_open(a), "the Studies tree row opens the study");
    let window = &a.panel().unwrap().study.as_ref().unwrap().window;
    assert!(!window.has_edits());
    assert!(window.pending_study().is_none(), "the saved study is already applied");
    assert_eq!(window_angle(a), -20.5);
    std::fs::remove_dir_all(dir).unwrap();
}

fn window_angle(a: &BikeCraftApp) -> f64 {
    a.panel().unwrap().study.as_ref().unwrap().saved["end_angle_deg"].as_f64().unwrap()
}

#[test]
fn the_study_needs_a_project_and_opens_as_a_non_modal_card() {
    let mut h = harness(english(), false);
    let ctx = h.ctx.clone();
    app(&mut h).run_command(KINEMATICS, &ctx);
    settle(&mut h);
    assert!(ctx.memory(|m| m.top_modal_layer().is_none()));
    let a = app(&mut h);
    assert!(study_open(a));
    assert_eq!(a.probe.layout.unwrap().params, a.probe.window);
    assert!(a.probe.window.is_some());
    a.close_doc(0);
    a.run_command(KINEMATICS, &ctx);
    assert!(a.panel().is_none() || !a.has_doc());
    a.run(Action::Home, &ctx);
}

#[test]
fn kinematics_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (name, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let mut h = harness(Settings { theme, lang: Lang::En, ..Settings::default() }, true);
        run_from_search(&mut h, "suspension");
        // Show a mid-travel pose of the Horst-type preset.
        h.get_all_by_label("Preset").find(|n| n.accesskit_node().role() != egui::accesskit::Role::Label).expect("preset box").click();
        settle(&mut h);
        h.get_by_label("Horst-type four-bar").click();
        settle(&mut h);
        h.get_by_role_and_label(egui::Role::Slider, "Wheel travel").set_value_accesskit(55.0);
        settle(&mut h);
        h.render().expect("render").save(format!("{dir}/kinematics-{name}.png")).unwrap();
    }
}
