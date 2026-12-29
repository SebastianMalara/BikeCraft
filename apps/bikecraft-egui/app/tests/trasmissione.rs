//! Studio drivetrain parity through the app's public panel entry points.

use bikecraft_core::drive_config::{Front, Level, Line, Rear, Tensioner};
use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::forms::trasmissione::configurator::DriveConfig;
use bikecraft_egui::forms::{self, Kind};
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

const GRAVEL: &str = include_str!("../../../../examples/gravel-drivetrain.json");
type State = Option<BikeCraftApp>;

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn harness() -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui),
        None,
    );
    h.step();
    load(app(&mut h));
    h
}

fn load(app: &mut BikeCraftApp) {
    assert!(app.load(serde_json::from_str(GRAVEL).unwrap(), None, "opened", true));
    app.tabs[0] = 3;
    app.doc_mut().views = [None; 2];
}

fn set(app: &mut BikeCraftApp, key: &str, value: &str) {
    let index = app.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("missing {key}"));
    app.panel_mut().unwrap().draft[index] = value.into();
}

fn assert_no_error(app: &BikeCraftApp) {
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
}

fn studio(app: &BikeCraftApp, op: &str, payload: Value) -> Value {
    let reply = bikecraft_core::execute(&json!({"contract_version":1,"operation":op,"payload":payload}), app.engine.resources());
    assert_eq!(reply["ok"], true, "{reply}");
    reply["result"].clone()
}

fn compare_edit(app: &mut BikeCraftApp, expected: &Value, edit: impl FnOnce(&mut BikeCraftApp)) {
    let before = bikecraft_host::project::save(&app.doc().document);
    let steps = app.doc().history.steps().len();
    edit(app);
    assert_no_error(app);
    assert_eq!(app.doc().history.steps().len(), steps + 1);
    let after = bikecraft_host::project::save(&app.doc().document);
    assert_eq!(&app.doc().document, expected);
    app.go_to(steps - 1);
    assert_eq!(bikecraft_host::project::save(&app.doc().document), before);
    app.go_to(steps);
    assert_eq!(bikecraft_host::project::save(&app.doc().document), after);
}

fn compare_geometry(app: &mut BikeCraftApp, changes: Value) {
    let expected = studio(
        app,
        "project.geometry",
        json!({
            "document":app.doc().document, "changes":{}, "wheel_changes":{},
            "drivetrain_changes":changes
        }),
    )["document"]
        .clone();
    compare_edit(app, &expected, |app| assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error));
}

fn observed_table(app: &BikeCraftApp) -> Vec<Vec<String>> {
    app.form()
        .unwrap()
        .fields
        .into_iter()
        .find_map(|f| match f.kind {
            Kind::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .unwrap()
}

#[test]
fn chainring_grid_matches_studio_and_changes_the_gear_table() {
    let mut h = harness();
    let app = app(&mut h);
    app.open_command("gear_table");
    let before = observed_table(app);
    app.open_command("chainrings");
    set(app, "teeth", "42");
    // drivetrain-grid-model.js: moveElement(gravel.drivetrain, "chainrings", 0, 42).
    let expected = studio(
        app,
        "assembly.drivetrain",
        json!({
            "document":app.doc().document,
            "changes":{"chainrings":[{"teeth":42,"chainline_mm":47.5,"thickness_mm":3},
                {"teeth":24,"chainline_mm":42.5,"thickness_mm":3}],"selected_chainring":0},
        }),
    )["document"]
        .clone();
    compare_edit(app, &expected, |app| assert!(app.apply_panel()));
    app.open_command("gear_table");
    assert_ne!(observed_table(app), before);
    let groups = forms::trasmissione::tree(app);
    assert_eq!(groups[0].rows.len(), 5);
    assert_eq!(groups[0].rows[0].cmd, "chainrings");
    assert_eq!(groups[0].rows[0].sel[1], ("row".into(), "0".into()));
}

fn cog_label(h: &mut Harness<'static, State>, count: u64) -> String {
    app(h).lang().f("driveGrid.cog.chip", &[("count", &count.to_string())])
}

fn settle_grid(h: &mut Harness<'static, State>) {
    h.run_steps(4);
}

/// Leave room for the full-width grid gestures. The card's default width
/// keeps the drawing visible, and the same grid scrolls at that width.
fn widen_grid(app: &mut BikeCraftApp) {
    let mut prefs = app.prefs();
    prefs.wide_card.size = Some([720.0, 740.0]);
    app.set_prefs(prefs);
}

fn pointer(h: &mut Harness<'static, State>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

fn drag_cog(h: &mut Harness<'static, State>, n: u64, delta: Vec2) {
    let label = cog_label(h, n);
    let at = h.get_by_label(&label).rect().center();
    let before = app(h).doc().history.revision().to_owned();
    h.event(Event::PointerMoved(at));
    h.step();
    pointer(h, at, true);
    for step in 1..=4 {
        h.event(Event::PointerMoved(at + delta * (step as f32 / 4.0)));
        h.step();
        assert_eq!(app(h).doc().history.revision(), before, "preview step {step}");
    }
    pointer(h, at + delta, false);
    settle_grid(h);
}

#[test]
fn grid_drags_move_and_remove_one_undo_step_each_with_studio_payloads() {
    let mut h = harness();
    app(&mut h).open_command("chainrings");
    widen_grid(app(&mut h));
    settle_grid(&mut h);
    let a = app(&mut h);
    let doc = a.doc().document.clone();
    let original = &doc["drivetrain"]["cassette"].as_array().unwrap();

    // Studio's moveElement(drive, "cassette", 4, 22): the active cog moves
    // past 21T and takes a new chainline between the 21T and 24T cogs.
    let mut moved = original.to_vec();
    moved.remove(4);
    moved.insert(5, json!({"teeth":22,"chainline_mm":36,"thickness_mm":2}));
    let expected = studio(
        a,
        "assembly.drivetrain",
        json!({
            "document":doc, "changes":{"cassette":moved, "selected_cog":5}
        }),
    )["document"]
        .clone();
    let steps = a.doc().history.steps().len();
    drag_cog(&mut h, 19, Vec2::new(72.0, 0.0));
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document, expected);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    a.go_to(steps - 1);
    assert_eq!(a.doc().document, doc);
    a.go_to(steps);
    assert_eq!(a.doc().document, expected);
    a.go_to(steps - 1);
    settle_grid(&mut h);

    // Studio's removeElement(drive, "cassette", 4) selects the next cog.
    let a = app(&mut h);
    let mut removed = original.to_vec();
    removed.remove(4);
    let expected = studio(
        a,
        "assembly.drivetrain",
        json!({
            "document":doc, "changes":{"cassette":removed, "selected_cog":4}
        }),
    )["document"]
        .clone();
    drag_cog(&mut h, 19, Vec2::new(0.0, 125.0));
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document, expected);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    a.go_to(steps - 1);
    assert_eq!(a.doc().document, doc);
    a.go_to(steps);
    assert_eq!(a.doc().document, expected);
}

#[test]
fn grid_keyboard_move_and_remove_keep_focus_and_announce() {
    let mut h = harness();
    app(&mut h).open_command("chainrings");
    widen_grid(app(&mut h));
    settle_grid(&mut h);
    let label = cog_label(&mut h, 19);
    h.get_by_label(&label).focus();
    h.step();
    h.key_press(Key::ArrowRight);
    settle_grid(&mut h);
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document["drivetrain"]["cassette"][4]["teeth"], 20);
    assert_eq!(a.doc().history.steps().len(), 2);
    let moved = a.lang().f("driveGrid.cog.moved", &[("from", "19"), ("count", "20")]);
    assert!(h.query_all_by_label(&moved).next().is_some());
    h.key_press(Key::Delete);
    settle_grid(&mut h);
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document["drivetrain"]["cassette"][4]["teeth"], 21);
    assert_eq!(a.doc().history.steps().len(), 3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle_grid(&mut h);
    assert_eq!(app(&mut h).doc().document["drivetrain"]["cassette"][4]["teeth"], 20);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    settle_grid(&mut h);
    assert_eq!(app(&mut h).doc().document["drivetrain"]["cassette"][4]["teeth"], 19);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    settle_grid(&mut h);
    assert_eq!(app(&mut h).doc().document["drivetrain"]["cassette"][4]["teeth"], 20);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    settle_grid(&mut h);
    assert_eq!(app(&mut h).doc().document["drivetrain"]["cassette"][4]["teeth"], 21);
}

#[test]
fn grid_add_uses_nearest_free_tooth_and_presets_stay_editable() {
    let mut h = harness();
    app(&mut h).open_command("chainrings");
    widen_grid(app(&mut h));
    settle_grid(&mut h);
    let before = app(&mut h).doc().document.clone();
    let lang = app(&mut h).lang();
    let source = format!("+ {}", lang.t("driveGrid.cog.source"));
    h.get_by_label(&source).click();
    settle_grid(&mut h);
    assert_eq!(app(&mut h).doc().history.steps().len(), 1);
    let free = lang.f("driveGrid.free", &[("count", "12")]);
    assert!(h.query_all_by_label(&free).next().is_some(), "11 teeth is occupied, so 12 is offered");
    h.get_by_label(lang.t("driveGrid.place")).click();
    settle_grid(&mut h);
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document["drivetrain"]["cassette"][1]["teeth"], 12);
    assert_eq!(a.doc().history.steps().len(), 2);

    h.get_by_label(lang.t("driveGrid.ring.presets")).click();
    settle_grid(&mut h);
    h.get_by_label(lang.t("driveGrid.ring.preset.road2x")).click();
    settle_grid(&mut h);
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document["drivetrain"]["chainrings"][0]["teeth"], 50);
    assert_eq!(a.doc().document["drivetrain"]["chainrings"][1]["teeth"], 34);
    assert_eq!(a.doc().history.steps().len(), 3);
    let before_active = a.doc().document.clone();
    let label = lang.f("driveGrid.ring.chip", &[("count", "34")]);
    h.get_by_label(&label).click();
    settle_grid(&mut h);
    let a = app(&mut h);
    assert_no_error(a);
    assert_eq!(a.doc().document["drivetrain"]["selected_chainring"], 1);
    assert_eq!(a.doc().history.steps().len(), 4);
    let after = a.doc().document.clone();
    a.go_to(2);
    assert_eq!(a.doc().document, before_active);
    a.go_to(0);
    assert_eq!(a.doc().document, before);
    a.go_to(3);
    assert_eq!(a.doc().document, after);
}

#[test]
fn grid_works_on_every_openable_example_with_drivetrain() {
    let mut h = harness();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    let mut count = 0;
    for entry in path.read_dir().unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let doc = serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap();
        let a = app(&mut h);
        if !doc["drivetrain"].is_object() || !a.load(doc, None, "opened", true) {
            continue;
        }
        count += 1;
        a.open_command("chainrings");
        widen_grid(a);
        let d = a.doc();
        let part = &d.document["drivetrain"];
        let active = part["selected_cog"].as_u64().unwrap() as usize;
        let n = part["cassette"][active]["teeth"].as_u64().unwrap();
        let steps = d.history.steps().len();
        let target = (n + 1..=100).find(|n| !part["cassette"].as_array().unwrap().iter().any(|r| r["teeth"] == *n)).unwrap();
        settle_grid(&mut h);
        let ring = app(&mut h).lang().t("driveGrid.ring.title");
        assert!(h.query_all_by_label(ring).next().is_some(), "{path:?}");
        drag_cog(&mut h, n, Vec2::new((target - n) as f32 * 24.0, 0.0));
        let a = app(&mut h);
        assert_no_error(a);
        assert_eq!(a.doc().history.steps().len(), steps + 1, "{path:?}");
        assert!(a.doc().document["drivetrain"]["cassette"].as_array().unwrap().iter().any(|r| r["teeth"] == target), "{path:?}");
        a.go_to(steps - 1);
        a.close_panel();
        a.close_doc(a.active);
    }
    assert_eq!(count, 3);
}

#[test]
fn dimensions_match_studio_for_cranks_pedals_chainline_chain_and_derailleurs() {
    let mut h = harness();
    let app = app(&mut h);
    app.open_command("cranks");
    set(app, "cadence_rpm", "100");
    compare_geometry(app, json!({"cadence_rpm":100}));

    app.open_command("pedals");
    set(app, "pedal_width_mm", "105");
    compare_geometry(app, json!({"pedal_width_mm":105}));

    app.open_command("chainline");
    let shown = app.form().unwrap().field("chainrings").unwrap().value.clone();
    let expected = app.doc().drawing.scene["drivetrain"]["metrics"]["front_chainline_selected_mm"].as_f64().unwrap();
    assert_eq!(forms::parse(app.settings.units, forms::Unit::Mm, &shown), Some(expected));
    let mut rings = app.doc().drawing.scene["drivetrain"]["parameters"]["chainrings"].clone();
    rings[0]["chainline_mm"] = json!(48);
    set(app, "chainrings", "48");
    compare_geometry(app, json!({"chainrings":rings}));

    app.open_command("chain");
    set(app, "extra_pairs", "2");
    let mut sizing = app.doc().drawing.scene["drivetrain"]["parameters"]["sizing"].clone();
    if sizing.is_null() {
        sizing = json!({"mode":"derailleur","belt_pitch_mm":11,"belt_teeth":[]});
    }
    sizing["extra_pairs"] = json!(2);
    compare_geometry(app, json!({"sizing":sizing}));

    app.open_command("derailleurs");
    app.form_select("side", "rear_derailleur".into());
    set(app, "family", "study");
    set(app, "pitch_gap_mm", "9");
    compare_geometry(
        app,
        json!({"rear_derailleur":{"pitch_gap_mm":9,"cage_length_mm":75,"cage_angle_deg":35,
        "guide_angle_deg":20,"guide_teeth":11,"tension_teeth":11}}),
    );
}

#[test]
fn core_errors_leave_the_document_and_history_unchanged() {
    let mut h = harness();
    let app = app(&mut h);
    app.open_command("cranks");
    set(app, "crank_length_mm", "-10");
    let before = app.doc().document.clone();
    let steps = app.doc().history.steps().len();
    assert!(!app.apply_panel());
    assert!(app.panel().unwrap().error.as_ref().is_some_and(|s| !s.is_empty()));
    assert_eq!(app.doc().document, before);
    assert_eq!(app.doc().history.steps().len(), steps);
}

#[test]
fn compatibility_displays_known_catalog_mismatches() {
    let mut h = harness();
    let app = app(&mut h);
    let bad = incompatible(app);
    assert!(app.load(bad, None, "opened", true));
    app.open_command("drive_compat");
    let error = app.lang().t("driveWizard.verdict.error");
    let table = observed_table(app);
    assert!(table.iter().any(|r| r[0] == app.lang().t("driveWizard.mount") && r[1] == error), "{table:?}");
}

fn incompatible(app: &BikeCraftApp) -> Value {
    let mut bad = studio(
        app,
        "component.catalog_apply",
        json!({"document":app.doc().document,
        "slot":"rear_derailleur","snapshot":{"id":"shimano-rd-r9250"}}),
    )["document"]
        .clone();
    bad["drivetrain"]["catalog"]["rear_derailleur_mount"] = json!("full_mount_udh");
    bad
}

#[test]
fn lab_shows_v16_numbers_and_saves_overrides_as_one_edit() {
    let mut h = harness();
    let app = app(&mut h);
    let report = studio(app, "drivetrain.lab.analyze", json!({"document":app.doc().document}));
    app.open_command("drive_lab");
    assert!(app.form().unwrap().window);
    app.form_instant("view", "results");
    let table = observed_table(app);
    assert_eq!(table.len(), 11);
    for (number, row) in table.iter().enumerate() {
        let expected = report["rows"][number]["target_mm"].as_f64().unwrap();
        assert_eq!(row[1], app.lang().number(expected, 2));
    }
    app.form_instant("view", "overrides");
    set(app, "note", "Measured from the cable datum");
    let mut study = report["study"].clone();
    study["overrides"]["note"] = json!("Measured from the cable datum");
    let expected = studio(app, "project.drivetrain_lab.save", json!({"document":app.doc().document,"study":study}))["document"].clone();
    compare_edit(app, &expected, |app| app.form_action("save"));
    app.form_instant("view", "overrides");
    set(app, "alignment_gear", "12");
    let before = app.doc().document.clone();
    app.form_action("save");
    assert!(app.panel().unwrap().error.is_some());
    assert_eq!(app.doc().document, before);
}

#[test]
fn p3_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let settings = Settings { theme, ..Settings::default() };
        let mut h =
            Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12).wgpu().build_ui_state(
                move |ui, app: &mut State| {
                    app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
                },
                None,
            );
        h.step();
        load(app(&mut h));
        let a = app(&mut h);
        let bad = incompatible(a);
        assert!(a.load(bad, None, "opened", true));
        a.doc_mut().views = [None; 2];
        let mut shots = Vec::new();
        for panel in forms::trasmissione::PANELS {
            let cmd = panel.cmd;
            let a = app(&mut h);
            a.open_command(cmd);
            if cmd == "drive_lab" {
                a.form_instant("view", "results");
            }
            for _ in 0..6 {
                h.step();
            }
            shots.push((format!("{dir}/{cmd}-{name}.png"), h.render().expect("render")));
        }
        for (path, image) in shots {
            image.save(path).unwrap();
        }
    }
}

#[test]
fn lab_reproduces_the_core_on_every_openable_example() {
    let mut h = harness();
    let app = app(&mut h);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    let mut count = 0;
    for entry in path.read_dir().unwrap().flatten() {
        if entry.path().extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let doc = serde_json::from_slice::<Value>(&std::fs::read(entry.path()).unwrap()).unwrap();
        if !app.load(doc, None, "opened", true) {
            continue;
        }
        count += 1;
        app.open_command("drive_lab");
        app.form_instant("view", "results");
        assert_no_error(app);
        let report = studio(app, "drivetrain.lab.analyze", json!({"document":app.doc().document}));
        let table = observed_table(app);
        assert_eq!(table.len(), report["rows"].as_array().unwrap().len());
        for (i, row) in table.iter().enumerate() {
            assert_eq!(row[1], app.lang().number(report["rows"][i]["target_mm"].as_f64().unwrap(), 2));
        }
        app.close_panel();
        app.close_doc(app.active);
    }
    assert!(count >= 20, "Only {count} examples opened");
}

/// The lab's Open button goes through the panel file hook (native dialog or the
/// browser's file chooser), and the results show Studio's cable plot next to the
/// tables: the target as is, take-up and release moved by the offset.
#[test]
fn lab_imports_through_the_file_hook_and_plots_cable_positions() {
    use bikecraft_egui::io::Msg;
    let mut h = harness();
    let a = app(&mut h);
    let report = studio(a, "drivetrain.lab.analyze", json!({"document":a.doc().document}));
    a.open_command("drive_lab");
    a.form_instant("view", "files");
    let form = a.form().unwrap();
    assert!(form.field("import_file").is_some(), "Open is offered on every platform");
    assert!(form.field("portable_json").is_none(), "no pasted JSON any more");

    // A study file arrives for the Open button: the lab shows it, the project is untouched.
    let mut study = report["study"].clone();
    study["overrides"]["note"] = json!("Imported");
    let before = (a.doc().document.clone(), a.doc().history.steps().len());
    let bytes = serde_json::to_vec(&json!({"study": study})).unwrap();
    let purpose = a.panel_file_purpose("import_file");
    a.tx.send(Msg::Opened { purpose, label: "lab.json".into(), path: None, bytes }).unwrap();
    for _ in 0..4 {
        h.step();
    }
    let a = app(&mut h);
    assert_no_error(a);
    let held: Value = serde_json::from_str(&a.panel().unwrap().sel["study"]).unwrap();
    assert_eq!(held["overrides"]["note"], "Imported");
    assert_eq!((a.doc().document.clone(), a.doc().history.steps().len()), before);
    let bad = b"{\"format\":\"other\"}".to_vec();
    let purpose = a.panel_file_purpose("import_file");
    a.tx.send(Msg::Opened { purpose, label: "x.json".into(), path: None, bytes: bad }).unwrap();
    for _ in 0..4 {
        h.step();
    }
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(a.lang().t("drivetrainLab.fileError")));

    a.panel_mut().unwrap().sel.remove("study");
    a.form_instant("view", "results");
    let form = a.form().unwrap();
    let Kind::Plot { series, .. } = &form.field("cable_plot").expect("cable plot").kind else { panic!("plot") };
    let rows = report["rows"].as_array().unwrap();
    let offset = report["offset_mm"].as_f64().unwrap();
    // Studio's lines: the target as is, the measured ones moved by the offset, nulls skipped.
    let expected: Vec<Vec<f64>> = [("target_mm", 0.0), ("take_up_mm", offset), ("release_mm", offset), ("detent_mm", offset)]
        .iter()
        .map(|(key, shift)| rows.iter().filter_map(|r| r[*key].as_f64().map(|v| v + shift)).collect::<Vec<_>>())
        .filter(|line| !line.is_empty())
        .collect();
    let drawn: Vec<Vec<f64>> = series.iter().map(|line| line.points.iter().map(|p| p[1]).collect()).collect();
    assert!(!drawn.is_empty() && drawn[0].len() == rows.len(), "the target line has every gear");
    assert_eq!(drawn, expected);
    assert_eq!(observed_table(a).len(), rows.len(), "the tables stay");
}

#[test]
fn empty_chainrings_points_to_the_setup_button() {
    let mut h = harness();
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("chainrings");
    let form = a.form().unwrap();
    let setup = form.field("attach").unwrap();
    assert!(form.notes.iter().any(|note| note.contains(&setup.label)));
    a.form_action("attach");
    assert_eq!(a.panel().unwrap().cmd, "drive_wizard");
}

// ----- drivetrain configurator ------------------------------------------------

fn configurator(app: &mut BikeCraftApp) -> &mut DriveConfig {
    if app.panel().is_none_or(|p| p.cmd != "drive_wizard") {
        app.open_command("drive_wizard");
    }
    app.panel_mut().and_then(|p| p.drive.as_deref_mut()).expect("configurator open")
}

fn keys(c: &DriveConfig) -> Vec<&'static str> {
    c.findings().into_iter().map(|f| f.key).collect()
}

/// Apply through the panel: one undo step, the window closes, undo restores.
fn apply_once(app: &mut BikeCraftApp) {
    let before = app.doc().document.clone();
    let steps = app.doc().history.steps().len();
    assert!(app.apply_panel(), "{:?}", app.panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()));
    assert!(app.panel().is_none(), "Apply closes the window");
    assert_eq!(app.doc().history.steps().len(), steps + 1, "one undo step");
    let after = app.doc().document.clone();
    app.go_to(steps - 1);
    assert_eq!(app.doc().document, before);
    app.go_to(steps);
    assert_eq!(app.doc().document, after);
}

fn side_svg(app: &BikeCraftApp) -> String {
    let preview =
        bikecraft_presentation::preview_in_language(&app.doc().document, "side", app.engine.resources(), Some(&json!("en")), None)
            .expect("side view");
    preview["svg"].as_str().unwrap().to_string()
}

/// UXA-6: on a project with no drivetrain, Apply on the untouched proposal adds it.
#[test]
fn apply_on_the_untouched_proposal_adds_the_drivetrain() {
    let mut h = harness();
    let a = app(&mut h);
    a.new_from_starter("road");
    assert!(!a.doc().document["drivetrain"].is_object(), "the starter has no drivetrain");
    let steps = a.doc().history.steps().len();
    assert!(!configurator(a).has_edits());
    assert!(a.apply_panel(), "{:?}", a.panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()));
    assert!(a.panel().is_none(), "Apply closes the window");
    assert!(a.doc().document["drivetrain"].is_object(), "the drivetrain was added");
    assert_eq!(a.doc().history.steps().len(), steps + 1, "one undo step");
}

/// Untouched Apply on a project that already has a drivetrain writes nothing.
#[test]
fn apply_on_an_unchanged_existing_drivetrain_writes_nothing() {
    let mut h = harness();
    let a = app(&mut h);
    assert!(a.doc().document["drivetrain"].is_object());
    let steps = a.doc().history.steps().len();
    assert!(!configurator(a).has_edits());
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps, "no empty undo step");
}

#[test]
fn configurator_opens_whole_at_1280_by_720_with_a_single_apply() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui),
        None,
    );
    h.step();
    load(app(&mut h));
    app(&mut h).open_command("drive_wizard");
    for _ in 0..4 {
        h.step();
    }
    let window = app(&mut h).probe.window.expect("window drawn");
    let screen = egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
    assert!(screen.contains_rect(window), "{window:?} inside {screen:?}");
    let apply = app(&mut h).lang().t("apply").to_string();
    let done = app(&mut h).lang().t("done").to_string();
    assert_eq!(h.query_all_by_label(&apply).count(), 0, "an untouched plan has no edit to apply");
    // Done closes without writing an unchanged configuration.
    let steps = app(&mut h).doc().history.steps().len();
    assert!(!configurator(app(&mut h)).has_edits());
    h.get_by_label(&done).click();
    for _ in 0..3 {
        h.step();
    }
    assert!(app(&mut h).panel().is_none());
    assert_eq!(app(&mut h).doc().history.steps().len(), steps);
}

#[test]
fn configurator_cancel_discards_the_draft() {
    let mut h = harness();
    let before = app(&mut h).doc().document.clone();
    let steps = app(&mut h).doc().history.steps().len();
    let c = configurator(app(&mut h));
    c.set_ring_count(3);
    assert!(c.has_edits());
    for _ in 0..3 {
        h.step();
    }
    let cancel = app(&mut h).lang().t("cancel").to_string();
    h.get_by_label(&cancel).click();
    for _ in 0..3 {
        h.step();
    }
    assert!(app(&mut h).panel().is_none());
    assert_eq!(app(&mut h).doc().document, before);
    assert_eq!(app(&mut h).doc().history.steps().len(), steps);
}

#[test]
fn configurator_escape_closes_an_open_list_first_and_keeps_the_draft() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false)).ui(ui),
        None,
    );
    h.step();
    load(app(&mut h));
    let before = app(&mut h).doc().document.clone();
    let c = configurator(app(&mut h));
    c.set_ring_count(3);
    for _ in 0..4 {
        h.step();
    }
    // Open one of the window's parts lists.
    let window = app(&mut h).probe.window.expect("window drawn");
    let list =
        h.query_all_by_role(egui::accesskit::Role::ComboBox).find(|n| window.contains_rect(n.rect())).expect("a parts list in the window");
    list.click();
    for _ in 0..3 {
        h.step();
    }
    assert!(egui::Popup::is_any_open(&h.ctx), "the list is open");
    // Esc closes only the list: the window and its draft stay.
    let escape = |pressed| Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    h.event(escape(true));
    for _ in 0..3 {
        h.step();
    }
    assert!(!egui::Popup::is_any_open(&h.ctx), "Esc closes the list");
    let c = app(&mut h).panel_mut().and_then(|p| p.drive.as_deref()).expect("the window stays open");
    assert!(c.has_edits(), "the draft survives");
    assert_eq!(c.state.plan.rings.len(), 3);
    h.event(escape(true));
    for _ in 0..3 {
        h.step();
    }
    assert!(app(&mut h).panel().is_some(), "a held Escape cannot close the parent");
    h.event(escape(false));
    // A new press with no list open asks whether to keep the draft.
    h.key_press(Key::Escape);
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(app(&mut h).pending_cmd, Some("dismiss"));
    app(&mut h).answer_pending(Some(false));
    assert!(app(&mut h).panel().is_none());
    assert_eq!(app(&mut h).doc().document, before);
}

#[test]
fn configurator_derailleur_flow_applies_once() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    c.set_line(Line::Chain);
    c.set_front(Front::Rings);
    c.set_rear(Rear::Cassette);
    c.set_ring_count(2);
    c.set_speeds(12);
    c.pick("freehub", "xdr");
    // Every list follows the earlier choices: 12 speeds on an XDR body.
    let cassettes = c.cassettes();
    assert!(!cassettes.is_empty());
    for cassette in &cassettes {
        assert_eq!(cassette["parameters"]["cassette_teeth"].as_array().unwrap().len(), 12, "{}", cassette["id"]);
    }
    let first = bikecraft_egui::forms::trasmissione::configurator::snapshot_key(&cassettes[0]);
    c.pick("cassette", &first);
    assert_eq!(c.state.plan.cogs.len(), 12);
    let rd = c.rear_derailleurs();
    assert!(!rd.is_empty() && rd.len() < 40, "{} rear derailleurs", rd.len());
    let rd = rd[0]["id"].as_str().unwrap().to_string();
    c.pick("rear_derailleur", &rd);
    assert!(c.fits(), "{:?}", keys(c));
    let (rings, cogs) = (c.state.plan.rings.clone(), c.state.plan.cogs.clone());
    apply_once(app);
    let drive = &app.doc().document["drivetrain"];
    let teeth = |key: &str| drive[key].as_array().unwrap().iter().map(|r| r["teeth"].as_u64().unwrap() as u32).collect::<Vec<_>>();
    assert_eq!(teeth("chainrings"), rings);
    assert_eq!(teeth("cassette"), cogs);
    assert_eq!(drive["catalog"]["rear_derailleur_id"], rd.as_str());
    assert_eq!(drive["catalog"]["frame_fit"]["rear_sprocket_interface"], "xdr");
}

#[test]
fn configurator_gain_ratio_follows_the_draft_crank_in_both_tables() {
    use bikecraft_core::drive_config::Scale;
    let mut h = harness();
    let crank_before = app(&mut h).doc().document["drivetrain"]["crank_length_mm"].clone();
    let c = configurator(app(&mut h));
    // 700x25: 672 mm outer diameter, radius 336 mm; 170 mm cranks, 50x25.
    c.wheel_mm = 672.0;
    c.state.crank_length = 170.0;
    c.set_front(Front::Rings);
    c.set_rear(Rear::Cassette);
    c.set_ring_count(1);
    assert!(c.set_teeth(true, "50"));
    assert!(c.set_teeth(false, "11 13 15 17 19 21 23 25"));
    c.scale = Scale::GainRatio;
    let table = c.table();
    let g = table.rows[0].gears.iter().find(|g| g.cog == 25).copied().expect("50x25");
    let gain = c.value(g.ratio, Scale::GainRatio);
    assert!((gain - 3.953).abs() < 1e-3, "{gain}");
    for _ in 0..3 {
        h.step();
    }
    // Plain cassette matrix: a Gain column per ring with the value.
    let lang = app(&mut h).lang();
    let head = lang.t("driveConfig.col.gain").to_string();
    assert_eq!(h.query_all_by_label(&head).count(), 1, "one Gain column for one ring");
    assert!(h.query_by_label(&lang.number(gain, 2)).is_some(), "50x25 gain ratio shown");
    assert!(h.query_by_label(lang.t("driveConfig.scale.gain")).is_some(), "scale choice");
    // The hover help explains the crank effect and credits Sheldon Brown.
    use bikecraft_egui::i18n::Lang;
    assert!(Lang::En.t("driveConfig.gainHelp").ends_with("Gain ratio after Sheldon Brown (sheldonbrown.com/gain.html)"));
    assert!(Lang::En.t("driveConfig.gainHelp").contains("A longer crank lowers the gain ratio"));
    for l in Lang::ALL {
        let help = l.t("driveConfig.gainHelp");
        assert!(help.contains("Sheldon Brown") && help.contains("sheldonbrown.com/gain.html"), "{l:?}");
    }
    // A longer crank before Apply lowers it, and the table follows the draft.
    let c = configurator(app(&mut h));
    let mut last = f64::INFINITY;
    for crank in [165.0, 170.0, 175.0] {
        c.state.crank_length = crank;
        let v = c.value(g.ratio, Scale::GainRatio);
        assert!(v < last, "{crank} mm: {v} not below {last}");
        last = v;
    }
    for _ in 0..3 {
        h.step();
    }
    let at_175 = lang.number(336.0 / 175.0 * 2.0, 2);
    assert!(h.query_by_label(&at_175).is_some(), "table shows the 175 mm draft: {at_175}");
    assert_eq!(app(&mut h).doc().document["drivetrain"]["crank_length_mm"], crank_before, "draft only until Apply");
    // Multi-stage table: two-speed bottom bracket in front, one row per gear.
    let c = configurator(app(&mut h));
    c.state.crank_length = 170.0;
    c.set_front(Front::TwoSpeed);
    assert_eq!(c.state.plan.front, Front::TwoSpeed);
    let table = c.table();
    let top = table.rows.iter().flat_map(|r| r.gears.iter()).map(|g| g.ratio).fold(0.0, f64::max);
    for _ in 0..3 {
        h.step();
    }
    let shown = lang.number(336.0 / 170.0 * top, 2);
    assert_eq!(h.query_all_by_label(&head).count(), 1, "one Gain column in the gear list");
    assert!(h.query_by_label(&shown).is_some(), "combined two-stage gain {shown}");
}

#[test]
fn configurator_mixes_a_hub_with_two_chainrings_on_a_chain_only() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    // Chain: every rear stage, and a hub keeps two chainrings.
    assert_eq!(bikecraft_core::drive_config::rear_choices(Front::Rings, Line::Chain).len(), 4);
    c.set_rear(Rear::Hub);
    c.pick("rear_product", "shimano-sg-s7001-11");
    c.set_ring_count(2);
    assert_eq!(c.state.plan.rings.len(), 2);
    assert_eq!(c.state.plan.cogs.len(), 1);
    let findings = c.findings();
    assert!(
        findings.iter().any(|f| f.key == "driveConfig.rule.frontUnknown" && f.level == Level::Warn && f.source.is_some()),
        "{findings:?}"
    );
    assert!(c.fits(), "{:?}", keys(c));
    // Four gear rows of 11: two rings times the hub.
    let table = c.table();
    assert_eq!(table.rows.len(), 2);
    assert!(table.rows.iter().all(|r| r.gears.len() == 11));
    apply_once(app);
    let drive = &app.doc().document["drivetrain"];
    assert_eq!(drive["catalog"]["internal_drive"]["id"], "shimano-sg-s7001-11");
    assert_eq!(drive["chainrings"].as_array().unwrap().len(), 2);
    // The core takes the hub with two chainrings and one sprocket.
    let checks = &app.doc().drawing.scene["drivetrain"]["catalog"]["internal_drive"]["checks"];
    assert_eq!(checks["external_sprockets"]["status"], "compatible", "{checks}");
    // Belt: one ring, single cog or hub only.
    let c = configurator(app);
    c.set_line(Line::Belt);
    assert_eq!(c.state.plan.rings.len(), 1);
    assert_eq!(bikecraft_core::drive_config::rear_choices(Front::Rings, Line::Belt), [Rear::Cog, Rear::Hub]);
    assert_eq!(c.state.plan.rear, Rear::Hub);
    c.set_front(Front::TwoSpeed);
    assert_eq!(c.state.plan.front, Front::Rings, "no two-speed bottom bracket with a belt");
    // Gearbox: one rear sprocket.
    c.set_line(Line::Chain);
    c.set_front(Front::Gearbox);
    assert_eq!(c.state.plan.rear, Rear::Cog);
    c.set_rear(Rear::Cassette);
    assert_eq!(c.state.plan.rear, Rear::Cog);
    // Two-speed bottom bracket with a cassette, Classified hub with its cassette.
    c.set_front(Front::TwoSpeed);
    c.set_rear(Rear::Cassette);
    assert_eq!(c.state.plan.rear, Rear::Cassette);
    c.set_front(Front::Rings);
    c.set_rear(Rear::HubCassette);
    c.pick("rear_product", "classified-powershift-hub-142-cd27");
    assert!(c.cassettes().iter().all(|s| s["brand"] == "Classified"), "Classified cassettes only");
}

#[test]
fn configurator_freehub_body_filters_cassettes_and_blocks_a_mismatch() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    c.set_rear(Rear::Cassette);
    c.set_speeds(12);
    let all = c.cassettes().len();
    c.pick("freehub", "microspline");
    let micro = c.cassettes();
    assert!(!micro.is_empty() && micro.len() < all, "{} of {all}", micro.len());
    for s in &micro {
        let text = bikecraft_egui::forms::trasmissione::configurator::cassette_freehub(s);
        let bodies = bikecraft_core::drive_config::body_ids(&text);
        assert!(
            bodies.is_empty()
                || bikecraft_core::drive_config::body_fit("microspline", &bodies) != bikecraft_core::drive_config::BodyFit::Mismatch,
            "{text}"
        );
    }
    // A cassette for another body: blocked with the fix, Apply refused, nothing written.
    let xdr = all_cassettes_for(c, "SRAM XDR");
    c.state.cassette = xdr;
    let findings = c.findings();
    let mismatch = findings.iter().find(|f| f.key == "driveConfig.rule.freehubMismatch").expect("mismatch");
    assert_eq!(mismatch.level, Level::Block);
    assert!(mismatch.args.iter().any(|(k, v)| *k == "needs" && v.contains("XDR")), "{mismatch:?}");
    assert!(!c.fits());
    let steps = app.doc().history.steps().len();
    assert!(!app.apply_panel());
    assert!(app.panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).is_some());
    assert_eq!(app.doc().history.steps().len(), steps);
}

#[test]
fn configurator_warns_when_the_cassette_body_is_unknown() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    c.set_rear(Rear::Cassette);
    c.set_speeds(8);
    // A record that names no freehub body: a visible warning, not a silent pass.
    c.state.cassette = c
        .cassettes()
        .into_iter()
        .find(|s| bikecraft_egui::forms::trasmissione::configurator::cassette_freehub(s).is_empty())
        .map(|s| bikecraft_egui::forms::trasmissione::configurator::snapshot_key(&s))
        .expect("an 8-speed cassette with no body");
    for body in ["", "hg"] {
        c.state.freehub = body.to_string();
        let unknown = c.findings().into_iter().find(|f| f.key == "driveConfig.rule.freehubUnknown").expect("warning");
        assert_eq!(unknown.level, Level::Warn, "{body:?}");
    }
    // The Campagnolo 10-12-speed sets now name the classic body: they fit it,
    // and an N3W body takes them with its ring.
    c.state.freehub.clear();
    c.set_speeds(12);
    c.state.cassette = all_cassettes_for(c, "Campagnolo classic");
    c.state.freehub = "campagnolo_fw".into();
    assert!(!keys(c).iter().any(|k| k.starts_with("driveConfig.rule.freehub")), "{:?}", keys(c));
    c.state.freehub = "campagnolo_n3w".into();
    assert!(keys(c).contains(&"driveConfig.rule.freehubSpacer"), "{:?}", keys(c));
}

fn all_cassettes_for(c: &mut DriveConfig, freehub: &str) -> String {
    let body = c.state.freehub.clone();
    c.state.freehub.clear();
    let found = c
        .cassettes()
        .into_iter()
        .find(|s| bikecraft_egui::forms::trasmissione::configurator::cassette_freehub(s) == freehub)
        .map(|s| bikecraft_egui::forms::trasmissione::configurator::snapshot_key(&s))
        .expect("cassette for the body");
    c.state.freehub = body;
    found
}

#[test]
fn configurator_belt_and_hub_flow_sizes_the_belt_and_draws_a_loop() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    c.set_line(Line::Belt);
    c.set_rear(Rear::Hub);
    c.pick("rear_product", "shimano-sg-s7001-11");
    c.pick("belt_line", "CDX");
    c.set_tensioner(Tensioner::SlidingDropout);
    assert!(keys(c).contains(&"driveConfig.rule.beltSplit"));
    c.state.split = true;
    let fits = c.belt_fits();
    assert!(!fits.is_empty());
    // The chosen belt is one that fits this frame's centre distance.
    let chosen = fits.iter().find(|b| b.id == c.state.belt).expect("a belt is chosen");
    assert_eq!(chosen.fits, Some(true), "{chosen:?} at {} mm", c.centre_mm);
    assert!(c.fits(), "{:?}", keys(c));
    apply_once(app);
    let drive = app.doc().document["drivetrain"].clone();
    assert_eq!(drive["sizing"]["mode"], "belt");
    assert_eq!(drive["sizing"]["gates"]["product_line"], "CDX");
    assert_eq!(drive["sizing"]["gates"]["tensioner_kind"], "sliding_dropout");
    assert_eq!(drive["sizing"]["gates"]["frame_opening"], "frame_split");
    assert!(drive["sizing"]["gates"]["belt_part_number"].is_string());
    assert_eq!(drive["chainrings"].as_array().unwrap().len(), 1);
    assert_eq!(drive["cassette"].as_array().unwrap().len(), 1);
    assert_eq!(drive["chainrings"][0]["chainline_mm"], drive["cassette"][0]["chainline_mm"]);
    assert_eq!(drive["catalog"]["internal_drive"]["id"], "shimano-sg-s7001-11");
    assert_eq!(drive["catalog"]["frame_fit"]["drive_line"], "belt");
    assert!(drive["rear_derailleur"].is_null() && drive["front_derailleur"].is_null());
    // Drawn as a closed loop between the sprockets, outlined like the chain.
    let svg = side_svg(app);
    let at = svg.find(r#"data-drivetrain="belt" data-drivetrain-part="chain_route"><polygon"#).expect("belt loop in the side view");
    let loop_markup = &svg[at..at + svg[at..].find("</g>").unwrap()];
    assert!(loop_markup.contains(r##"stroke="#71522e""##) && !loop_markup.contains("dasharray"), "{loop_markup}");
    let points = loop_markup.split("points=\"").nth(1).unwrap().split('"').next().unwrap();
    let xs: Vec<f64> = points.split(' ').map(|p| p.split(',').next().unwrap().parse().unwrap()).collect();
    let (min, max) = xs.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    // It spans the chainstay: from behind the rear axle to just ahead of the bottom bracket.
    let ring_radius = 11.0 * f64::from(drive["chainrings"][0]["teeth"].as_u64().unwrap() as u32) / (2.0 * std::f64::consts::PI);
    assert!(max <= ring_radius * 1.05 + 1.0, "loop ends at the front sprocket, not past the BB: {max}");
    assert!(min < -300.0, "loop reaches the rear sprocket: {min}");
    app.open_command("chain");
    let form = app.form().unwrap();
    assert_eq!(form.diagram, Some("chain"));
    for (key, letter) in [("belt_pitch_mm", 'C'), ("belt_teeth", 'D')] {
        let field = form.field(key).unwrap();
        assert_eq!(field.letter, Some(letter));
        assert!(!field.enabled);
    }
}

// ----- drivetrain panels feedback (2026-12-11) ---------------------------------

const RX822: &str = "shimano-rd-rx822-sgs";

/// Bind a rear derailleur model through the Derailleurs panel: one undo step.
fn pick_rear_model(app: &mut BikeCraftApp, model: &str) {
    app.open_command("derailleurs");
    app.form_select("side", "rear_derailleur".into());
    let steps = app.doc().history.steps().len();
    set(app, "model", model);
    assert!(app.apply_panel());
    assert_no_error(app);
    assert_eq!(app.doc().history.steps().len(), steps + 1);
}

#[test]
fn derailleurs_panel_shows_and_picks_the_catalogue_model() {
    let mut h = harness();
    let app = app(&mut h);
    app.open_command("derailleurs");
    app.form_select("side", "rear_derailleur".into());
    let form = app.form().unwrap();
    let Kind::Choice(models) = &form.field("model").expect("a model choice").kind else { panic!("model is a choice") };
    // Every catalogue model is offered, the 12-speed GRX too on this 10-speed cassette.
    assert!(models.iter().any(|(id, name)| id == RX822 && name.contains("RD-RX822-SGS")), "{models:?}");
    pick_rear_model(app, RX822);
    assert_eq!(app.doc().document["drivetrain"]["catalog"]["rear_derailleur_id"], RX822);
    let form = app.form().unwrap();
    assert_eq!(form.field("model").unwrap().value, RX822);
    assert!(form.notes.iter().any(|n| n.contains("RD-RX822-SGS") && n.contains("12")), "{:?}", form.notes);
    // Its published mount is offered; choosing it fills the mount check.
    let Kind::Choice(mounts) = &form.field("mount").expect("a mount choice").kind else { panic!() };
    assert!(mounts.iter().any(|(id, _)| id == "udh_with_hanger"), "{mounts:?}");
    set(app, "mount", "udh_with_hanger");
    assert!(app.apply_panel());
    assert_eq!(app.doc().document["drivetrain"]["catalog"]["rear_derailleur_mount"], "udh_with_hanger");
    assert_eq!(app.doc().document["drivetrain"]["catalog"]["rear_derailleur_id"], RX822);
    // "Not chosen" removes the binding and its mount.
    set(app, "model", "");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let catalog = &app.doc().document["drivetrain"]["catalog"];
    assert!(catalog["rear_derailleur_id"].is_null() && catalog["rear_derailleur_mount"].is_null(), "{catalog}");
}

#[test]
fn compatibility_lists_each_open_requirement_and_where_to_fill_it() {
    let mut h = harness();
    let app = app(&mut h);
    pick_rear_model(app, RX822);
    app.open_command("drive_compat");
    let lang = app.lang();
    let table = observed_table(app);
    let mount = table.iter().find(|r| r[0] == lang.t("driveWizard.mount")).unwrap_or_else(|| panic!("{table:?}"));
    assert_eq!(mount[1], lang.t("driveWizard.verdict.unknown"));
    assert!(mount[2].contains("RD-RX822-SGS"), "the part by name: {mount:?}");
    assert!(mount[2].contains(lang.t("cmd.derailleurs")), "where to fill it: {mount:?}");
    assert!(mount[2].contains(lang.t("driveParts.mount.udh_with_hanger")), "the mount by name: {mount:?}");
    // The cable pull advisory comes before the unknown mount.
    let speeds = table.iter().position(|r| r[0] == lang.t("driveWizard.rearSpeeds")).expect("speed row");
    assert_eq!(table[speeds][1], lang.t("driveCompat.toVerify"));
    assert!(speeds < table.iter().position(|r| r[0] == lang.t("driveWizard.mount")).unwrap());
    let form = app.form().unwrap();
    assert!(form.read_only);
    assert!(!form.notes.contains(&lang.t("driveWizard.fitUnknown").to_string()));
    // Filling the mount in takes its row away.
    app.open_command("derailleurs");
    app.form_select("side", "rear_derailleur".into());
    set(app, "mount", "udh_with_hanger");
    assert!(app.apply_panel());
    app.open_command("drive_compat");
    assert!(observed_table(app).iter().all(|r| r[0] != app.lang().t("driveWizard.mount")));
}

#[test]
fn configurator_keeps_a_12_speed_derailleur_on_11_speeds_with_a_warning() {
    let mut h = harness();
    let app = app(&mut h);
    pick_rear_model(app, RX822);
    app.close_panel();
    let c = configurator(app);
    assert_eq!(c.state.rear_derailleur, RX822, "the panel's pick reaches the configurator");
    c.set_ring_count(1);
    c.set_speeds(11);
    let cassette = c.cassettes().into_iter().find(|s| s["id"] == "shimano-cs-m5100-11-11-51").expect("CS-M5100-11 11-51");
    c.pick("cassette", &bikecraft_egui::forms::trasmissione::configurator::snapshot_key(&cassette));
    assert_eq!(c.state.plan.cogs, [11, 13, 15, 18, 21, 24, 28, 33, 39, 45, 51]);
    assert_eq!(c.state.rear_derailleur, RX822, "a different speed count no longer drops it");
    let warning = c.findings().into_iter().find(|f| f.key == "driveConfig.rule.rearSpeeds").expect("speed warning");
    assert_eq!(warning.level, Level::Warn);
    assert!(c.fits(), "{:?}", keys(c));
    let lang = app.lang();
    for _ in 0..4 {
        h.step();
    }
    assert!(h.query_by_label(lang.t("driveCompat.toVerify")).is_some());
    assert!(h.query_by_label(lang.t("driveConfig.fitsVerdict")).is_none());
    let app = self::app(&mut h);
    apply_once(app);
    let drive = &app.doc().document["drivetrain"];
    assert_eq!(drive["catalog"]["rear_derailleur_id"], RX822);
    assert_eq!(drive["cassette"].as_array().unwrap().len(), 11);
    app.settings.lang = bikecraft_egui::i18n::Lang::En;
    app.open_command("drive_compat");
    let table = observed_table(app);
    let speeds = table.iter().find(|r| r[0] == app.lang().t("driveWizard.rearSpeeds")).expect("speed row");
    assert_eq!(speeds[1], "To verify");
    assert!(speeds[2].contains("12 vs 11") && speeds[2].contains("cable pull"), "{speeds:?}");
}

#[test]
fn read_only_drivetrain_panels_have_a_single_close_button() {
    let mut h = harness();
    for (cmd, read_only) in [("gear_table", true), ("drive_compat", true), ("derailleurs", false), ("chain", false), ("cranks", false)] {
        let a = app(&mut h);
        a.open_command(cmd);
        assert_eq!(a.form().unwrap().read_only, read_only, "{cmd}");
        for _ in 0..3 {
            h.step();
        }
        let a = app(&mut h);
        let (close, apply, done) = (a.lang().t("close").to_string(), a.lang().t("apply").to_string(), a.lang().t("done").to_string());
        let apply_count = h.query_all_by_label(&apply).count();
        let done_count = h.query_all_by_label(&done).count();
        if read_only {
            assert_eq!((apply_count, done_count), (0, 0), "{cmd}");
            assert!(h.query_all_by_label(&close).count() >= 1, "{cmd}");
        } else {
            assert_eq!((apply_count, done_count), (1, 1), "{cmd}");
        }
    }
}

#[test]
fn the_lab_switch_hides_it_from_the_ribbon_and_search_but_it_still_opens() {
    use bikecraft_egui::commands::{self, Hit};
    use bikecraft_egui::forms::trasmissione::DRIVE_LAB;
    let lab = commands::find("drive_lab").unwrap();
    assert_eq!(lab.shown(), DRIVE_LAB);
    let lang = bikecraft_egui::i18n::Lang::En;
    let hits = commands::search(lab.label(lang), lang, 20);
    assert_eq!(hits.iter().any(|h| matches!(h, Hit::Command(c) if c.id == "drive_lab")), DRIVE_LAB, "{hits:?}");
    let groups = commands::groups(commands::Env::Progetto, "trasmissione");
    let shown: Vec<&str> = groups.iter().flat_map(|(_, cmds)| cmds.iter().filter(|c| c.shown()).map(|c| c.id)).collect();
    assert!(shown.contains(&"gear_table"), "{shown:?}");
    assert_eq!(shown.contains(&"drive_lab"), DRIVE_LAB, "{shown:?}");
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("drive_lab");
    assert!(a.form().unwrap().window, "the switch hides the entry, not the panel");
}

#[test]
fn chainline_view_separates_selection_average_and_signed_offset_in_both_units() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("chainline");
    let check = |a: &BikeCraftApp| {
        let f = a.form().unwrap();
        let Kind::Diagram { svg, marks, .. } = &f.field("chainline_view").unwrap().kind else { panic!() };
        usvg::roxmltree::Document::parse(svg).unwrap();
        assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), ['A', 'B']);
        assert_eq!(f.field("chainrings").unwrap().letter, Some('A'));
        assert_eq!(f.field("cassette").unwrap().letter, Some('B'));
        let metrics = &a.doc().drawing.scene["drivetrain"]["metrics"];
        let units = a.settings.units;
        for key in ["front_chainline_selected_mm", "rear_chainline_selected_mm", "front_chainline_mean_mm", "rear_chainline_mean_mm"] {
            let value = metrics[key].as_f64().unwrap();
            assert!(svg.contains(&format!("+{} {}", units.format(value, a.lang()), units.suffix())));
        }
        let negative = metrics["chainline_offset_mm"].as_f64().unwrap() < 0.;
        let offset = &f.field("offset").unwrap().value;
        assert!(offset.starts_with(if negative { '−' } else { '+' }));
        assert!(svg.contains(&format!("Q {}", f.field("q_factor").unwrap().value)));
        svg.clone()
    };
    let mut negative: Value = serde_json::from_str(GRAVEL).unwrap();
    negative["drivetrain"]["selected_cog"] = 0.into();
    assert!(a.load(negative, None, "opened", true));
    a.open_command("chainline");
    check(a);
    assert!(a.form().unwrap().field("offset").unwrap().value.contains(a.lang().t("plan.left")));
    load(a);
    a.open_command("chainline");
    let before = check(a);
    set(a, "chainrings", "48");
    assert!(a.apply_panel());
    assert_ne!(before, check(a));
    a.settings.units = bikecraft_egui::settings::Units::Inches;
    assert!(!check(a).contains(" mm"));
    a.new_from_starter("road");
    a.open_command("chainline");
    let f = a.form().unwrap();
    assert!(f.fields.iter().any(|field| field.label == a.lang().t("line.none")));
    assert!(f.field("attach").is_some());
}

#[test]
fn narrow_chainline_badges_focus_selected_sprockets_in_order() {
    let mut h = harness();
    let a = app(&mut h);
    let mut prefs = a.prefs();
    prefs.params_width = bikecraft_ui_kit::panels::PARAMS.min;
    a.set_prefs(prefs);
    a.open_command("chainline");
    h.run();
    for letter in ["B", "A"] {
        let key = if letter == "A" { "chainrings" } else { "cassette" };
        let name = format!("{letter} — {}", app(&mut h).form().unwrap().field(key).unwrap().label);
        h.get_by_role_and_label(egui::Role::Button, &name).click();
        h.run();
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))));
    }
    h.key_press(Key::Tab);
    h.run();
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "cassette")))));
}

#[test]
fn drivetrain_diagram_letters_and_unmounted_gate_follow_the_form() {
    let mut h = harness();
    let a = app(&mut h);
    for (cmd, diagram, count) in [
        ("chainrings", "chainrings", 9),
        ("cranks", "cranks", 7),
        ("chain", "chain", 4),
        ("pedals", "pedals", 3),
        ("derailleurs", "derailleur_front", 7),
    ] {
        a.open_command(cmd);
        if cmd == "chainrings" {
            a.form_instant("part", "chainrings");
        }
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some(diagram));
        assert!(!form.schematic);
        assert!(bikecraft_egui::form_ui::panel_has_drawing(a));
        assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<Vec<_>>(), ('A'..='Z').take(count).collect::<Vec<_>>());
    }
    a.open_command("derailleurs");
    a.form_select("side", "rear_derailleur".into());
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("derailleur_rear"));
    assert!(!form.schematic);
    assert!(bikecraft_egui::form_ui::panel_has_drawing(a));
    assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDEF");
    a.open_command("chainrings");
    a.form_instant("part", "cassette");
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("chainrings-cassette"));
    assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCD");

    a.open_command("chain");
    for mode in ["single_speed", "belt", "derailleur"] {
        set(a, "mode", mode);
        for pending in [true, false] {
            if !pending {
                assert!(a.apply_panel());
            }
            let form = a.form().unwrap();
            assert_eq!(form.diagram, Some("chain"));
            assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCD");
        }
    }

    a.new_from_starter("road");
    for cmd in ["chainrings", "cranks", "chain", "pedals", "derailleurs"] {
        a.open_command(cmd);
        let form = a.form().unwrap();
        assert!(form.diagram.is_none() && !form.schematic);
        assert!(form.fields.iter().all(|field| field.letter.is_none()));
        assert!(!bikecraft_egui::form_ui::panel_has_drawing(a));
    }
}

#[test]
fn repeated_crank_applies_each_have_an_undo_step() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("cranks");
    let before = a.doc().document.clone();
    let steps = a.doc().history.steps().len();
    set(a, "crank_length_mm", "166");
    assert!(a.apply_panel());
    let first = a.doc().document.clone();
    set(a, "cadence_rpm", "92");
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps + 2);
    let after = a.doc().document.clone();
    a.go_to(steps - 1);
    assert_eq!(a.doc().document, before);
    a.go_to(steps);
    assert_eq!(a.doc().document, first);
    a.go_to(steps + 1);
    assert_eq!(a.doc().document, after);
}

const FD_CLAMP: &str = "campagnolo-athena-11s-front-derailleur-double-2013";

#[test]
fn derailleurs_front_clamp_keeps_stable_letters_and_explicit_states() {
    let mut h = harness();
    let a = app(&mut h);
    let clamp_model = FD_CLAMP.to_owned();
    let lang = a.lang();

    // Absent by default: all study fields A-G carry the absent-state hint.
    a.open_command("derailleurs");
    let form = a.form().unwrap();
    assert_eq!(form.field("mount_height_mm").unwrap().letter, Some('A'));
    assert_eq!(form.field("mount_height_mm").unwrap().hint.as_deref(), Some(lang.t("diagram.derailleurs.state_absent_row")));

    // Pick a clamp-band catalogue model: clamp_diameter_mm gets stable H without shifting A-G.
    set(a, "model", &clamp_model);
    assert!(a.apply_panel());
    set(a, "mount", "clamp_band");
    assert!(a.apply_panel());
    let form = a.form().unwrap();
    assert_eq!(form.field("clamp_diameter_mm").unwrap().letter, Some('H'));
    assert!(form.field("clamp_diameter_mm").unwrap().hint.is_none(), "catalogue clamp stays independent");
    for (letter, key) in ('A'..='G').zip([
        "mount_height_mm",
        "direct_spacing_mm",
        "pitch_gap_mm",
        "cage_length_mm",
        "cage_width_mm",
        "cage_angle_deg",
        "cage_yaw_deg",
    ]) {
        assert_eq!(form.field(key).unwrap().letter, Some(letter), "{key} must keep stable letter {letter}");
    }

    // Braze-on with cage shown on 2x gravel: only direct_spacing_mm (B) carries the direct-only hint.
    set(a, "family", "braze_on");
    set(a, "show_cage", "true");
    assert!(a.apply_panel());
    let form = a.form().unwrap();
    assert!(form.field("mount_height_mm").unwrap().hint.is_none());
    assert_eq!(form.field("direct_spacing_mm").unwrap().hint.as_deref(), Some(lang.t("diagram.derailleurs.state_direct_only")));
    assert!(form.field("pitch_gap_mm").unwrap().hint.is_none());

    // Direct mount with show_cage off: direct_spacing_mm active, C-G carry cage-hidden hint.
    set(a, "family", "direct");
    set(a, "show_cage", "false");
    assert!(a.apply_panel());
    let form = a.form().unwrap();
    assert!(form.field("direct_spacing_mm").unwrap().hint.is_none());
    for key in ["pitch_gap_mm", "cage_length_mm", "cage_width_mm", "cage_angle_deg", "cage_yaw_deg"] {
        assert_eq!(form.field(key).unwrap().hint.as_deref(), Some(lang.t("diagram.derailleurs.state_cage_hidden")), "{key}");
    }

    // Single chainring with direct mount + show_cage on: C-G carry illustrative single-ring hint.
    let mut one_by: Value = serde_json::from_str(GRAVEL).unwrap();
    one_by["drivetrain"]["chainrings"] = json!([{"teeth":40,"chainline_mm":47.5,"thickness_mm":3}]);
    one_by["drivetrain"]["selected_chainring"] = json!(0);
    assert!(a.load(one_by, None, "opened", true));
    a.open_command("derailleurs");
    set(a, "family", "direct");
    set(a, "show_cage", "true");
    assert!(a.apply_panel());
    let form = a.form().unwrap();
    assert!(form.field("mount_height_mm").unwrap().hint.is_none());
    assert!(form.field("direct_spacing_mm").unwrap().hint.is_none());
    for key in ["pitch_gap_mm", "cage_length_mm", "cage_width_mm", "cage_angle_deg", "cage_yaw_deg"] {
        assert_eq!(form.field(key).unwrap().hint.as_deref(), Some(lang.t("diagram.derailleurs.state_single_ring")), "{key}");
    }

    // Live draft updates before Apply: switching show_cage off updates the rendered row hint immediately.
    set(a, "show_cage", "false");
    h.run_steps(3);
    let cage_hidden = lang.t("diagram.derailleurs.state_cage_hidden");
    assert!(h.query_all_by_label(cage_hidden).next().is_some(), "live row hint must update before Apply");
}

#[test]
fn derailleurs_builder_flow_pending_guard_and_undo_each_apply() {
    let mut h = harness();
    let a = app(&mut h);
    let lang = a.lang();

    // Frame-only starter -> Deragliatori unmounted shortcut -> Configura trasmissione -> Apply default drivetrain.
    a.new_from_starter("road");
    a.open_command("derailleurs");
    assert!(!bikecraft_egui::form_ui::panel_has_drawing(a));
    assert!(a.form().unwrap().field("attach").is_some());
    a.form_action("attach");
    assert_eq!(a.panel().unwrap().cmd, "drive_wizard");
    assert!(a.apply_panel());
    assert!(a.doc().document["drivetrain"].is_object());

    // Open Deragliatori session: editing a study field while Absent blocks side switch,
    // and Apply clears the no-op draft & error so switching sides is never trapped.
    a.open_command("derailleurs");
    let before_session = a.doc().document.clone();
    let steps_before = a.doc().history.steps().len();
    set(a, "mount_height_mm", "110");
    a.form_select("side", "rear_derailleur".into());
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(lang.t("diagram.derailleurs.pending_side")));
    assert!(a.apply_panel());
    assert!(!a.panel_pending(), "no-op Apply while Absent must clear pending draft");
    assert_eq!(a.doc().history.steps().len(), steps_before, "no-op Apply adds no history step");
    a.form_select("side", "rear_derailleur".into());
    assert_eq!(a.panel().unwrap().sel.get("side").map(String::as_str), Some("rear_derailleur"));
    a.form_select("side", "front_derailleur".into());

    // Edit front mount + cage.
    set(a, "family", "direct");
    set(a, "mount_height_mm", "112");
    set(a, "direct_spacing_mm", "24");

    // Switching side with pending edits is blocked and preserves the draft.
    a.form_select("side", "rear_derailleur".into());
    assert_eq!(a.panel().unwrap().sel.get("side").map(String::as_str), Some("front_derailleur"), "side stays on front_derailleur");
    assert_eq!(a.panel().unwrap().error.as_deref(), Some(lang.t("diagram.derailleurs.pending_side")));
    let height_idx = a.form().unwrap().fields.iter().position(|f| f.key == "mount_height_mm").unwrap();
    assert_eq!(a.panel().unwrap().draft[height_idx], "112", "pending draft preserved");

    // Confirm the front and rear adjustments as separate revisions.
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps_before + 1);
    let front = a.doc().document.clone();
    a.form_select("side", "rear_derailleur".into());
    assert_eq!(a.panel().unwrap().sel.get("side").map(String::as_str), Some("rear_derailleur"));
    set(a, "family", "study");
    set(a, "pitch_gap_mm", "10");
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps_before + 2);
    let after_session = a.doc().document.clone();
    assert_eq!(after_session["drivetrain"]["front_derailleur"]["mount_height_mm"], 112.0);
    assert_eq!(after_session["drivetrain"]["rear_derailleur"]["pitch_gap_mm"], 10.0);

    // Unapplied edit + cancel adds no history step and leaves saved document untouched.
    set(a, "cage_length_mm", "85");
    a.close_panel();
    assert_eq!(a.doc().history.steps().len(), steps_before + 2);
    assert_eq!(a.doc().document, after_session);

    // Undo restores both sides; Redo restores both sides.
    a.go_to(steps_before - 1);
    assert_eq!(a.doc().document, before_session);
    a.go_to(steps_before);
    assert_eq!(a.doc().document, front);
    a.go_to(steps_before + 1);
    assert_eq!(a.doc().document, after_session);

    // Reopening starts a fresh session (+1 new undo step).
    a.open_command("derailleurs");
    set(a, "mount_height_mm", "118");
    assert!(a.apply_panel());
    assert_eq!(a.doc().history.steps().len(), steps_before + 3, "the reopened panel adds another confirmation");
}

#[test]
fn derailleurs_front_and_rear_badges_support_keyboard_focus_and_activation() {
    let mut h = harness();
    let clamp_model = FD_CLAMP;
    {
        let a = app(&mut h);
        let mut prefs = a.prefs();
        prefs.params_width = bikecraft_ui_kit::panels::PARAMS.min;
        a.set_prefs(prefs);
        a.open_command("derailleurs");
        set(a, "model", clamp_model);
        assert!(a.apply_panel());
        set(a, "mount", "clamp_band");
        set(a, "family", "direct");
        assert!(a.apply_panel());
    }
    h.run_steps(4);

    // Front derailleur: all 8 badges A..H (including optional clamp H) have >= 24x24 targets,
    // are keyboard-focusable, expose localized names, and activate/focus their matching fields.
    let front_pairs = [
        ('A', "mount_height_mm"),
        ('B', "direct_spacing_mm"),
        ('C', "pitch_gap_mm"),
        ('D', "cage_length_mm"),
        ('E', "cage_width_mm"),
        ('F', "cage_angle_deg"),
        ('G', "cage_yaw_deg"),
        ('H', "clamp_diameter_mm"),
    ];
    for (letter, key) in front_pairs {
        let label = format!("{letter} — {}", app(&mut h).form().unwrap().field(key).unwrap().label);
        let node = h.get_by_role_and_label(egui::Role::Button, &label);
        assert!(node.rect().width() >= 24.0 && node.rect().height() >= 24.0, "{label} hit area: {:?}", node.rect());
        node.focus();
        h.run_steps(2);
        assert!(
            !h.get_by_role_and_label(egui::Role::Button, &label).accesskit_node().data().described_by().is_empty(),
            "{label} described_by"
        );
    }
    // Keyboard Enter on badge G focuses cage_yaw_deg; Space on badge H focuses clamp_diameter_mm.
    for (letter, key, trigger) in [('G', "cage_yaw_deg", Key::Enter), ('H', "clamp_diameter_mm", Key::Space)] {
        let label = format!("{letter} — {}", app(&mut h).form().unwrap().field(key).unwrap().label);
        h.get_by_role_and_label(egui::Role::Button, &label).focus();
        h.run_steps(2);
        h.key_press(trigger);
        h.run_steps(3);
        assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", key)))), "{label} did not focus {key}");
    }

    // Rear derailleur: all 6 badges A..F have >= 24x24 targets and keyboard activation works.
    app(&mut h).form_select("side", "rear_derailleur".into());
    h.run_steps(4);
    for (letter, key) in [
        ('A', "pitch_gap_mm"),
        ('B', "cage_length_mm"),
        ('C', "cage_angle_deg"),
        ('D', "guide_angle_deg"),
        ('E', "guide_teeth"),
        ('F', "tension_teeth"),
    ] {
        let label = format!("{letter} — {}", app(&mut h).form().unwrap().field(key).unwrap().label);
        let node = h.get_by_role_and_label(egui::Role::Button, &label);
        assert!(node.rect().width() >= 24.0 && node.rect().height() >= 24.0, "{label} hit area: {:?}", node.rect());
    }
    let label_d = format!("D — {}", app(&mut h).form().unwrap().field("guide_angle_deg").unwrap().label);
    h.get_by_role_and_label(egui::Role::Button, &label_d).focus();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(h.ctx.memory(|m| m.has_focus(egui::Id::NULL.with(("form-field", "guide_angle_deg")))));
}

// ----- gear table speed and drive mode (DT3 piece C) ----------------------------

fn table_cell(app: &BikeCraftApp, row: usize, column: usize) -> String {
    observed_table(app)[row][column].replace('\u{a0}', " ").replace('\n', " · ")
}

fn headings(app: &BikeCraftApp) -> String {
    app.form().unwrap().fields.into_iter().filter(|f| f.kind == Kind::Heading).map(|f| f.label).collect::<Vec<_>>().join("\n")
}

fn typed(app: &BikeCraftApp, key: &str) -> String {
    let p = app.panel().unwrap();
    p.draft[p.draft_keys.iter().position(|k| k == key).unwrap()].clone()
}

/// What Save, Undo and the pending prompt see.
fn saved_state(app: &BikeCraftApp) -> (Vec<u8>, usize, usize, bool, bool) {
    let d = app.doc();
    (bikecraft_host::project::save(&d.document), d.history.steps().len(), d.history.current(), d.dirty(), app.panel_pending())
}

fn commit_drive(app: &mut BikeCraftApp, changes: Value) {
    let next = studio(app, "assembly.drivetrain", json!({"document":app.doc().document,"changes":changes}))["document"].clone();
    app.commit(next, "test", "");
}

#[test]
fn gear_table_shows_speed_at_a_local_cadence() {
    let mut h = harness();
    let app = app(&mut h);
    app.settings.lang = bikecraft_egui::i18n::Lang::En;
    app.open_command("gear_table");
    let before = saved_state(app);
    assert_eq!(typed(app, "cadence_rpm"), "90");
    assert!(headings(app).contains("Speed at 90 rpm"), "{}", headings(app));
    assert!(!headings(app).contains("Internal gear"));
    assert_eq!(table_cell(app, 0, 1), "3.64 · 8.07 m · 43.6 km/h");
    assert!(observed_table(app).iter().flatten().any(|cell| cell.starts_with("● ")));
    for (text, speed, caption) in [
        ("60", "29 km/h", "Speed at 60 rpm"),
        ("0", "0 km/h", "Speed at 0 rpm"),
        ("300", "145.2 km/h", "Speed at 300 rpm"),
        ("72,5", "35.1 km/h", "Speed at 72.5 rpm"),
    ] {
        set(app, "cadence_rpm", text);
        assert_eq!(table_cell(app, 0, 1), format!("3.64 · 8.07 m · {speed}"));
        assert!(headings(app).contains(caption), "{}", headings(app));
        assert!(app.form().unwrap().field("cadence_rpm").unwrap().error.is_none());
        assert_eq!(saved_state(app), before, "{text}");
        assert!(app.apply_panel(), "Enter in the field writes nothing");
        assert_eq!(saved_state(app), before, "{text}");
        assert_eq!(typed(app, "cadence_rpm"), text);
    }
    // Outside the range there is no cadence in effect: no speed, and the field says why.
    for text in ["-1", "300.5", "abc", ""] {
        set(app, "cadence_rpm", text);
        assert_eq!(table_cell(app, 0, 1), "3.64 · 8.07 m · —", "{text:?}");
        assert!(headings(app).contains("Speed at — rpm"), "{}", headings(app));
        let error = app.form().unwrap().field("cadence_rpm").unwrap().error.clone().unwrap();
        assert!(error.contains("0") && error.contains("300"), "{error}");
        assert_eq!(saved_state(app), before, "{text:?}");
    }
    // Nothing to lose: another panel opens at once, and the tab still knows the cadence.
    set(app, "cadence_rpm", "60");
    app.open_command("cranks");
    assert!(app.pending_cmd.is_none());
    assert_eq!(app.form().unwrap().field("cadence_rpm").unwrap().value, "90");
    app.open_command("gear_table");
    assert_eq!(typed(app, "cadence_rpm"), "60");
    assert_eq!(saved_state(app), before);
}

#[test]
fn gear_table_starts_from_the_saved_cadence_and_tells_missing_from_zero() {
    let mut h = harness();
    let app = app(&mut h);
    app.settings.lang = bikecraft_egui::i18n::Lang::En;
    for (saved, speed) in [(0, "0 km/h"), (70, "33.9 km/h")] {
        commit_drive(app, json!({"cadence_rpm":saved}));
        app.open_command("gear_table");
        assert_eq!(typed(app, "cadence_rpm"), saved.to_string());
        assert_eq!(table_cell(app, 0, 1), format!("3.64 · 8.07 m · {speed}"));
        app.close_panel();
    }
    // Missing results from the core: a dash each, never a zero.
    app.open_command("gear_table");
    let first = |app: &mut BikeCraftApp, key: &str, v: Value| {
        app.doc_mut().drawing.scene["drivetrain"]["metrics"]["combinations"][0][key] = v;
    };
    first(app, "speed_kph", Value::Null);
    assert_eq!(table_cell(app, 0, 1), "3.64 · 8.07 m · —");
    set(app, "cadence_rpm", "90");
    assert_eq!(table_cell(app, 0, 1), "3.64 · 8.07 m · 43.6 km/h", "a local cadence needs only the rollout");
    first(app, "rollout_mm", Value::Null);
    assert_eq!(table_cell(app, 0, 1), "3.64 · — · —");
    first(app, "rollout_mm", json!(0));
    assert_eq!(table_cell(app, 0, 1), "3.64 · 0 m · 0 km/h");
    // No saved cadence, or one out of range: 90.
    for value in [Value::Null, json!(301), json!(-1)] {
        load(app);
        app.doc_mut().drawing.scene["drivetrain"]["parameters"]["cadence_rpm"] = value;
        app.open_command("gear_table");
        assert_eq!(typed(app, "cadence_rpm"), "90");
    }
}

#[test]
fn gear_table_names_the_internal_gear_in_use() {
    let mut h = harness();
    let app = app(&mut h);
    app.settings.lang = bikecraft_egui::i18n::Lang::En;
    let c = configurator(app);
    c.set_rear(Rear::Hub);
    c.pick("rear_product", "shimano-sg-s7001-11");
    c.set_ring_count(2);
    apply_once(app);
    let mut speeds = Vec::new();
    for gear in [0, 6, 10] {
        let mut catalog = app.doc().document["drivetrain"]["catalog"].clone();
        catalog["internal_drive"]["gear_index"] = json!(gear);
        commit_drive(app, json!({"catalog":catalog}));
        app.open_command("gear_table");
        assert!(headings(app).contains(&format!("Internal gear {}", gear + 1)), "{}", headings(app));
        let selected = app.doc().drawing.scene["drivetrain"]["metrics"]["selected"].clone();
        assert_eq!(selected["internal_gear_index"], gear);
        let speed = format!("{} km/h", app.lang().number(selected["speed_kph"].as_f64().unwrap(), 1));
        let form = app.form().unwrap();
        assert_eq!(form.field("speed").unwrap().value.replace('\u{a0}', " "), speed);
        let active: Vec<_> = observed_table(app).into_iter().flatten().filter(|cell| cell.starts_with("● ")).collect();
        assert_eq!(active.len(), 1);
        assert!(active[0].replace('\u{a0}', " ").contains(&speed), "{active:?} {speed}");
        speeds.push(speed);
        app.close_panel();
    }
    speeds.dedup();
    assert_eq!(speeds.len(), 3);
}

#[test]
fn gear_table_cadence_stays_in_its_tab_through_undo_and_edits() {
    let mut h = harness();
    let app = app(&mut h);
    commit_drive(app, json!({"crank_length_mm":165}));
    app.open_command("gear_table");
    set(app, "cadence_rpm", "60");
    load(app);
    let (first, second) = (0, app.active);
    assert_ne!(first, second);
    app.open_command("gear_table");
    assert_eq!(typed(app, "cadence_rpm"), "90");
    set(app, "cadence_rpm", "110");
    for (tab, cadence) in [(first, "60"), (second, "110"), (first, "60")] {
        app.switch_to(tab);
        assert_eq!(app.active, tab, "a local cadence never asks before leaving");
        app.open_command("gear_table");
        assert_eq!(typed(app, "cadence_rpm"), cadence);
        assert!(headings(app).contains(cadence));
    }
    // Undo, Redo and an edit from elsewhere redraw the table; the cadence stays.
    let steps = app.doc().history.steps().len();
    app.go_to(steps - 2);
    assert_eq!(typed(app, "cadence_rpm"), "60");
    app.go_to(steps - 1);
    assert_eq!(typed(app, "cadence_rpm"), "60");
    commit_drive(app, json!({"cadence_rpm":80}));
    assert_eq!(typed(app, "cadence_rpm"), "60");
    app.refresh_draft();
    assert_eq!(typed(app, "cadence_rpm"), "60");
    // An untouched cadence follows the project instead.
    load(app);
    commit_drive(app, json!({"cadence_rpm":80}));
    app.open_command("gear_table");
    assert_eq!(typed(app, "cadence_rpm"), "80");
    app.go_to(app.doc().history.current() - 1);
    assert_eq!(typed(app, "cadence_rpm"), "90");
}

#[test]
fn gear_table_links_its_numbers_to_the_drawing() {
    let mut h = harness();
    let a = app(&mut h);
    a.open_command("gear_table");
    let form = a.form().unwrap();
    assert!(form.diagram.is_some() && bikecraft_egui::form_ui::panel_has_drawing(a));
    let lettered: Vec<_> = form.fields.iter().filter_map(|f| Some((f.letter?, f.key.as_str()))).collect();
    assert_eq!(lettered, [('A', "cadence_rpm"), ('B', "ratio"), ('C', "rollout"), ('D', "speed")]);
    for _ in 0..4 {
        h.step();
    }
    let name = app(&mut h).form().unwrap().field("speed").unwrap().label.clone();
    assert!(h.query_all_by(|n| n.label().is_some_and(|l| l.starts_with(&format!("D — {name}")))).count() >= 1);
    // Unmounted: no drawing without numbers, only the way to add a drivetrain.
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("gear_table");
    let form = a.form().unwrap();
    assert!(form.diagram.is_none() && form.field("cadence_rpm").is_none() && form.field("attach").is_some());
    assert!(!bikecraft_egui::form_ui::panel_has_drawing(a));
}

const MODES: [&str; 3] = ["derailleur", "single_speed", "belt"];
/// (field, belt only, valid text, invalid text)
const SIZED: [(&str, bool, &str, &str); 3] =
    [("extra_pairs", false, "3", "x"), ("belt_pitch_mm", true, "8", "x"), ("belt_teeth", true, "118, 120", "118, 118")];

fn sizing(app: &BikeCraftApp) -> Value {
    app.doc().drawing.scene["drivetrain"]["parameters"]["sizing"].clone()
}

/// Fields drawn, checked and applied agree on the mode chosen in the panel.
fn assert_mode_fields(app: &BikeCraftApp, mode: &str) {
    let form = app.form().unwrap();
    for (key, belt, ..) in SIZED {
        let field = form.field(key).unwrap();
        assert_eq!(field.enabled, belt == (mode == "belt"), "{key} in {mode}");
        assert_eq!(field.hint.as_ref().is_some_and(|h| !h.is_empty()), !field.enabled, "{key} says why it is off in {mode}");
        assert!(field.letter.is_some());
    }
    assert!(form.field("mode").unwrap().enabled && form.field("chain_pitch_mm").unwrap().enabled);
}

fn seed_sizing(app: &mut BikeCraftApp, mode: &str) -> Value {
    commit_drive(app, json!({"sizing":{"mode":mode,"extra_pairs":2,"belt_pitch_mm":14,"belt_teeth":[60,62]}}));
    app.open_command("chain");
    sizing(app)
}

#[test]
fn chain_and_belt_fields_follow_the_chosen_mode_everywhere() {
    for (saved, target) in MODES.into_iter().flat_map(|a| MODES.map(|b| (a, b))) {
        for invalid in [false, true] {
            let context = format!("{saved} → {target}, invalid {invalid}");
            let mut h = harness();
            let app = app(&mut h);
            let before = seed_sizing(app, saved);
            assert_mode_fields(app, saved);
            // Type in every field while its mode is on, then settle on the target.
            for mode in ["belt", "derailleur", target] {
                set(app, "mode", mode);
                assert_mode_fields(app, mode);
                if mode != target {
                    for (key, belt, good, bad) in SIZED {
                        if belt == (mode == "belt") && belt != (target == "belt") {
                            set(app, key, if invalid { bad } else { good });
                        }
                    }
                }
            }
            let steps = app.doc().history.steps().len();
            assert_eq!(app.panel_pending(), saved != target, "{context}");
            assert!(app.apply_panel(), "{context}: {:?}", app.panel().unwrap().error);
            assert_eq!(app.doc().history.steps().len(), steps + usize::from(saved != target), "{context}");
            let mut expected = before.clone();
            expected["mode"] = json!(target);
            assert_eq!(sizing(app), expected, "{context}: inactive values keep what was saved");
            assert!(!app.panel_pending(), "{context}");
            // Back in the other mode the typed values are still there, and count again.
            let back = if target == "belt" { "derailleur" } else { "belt" };
            set(app, "mode", back);
            assert_mode_fields(app, back);
            let mut next = expected.clone();
            next["mode"] = json!(back);
            for (key, belt, good, bad) in SIZED {
                if belt == (back == "belt") {
                    assert_eq!(typed(app, key), if invalid { bad } else { good }, "{context}: {key}");
                }
            }
            let steps = app.doc().history.steps().len();
            if invalid {
                let document = app.doc().document.clone();
                assert!(!app.apply_panel(), "{context}");
                assert!(app.panel().unwrap().error.is_some());
                assert_eq!(app.doc().history.steps().len(), steps);
                assert_eq!(app.doc().document, document);
                // The refused field, not the mode, takes the focus.
                let focus = app.panel().unwrap().focus.unwrap();
                assert!(SIZED.iter().any(|(key, ..)| app.panel().unwrap().draft_keys[focus] == *key), "{context}: focus {focus}");
                continue;
            }
            if back == "belt" {
                next["belt_pitch_mm"] = json!(8.0);
                next["belt_teeth"] = json!([118, 120]);
            } else {
                next["extra_pairs"] = json!(3);
            }
            assert!(app.apply_panel(), "{context}: {:?}", app.panel().unwrap().error);
            assert_eq!(app.doc().history.steps().len(), steps + 1, "{context}");
            assert_eq!(sizing(app), next, "{context}");
            app.go_to(steps - 1);
            assert_eq!(sizing(app), expected, "{context}: one Undo");
            assert_mode_fields(app, target);
        }
    }
}

#[test]
fn values_of_the_other_drive_mode_never_leak_or_ask() {
    let mut h = harness();
    let app = app(&mut h);
    app.settings.lang = bikecraft_egui::i18n::Lang::En;
    for (saved, other, key, bad) in [("derailleur", "belt", "belt_teeth", "118, 118"), ("belt", "derailleur", "extra_pairs", "99")] {
        let before = seed_sizing(app, saved);
        set(app, "mode", other);
        set(app, key, bad);
        assert!(!app.apply_panel());
        assert!(app.panel().unwrap().error.is_some());
        let focus = app.panel().unwrap().focus.unwrap();
        assert_eq!(app.panel().unwrap().draft_keys[focus], key);
        set(app, "mode", saved);
        let state = saved_state(app);
        assert!(!state.4, "nothing that applies is pending");
        // An edit elsewhere, Undo and a visit to another tab keep the typed value.
        commit_drive(app, json!({"crank_length_mm":165}));
        assert_eq!(typed(app, key), bad);
        app.go_to(app.doc().history.current() - 1);
        assert_eq!(typed(app, key), bad);
        let tab = app.active;
        load(app);
        app.switch_to(tab);
        assert_eq!(app.active, tab);
        assert_eq!(typed(app, key), bad);
        assert_eq!(sizing(app), before);
        // × and Escape close at once; the next opening shows the project again.
        app.dismiss_panel();
        assert!(app.panel().is_none());
        app.open_command("chain");
        assert_ne!(typed(app, key), bad);
        assert_mode_fields(app, saved);
        app.close_panel();
    }
}

#[test]
fn a_refusal_leaves_with_the_mode_it_was_about() {
    let mut h = harness();
    let a = app(&mut h);
    seed_sizing(a, "derailleur");
    set(a, "mode", "belt");
    set(a, "belt_teeth", "118, 118");
    assert!(!a.apply_panel());
    for _ in 0..3 {
        h.step();
    }
    let a = app(&mut h);
    let error = a.panel().unwrap().error.clone().expect("still shown while the field counts");
    let combo = a.form().unwrap().field("mode").unwrap().label.clone();
    h.query_all_by_label(&error).next().expect("the refusal is on screen");
    h.query_all_by(|n| n.label().as_deref() == Some(combo.as_str()) && n.role() == egui::accesskit::Role::ComboBox)
        .next()
        .expect("mode picker")
        .click();
    for _ in 0..3 {
        h.step();
    }
    let single = app(&mut h).lang().t("sizing.single").to_string();
    h.query_all_by_label(&single).last().expect("option").click();
    for _ in 0..4 {
        h.step();
    }
    let a = app(&mut h);
    assert_eq!(typed(a, "mode"), "single_speed");
    assert_mode_fields(a, "single_speed");
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    assert_eq!(typed(a, "belt_teeth"), "118, 118");
}

#[test]
fn a_catalogue_belt_locks_the_mode_and_the_belt_fields() {
    let mut h = harness();
    let app = app(&mut h);
    let c = configurator(app);
    c.set_line(Line::Belt);
    c.set_rear(Rear::Hub);
    c.pick("rear_product", "shimano-sg-s7001-11");
    c.pick("belt_line", "CDX");
    c.set_tensioner(Tensioner::SlidingDropout);
    c.state.split = true;
    apply_once(app);
    let before = sizing(app);
    assert!(before["gates"].is_object());
    app.open_command("chain");
    let form = app.form().unwrap();
    for key in ["mode", "extra_pairs", "belt_pitch_mm", "belt_teeth"] {
        let field = form.field(key).unwrap();
        assert!(!field.enabled && field.hint.as_ref().is_some_and(|h| !h.is_empty()), "{key}");
    }
    assert_eq!(form.field("mode").unwrap().hint, form.field("belt_teeth").unwrap().hint);
    assert_ne!(form.field("mode").unwrap().hint, form.field("extra_pairs").unwrap().hint);
    // Its table of lengths stacks where the last column would leave the panel.
    let status = observed_table(app)[0].last().unwrap().clone();
    for (width, height) in [(1440.0, 900.0), (390.0, 844.0), (360.0, 740.0), (844.0, 390.0)] {
        h.set_size(Vec2::new(width, height));
        for _ in 0..5 {
            h.step();
        }
        let panel = self::app(&mut h).probe.layout.as_ref().unwrap().params.unwrap();
        let cell = h
            .query_all_by(|n| {
                n.role() == egui::accesskit::Role::Cell && n.label().is_some_and(|l| l.replace('\u{a0}', " ").contains(&status))
            })
            .next()
            .unwrap()
            .rect();
        assert!(cell.left() >= panel.left() && cell.right() <= panel.right(), "{width}x{height}: {cell:?} in {panel:?}");
    }
    let app = self::app(&mut h);
    // Text forced into the locked fields neither applies nor blocks the one that does.
    for (key, text) in [("mode", "derailleur"), ("extra_pairs", "3"), ("belt_pitch_mm", "8"), ("belt_teeth", "x")] {
        set(app, key, text);
    }
    assert!(!app.panel_pending());
    let steps = app.doc().history.steps().len();
    set(app, "chain_pitch_mm", "12.5");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), steps + 1);
    assert_eq!(sizing(app), before);
    assert_eq!(app.doc().document["drivetrain"]["chain_pitch_mm"], 12.5);
}

#[test]
fn both_panels_stay_readable_on_a_phone() {
    use egui::accesskit::Role;
    for (width, height) in [(390.0, 844.0), (360.0, 740.0), (844.0, 390.0)] {
        let context = format!("{width}x{height}");
        let mut h = harness();
        h.set_size(Vec2::new(width, height));
        for cmd in ["gear_table", "chain"] {
            app(&mut h).open_command(cmd);
            for _ in 0..5 {
                h.step();
            }
            let panel = app(&mut h).probe.layout.as_ref().unwrap().params.unwrap();
            let letters = h.query_all_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("A — "))).count();
            let aside = width > height;
            assert_eq!(letters, usize::from(aside), "{cmd} at {context}: a strip above the fields, or the whole drawing beside them");
            if cmd == "chain" {
                let combo = app(&mut h).form().unwrap().field("mode").unwrap().label.clone();
                let picker = h.query_all_by(|n| n.role() == Role::ComboBox && n.label().as_deref() == Some(combo.as_str())).next().unwrap();
                let share = if aside { 0.4 } else { 0.75 };
                assert!(picker.rect().width() > panel.width() * share, "{context}: the mode fits on one line, {:?}", picker.rect());
            } else if height > width {
                let row = h.query_all_by(|n| n.label().is_some_and(|l| l.contains("8,07"))).next().unwrap().rect();
                assert!(row.bottom() < panel.bottom() - 48.0, "{context}: the first gears show without scrolling, {row:?} in {panel:?}");
            }
            if aside {
                // On a phone on its side the drawing stays where it is while the fields scroll.
                let letter = |h: &Harness<'static, State>| {
                    h.query_all_by(|n| n.role() == Role::Button && n.label().is_some_and(|l| l.starts_with("A — "))).next().unwrap().rect()
                };
                let first = |h: &Harness<'static, State>| {
                    let field = |n: &egui_kittest::Node<'_>| {
                        matches!(n.accesskit_node().role(), Role::ComboBox | Role::TextInput)
                            && panel.contains(n.rect().center())
                            && n.rect().left() > panel.center().x - 60.0
                    };
                    h.query_all_by(|_| true).filter(field).map(|n| n.rect().top()).fold(f32::INFINITY, f32::min)
                };
                let before = (letter(&h), first(&h));
                h.event(Event::PointerMoved(panel.lerp_inside(Vec2::new(0.8, 0.6))));
                h.event(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -20.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Modifiers::NONE,
                });
                h.run_steps(20);
                let after = (letter(&h), first(&h));
                assert!(after.0 == before.0 && after.1 != before.1, "{cmd} at {context}: {before:?} {after:?}");
            }
        }
    }
}

#[test]
fn a_phone_on_its_side_names_the_internal_gear_above_the_first_gears() {
    let mut h = harness();
    let a = app(&mut h);
    let c = configurator(a);
    c.set_rear(Rear::Hub);
    c.pick("rear_product", "shimano-sg-s7001-11");
    apply_once(a);
    h.set_size(Vec2::new(844.0, 390.0));
    app(&mut h).open_command("gear_table");
    h.run_steps(5);
    let mut panel = app(&mut h).probe.layout.as_ref().unwrap().params.unwrap();
    panel.max.y -= 6.0;
    let gear = format!("{} ", app(&mut h).lang().t("driveWizard.gear"));
    for text in [gear.as_str(), "km/h"] {
        let rect = h
            .query_all_by(|n| n.label().or_else(|| n.value()).is_some_and(|l| l.contains(text)))
            .next()
            .unwrap_or_else(|| panic!("no {text}"))
            .rect();
        assert!(panel.contains_rect(rect), "{text}: {rect:?} in {panel:?}");
    }
}

/// Types `text` into a typed teeth list and leaves the box, as a person would.
fn type_teeth(h: &mut Harness<'static, State>, name: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, name).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.to_owned()));
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
}

/// R7-01: a typed list that is refused says the range of one sprocket and that
/// numbers are whole; one with too many entries is not cut short unsaid.
#[test]
fn configurator_typed_teeth_lists_say_the_range_and_whole_numbers() {
    use bikecraft_egui::i18n::Lang;
    let many: Vec<String> = (11..=25).map(|n| n.to_string()).collect();
    let many = many.join(" / ");
    let mut wrong = Vec::new();
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        for (rings, typed) in [
            (true, "50 / 34.5"),
            (true, "50 / abc"),
            (true, "50 / 101"),
            (false, "11 / 12.5"),
            (false, "7 / 11"),
            (true, "50 / 40 / 34 / 26"),
            (false, many.as_str()),
        ] {
            let mut h = harness();
            app(&mut h).settings.lang = lang;
            h.run_steps(4);
            let c = configurator(app(&mut h));
            c.set_front(Front::Rings);
            c.set_rear(Rear::Cassette);
            h.run_steps(4);
            let name = lang.t(match rings {
                true => "driveConfig.ringTeeth",
                false => "driveConfig.cogTeeth",
            });
            let before = app(&mut h).doc().document.clone();
            type_teeth(&mut h, name, typed);
            let accepted = app(&mut h).apply_panel();
            h.run_steps(4);
            let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).unwrap_or_default();
            let at = format!("{lang:?} {typed:?} accepted={accepted} {said:?}");
            println!("TEETH {at}");
            let whole = lang.t("diagram.refusal.whole");
            // One of too many is told how many the stage takes; anything else, the
            // range of one sprocket.
            let entries = typed.split(" / ").count();
            let worded = match (rings, entries) {
                (true, 4..) => said == lang.f("driveConfig.mix.ringCount", &[("max", "3")]),
                (false, 15..) => said == lang.f("driveConfig.mix.cogCount", &[("min", "2"), ("max", "14")]),
                _ => said.starts_with(name) && said.contains("100") && said.ends_with(whole),
            };
            if accepted || !worded || app(&mut h).doc().document != before {
                wrong.push(at);
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// The boxes keep typed values inside the engine's limits, so the draft is set
/// past one: what the engine then refuses is worded, marked and said once.
#[test]
fn configurator_words_an_engine_refusal_marks_its_box_and_says_it_once() {
    use bikecraft_egui::i18n::Lang;
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT as _;
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let mut h = harness();
        app(&mut h).settings.lang = lang;
        h.run_steps(4);
        configurator(app(&mut h)).state.cadence = 301.0;
        h.run_steps(4);
        let before = app(&mut h).doc().document.clone();
        assert!(!app(&mut h).apply_panel(), "{lang:?}: accepted");
        h.run_steps(8);
        assert_eq!(app(&mut h).doc().document, before, "{lang:?}: changed");
        let said = configurator(app(&mut h)).error.clone().unwrap();
        let label = lang.t("diagram.refusal.part.cadence_rpm");
        let unit = match lang {
            Lang::It => "giri/min",
            Lang::De => "U/min",
            Lang::Fr => "tr/min",
            _ => "rpm",
        };
        let (min, max) = (format!("0 {unit}"), format!("300 {unit}"));
        let expected = lang.f("geometry.range.closed", &[("field", label), ("min", &min), ("max", &max)]);
        assert_eq!(said, expected, "{lang:?}");
        let alerts = h.query_all_by(|n| n.role() == Role::Alert && n.label().is_some_and(|l| l == said)).count();
        assert_eq!(alerts, 1, "{lang:?}: alerts");
        let marked: Vec<_> = h.query_all_by(|n| n.data().invalid().is_some()).map(|n| n.accesskit_node().label()).collect();
        assert_eq!(marked, [Some(lang.t("driveConfig.cadence").to_owned())], "{lang:?}: marked box");
        configurator(app(&mut h)).state.cadence = 90.0;
        h.run_steps(4);
        assert_eq!(configurator(app(&mut h)).error, None, "{lang:?}: stays after the value changed");
    }
}

/// R8B-03: a typed cassette the window takes is saved as typed, also after the
/// window is opened on it again; one it cannot save is refused with the count.
#[test]
fn configurator_saves_a_typed_cassette_as_typed_or_refuses_it() {
    let saved = |h: &mut Harness<'static, State>| -> Vec<u64> {
        app(h).doc().document["drivetrain"]["cassette"].as_array().unwrap().iter().filter_map(|r| r["teeth"].as_u64()).collect()
    };
    let cassette = |h: &mut Harness<'static, State>, typed: &[u64]| -> bool {
        let c = configurator(app(h));
        c.set_front(Front::Rings);
        c.set_rear(Rear::Cassette);
        h.run_steps(4);
        let name = app(h).lang().t("driveConfig.cogTeeth");
        type_teeth(h, name, &typed.iter().map(u64::to_string).collect::<Vec<_>>().join(" / "));
        let accepted = app(h).apply_panel();
        h.run_steps(4);
        accepted
    };
    let mut wrong = Vec::new();
    for typed in [
        &[10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36, 40][..],
        &[10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 22, 25],
        &[10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 23],
        &[11, 13, 15, 17, 19, 21, 23, 25],
        &[11, 13, 15, 18, 21, 24, 28],
        &[11, 13],
    ] {
        let mut h = harness();
        let accepted = cassette(&mut h, typed);
        if !accepted || saved(&mut h) != typed {
            let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone());
            wrong.push(format!("{typed:?}: accepted={accepted} {said:?} saved {:?}", saved(&mut h)));
            continue;
        }
        // Opened on it again, another choice changes nothing about the cogs.
        let c = configurator(app(&mut h));
        assert!(!c.has_edits(), "{typed:?}: opening is an edit");
        c.set_tensioner(Tensioner::EccentricBb);
        h.run_steps(4);
        let c = configurator(app(&mut h));
        let cogs: Vec<u64> = c.state.plan.cogs.iter().map(|&n| u64::from(n)).collect();
        if cogs != typed {
            wrong.push(format!("{typed:?}: reopened {cogs:?}"));
        }
    }
    // One cog is under the cassette's two.
    let mut h = harness();
    let before = saved(&mut h);
    let accepted = cassette(&mut h, &[11]);
    let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).unwrap_or_default();
    let worded = app(&mut h).lang().f("driveConfig.mix.cogCount", &[("min", "2"), ("max", "14")]);
    if accepted || said != worded || saved(&mut h) != before {
        wrong.push(format!("[11]: accepted={accepted} {said:?} saved {:?}", saved(&mut h)));
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

/// A rear that takes one cog says one number, not «1 to 1».
#[test]
fn configurator_says_one_number_for_a_single_cog_rear() {
    use bikecraft_egui::i18n::Lang;
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let mut h = harness();
        app(&mut h).settings.lang = lang;
        h.run_steps(4);
        let c = configurator(app(&mut h));
        c.set_front(Front::Rings);
        c.set_rear(Rear::Cog);
        h.run_steps(4);
        type_teeth(&mut h, lang.t("driveConfig.cog"), "16 / 18");
        assert!(!app(&mut h).apply_panel());
        h.run_steps(4);
        let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).unwrap_or_default();
        assert_eq!(said.matches('1').count(), 1, "{lang:?}: {said:?}");
    }
}

/// R3-03: a sign stays with its count and no count is negative; `/`, `,`, a
/// space and a dash between two counts separate them.
#[test]
fn configurator_refuses_a_negative_count_and_saves_nothing() {
    let project = |h: &mut Harness<'static, State>| bikecraft_host::json::pretty(&app(h).doc().document);
    let mut wrong = Vec::new();
    for (rings, typed, saved) in [
        (true, "50 / -34", None),
        (true, "50 -34", None),
        (true, "-50 / 34", None),
        (true, "50/-34", None),
        (true, "50 / - 34", None),
        (true, "50, -34", None),
        (true, "50--34", None),
        (false, "11 / -13 / 15", None),
        (false, "-11 13 15", None),
        (true, "50-34", Some(vec![50, 34])),
        (true, "50 - 34", Some(vec![50, 34])),
        (true, "50- 34", Some(vec![50, 34])),
        (true, "50, 34", Some(vec![50, 34])),
        (false, "11-13-15", Some(vec![11, 13, 15])),
    ] {
        let mut h = harness();
        let c = configurator(app(&mut h));
        c.set_front(Front::Rings);
        c.set_rear(Rear::Cassette);
        h.run_steps(4);
        let before = project(&mut h);
        let name = app(&mut h).lang().t(if rings { "driveConfig.ringTeeth" } else { "driveConfig.cogTeeth" });
        type_teeth(&mut h, name, typed);
        let accepted = app(&mut h).apply_panel();
        h.run_steps(4);
        let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).unwrap_or_default();
        match saved {
            None => {
                let lang = app(&mut h).lang();
                let range = lang.f("geometry.range.closed", &[("field", name), ("min", "8"), ("max", "100")]);
                let worded = format!("{range} {}", lang.t("diagram.refusal.whole"));
                if accepted || said != worded || project(&mut h) != before {
                    wrong.push(format!("{typed:?}: accepted={accepted} {said:?}"));
                }
            }
            Some(teeth) => {
                let list = if rings { "chainrings" } else { "cassette" };
                let now: Vec<u64> = app(&mut h).doc().document["drivetrain"][list].as_array().unwrap().iter().filter_map(|r| r["teeth"].as_u64()).collect();
                if !accepted || now != teeth {
                    wrong.push(format!("{typed:?}: accepted={accepted} {said:?} saved {now:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
}

// ----- R12-01: what is typed is taken by Apply, focus lost or not ---------------

/// Writes a box the way assistive tools do: its value, without focus.
fn write_unfocused(h: &mut Harness<'static, State>, key: &str, value: &str) {
    let label = app(h).lang().t(key).to_owned();
    let target_node = h.get_by_role_and_label(egui::accesskit::Role::TextInput, &label).accesskit_node().locate().0;
    h.event(Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::SetValue,
        target_tree: egui::accesskit::TreeId::ROOT,
        target_node,
        data: Some(egui::accesskit::ActionData::Value(value.into())),
    }));
    h.run_steps(3);
}

/// The configurator with every teeth box open to typing.
fn hand_typed_gears() -> Harness<'static, State> {
    let mut h = harness();
    let c = configurator(app(&mut h));
    c.set_line(Line::Chain);
    c.set_front(Front::Rings);
    c.set_rear(Rear::Cassette);
    c.set_ring_count(2);
    c.set_speeds(12);
    c.pick("crankset", "");
    c.pick("cassette", "");
    h.run_steps(3);
    h
}

fn press_apply(h: &mut Harness<'static, State>) {
    let apply = app(h).lang().t("apply").to_owned();
    h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).click();
    h.run_steps(4);
}

fn saved_teeth(h: &mut Harness<'static, State>, key: &str) -> Vec<u64> {
    app(h).doc().document["drivetrain"][key].as_array().into_iter().flatten().filter_map(|r| r["teeth"].as_u64()).collect()
}

const THIRTEEN: &str = "10 11 12 13 14 15 16 17 19 21 24 28 33";
const THIRTEEN_LIST: [u64; 13] = [10, 11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 28, 33];

#[test]
fn apply_takes_teeth_and_numbers_typed_in_a_box_that_never_had_focus() {
    let mut h = hand_typed_gears();
    write_unfocused(&mut h, "driveConfig.ringTeeth", "46 / 30");
    write_unfocused(&mut h, "driveConfig.cogTeeth", THIRTEEN);
    write_unfocused(&mut h, "driveConfig.crankLength", "172,5");
    press_apply(&mut h);
    assert!(app(&mut h).panel().is_none(), "{:?}", app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()));
    assert_eq!(saved_teeth(&mut h, "chainrings"), [46, 30]);
    assert_eq!(saved_teeth(&mut h, "cassette"), THIRTEEN_LIST);
    assert_eq!(app(&mut h).doc().document["drivetrain"]["crank_length_mm"], json!(172.5));
}

#[test]
fn a_typed_list_apply_cannot_take_says_why_and_saves_nothing() {
    for (cogs, range) in [("abc", true), ("10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26", false)] {
        let mut h = hand_typed_gears();
        let before = app(&mut h).doc().document.clone();
        // Good rings typed beside it must not wipe the list that is not taken.
        write_unfocused(&mut h, "driveConfig.ringTeeth", "46 / 30");
        write_unfocused(&mut h, "driveConfig.cogTeeth", cogs);
        press_apply(&mut h);
        let said = app(&mut h).panel().and_then(|p| p.drive.as_ref()).and_then(|d| d.error.clone()).unwrap_or_default();
        let lang = app(&mut h).lang();
        assert_eq!(said.contains(lang.t("diagram.refusal.whole")), range, "{cogs}: {said}");
        assert!(range || said.contains("26") || said.chars().any(|c| c.is_ascii_digit()), "{cogs}: {said}");
        assert_eq!(app(&mut h).doc().document, before, "{cogs}");
    }
}

#[test]
fn a_tap_on_apply_inside_one_frame_takes_the_list_still_being_typed() {
    let mut h = hand_typed_gears();
    let label = app(&mut h).lang().t("driveConfig.cogTeeth").to_owned();
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &label).focus();
    h.run_steps(3);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(THIRTEEN.into()));
    h.run_steps(3);
    let apply = app(&mut h).lang().t("apply").to_owned();
    let pos = h.get_by_role_and_label(egui::accesskit::Role::Button, &apply).rect().center();
    h.event(Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(4);
    assert_eq!(saved_teeth(&mut h, "cassette"), THIRTEEN_LIST);
}

#[test]
fn effigear_compatibility_labels_all_six_languages_without_marks() {
    use bikecraft_egui::i18n::Lang;

    let mut doc: Value = serde_json::from_str(GRAVEL).unwrap();
    doc["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    doc["drivetrain"]["selected_chainring"] = json!(0);
    doc["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
    doc["drivetrain"]["selected_cog"] = json!(0);
    doc["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "effigear-mimic-evo-6"}});

    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
    assert!(app.load(doc, None, "opened", true));
    let scene = app.doc().drawing.scene.clone();
    let checks = scene["drivetrain"]["catalog"]["internal_drive"]["checks"].as_object().expect("effigear checks");
    for key in ["gearbox_mount", "gearbox_clearance", "drive_line"] {
        assert_eq!(checks.get(key).and_then(|c| c["status"].as_str()), Some("unknown"), "{key}: {checks:?}");
    }
    assert_eq!(checks.len(), 4, "external_sprockets plus three unknown checks expected: {checks:?}");

    let expected: [(Lang, [&str; 3]); 6] = [
        (Lang::It, ["Attacco del cambio centrale al telaio", "Spazio attorno al cambio centrale", "Linea catena o cinghia"]),
        (Lang::En, ["Gearbox mount", "Gearbox clearance", "Chainline or beltline"]),
        (Lang::De, ["Getriebeaufnahme", "Freiraum für das Getriebe", "Ketten- oder Riemenlinie"]),
        (Lang::Es, ["Anclaje de la caja de cambios", "Holgura de la caja de cambios", "Línea de cadena o correa"]),
        (Lang::Fr, ["Fixation de la boîte de vitesses", "Dégagement de la boîte de vitesses", "Ligne de chaîne ou de courroie"]),
        (Lang::Pt, ["Fixação da caixa de velocidades", "Folga da caixa de velocidades", "Linha de corrente ou correia"]),
    ];
    for (lang, labels) in expected {
        app.settings.lang = lang;
        let form = forms::build(&app, "drive_compat", &Default::default());
        let rows = form
            .fields
            .iter()
            .find_map(|f| match &f.kind {
                Kind::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .expect("compat table");
        let got: std::collections::BTreeSet<&str> = rows.iter().map(|r| r[0].as_str()).collect();
        let want: std::collections::BTreeSet<&str> = labels.into_iter().collect();
        assert_eq!(got, want, "{lang:?}");
        assert!(form.fields.iter().all(|f| !f.key.starts_with("compat_row:")), "{lang:?}: unexpected mark on Effigear rows");
    }
}

#[test]
fn explicit_mark_set_preserves_old_marks_and_skips_new_checks() {
    let install_scene = |a: &mut BikeCraftApp| {
        let scene = &mut a.doc_mut().drawing.scene["drivetrain"];
        scene["catalog"] = json!({
            "chain": {"id": null, "checks": {
                "cassette_chain": {"status": "incompatible", "required": ["HG+"], "component": ["LG"]}
            }},
            "rear": {"id": null, "checks": {
                "capacity": {"status": "incompatible", "required": 40, "component": 35}
            }},
            "gearbox": {"id": null, "checks": {
                "gearbox_mount": {"status": "unknown", "required": ["pinion_classic"], "component": null}
            }}
        });
        scene["metrics"]["sizing"]["gates"]["checks"] = Value::Null;
        scene["metrics"]["sizing"]["status"] = Value::Null;
    };

    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
    assert!(app.load(serde_json::from_str(GRAVEL).unwrap(), None, "opened", true));
    install_scene(&mut app);

    let form = forms::build(&app, "drive_compat", &Default::default());
    let marks: Vec<_> = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).collect();
    assert_eq!(marks.len(), 2, "only cassette_chain and capacity are marked: {marks:?}");
    assert_eq!(marks[0].letter, Some('A'));
    assert!(marks[0].key.ends_with(":comparison"));
    assert_eq!(marks[0].label, app.lang().t("driveWizard.cassetteChain"));
    assert_eq!(marks[0].value, "HG+");
    assert_eq!(marks[0].hint.as_deref(), Some("LG"));
    assert_eq!(marks[1].letter, Some('B'));
    assert!(marks[1].key.ends_with(":capacity_rear"));
    assert_eq!(marks[1].label, app.lang().t("driveWizard.capacity"));
    assert_eq!(marks[1].value, "40");
    assert_eq!(marks[1].hint.as_deref(), Some("35"));

    // Activate the non-numeric chip inside the UI harness and verify row focus + caption.
    let mut h = harness();
    let cassette_label = {
        let a = self::app(&mut h);
        install_scene(a);
        a.settings.flags.insert("diagram_open_drive_compat".into(), true);
        a.open_command("drive_compat");
        a.lang().t("driveWizard.cassetteChain").to_owned()
    };
    for _ in 0..4 {
        h.step();
    }
    let chip = h
        .query_all_by_role(egui::Role::Button)
        .find(|n| {
            let l = n.accesskit_node().label().unwrap_or_default();
            l.starts_with("A — ") && l.contains("HG+") && l.contains("LG")
        })
        .expect("diagram chip A with both chain families");
    chip.click();
    for _ in 0..4 {
        h.step();
    }
    let row_badge = h
        .query_all_by_role(egui::Role::Button)
        .find(|n| {
            let l = n.accesskit_node().label().unwrap_or_default();
            l.starts_with("A — ") && l.contains(&cassette_label) && !l.contains("HG+")
        })
        .expect("matching row badge A");
    assert!(row_badge.is_focused(), "row badge A should receive focus after clicking chip");
    let described = row_badge.accesskit_node().data().described_by().to_vec();
    assert!(!described.is_empty(), "row badge A should be described by a caption");
    let caption = described
        .iter()
        .find_map(|id| {
            h.query_all_by(|n| n.locate().0 == *id)
                .next()
                .and_then(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value()))
        })
        .unwrap_or_default();
    assert!(caption.contains("HG+") && caption.contains("LG"), "caption missing chain families: {caption:?}");
}

#[test]
fn effigear_mount_and_gates_application_omit_false_guidance() {
    use bikecraft_egui::i18n::Lang;

    let mut doc: Value = serde_json::from_str(GRAVEL).unwrap();
    doc["drivetrain"]["chainrings"] = json!([{"teeth": 39, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    doc["drivetrain"]["selected_chainring"] = json!(0);
    doc["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
    doc["drivetrain"]["selected_cog"] = json!(0);
    doc["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "effigear-mimic-evo-6"}});
    doc["drivetrain"]["sizing"] = json!({
        "mode": "belt",
        "belt_pitch_mm": 11.0,
        "gates": {
            "product_line": "CDX",
            "belt_part_number": "11M-108T-12CTS BLUE",
            "front_sprocket_part_number": "CT11394AA",
            "rear_sprocket_part_number": "CT1119SMN"
        }
    });
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(doc, None, "opened", true));
    let form = forms::build(&app, "drive_compat", &Default::default());
    let rows = form
        .fields
        .iter()
        .find_map(|f| match &f.kind {
            Kind::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .expect("compat table");

    let mount = rows.iter().find(|r| r[0] == Lang::En.t("driveCheck.gearbox_mount")).expect("effigear gearbox_mount row");
    assert_eq!(
        mount,
        &vec![
            "Gearbox mount".to_owned(),
            "Unverified".to_owned(),
            "Effigear MIMIC Evo 6-speed\nCheck this point in the manufacturer's documents.".to_owned(),
        ],
        "{mount:?}"
    );

    let app_row = rows.iter().find(|r| r[0] == Lang::En.t("driveCheck.application")).unwrap_or_else(|| panic!("missing gates application row in {rows:?}"));
    assert_eq!(
        app_row,
        &vec!["Intended use (Gates)".to_owned(), "Unverified".to_owned(), "Check this point in the manufacturer's documents.".to_owned()],
        "{app_row:?}"
    );
}

#[test]
fn rear_old_gets_comparison_mark_for_legacy_and_modern_hubs() {
    use bikecraft_egui::{i18n::Lang, settings::Units};

    let base_doc: Value = serde_json::from_str(GRAVEL).unwrap();
    let make = |units, doc: Value| {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, units, ..Settings::default() }, false);
        assert!(app.load(doc, None, "opened", true));
        app
    };

    // Legacy hub (mm and inches).
    let mut legacy = base_doc.clone();
    legacy["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    legacy["drivetrain"]["selected_chainring"] = json!(0);
    legacy["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
    legacy["drivetrain"]["selected_cog"] = json!(0);
    legacy["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "kindernay-vii-135-integrated"}});
    for (units, req, act) in [(Units::Millimetres, "142 mm", "135 mm"), (Units::Inches, "5.59 in", "5.31 in")] {
        let app = make(units, legacy.clone());
        let form = forms::build(&app, "drive_compat", &Default::default());
        let marks: Vec<_> = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).collect();
        let old = marks.iter().find(|f| f.label == Lang::En.t("driveCheck.rear_old")).expect("legacy rear_old mark");
        assert!(old.key.ends_with(":rear_old"), "expected rear_old kind: {}", old.key);
        assert_eq!(old.letter, Some('A'));
        assert_eq!(old.value, req);
        assert_eq!(old.hint.as_deref(), Some(act));
        // Numberless rows stay without marks.
        assert!(marks.iter().all(|f| f.label != Lang::En.t("driveCheck.rear_dropout") && f.label != Lang::En.t("driveCheck.rear_axle")));
    }

    // Modern hub (mm).
    let mut modern = base_doc;
    modern["frame"]["geometry"]["rear_old"] = json!(148.0);
    modern["wheels"]["rear"]["hub_old_mm"] = json!(148.0);
    modern["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "classified-powershift-hub-142-cd27"}});
    let app = make(Units::Millimetres, modern);
    let form = forms::build(&app, "drive_compat", &Default::default());
    let marks: Vec<_> = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).collect();
    let old = marks.iter().find(|f| f.label == Lang::En.t("driveCheck.rear_old")).expect("modern rear_old mark");
    assert!(old.key.ends_with(":rear_old"), "expected rear_old kind: {}", old.key);
    assert_eq!(old.value, "148 mm");
    assert_eq!(old.hint.as_deref(), Some("142 mm"));
}

#[test]
fn derailleur_mount_direction_follows_control_availability() {
    use bikecraft_egui::i18n::Lang;

    let mut doc: Value = serde_json::from_str(GRAVEL).unwrap();
    doc["drivetrain"]["catalog"]["rear_derailleur_id"] = json!("sram-rival-mechanical-unidentified");
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(doc, None, "opened", true));
    let form = forms::build(&app, "drive_compat", &Default::default());
    let rows = form.fields.iter().find_map(|f| match &f.kind { Kind::Table { rows, .. } => Some(rows), _ => None }).expect("compat table");
    let mount = rows.iter().find(|r| r[0] == Lang::En.t("driveWizard.mount")).expect("sram rival mount row");
    assert_eq!(
        mount,
        &vec![
            Lang::En.t("driveWizard.mount").to_owned(),
            "Unverified".to_owned(),
            "SRAM Rival mechanical Long cage, model unidentified\nCheck this point in the manufacturer's documents.".to_owned(),
        ],
        "model without mounts must omit Derailleurs direction: {mount:?}"
    );

    // Model with mounts keeps the Derailleurs direction.
    let mut doc: Value = serde_json::from_str(GRAVEL).unwrap();
    doc["drivetrain"]["catalog"]["rear_derailleur_id"] = json!(RX822);
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(doc, None, "opened", true));
    let form = forms::build(&app, "drive_compat", &Default::default());
    let rows = form.fields.iter().find_map(|f| match &f.kind { Kind::Table { rows, .. } => Some(rows), _ => None }).expect("compat table");
    let mount = rows.iter().find(|r| r[0] == Lang::En.t("driveWizard.mount")).expect("rx822 mount row");
    assert!(mount[2].contains(Lang::En.t("cmd.derailleurs")), "model with mounts keeps direction: {mount:?}");
}

#[test]
fn operandless_legacy_mark_is_omitted_while_text_array_comparison_stays_marked() {
    use bikecraft_egui::i18n::Lang;

    let mut doc: Value = serde_json::from_str(GRAVEL).unwrap();
    doc["drivetrain"]["chainrings"] = json!([{"teeth": 34, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    doc["drivetrain"]["selected_chainring"] = json!(0);
    doc["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "schlumpf-speed-drive-34t"}});
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    assert!(app.load(doc, None, "opened", true));
    let form = forms::build(&app, "drive_compat", &Default::default());
    let rows = form.fields.iter().find_map(|f| match &f.kind { Kind::Table { rows, .. } => Some(rows), _ => None }).expect("compat table");
    let marks: Vec<_> = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).collect();
    let chainline_label = Lang::En.t("driveWizard.chainline");
    let chainline = rows.iter().find(|r| r[0] == chainline_label).expect("schlumpf chainline row");
    assert_eq!(chainline[1], "Unverified");
    assert_eq!(
        chainline[2],
        "Schlumpf Speed Drive 34T integrated ring\nCheck this point in the manufacturer's documents.",
        "row must have neither invented values nor direction, with checkDocs sentence: {chainline:?}"
    );
    assert!(marks.iter().all(|f| f.label != chainline_label), "operandless chainline must not emit a mark: {marks:?}");

    // Text-array chain-family comparison keeps its mark because both operands exist.
    app.doc_mut().drawing.scene["drivetrain"]["catalog"]["chain"] = json!({
        "id": null,
        "checks": {
            "cassette_chain": {"status": "incompatible", "required": ["HG+"], "component": ["LG"]}
        }
    });
    let form = forms::build(&app, "drive_compat", &Default::default());
    let marks: Vec<_> = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).collect();
    assert!(marks.iter().all(|f| f.label != chainline_label), "chainline remains unmarked: {marks:?}");
    let cc = marks.iter().find(|f| f.label == Lang::En.t("driveWizard.cassetteChain")).expect("cassette_chain mark");
    assert!(cc.key.ends_with(":comparison"), "chain-family mismatch must use comparison, never rear_old: {}", cc.key);
    assert!(marks.iter().all(|f| !f.key.ends_with(":rear_old")), "chain mismatch alone must not emit rear_old: {marks:?}");
    assert_eq!(cc.value, "HG+");
    assert_eq!(cc.hint.as_deref(), Some("LG"));
}

#[test]
fn compat_rows_report_exact_facts_and_only_existing_controls() {
    use bikecraft_egui::i18n::Lang;

    let base: Value = serde_json::from_str(GRAVEL).unwrap();
    let check_docs = "Check this point in the manufacturer's documents.";
    let rows_for = |doc: Value| -> Vec<Vec<String>> {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
        assert!(app.load(doc, None, "opened", true));
        forms::build(&app, "drive_compat", &Default::default())
            .fields
            .into_iter()
            .find_map(|f| match f.kind {
                Kind::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .expect("compat table")
    };
    let find = |rows: &[Vec<String>], key: &str| -> Vec<String> {
        rows.iter().find(|r| r[0] == Lang::En.t(key)).unwrap_or_else(|| panic!("missing {key} in {rows:?}")).clone()
    };

    // 1. Schlumpf 34T in a shell wider than 72 mm.
    let mut schlumpf = base.clone();
    schlumpf["frame"]["geometry"]["bb_width"] = json!(73.0);
    schlumpf["drivetrain"]["chainrings"] = json!([{"teeth": 34, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    schlumpf["drivetrain"]["selected_chainring"] = json!(0);
    schlumpf["drivetrain"]["catalog"] = json!({"internal_drive": {"id": "schlumpf-speed-drive-34t"}});
    let rows = rows_for(schlumpf);
    assert_eq!(
        find(&rows, "driveCheck.shell_width"),
        vec!["Shell width", "Error", &format!("Schlumpf Speed Drive 34T integrated ring\n{check_docs}")]
    );

    // 2. Gates CDN refused by its product-line rule (urban with 19T rear < 22T).
    let mut gates = base.clone();
    gates["drivetrain"]["chainrings"] = json!([{"teeth": 39, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    gates["drivetrain"]["selected_chainring"] = json!(0);
    gates["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
    gates["drivetrain"]["selected_cog"] = json!(0);
    gates["drivetrain"]["catalog"] = Value::Null;
    gates["drivetrain"]["sizing"] = json!({
        "mode": "belt",
        "belt_pitch_mm": 11.0,
        "gates": {
            "product_line": "CDN",
            "belt_part_number": "11M-111T-12CT CDN BLACK",
            "application": "urban"
        }
    });
    let rows = rows_for(gates);
    assert_eq!(
        find(&rows, "driveCheck.application"),
        vec!["Intended use (Gates)", "Error", check_docs]
    );

    // 3-5. Enviolo City 135: no declaration, chain, belt.
    let enviolo_doc = |drive_line: Option<&str>| {
        let mut d = base.clone();
        d["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        d["drivetrain"]["selected_chainring"] = json!(0);
        d["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        d["drivetrain"]["selected_cog"] = json!(0);
        let mut cat = json!({"internal_drive": {"id": "enviolo-city-135-2023-2024"}});
        if let Some(line) = drive_line {
            cat["frame_fit"] = json!({"drive_line": line});
        }
        d["drivetrain"]["catalog"] = cat;
        d
    };
    let rows = rows_for(enviolo_doc(None));
    assert_eq!(
        find(&rows, "driveCheck.drive_line"),
        vec!["Chainline or beltline", "Unverified", &format!("Enviolo City 135 mm Solid MY2023/2024\n{check_docs}")]
    );
    assert_eq!(
        find(&rows, "driveCheck.rear_old"),
        vec![
            "Rear hub spacing (OLD)",
            "Error",
            "Enviolo City 135 mm Solid MY2023/2024\nProject: 142 mm · Catalogue: 135 mm\nDoes not match: change it under Configure."
        ]
    );
    let rows = rows_for(enviolo_doc(Some("chain")));
    assert_eq!(
        find(&rows, "driveCheck.drive_line"),
        vec!["Chainline or beltline", "Error", &format!("Enviolo City 135 mm Solid MY2023/2024\n{check_docs}")]
    );
    // Beltline 45.5 mm ± 0.5 mm matches project 45.0 mm (omitted as compatible); 47.0 mm fails.
    let mut enviolo_belt_ok = enviolo_doc(Some("belt"));
    assert!(rows_for(enviolo_belt_ok.clone()).iter().all(|r| r[0] != Lang::En.t("driveCheck.drive_line")));
    enviolo_belt_ok["drivetrain"]["cassette"][0]["chainline_mm"] = json!(47.0);
    let rows = rows_for(enviolo_belt_ok);
    assert_eq!(
        find(&rows, "driveCheck.drive_line"),
        vec!["Chainline or beltline", "Error", &format!("Enviolo City 135 mm Solid MY2023/2024\n{check_docs}")]
    );

    // 6. Configurable Pinion C1.12 without declaration and with chain declaration (no confirmed stock sprocket).
    for drive_line in [None, Some("chain")] {
        let mut pinion = base.clone();
        pinion["drivetrain"]["chainrings"] = json!([{"teeth": 39, "chainline_mm": 50.0, "thickness_mm": 3.0}]);
        pinion["drivetrain"]["selected_chainring"] = json!(0);
        pinion["drivetrain"]["cassette"] = json!([{"teeth": 26, "chainline_mm": 50.0, "thickness_mm": 2.0}]);
        pinion["drivetrain"]["selected_cog"] = json!(0);
        let mut cat = json!({"internal_drive": {"id": "pinion-c1.12"}});
        if let Some(line) = drive_line {
            cat["frame_fit"] = json!({"drive_line": line});
        }
        pinion["drivetrain"]["catalog"] = cat;
        let rows = rows_for(pinion);
        assert_eq!(
            find(&rows, "driveCheck.drive_line"),
            vec!["Chainline or beltline", "Unverified", &format!("Pinion C-Line C1.12\n{check_docs}")]
        );
    }

    // 7. Single-cog chain drive with HG54: keeps operands, omits Configure direction.
    let mut single_hg = base.clone();
    single_hg["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
    single_hg["drivetrain"]["selected_chainring"] = json!(0);
    single_hg["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
    single_hg["drivetrain"]["selected_cog"] = json!(0);
    single_hg["drivetrain"]["catalog"] = json!({"chain_id": "shimano-cn-hg54"});
    let rows = rows_for(single_hg);
    assert_eq!(
        find(&rows, "driveWizard.chainSpeeds"),
        vec!["Chain speeds", "Error", "Shimano HG-X 10-speed CN-HG54\nProject: 1 · Catalogue: 10"]
    );

    // 8. Stacked rendering at 390px: populated Details renders, empty Details is skipped.
    let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).build_ui_state(
        |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::En, ..Settings::default() }, false)).ui(ui),
        None,
    );
    h.step();
    {
        let a = app(&mut h);
        assert!(a.load(base, None, "opened", true));
        a.open_command("drive_compat");
        let scene = &mut a.doc_mut().drawing.scene["drivetrain"];
        scene["catalog"] = json!({"internal_drive": {"id": null, "checks": {"application": {"status": "unknown"}}}});
        scene["metrics"]["sizing"]["gates"] = json!({"checks": {"application": {"status": "unknown"}}});
    }
    for _ in 0..4 {
        h.step();
    }
    let details_nodes: Vec<String> = h
        .query_all_by(|n| {
            let l = n.label().unwrap_or_default();
            l.starts_with("Details:")
        })
        .map(|n| n.accesskit_node().label().unwrap_or_default().to_owned())
        .collect();
    assert!(!details_nodes.is_empty(), "populated Details line must render");
    assert!(details_nodes.iter().all(|l| l.contains(check_docs)), "unexpected Details nodes: {details_nodes:?}");
}

#[test]
fn internal_drive_status_only_rows_show_only_check_docs_except_rear_old() {
    use bikecraft_egui::i18n::Lang;

    let base: Value = serde_json::from_str(GRAVEL).unwrap();
    let check_docs = "Check this point in the manufacturer's documents.";
    let panels = ["Configure", "Wheels", "Sections", "Chainline", "Derailleurs"];
    let build = |doc: Value| -> (Vec<Vec<String>>, Vec<String>) {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
        assert!(app.load(doc, None, "opened", true));
        let form = forms::build(&app, "drive_compat", &Default::default());
        let marks = form.fields.iter().filter(|f| f.key.starts_with("compat_row:")).map(|f| f.key.clone()).collect();
        let rows = form
            .fields
            .into_iter()
            .find_map(|f| match f.kind {
                Kind::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .expect("compat table");
        (rows, marks)
    };
    let check_row = |rows: &[Vec<String>], case: &str, key: &str, status: &str, part: &str| {
        let row = rows.iter().find(|r| r[0] == Lang::En.t(key)).unwrap_or_else(|| panic!("{case}: missing {key} in {rows:?}"));
        assert_eq!(row[1], status, "{case}/{key}: {row:?}");
        let expected = format!("{part}\n{check_docs}");
        assert_eq!(row[2], expected, "{case}/{key}: must carry no invented numbers or panel direction");
        assert!(!panels.iter().any(|p| row[2].contains(p)), "{case}/{key}: {row:?}");
    };

    // Classified 142 and 148: exact matrix of wheel axle, frame_fit axle, open_slot, ebike + 42T, 38T ring.
    for (hub, old, part) in [
        ("classified-powershift-hub-142-cd27", 142.0, "Classified Powershift Hub 12 × 142 mm · CD27 (10T/11T)"),
        ("classified-powershift-hub-148-cd27", 148.0, "Classified Powershift Hub 12 × 148 mm Boost · CD27 (10T/11T)"),
    ] {
        let make = |wheel_axle: f64, fit: Value, cog42: bool| {
            let mut d = base.clone();
            d["frame"]["geometry"]["rear_old"] = json!(old);
            d["wheels"]["rear"]["hub_old_mm"] = json!(old);
            d["wheels"]["rear"]["axle_diameter_mm"] = json!(wheel_axle);
            d["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
            d["drivetrain"]["selected_chainring"] = json!(0);
            if cog42 {
                d["drivetrain"]["cassette"][9]["teeth"] = json!(42);
            }
            let mut cat = json!({"internal_drive": {"id": hub}});
            if !fit.is_null() {
                cat["frame_fit"] = fit;
            }
            d["drivetrain"]["catalog"] = cat;
            d
        };

        let (rows, _) = build(make(10.0, Value::Null, false));
        check_row(&rows, &format!("{hub}/wheel10"), "driveCheck.axle_interface", "Error", part);
        if hub == "classified-powershift-hub-142-cd27" {
            check_row(&rows, &format!("{hub}/ring38"), "driveCheck.front_chainring_min", "Error", part);
        } else {
            assert!(rows.iter().all(|r| r[0] != Lang::En.t("driveCheck.front_chainring_min")), "{hub}: 38T >= 30T");
        }

        let (rows, _) = build(make(10.0, json!({"rear_axle_diameter_mm": 12.0}), false));
        check_row(&rows, &format!("{hub}/decl12_wheel10"), "driveCheck.axle_interface", "Error", part);

        let (rows, _) = build(make(12.0, json!({"rear_axle_diameter_mm": 10.0}), false));
        check_row(&rows, &format!("{hub}/decl10_wheel12"), "driveCheck.axle_interface", "Error", part);

        let (rows, _) = build(make(12.0, json!({"rear_axle_diameter_mm": 12.0, "rear_dropout": "open_slot"}), false));
        check_row(&rows, &format!("{hub}/open_slot_both12"), "driveCheck.axle_interface", "Error", part);

        if hub == "classified-powershift-hub-148-cd27" {
            let (rows, _) = build(make(12.0, json!({"ebike": true}), true));
            check_row(&rows, "cls148/ebike_42t", "driveCheck.cassette_range_and_ebike", "Error", part);
        }
    }

    // Kindernay VII 142: 10 mm bore declared against 12 mm hub, closed_thru -> rear_axle_diameter Error, no guesses; rear_old keeps pair/panel/mark.
    {
        let mut d = base.clone();
        d["frame"]["geometry"]["rear_old"] = json!(142.0);
        d["wheels"]["rear"]["hub_old_mm"] = json!(142.0);
        d["wheels"]["rear"]["axle_diameter_mm"] = json!(12.0);
        d["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 45.0, "thickness_mm": 3.0}]);
        d["drivetrain"]["selected_chainring"] = json!(0);
        d["drivetrain"]["cassette"] = json!([{"teeth": 19, "chainline_mm": 45.0, "thickness_mm": 2.0}]);
        d["drivetrain"]["selected_cog"] = json!(0);
        d["drivetrain"]["catalog"] = json!({
            "internal_drive": {"id": "kindernay-vii-142-integrated"},
            "frame_fit": {"rear_dropout": "closed_thru", "rear_axle_diameter_mm": 10.0}
        });
        let (rows, _) = build(d.clone());
        check_row(&rows, "kindernay142", "driveCheck.rear_axle_diameter", "Error", "Kindernay VII 142 mm integrated");

        // Trigger rear_old mismatch on the same hub to confirm rear_old keeps its pair, panel, and rear_old mark.
        d["frame"]["geometry"]["rear_old"] = json!(148.0);
        d["wheels"]["rear"]["hub_old_mm"] = json!(148.0);
        let (rows, marks) = build(d);
        let old = rows.iter().find(|r| r[0] == Lang::En.t("driveCheck.rear_old")).expect("rear_old row");
        assert_eq!(
            old,
            &vec![
                "Rear hub spacing (OLD)".to_owned(),
                "Error".to_owned(),
                "Kindernay VII 142 mm integrated\nProject: 148 mm · Catalogue: 142 mm\nDoes not match: change it under Configure.".to_owned(),
            ]
        );
        assert!(marks.iter().any(|k| k.ends_with(":rear_old")), "rear_old mark kept: {marks:?}");
    }

    // Rohloff 135 CC OEM: drive_line carries no invented project value and no direction.
    for declared in [None, Some("chain"), Some("belt")] {
        let mut d = base.clone();
        d["drivetrain"]["chainrings"] = json!([{"teeth": 38, "chainline_mm": 54.0, "thickness_mm": 3.0}]);
        d["drivetrain"]["selected_chainring"] = json!(0);
        d["drivetrain"]["cassette"] = json!([{"teeth": 16, "chainline_mm": 54.0, "thickness_mm": 2.0}]);
        d["drivetrain"]["selected_cog"] = json!(0);
        let mut cat = json!({"internal_drive": {"id": "rohloff-speedhub-135-cc-oem"}});
        if let Some(line) = declared {
            cat["frame_fit"] = json!({"drive_line": line});
        }
        d["drivetrain"]["catalog"] = cat;
        let (rows, _) = build(d);
        check_row(&rows, &format!("rohloff/{declared:?}"), "driveCheck.drive_line", "Unverified", "Rohloff Speedhub 500/14 Standard 135 CC OEM");
    }
}
