//! Study payload parity, transaction boundaries and the real window frame.

use std::{fs, path::Path};

use bikecraft_egui::{
    app::BikeCraftApp,
    engine::Engine,
    forms::{self, Kind},
    i18n::Lang,
    io::{Action, Msg},
    settings::{Settings, ThemeMode},
};
use egui::{Id, Key, Vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use serde_json::{Value, json};

const STUDIES: &[&str] = &["long_john", "longtail", "tandem", "power_unit", "beam"];
const PREVIEW: &str = "window.apply";

fn example(name: &str) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap()
}

fn power_frame(document: &Value) -> &Value {
    document.get("frame").filter(|frame| frame.is_object()).unwrap_or(document)
}

fn power_frame_mut(document: &mut Value) -> &mut Value {
    if document.get("assembly_version").is_some() { &mut document["frame"] } else { document }
}

fn power_row(document: &Value) -> &Value {
    &power_frame(document)["studies"]["power_unit"]
}

fn custom_power_configuration() -> Value {
    let (sin, cos) = 15.0f64.to_radians().sin_cos();
    json!({
        "kind": "motor_gearbox",
        "housing_length_mm": 300.0, "housing_width_mm": 140.0, "housing_height_mm": 160.0,
        "housing_center_x_mm": 25.0, "housing_center_z_mm": -30.0, "rotation_deg": 15.0,
        "output_x_mm": 20.0, "output_z_mm": 5.0, "output_chainline_mm": 55.0,
        "battery_mount": "downtube_outer", "battery_length_mm": 400.0,
        "battery_width_mm": 80.0, "battery_height_mm": 90.0,
        "battery_station_pct": 60.0, "battery_gap_mm": 10.0,
        "mount_tolerance_mm": 0.8,
        "mount_pairs": [
            {"unit_mm": [0.0, 0.0, 0.0], "frame_mm": [0.0, 0.0, 0.0]},
            {"unit_mm": [10.0, 0.0, 0.0], "frame_mm": [10.0 * cos, 0.0, -10.0 * sin]}
        ],
        "source": "Round-trip fixture"
    })
}

fn apply_power_configuration(app: &mut BikeCraftApp, configuration: &Value) -> Value {
    app.open_command("power_unit");
    app.panel_mut().unwrap().sel.insert("study.preview.project".into(), json!({"configuration": configuration}).to_string());
    app.reset_draft();
    let before = app.doc().document.clone();
    let history = app.doc().history.steps().len();
    app.form_action(PREVIEW);
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), history + 1);
    let mut expected = before.clone();
    power_frame_mut(&mut expected)["studies"]["power_unit"] = json!({"configuration": configuration});
    assert_eq!(app.doc().document, expected, "Apply changes only the saved motor row");
    before
}

fn run(engine: &Engine, operation: &str, payload: Value) -> Value {
    let response = bikecraft_core::execute(&json!({"contract_version":1,"operation":operation,"payload":payload}), engine.resources());
    assert_eq!(response["ok"], true, "{operation}: {}", response["errors"]);
    response["result"].clone()
}

fn app() -> BikeCraftApp {
    BikeCraftApp::new(&egui::Context::default(), Settings::default(), false)
}

fn set(app: &mut BikeCraftApp, field: &str, value: &str) {
    let i = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
    app.panel_mut().unwrap().draft[i] = value.to_owned();
}

fn number(app: &BikeCraftApp, row: usize) -> f64 {
    let form = app.form().unwrap();
    let Kind::Table { rows, .. } = &form.field("study.results").expect("study results").kind else { panic!("table") };
    rows[row][1].split_whitespace().next().unwrap().trim_end_matches('°').replace(',', ".").parse().unwrap()
}

fn check_number(app: &BikeCraftApp, row: usize, expected: &Value, tolerance: f64) {
    let got = number(app, row);
    let expected = expected.as_f64().unwrap();
    assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
}

#[test]
fn piece_f_r2_tandem_recovery_has_no_letter_instruction() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    let a = h.state_mut().as_mut().unwrap();
    let tandem = a.engine.operation("project.special_frame.apply", json!({
        "family":"tandem", "variant":"diamond", "configuration":{"boom_x_mm":755}
    })).unwrap();
    assert!(a.load(tandem, None, "opened", true));
    a.open_command("tandem");
    settle(&mut h);
    let a = h.state().as_ref().unwrap();
    let hint = a.lang().t("letter_hint");
    assert!(h.query_by_label(a.lang().t("diagram.tandem.openRoad")).is_some());
    assert!(h.query_by_label(hint).is_none());
}

#[test]
fn piece_f_material_tandem_opens_the_study_on_a_separate_road_tab() {
    let mut a = app();
    a.new_from_starter("road");
    let tandem = a.engine.operation("project.special_frame.apply", json!({
        "document": a.doc().document, "family": "tandem", "variant": "diamond", "change_type": true,
        "configuration": {"boom_x_mm": 755.0}
    })).unwrap();
    let bytes = bikecraft_host::project::save(&tandem);
    let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
    assert!(a.load(reopened, None, "opened", true));
    let tandem_id = a.doc().id;
    let tandem_before = a.doc().document.clone();
    let tandem_steps = a.doc().history.steps().len();
    a.open_command("tandem");
    let form = a.form().unwrap();
    assert_eq!(form.field("tandem.open_road").unwrap().label, "Apri nuovo telaio Strada");
    assert_eq!(form.diagram, Some("special_tandem"));
    a.form_action("tandem.open_road");
    assert_ne!(a.doc().id, tandem_id);
    assert_eq!(a.doc().document["geometry"]["source_id"], "road");
    assert_eq!(a.doc().history.steps().len(), 1);
    assert_eq!(a.panel().unwrap().cmd, "tandem");
    let road_before = a.doc().document.clone();
    set(&mut a, "boom_x_mm", "780");
    a.form_action(PREVIEW);
    assert_eq!(a.doc().document["studies"]["tandem"]["configuration"]["boom_x_mm"], 780.0);
    a.go_to(0);
    assert_eq!(a.doc().document, road_before);
    let tandem = a.docs.iter().find(|doc| doc.id == tandem_id).unwrap();
    assert_eq!(tandem.document, tandem_before);
    assert_eq!(tandem.history.steps().len(), tandem_steps);
    assert!(!tandem.dirty());
}

#[test]
fn study_readings_match_studio_payloads() {
    for (cmd, operation, fixture, key, text, model_value, row, pointer, tolerance) in [
        ("long_john", "project.bakfiets", "bakfiets-study-document", "handlebar_deg", "10", json!(10), 0, "/pose/fork_deg", 0.051),
        ("tandem", "project.tandem", "tandem-study-document", "boom_x_mm", "720", json!(720), 0, "/ground/wheelbase_mm", 0.006),
        (
            "power_unit",
            "project.power_unit",
            "power-unit-study-document",
            "output_x_mm",
            "25",
            json!(25),
            0,
            "/output_to_rear_center_distance_mm",
            0.006,
        ),
    ] {
        let study = example(fixture);
        let mut a = app();
        assert!(a.load(study["document"].clone(), None, "opened", true), "{fixture}");
        let doc = a.doc().document.clone();
        let before = a.doc().history.steps().len();
        let mut payload = json!({"document":doc});
        if cmd == "long_john" {
            payload["handlebar_deg"] = json!(0);
        }
        let default = run(&a.engine, operation, payload.clone());
        a.open_command(cmd);
        check_number(&a, row, default.pointer(pointer).unwrap(), tolerance);
        set(&mut a, key, text);
        payload["configuration"] = default["configuration"].clone();
        if cmd == "long_john" {
            payload[key] = model_value;
        } else {
            payload["configuration"][key] = model_value;
        }
        let expected = run(&a.engine, operation, payload);
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_none(), "{cmd}: {:?}", a.panel().unwrap().error);
        assert!(!a.panel_pending(), "{cmd}");
        check_number(&a, row, expected.pointer(pointer).unwrap(), tolerance);
        assert_eq!(a.doc().history.steps().len(), before + 1, "{cmd}");
        assert_eq!(a.doc().document["geometry"], doc["geometry"]);
        assert!(a.doc().document["studies"][cmd].is_object(), "{cmd}");
    }

    let doc = example("longtail-559-406-frame");
    let mut a = app();
    assert!(a.load(doc.clone(), None, "opened", true));
    let before = a.doc().document.clone();
    a.open_command("longtail");
    let mut configuration = example("longtail-559-406-study");
    let default = run(&a.engine, "project.longtail", json!({"document":doc, "configuration":configuration}));
    check_number(&a, 0, &default["ground"]["wheelbase_mm"], 0.051);
    set(&mut a, "deck_length_mm", "830");
    set(&mut a, "rear_tire_height", "55");
    a.form_action(PREVIEW);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    configuration["deck_length_mm"] = json!(830);
    let candidate = run(
        &a.engine,
        "project.geometry",
        json!({
            "document":doc, "changes":{"rear_tire_height":55, "rear_tire_width":55}
        }),
    );
    let expected = run(&a.engine, "project.longtail", json!({"document":candidate["document"], "configuration":configuration}));
    check_number(&a, 0, &expected["ground"]["wheelbase_mm"], 0.051);
    check_number(&a, 3, &expected["deck"]["ground"]["rear_overhang_mm"], 0.051);
    assert_eq!(a.doc().document["geometry"], before["geometry"]);
    assert_eq!(a.doc().history.steps().len(), 2);
}

#[test]
fn longtail_apply_undo_and_redo_match_core_document() {
    let mut a = app();
    assert!(a.load(example("longtail-559-406-frame"), None, "opened", true));
    a.open_command("longtail");
    a.form_select("study.source", "project".into());
    let before = a.doc().document.clone();
    set(&mut a, "deck_length_mm", "830");
    let mut config = example("longtail-559-406-study");
    config["deck_length_mm"] = json!(830);
    let mut expected =
        a.engine.operation("project.longtail.apply", json!({"document":before, "configuration":config, "geometry":{}})).unwrap();
    expected["studies"]["longtail"] = json!({"source": "project", "project": {"configuration": expected["geometry"]["longtail"]}});
    a.form_action("apply_project");
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), 2);
    assert_eq!(a.doc().document, expected);
    let applied = bikecraft_host::project::save(&a.doc().document);
    a.go_to(0);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), bikecraft_host::project::save(&before));
    a.go_to(1);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), applied);
}

#[test]
fn applying_from_a_special_family_uses_studios_configuration_payload() {
    for (command, family, fixture, field, value) in [
        ("long_john", "long_john", "bakfiets-long-john-study", "bucket_length_mm", 780.0),
        ("tandem", "tandem", "tandem-two-station-study", "boom_x_mm", 720.0),
    ] {
        let mut a = app();
        let document = a
            .engine
            .operation("project.special_frame.apply", json!({"family":family, "variant":"diamond", "configuration":example(fixture)}))
            .unwrap();
        assert!(a.load(document, None, "opened", true), "{family}");
        let before = a.doc().document.clone();
        a.open_command(command);
        set(&mut a, field, &value.to_string());
        let mut configuration = before["special_frame"]["configuration"].clone();
        configuration[field] = json!(value);
        let geometry = before["geometry"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| v.is_number())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<serde_json::Map<_, _>>();
        let mut expected = a
            .engine
            .operation(
                "project.special_frame.apply",
                json!({
                    "document":before, "family":family, "variant":"diamond",
                    "name":before["geometry"]["name"], "geometry":geometry, "configuration":configuration,
                }),
            )
            .unwrap();
        expected["studies"][command]["configuration"] = expected["special_frame"]["configuration"].clone();
        if command == "long_john" {
            expected["studies"][command]["handlebar_deg"] = json!(0);
        }
        a.form_action("apply_project");
        assert!(a.panel().is_none(), "{family}: {:?}", a.panel().and_then(|panel| panel.error.as_ref()));
        assert_eq!(a.doc().history.steps().len(), 2, "{family}");
        assert_eq!(a.doc().document, expected, "{family}");
        a.go_to(0);
        assert_eq!(a.doc().document, before, "{family}");
    }
}

#[test]
fn core_errors_keep_the_document_and_last_valid_readings() {
    let mut a = app();
    assert!(a.load(example("longtail-559-406-frame"), None, "opened", true));
    a.open_command("longtail");
    let before = a.doc().document.clone();
    let wheelbase = number(&a, 0);
    set(&mut a, "deck_length_mm", "1");
    a.form_action(PREVIEW);
    let label = a.form().unwrap().field("deck_length_mm").unwrap().label.clone();
    assert!(a.panel().unwrap().error.as_ref().is_some_and(|error| error.contains(&label)));
    assert_eq!(number(&a, 0), wheelbase);
    assert_eq!(a.doc().document, before);
    assert_eq!(a.doc().history.steps().len(), 1);
    assert!(a.panel_pending());
    set(&mut a, "deck_length_mm", "830");
    a.form_action(PREVIEW);
    assert!(a.panel().unwrap().error.is_none());
    assert!(!a.panel_pending());

    // The Studio deck defaults can start ahead of a short frame's bottom
    // bracket. The controls must stay editable so the study can be recovered.
    a.close_panel();
    assert!(a.load(example("albarda-m"), None, "opened", true));
    a.open_command("longtail");
    a.form_select("study.source", "project".into());
    assert!(a.form().unwrap().field("study.results").is_none());
    set(&mut a, "deck_front_from_axle_mm", "310");
    a.form_action(PREVIEW);
    assert!(a.panel().unwrap().error.is_none());
    assert!(a.form().unwrap().field("study.results").is_some());
    assert_eq!(a.doc().history.steps().len(), 2);
}

#[test]
fn motor_study_opens_on_a_frame_without_down_tube() {
    let mut a = app();
    assert!(a.load(example("no-downtube-study"), None, "opened", true));
    a.open_command("power_unit");
    let form = a.form().unwrap();
    assert!(form.notes.is_empty(), "{:?}", form.notes);
    assert!(form.field("study.results").is_some());
    let mount = form.field("battery_mount").expect("battery mount");
    assert_eq!(mount.value, "none");
    let Kind::Choice(options) = &mount.kind else { panic!("choice") };
    assert!(options.iter().all(|(value, _)| !value.starts_with("downtube")), "{options:?}");
    assert!(form.field("housing_length_mm").is_some());

    // The battery size fields are off while there is no battery.
    for key in ["battery_length_mm", "battery_width_mm", "battery_height_mm", "battery_station_pct", "battery_gap_mm"] {
        assert!(!a.form().unwrap().field(key).expect(key).enabled, "{key}");
    }

    // A mount the project cannot host fails at once, in plain words, and keeps
    // the fields; the last good readings are not shown beside the error.
    a.form_instant("battery_mount", "rear_rack");
    let error = a.panel().unwrap().error.clone().expect("rack error");
    assert_eq!(error, "Configura un portapacchi posteriore nel progetto oppure cambia supporto batteria.");
    let form = a.form().unwrap();
    assert!(form.field("housing_length_mm").is_some());
    assert!(form.field("study.results").is_none());
    assert_eq!(form.field("battery_mount").unwrap().value, "rear_rack");
    assert!(form.notes.is_empty(), "{:?}", form.notes);
    assert!(form.field("battery_length_mm").unwrap().enabled);

    // Picking again repairs it at once, without pressing Apply.
    a.form_instant("battery_mount", "none");
    assert!(a.panel().unwrap().error.is_none());
    assert!(a.form().unwrap().field("study.results").is_some());

    // Frames that keep the down tube still offer it.
    a.close_panel();
    assert!(a.load(example("albarda-m"), None, "opened", true));
    a.open_command("power_unit");
    let form = a.form().unwrap();
    assert_eq!(form.field("battery_mount").unwrap().value, "downtube_inner");
}

type State = Option<BikeCraftApp>;

fn harness(size: Vec2, settings: Settings, render: bool) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut State| app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui),
        None,
    );
    h.step();
    h.state_mut().as_mut().unwrap().open_sample();
    settle(&mut h);
    h
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

#[test]
fn registered_windows_fit_and_cancel_without_moving_the_view() {
    for (w, h) in [(1280., 800.), (1920., 1080.)] {
        for scale in [1.0, 1.5] {
            for theme in [ThemeMode::Light, ThemeMode::Dark] {
                let mut h = harness(Vec2::new(w, h), Settings { ui_scale: scale, theme, ..Settings::default() }, false);
                for cmd in forms::commands() {
                    let app = h.state_mut().as_mut().unwrap();
                    app.open_command(cmd);
                    if !app.form().unwrap().window {
                        app.close_panel();
                        continue;
                    }
                    let before = app.probe.sheet;
                    settle(&mut h);
                    let app = h.state().as_ref().unwrap();
                    let window = app.probe.window.expect(cmd);
                    let layout = app.probe.layout.unwrap();
                    assert_eq!(app.probe.sheet, before, "{cmd}");
                    if cmd == bikecraft_egui::app::DRIVE_CONFIG {
                        assert!(h.ctx.content_rect().contains_rect(window), "{cmd} {window:?}");
                        assert!(layout.params.is_none(), "{cmd}");
                        assert!(h.ctx.memory(|m| m.top_modal_layer().is_some()), "{cmd}");
                    } else {
                        assert!(layout.work.contains_rect(window), "{cmd} {window:?}");
                        assert_eq!(layout.params, Some(window), "{cmd}");
                        assert!(h.ctx.memory(|m| m.top_modal_layer().is_none()), "{cmd}");
                        let close = app.lang().t("close");
                        h.query_all_by_label(close)
                            .find(|n| n.accesskit_node().role() == egui::Role::Button && window.contains_rect(n.rect()))
                            .expect("close in the card")
                            .focus();
                    }
                    if cmd == "long_john" {
                        // A focused study edit must ask before closing.
                        set(h.state_mut().as_mut().unwrap(), "handlebar_deg", "15");
                        h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("form-field", "handlebar_deg"))));
                    }
                    settle(&mut h);
                    h.key_press(Key::Escape);
                    settle(&mut h);
                    if cmd == "long_john" {
                        let app = h.state_mut().as_mut().unwrap();
                        assert_eq!(app.pending_cmd, Some("dismiss"));
                        app.answer_pending(Some(false));
                        settle(&mut h);
                    }
                    let app = h.state().as_ref().unwrap();
                    assert!(app.panel().is_none(), "{cmd} did not cancel");
                    assert_eq!(app.probe.sheet, before, "{cmd} moved the drawing");
                }
            }
        }
    }
}

/// The line that says which numbers differ, and its button.
const NUMBERS: &str = "study.numbers";

/// A real frame of each family, holding its own study numbers.
fn frame_of(family: &str) -> Value {
    if family == "longtail" {
        return example("longtail-wizard-project");
    }
    let fixture = if family == "tandem" { "tandem-two-station-study" } else { "bakfiets-long-john-study" };
    let payload = json!({"family":family, "variant":"diamond", "configuration":example(fixture)});
    app().engine.operation("project.special_frame.apply", payload).unwrap()
}

/// The frame's own value of a study number.
fn held<'a>(document: &'a Value, family: &str, key: &str) -> &'a Value {
    if family == "longtail" { &document["geometry"]["longtail"][key] } else { &document["special_frame"]["configuration"][key] }
}

fn kept<'a>(document: &'a Value, family: &str, key: &str) -> &'a Value {
    let study = &document["studies"][family];
    if family == "longtail" { &study["project"]["configuration"][key] } else { &study["configuration"][key] }
}

fn text(a: &BikeCraftApp, key: &str) -> String {
    let i = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("missing {key}"));
    a.panel().unwrap().draft[i].clone()
}

fn shown(a: &BikeCraftApp, key: &str) -> f64 {
    let text = text(a, key);
    forms::parse(a.settings.units, forms::Unit::Mm, &text).unwrap_or_else(|| panic!("{key}: {text:?}"))
}

fn close_to(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 0.05, "{what}: {got} vs {want}");
}

/// The line and the button's label, when the frame and the study differ.
fn line(a: &BikeCraftApp) -> Option<(String, String)> {
    a.form().unwrap().field(NUMBERS).filter(|f| !f.value.is_empty()).map(|f| (f.value.clone(), f.label.clone()))
}

/// A Long-tail frame opened from disk with a saved study that holds other numbers.
fn lt_with_study(configuration: &[(&str, f64)], geometry: Value) -> BikeCraftApp {
    let mut document = frame_of("longtail");
    let mut saved = document["geometry"]["longtail"].clone();
    for (key, value) in configuration {
        saved[*key] = json!(value);
    }
    let mut study = json!({"configuration": saved});
    if !geometry.is_null() {
        study["geometry"] = geometry;
    }
    document["studies"]["longtail"] = json!({"source": "project", "project": study});
    let mut a = app();
    assert!(a.load(document, None, "opened", true));
    a.open_command("longtail");
    a
}

fn label(a: &BikeCraftApp, key: &str) -> String {
    a.form().unwrap().field(key).unwrap().label.trim_end_matches(" (mm)").to_owned()
}

#[test]
fn the_study_button_leaves_typed_numbers_alone() {
    let mut a = lt_with_study(&[("deck_length_mm", 830.0), ("deck_width_mm", 170.0)], json!({"fork_length": 455}));
    let fork = shown(&a, "fork_length");
    set(&mut a, "deck_length_mm", "815");
    set(&mut a, "fork_length", &(fork + 2.0).to_string());
    let (said, _) = line(&a).expect("the width still differs");
    assert!(said.starts_with(&label(&a, "deck_width_mm")) && !said.contains("815"), "{said}");
    a.form_action(NUMBERS);
    assert_eq!((shown(&a, "deck_length_mm"), shown(&a, "deck_width_mm")), (815.0, 170.0));
    assert_eq!(shown(&a, "fork_length"), fork + 2.0, "a typed number of the other group");
    assert_eq!(line(&a), None, "no untouched number differs");
    assert!(a.form().unwrap().field(NUMBERS).is_some(), "the row stays: typed text is kept by row");

    // The same on the way back to the frame's numbers.
    a.form_action(PREVIEW);
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    set(&mut a, "deck_length_mm", "822");
    a.form_action(NUMBERS);
    assert_eq!(shown(&a, "deck_length_mm"), 822.0);
}

#[test]
fn apply_checks_the_study_it_would_save() {
    // Frame: deck starts 515 ahead of the axle. Study: 580. 550 long suits only the frame.
    for command in [PREVIEW, "apply_project"] {
        let mut a = lt_with_study(&[("deck_front_from_axle_mm", 580.0), ("deck_width_mm", 170.0)], Value::Null);
        let before = a.doc().document.clone();
        set(&mut a, "deck_length_mm", "550");
        a.form_action(command);
        let after = a.doc().document.clone();
        if command == PREVIEW {
            assert_eq!(after, before, "a study that cannot be solved was saved");
            assert!(a.panel().unwrap().error.is_some(), "no refusal");
            assert_eq!(text(&a, "deck_length_mm"), "550", "the draft was lost");
        } else {
            assert_eq!(held(&after, "longtail", "deck_length_mm").as_f64(), Some(550.0));
            assert_eq!(after["studies"], before["studies"], "the saved study must stay as it was");
            let said = a.lang().t("diagram.studies.kept");
            assert!(a.toasts.iter().any(|t| t.text == said), "a kept study is not announced as updated");
        }
        let (said, _) = line(&a).expect("line");
        assert!(said.starts_with(&label(&a, "deck_front_from_axle_mm")), "{command}: {said}");
    }
}

#[test]
fn a_study_saved_by_apply_configuration_opens_again() {
    // 406 wheel, deck top 310, 25 thick, 10 clearance: a 50 tyre on the frame, 60 in the study.
    let mut a = app();
    let mut document = a
        .engine
        .operation(
            "project.longtail.apply",
            json!({"document": frame_of("longtail"),
                   "configuration": {"deck_top_from_axle_mm": 310, "deck_thickness_mm": 25, "min_tire_clearance_mm": 10},
                   "geometry": {"rear_tire_height": 50}}),
        )
        .unwrap();
    let study = json!({"configuration": document["geometry"]["longtail"], "geometry": {"rear_tire_height": 60}});
    document["studies"]["longtail"] = json!({"source": "project", "project": study});
    assert!(a.load(document, None, "opened", true));
    a.open_command("longtail");
    set(&mut a, "deck_top_from_axle_mm", "292");
    a.form_action("apply_project");
    assert!(a.panel().is_none_or(|p| p.error.is_none()), "{:?}", a.panel().map(|p| &p.error));
    assert_eq!(a.doc().document["geometry"]["longtail"]["deck_top_from_axle_mm"].as_f64(), Some(292.0));

    let bytes = bikecraft_host::project::save(&a.doc().document);
    let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
    let mut b = app();
    assert!(b.load(reopened, None, "opened", true));
    b.open_command("longtail");
    b.form_action(NUMBERS);
    b.form_action(PREVIEW);
    assert!(b.panel().unwrap().error.is_none(), "{:?}", b.panel().unwrap().error);
    assert!(b.form().unwrap().field("study.error").is_none(), "the saved study does not calculate");
    assert_eq!(shown(&b, "rear_tire_height"), 60.0);
}

#[test]
fn a_saved_view_is_forgotten_when_the_frame_changes_or_the_panel_closes() {
    let mut a = with_saved_study("longtail", "deck_width_mm");
    change_frame(&mut a, "longtail", "deck_length_mm");
    a.form_action(PREVIEW);
    a.close_panel();
    a.open_command("longtail");
    close_to(shown(&a, "deck_length_mm"), held(&a.doc().document, "longtail", "deck_length_mm").as_f64().unwrap(), "reopened");

    // Saved view, then an ordinary edit away and another one back.
    set(&mut a, "deck_width_mm", "172");
    a.form_action(PREVIEW);
    let old = kept(&a.doc().document, "longtail", "deck_length_mm").as_f64().unwrap();
    close_to(shown(&a, "deck_length_mm"), old, "saved view");
    let here = a.doc().document.clone();
    let live = change_frame(&mut a, "longtail", "deck_length_mm");
    assert_ne!(live, old);
    a.commit(here.clone(), "edit", "");
    close_to(shown(&a, "deck_length_mm"), held(&here, "longtail", "deck_length_mm").as_f64().unwrap(), "back again");
}

#[test]
fn numbers_that_look_the_same_keep_the_frame_s_exact_value() {
    let payload = json!({"document": frame_of("longtail"), "configuration": {"deck_length_mm": 790.04}});
    let resized = app().engine.operation("project.longtail.apply", payload).unwrap();
    let mut saved = resized["geometry"]["longtail"].clone();
    saved["deck_length_mm"] = json!(790.0);
    saved["deck_width_mm"] = json!(170.04);
    let mut document = resized;
    document["studies"]["longtail"] = json!({"source": "project", "project": {"configuration": saved, "geometry": {"front_bsd": 600}}});
    let mut a = app();
    assert!(a.load(document, None, "opened", true));
    a.open_command("longtail");
    // Save: the saved numbers stay in sight, all but the one that reads like the frame's.
    set(&mut a, "deck_thickness_mm", "26");
    a.form_action(PREVIEW);
    a.form_action("apply_project");
    assert_eq!(held(&a.doc().document, "longtail", "deck_length_mm").as_f64(), Some(790.04));
    // The button copies the study's number, not its rounded text, and names a custom wheel.
    a.form_action(NUMBERS);
    let field = a.form().unwrap().field("front_bsd").unwrap().clone();
    let forms::Kind::Choice(options) = &field.kind else { panic!("front_bsd") };
    let chosen = text(&a, "front_bsd");
    assert!(options.iter().any(|(value, label)| *value == chosen && label.ends_with("mm")), "{chosen}: {options:?}");
    close_to(shown(&a, "deck_width_mm"), 170.04, "button");
    a.form_action("apply_project");
    let width = held(&a.doc().document, "longtail", "deck_width_mm").as_f64().unwrap();
    assert!((width - 170.04).abs() < 1e-9, "{width}");
}

#[test]
fn a_locked_rear_tyre_width_does_not_stop_a_height_the_frame_takes() {
    let mut document = frame_of("longtail");
    document["geometry"]["rear_tire_height"] = json!(50.0);
    document["geometry"]["rear_tire_width"] = json!(80.0);
    document["constraints"]["locked_fields"] = json!(["rear_tire_width"]);
    let configuration = document["geometry"]["longtail"].clone();
    document["studies"]["longtail"] =
        json!({"source": "project", "project": {"configuration": configuration, "geometry": {"rear_tire_height": 50.0}}});
    let mut a = app();
    assert!(a.load(document, None, "opened", true));
    a.open_command("longtail");
    for (field, value, command) in [("deck_width_mm", "165", PREVIEW), ("rear_tire_height", "52", "apply_project")] {
        set(&mut a, field, value);
        a.form_action(command);
        assert!(a.panel().unwrap().error.is_none(), "{field}: {:?}", a.panel().unwrap().error);
    }
    let geometry = &a.doc().document["geometry"];
    assert_eq!((geometry["rear_tire_height"].as_f64(), geometry["rear_tire_width"].as_f64()), (Some(52.0), Some(80.0)));
}

#[test]
fn apply_configuration_on_a_long_john_keeps_hand_edits_and_ends_as_a_drag_does() {
    let mut document = frame_of("long_john");
    document["geometry"]["down_tube"]["trim_start"] = json!(9.0);
    let mut a = app();
    assert!(a.load(document, None, "opened", true));
    let before = a.doc().document.clone();
    let scene = a.doc().drawing.scene.clone();
    let length = held(&before, "long_john", "bucket_length_mm").as_f64().unwrap() + 20.0;
    let dragged = a.engine.change_component(&before, &scene, "bucket", "bucket_length_mm", length).unwrap();
    a.open_command("long_john");
    set(&mut a, "bucket_length_mm", &length.to_string());
    a.form_action("apply_project");
    let typed = &a.doc().document;
    assert_eq!(typed["geometry"], dragged["geometry"]);
    assert_eq!(typed["special_frame"], dragged["special_frame"]);
    a.go_to(a.doc().history.steps().len() - 2);
    assert_eq!(a.doc().document, before, "one Undo");
}

#[test]
fn the_row_without_a_line_is_never_an_edit() {
    let mut a = with_saved_study("longtail", "deck_width_mm");
    change_frame(&mut a, "longtail", "deck_length_mm");
    let typed = shown(&a, "deck_length_mm") + 1.0;
    set(&mut a, "deck_length_mm", &typed.to_string());
    set(&mut a, "deck_width_mm", "161");
    assert_eq!(line(&a), None);
    a.close_panel();
    a.open_command("longtail");
    assert!(!a.panel_pending(), "opening is not an edit");
}

#[test]
fn the_portuguese_fork_length_is_feminine() {
    assert_eq!(Lang::Pt.t("special.bakfiets.fork_length_mm"), "Comprimento da forqueta (mm)");
}

/// The frame changed elsewhere (a drag of its handle, another edit), as one step.
fn change_frame(a: &mut BikeCraftApp, family: &str, key: &str) -> f64 {
    let document = a.doc().document.clone();
    let scene = a.doc().drawing.scene.clone();
    let next = match family {
        "long_john" => {
            let value = held(&document, family, key).as_f64().unwrap() + 10.0;
            a.engine.change_component(&document, &scene, "bucket", key, value).unwrap()
        }
        "longtail" => {
            let xy = a.doc().drawing.nodes.iter().find(|n| n.id == "joint:longtail-back-drive").unwrap().xy;
            a.engine.move_node(&document, &scene, "joint:longtail-back-drive", [f64::from(xy[0]) + 10.0, f64::from(xy[1])]).unwrap()
        }
        _ => {
            let mut configuration = document["special_frame"]["configuration"].clone();
            configuration[key] = json!(held(&document, family, key).as_f64().unwrap() + 10.0);
            let geometry: serde_json::Map<_, _> = document["geometry"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(_, v)| v.is_number())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let payload = json!({"document":document, "family":family, "variant":document["special_frame"]["variant"],
                                 "name":document["geometry"]["name"], "geometry":geometry, "configuration":configuration});
            // The same family and variant: the operation changes only this number. Studies are kept, as a drag keeps them.
            let mut next = a.engine.operation("project.special_frame.apply", payload).unwrap();
            next["studies"] = document["studies"].clone();
            next
        }
    };
    let value = held(&next, family, key).as_f64().unwrap();
    a.commit(next, "drag", "");
    value
}

const FAMILIES: [(&str, &str, &str); 3] = [
    ("longtail", "deck_length_mm", "deck_width_mm"),
    ("long_john", "bucket_length_mm", "bucket_width_mm"),
    ("tandem", "boom_x_mm", "stoker_bb_z_mm"),
];

/// A frame with a study saved on it through the panel, both holding the same numbers.
fn with_saved_study(family: &'static str, other: &str) -> BikeCraftApp {
    let mut a = app();
    assert!(a.load(frame_of(family), None, "opened", true), "{family}");
    let opened = a.doc().document.clone();
    a.open_command(family);
    assert_eq!(line(&a), None, "{family}: nothing differs yet");
    a.close_panel();
    assert_eq!((a.doc().history.steps().len(), &a.doc().document), (1, &opened), "{family}: looking wrote");
    a.open_command(family);
    let value = shown(&a, other) + 5.0;
    set(&mut a, other, &value.to_string());
    a.form_action(PREVIEW);
    assert!(a.panel().unwrap().error.is_none(), "{family}: {:?}", a.panel().unwrap().error);
    // The first save writes everything shown, and the panel keeps showing it.
    let a_key = FAMILIES.iter().find(|f| f.0 == family).unwrap().1;
    close_to(kept(&a.doc().document, family, a_key).as_f64().unwrap(), held(&opened, family, a_key).as_f64().unwrap(), family);
    close_to(shown(&a, other), value, family);
    a
}

#[test]
fn piece_f_longtail_distinguishes_study_save_and_frame_apply() {
    let mut a = with_saved_study("longtail", "deck_width_mm");
    change_frame(&mut a, "longtail", "deck_length_mm");
    let form = a.form().unwrap();
    assert_eq!(form.field(PREVIEW).unwrap().label, "Salva studio");
    assert_eq!(form.field("apply_project").unwrap().label, "Applica al telaio");
}

#[test]
fn only_edited_study_numbers_are_written() {
    for (family, dragged, other) in FAMILIES {
        for command in ["apply_project", PREVIEW] {
            let what = format!("{family} {command}");
            let mut a = with_saved_study(family, other);
            let old = kept(&a.doc().document, family, dragged).as_f64().unwrap();
            let live = change_frame(&mut a, family, dragged);
            assert_ne!(live, old, "{what}: the change did nothing");
            close_to(shown(&a, dragged), live, &format!("{what}: untouched field"));
            let (said, button) = line(&a).unwrap_or_else(|| panic!("{what}: no line"));
            let label = a.form().unwrap().field(dragged).unwrap().label.clone();
            assert!(said.starts_with(label.trim_end_matches(" (mm)")) && !said.contains("(mm)"), "{what}: {said}");
            assert_eq!(button, a.lang().t("diagram.studies.useStudy"), "{what}");

            let edited = shown(&a, other) + 3.0;
            set(&mut a, other, &edited.to_string());
            let before = a.doc().document.clone();
            let steps = a.doc().history.steps().len();
            a.form_action(command);
            assert!(a.panel().is_none_or(|p| p.error.is_none()), "{what}: {:?}", a.panel().unwrap().error);
            let after = a.doc().document.clone();
            close_to(kept(&after, family, other).as_f64().unwrap(), edited, &what);
            close_to(kept(&after, family, dragged).as_f64().unwrap(), old, &format!("{what}: the study lost a number"));
            assert_eq!(a.doc().history.steps().len(), steps + 1, "{what}");
            if command == PREVIEW {
                assert_eq!(held(&after, family, dragged), held(&before, family, dragged), "{what}");
                // The study's numbers stay in sight, and the line reads the other way.
                close_to(shown(&a, dragged), old, &what);
                let (_, button) = line(&a).unwrap_or_else(|| panic!("{what}: no way back to the frame"));
                assert_eq!(button, a.lang().t("diagram.studies.useFrame"), "{what}");
                a.form_action(NUMBERS);
                close_to(shown(&a, dragged), live, &what);
                assert!(a.panel_pending(), "{what}");
                assert_eq!(a.doc().document, after, "{what}: the button wrote");
                // Reopened, the frame's number is shown, one press from the saved one.
                assert!(a.load(after.clone(), None, "opened", true), "{what}");
                a.open_command(family);
                close_to(shown(&a, dragged), live, &what);
                a.form_action(NUMBERS);
                close_to(shown(&a, dragged), old, &what);
                a.close_panel();
                a.close_doc(a.active);
            } else {
                close_to(held(&after, family, dragged).as_f64().unwrap(), live, &format!("{what}: the drag was undone"));
                close_to(held(&after, family, other).as_f64().unwrap(), edited, &what);
            }
            a.go_to(steps - 1);
            assert_eq!(a.doc().document, before, "{what}: one Undo");
        }
    }
}

/// With a number typed and not applied, a drag on the drawing is refused: the
/// frame stays, and so does what was typed.
#[test]
fn a_drag_with_a_study_draft_open_is_refused() {
    for (family, handle, field) in [
        ("longtail", "joint:longtail-back-drive", "deck_width_mm"),
        ("long_john", "component/bucket/bucket_length_mm", "bucket_width_mm"),
        ("tandem", "component/fork/fork_length", "boom_x_mm"),
    ] {
        let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
        let app = h.state_mut().as_mut().unwrap();
        assert!(app.load(frame_of(family), None, "opened", true), "{family}");
        app.open_command(family);
        set(app, field, "321");
        let before = app.doc().document.clone();
        settle(&mut h);
        let handles = h.ctx.data(|d| d.get_temp::<Vec<(String, egui::Pos2)>>(Id::NULL.with("canvas-handle-ids"))).unwrap();
        let from = handles.iter().find(|(id, _)| id == handle).unwrap_or_else(|| panic!("{family}: no {handle}")).1;
        h.drag_at(from);
        h.step();
        h.hover_at(from + egui::vec2(40.0, 0.0));
        h.step();
        h.drop_at(from + egui::vec2(40.0, 0.0));
        settle(&mut h);
        let app = h.state().as_ref().unwrap();
        assert_eq!(app.doc().document, before, "{family}");
        assert_eq!(text(app, field), "321", "{family}: the draft was lost");
        assert_eq!(app.panel().unwrap().error.as_deref(), Some(app.lang().t("plan.pending")), "{family}: not refused");
    }
}

#[test]
fn an_emptied_optional_load_size_stays_empty() {
    let mut a = app();
    assert!(a.load(frame_of("longtail"), None, "opened", true));
    a.open_command("longtail");
    set(&mut a, "load_width_mm", "200");
    a.form_action(PREVIEW);
    assert_eq!(kept(&a.doc().document, "longtail", "load_width_mm").as_f64(), Some(200.0));
    set(&mut a, "load_width_mm", "");
    a.form_action(PREVIEW);
    assert!(kept(&a.doc().document, "longtail", "load_width_mm").is_null());
    assert_eq!(text(&a, "load_width_mm"), "");
}

#[test]
fn the_line_and_its_button_fit_a_phone() {
    for (width, height) in [(1440.0, 900.0), (390.0, 844.0), (320.0, 568.0)] {
        let shots = std::env::var("BIKECRAFT_SHOTS").ok();
        let mut h = harness(Vec2::new(width, height), Settings { lang: Lang::It, ..Settings::default() }, shots.is_some());
        let mut document = frame_of("longtail");
        let mut configuration = document["geometry"]["longtail"].clone();
        configuration["deck_length_mm"] = json!(830);
        configuration["deck_width_mm"] = json!(170);
        document["studies"]["longtail"] = json!({"source": "project", "project": {"configuration": configuration}});
        let app = h.state_mut().as_mut().unwrap();
        assert!(app.load(document, None, "opened", true));
        app.open_command("longtail");
        let (said, button) = line(app).expect("line");
        settle(&mut h);
        if let Some(dir) = &shots {
            fs::create_dir_all(dir).unwrap();
            h.render().expect("render").save(format!("{dir}/open-{width}x{height}.png")).unwrap();
        }
        // On a phone the drawing above takes most of the panel: scroll, as a finger would,
        // until the button ends just above the footer.
        let app = h.state().as_ref().unwrap();
        let window = app.probe.window.expect("window");
        let cancel = app.lang().t("cancel");
        // The field list ends above the footer's padding and rule, 16 px over its buttons.
        let footer = h.get_by_role_and_label(egui::Role::Button, cancel).rect().top() - 16.0;
        let hidden = h.get_by_role_and_label(egui::Role::Button, &button).rect().bottom() - (footer - 2.0);
        if hidden > 0.0 {
            h.event(egui::Event::PointerMoved(egui::pos2(window.center().x, footer - 20.0)));
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -hidden),
                modifiers: Default::default(),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            for _ in 0..4 {
                settle(&mut h);
            }
        }
        let line = h.get_by_label(&said).rect();
        let pressed = h.get_by_role_and_label(egui::Role::Button, &button);
        let rect = pressed.rect();
        for (what, r) in [("line", line), ("button", rect)] {
            assert!(window.expand(0.5).contains_rect(r), "{width}x{height} {what} {r:?} outside {window:?}");
            assert!(r.bottom() <= footer, "{width}x{height} {what} {r:?} under the footer at {footer}");
        }
        assert!(rect.height() >= 43.5, "{width}x{height}: {rect:?}");
        if let Some(dir) = &shots {
            h.render().expect("render").save(format!("{dir}/line-{width}x{height}.png")).unwrap();
        }
        h.get_by_role_and_label(egui::Role::Button, &button).focus();
        settle(&mut h);
        h.key_press(Key::Enter);
        settle(&mut h);
        let app = h.state().as_ref().unwrap();
        assert_eq!(text(app, "deck_length_mm"), "830", "{width}x{height}: the keyboard did not press it");
    }
}

#[test]
fn the_line_after_apply_says_what_its_message_says() {
    // Study: deck starts 580 ahead of the axle. 550 long suits only the frame, so the study is kept.
    // 800 is what the frame and the study already hold.
    for (length, key) in [("550", "diagram.studies.kept"), ("800", "diagram.studies.unchanged"), ("820", "diagram.studies.saved")] {
        let mut a = lt_with_study(&[("deck_front_from_axle_mm", 580.0), ("deck_width_mm", 170.0)], Value::Null);
        let line = |a: &BikeCraftApp| a.form().unwrap().field("study.saved").unwrap().label.clone();
        set(&mut a, "deck_length_mm", length);
        a.form_action("apply_project");
        let said = a.lang().t(key);
        assert!(a.toasts.iter().any(|t| t.text == said), "{length}: message");
        assert_eq!(line(&a), said, "{length}: the line in the panel");
        a.close_panel();
        a.open_command("longtail");
        assert_eq!(line(&a), "", "{length}: reopened");
        set(&mut a, "deck_width_mm", "171");
        a.form_action("apply_project");
        assert!(!line(&a).is_empty(), "{length}: answered again");
        a.go_to(a.doc().history.steps().len() - 2);
        assert_eq!(line(&a), "", "{length}: that Apply was undone");
    }
}

/// 406 wheel, deck top 310, 25 thick, 10 clearance, a 50 tyre on the frame: a study
/// saved with `deck` and a 60 tyre, then deck 292 applied to the frame.
fn study_after_deck_292(deck: f64) -> BikeCraftApp {
    let mut a = app();
    let mut document = a
        .engine
        .operation(
            "project.longtail.apply",
            json!({"document": frame_of("longtail"),
                   "configuration": {"deck_top_from_axle_mm": 310, "deck_thickness_mm": 25, "min_tire_clearance_mm": 10},
                   "geometry": {"rear_tire_height": 50}}),
        )
        .unwrap();
    let mut configuration = document["geometry"]["longtail"].clone();
    configuration["deck_top_from_axle_mm"] = json!(deck);
    let study = json!({"configuration": configuration, "geometry": {"rear_tire_height": 60}});
    document["studies"]["longtail"] = json!({"source": "project", "project": study});
    assert!(a.load(document, None, "opened", true));
    a.open_command("longtail");
    set(&mut a, "deck_top_from_axle_mm", "292");
    a.form_action("apply_project");
    assert!(a.panel().is_none_or(|p| p.error.is_none()), "{:?}", a.panel().map(|p| &p.error));
    assert_eq!(a.doc().document["geometry"]["longtail"]["deck_top_from_axle_mm"].as_f64(), Some(292.0));
    a
}

#[test]
fn a_saved_study_calculates_under_the_study_s_rules() {
    // Deck 292 with the 60 tyre is a tight clearance; deck 310 is a clear one.
    for deck in [292.0, 310.0] {
        let a = study_after_deck_292(deck);
        let bytes = bikecraft_host::project::save(&a.doc().document);
        let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
        let mut b = app();
        assert!(b.load(reopened, None, "opened", true));
        b.open_command("longtail");
        b.form_action(NUMBERS);
        b.form_action(PREVIEW);
        assert!(b.panel().unwrap().error.is_none(), "{deck}: {:?}", b.panel().unwrap().error);
        assert!(b.form().unwrap().field("study.error").is_none(), "{deck}: the saved study does not calculate");
        assert_eq!(shown(&b, "rear_tire_height"), 60.0, "{deck}");
    }
}

#[test]
fn the_frame_still_refuses_a_deck_its_tyre_touches() {
    let mut a = study_after_deck_292(310.0);
    a.open_command("longtail");
    let before = a.doc().document.clone();
    set(&mut a, "deck_top_from_axle_mm", "260");
    a.form_action("apply_project");
    assert!(a.panel().unwrap().error.is_some());
    assert_eq!(a.doc().document, before);
}

#[test]
fn a_deck_the_tyre_touches_names_the_clearance_it_needs() {
    let mut a = study_after_deck_292(310.0);
    a.open_command("longtail");
    set(&mut a, "deck_top_from_axle_mm", "260");
    a.form_action("apply_project");
    let error = a.panel().unwrap().error.clone().expect("the frame refuses the deck");
    let why = a.lang().f("diagram.refusal.deckTyre", &[("clearance", "10 mm")]);
    assert!(error.contains(&why), "{error}");
}

/// A saved study no frame can calculate (its deck ends ahead of the rear axle) is
/// kept as it is, and both the message and the calculation name that limit.
#[test]
fn a_kept_study_that_cannot_be_calculated_says_why() {
    let mut a = lt_with_study(&[("deck_front_from_axle_mm", 580.0), ("deck_length_mm", 550.0)], Value::Null);
    let saved = a.doc().document["studies"].clone();
    let why = a.lang().t("longtail.error.deckBehind");
    set(&mut a, "deck_width_mm", "171");
    a.form_action("apply_project");
    assert!(a.panel().is_none_or(|p| p.error.is_none()), "{:?}", a.panel().map(|p| &p.error));
    assert_eq!(a.doc().document["geometry"]["longtail"]["deck_width_mm"].as_f64(), Some(171.0));
    assert_eq!(a.doc().document["studies"], saved);
    let said = format!("{} {why}", a.lang().t("diagram.studies.keptBroken"));
    assert!(a.toasts.iter().any(|t| t.text == said), "{:?}", a.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
    assert_eq!(a.form().unwrap().field("study.saved").unwrap().label, said);
    a.form_action(NUMBERS);
    a.form_action(PREVIEW);
    let error = a.panel().unwrap().error.clone().expect("the study cannot be calculated");
    assert!(error.contains(why), "{error}");
}

#[test]
fn the_updated_line_only_answers_an_apply_made_in_this_panel() {
    let mut a = with_saved_study("longtail", "deck_width_mm");
    let saved = |a: &BikeCraftApp| a.form().unwrap().field("study.saved").is_some_and(|line| !line.label.is_empty());
    assert!(saved(&a), "after Apply");
    a.close_panel();
    a.open_command("longtail");
    assert!(!saved(&a), "opening a saved study");
    set(&mut a, "deck_width_mm", "171");
    a.form_action(PREVIEW);
    assert!(saved(&a), "after the second Apply");
    a.go_to(a.doc().history.steps().len() - 2);
    assert!(!saved(&a), "that Apply was undone");
}

#[test]
fn the_deck_start_label_keeps_its_direction_and_no_fixed_unit() {
    for lang in Lang::ALL {
        let mut a = BikeCraftApp::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false);
        assert!(a.load(frame_of("longtail"), None, "opened", true));
        a.open_command("longtail");
        let label = a.form().unwrap().field("deck_front_from_axle_mm").unwrap().label.clone();
        assert!(label.contains("(+ ") && !label.contains("mm"), "{}: {label}", lang.code());
    }
}

#[test]
fn long_john_handles_name_their_numbers_as_the_panel_does() {
    for lang in Lang::ALL {
        let mut h = harness(Vec2::new(1440.0, 900.0), Settings { lang, ..Settings::default() }, false);
        assert!(h.state_mut().as_mut().unwrap().load(frame_of("long_john"), None, "opened", true));
        settle(&mut h);
        for key in ["fork_length_mm", "fork_offset_mm", "front_tire_radius_mm", "bucket_length_mm", "bucket_height_mm"] {
            let name = lang.t(&format!("special.bakfiets.{key}")).trim_end_matches(" (mm)").to_owned();
            let named = h.query_all_by_label_contains(&format!(" · {name} · ")).next().is_some();
            assert!(named, "{}: no handle named {name}", lang.code());
        }
        for raw in ["length mm", "offset mm", "height mm", "radius mm"] {
            assert!(h.query_all_by_label_contains(raw).next().is_none(), "{}: a raw key, {raw}", lang.code());
        }
    }
}

#[test]
fn window_apply_saves_the_study_and_cancel_discards_only_unapplied_edits() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings { lang: Lang::En, ..Settings::default() }, false);
    {
        let a = h.state_mut().as_mut().unwrap();
        a.open_command("long_john");
        set(a, "handlebar_deg", "15");
    }
    settle(&mut h);
    h.get_by_label("Save study").click();
    settle(&mut h);
    let preview = h.state().as_ref().unwrap();
    assert!(!preview.panel_pending());
    assert!(preview.panel().unwrap().error.is_none());
    assert!(number(preview, 0).abs() > 0.1);
    let a = h.state_mut().as_mut().unwrap();
    set(a, "handlebar_deg", "20");
    settle(&mut h);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    let a = h.state_mut().as_mut().unwrap();
    assert!(a.panel().is_none());
    assert_eq!(a.doc().history.steps().len(), 2);
    a.open_command("long_john");
    assert_eq!(a.form().unwrap().field("handlebar_deg").unwrap().value, "15");
}

#[test]
fn saved_studies_round_trip_and_follow_history_while_open() {
    for (cmd, field, first, second) in
        [("long_john", "handlebar_deg", "10", "15"), ("longtail", "deck_length_mm", "830", "840"), ("tandem", "boom_x_mm", "720", "725")]
    {
        let mut a = app();
        let example_name = if cmd == "longtail" { "longtail-559-406-frame" } else { "albarda-m" };
        assert!(a.load(example(example_name), None, "opened", true));
        let original = a.doc().document.clone();
        a.open_command(cmd);
        let default = a.form().unwrap().field(field).unwrap().value.clone();
        assert_ne!(default, first);
        a.form_action(PREVIEW);
        assert_eq!(a.doc().history.steps().len(), 1, "{cmd}: unchanged Apply");
        set(&mut a, field, first);
        a.form_action(PREVIEW);
        set(&mut a, field, second);
        assert!(a.apply_panel());
        assert_eq!(a.doc().history.steps().len(), 3, "{cmd}: two changed confirmations");
        assert!(a.panel().unwrap().sel.is_empty());
        assert!(!a.panel_pending());
        let next = a.doc().document.clone();
        assert_eq!(next["geometry"], original["geometry"]);
        let input = |a: &BikeCraftApp| a.form().unwrap().field(field).unwrap().value.clone();
        assert_eq!(input(&a), second);
        a.go_to(0);
        assert_eq!(input(&a), default);
        assert_eq!(a.doc().document, original);
        a.go_to(1);
        assert_eq!(input(&a), first);
        a.go_to(2);
        assert_eq!(input(&a), second);
        let bytes = bikecraft_host::project::save(&next);
        let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
        assert_eq!(bikecraft_host::project::save(&reopened["studies"]), bikecraft_host::project::save(&next["studies"]));
        let assembly = bikecraft_core::assembly::promote_document(&reopened).unwrap();
        assert_eq!(assembly["frame"]["studies"], reopened["studies"]);
        let assembly = bikecraft_core::assembly::normalize(&assembly).unwrap();
        assert!(a.load(assembly, None, "opened", true));
        a.open_command(cmd);
        assert_eq!(input(&a), second);
        assert!(forms::studi::tree(&a).iter().flat_map(|group| &group.rows).any(|row| row.cmd == cmd));

        let mut malformed = next;
        malformed["studies"][cmd] = json!([]);
        assert!(a.engine.normalize(&malformed).is_err());
    }
}

#[test]
fn longtail_sources_keep_their_own_saved_dimensions() {
    let mut a = app();
    assert!(a.load(example("longtail-559-406-frame"), None, "opened", true));
    a.open_command("longtail");
    a.form_select("study.source", "project".into());
    set(&mut a, "deck_length_mm", "830");
    a.form_select("study.source", "preset".into());
    assert_eq!(a.form().unwrap().field("study.source").unwrap().value, "project");
    assert!(a.panel_pending(), "switch must keep the uncommitted project draft");
    a.form_action(PREVIEW);
    a.form_select("study.source", "preset".into());
    set(&mut a, "deck_length_mm", "840");
    a.form_action(PREVIEW);
    assert_eq!(a.doc().history.steps().len(), 3);
    let longtail = &a.doc().document["studies"]["longtail"];
    assert_eq!(longtail["source"], "preset");
    assert_eq!(longtail["preset"]["configuration"]["deck_length_mm"].as_f64(), Some(840.0));
    assert_eq!(longtail["project"]["configuration"]["deck_length_mm"].as_f64(), Some(830.0));
    a.form_select("study.source", "project".into());
    assert_eq!(a.form().unwrap().field("deck_length_mm").unwrap().value, "830");
    a.go_to(0);
    a.go_to(1);
    assert_eq!(a.form().unwrap().field("deck_length_mm").unwrap().value, "830");
    a.go_to(2);
    assert_eq!(a.form().unwrap().field("deck_length_mm").unwrap().value, "840");
}

#[test]
fn study_fields_have_two_disjoint_localized_diagrams() {
    for (cmd, expected) in [("long_john", 15), ("longtail", 19), ("tandem", 17)] {
        let mut a = app();
        a.open_sample();
        a.open_command(cmd);
        let form = a.form().unwrap();
        let mut current = None;
        let mut letters = String::new();
        let mut groups = 0;
        for field in &form.fields {
            if let Kind::PanelDiagram(view) = field.kind {
                current = Some(view);
                groups += 1;
            }
            if matches!(field.kind, Kind::Number { .. } | Kind::Choice(_)) && field.key != "study.source" {
                let view = current.expect("numeric field belongs to a drawing");
                let prefix = format!("diagram.{view}");
                letters.push(field.letter.expect("field has a badge"));
                for lang in Lang::ALL {
                    assert!(lang.has(&format!("{prefix}.{}", field.key)));
                    assert!(lang.has(&format!("{prefix}.title")));
                }
                let marks = Lang::En.t(&format!("{prefix}.marks"));
                assert!(marks.split(';').any(|entry| entry.split(' ').next() == Some(field.key.as_str())));
            }
        }
        assert_eq!(groups, 2);
        assert_eq!(letters, ('A'..='Z').take(expected).collect::<String>());
    }
}

#[test]
fn study_tabs_change_view_and_reach_the_matching_fields() {
    let mut h = harness(Vec2::new(390.0, 844.0), Settings { lang: Lang::En, ..Settings::default() }, false);
    h.state_mut().as_mut().unwrap().open_command("longtail");
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Tab, "Wheels and frame").click();
    settle(&mut h);
    assert!(h.query_by_label("I — Front rim").is_some());
    h.get_by_role_and_label(egui::Role::Tab, "Deck and load").click();
    settle(&mut h);
    assert!(h.query_by_label("I — Front rim").is_none());
    assert!(h.query_by_label("B — Deck length").is_some());
}

/// The motor study's drawing: each of the 14 numbers has a letter, a datum in every
/// language, a tagged line on the picture and a place for its letter; the drawing follows
/// the battery support; a letter focuses its field.
#[test]
fn motor_study_draws_its_numbers() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    h.state_mut().as_mut().unwrap().open_command("power_unit");
    settle(&mut h);
    let form = h.state().as_ref().unwrap().form().unwrap().clone();
    let lettered: Vec<(char, &str)> = form.fields.iter().filter_map(|f| Some((f.letter?, f.key.as_str()))).collect();
    assert_eq!(lettered.iter().map(|(l, _)| *l).collect::<String>(), "ABCDEFGHIJKLMN");
    assert!(form.diagram == Some("motor"));
    // The lit field's lines take the accent from attributes the widget adds, so a tagged element
    // carries no stroke of its own (a repeated attribute is not an SVG).
    for (id, keys) in [("motor", 14), ("motor-outer", 14), ("motor-rack", 14), ("motor-none", 9)] {
        let svg = Lang::En.t(&format!("diagram.{id}.svg"));
        let marks = Lang::En.t(&format!("diagram.{id}.marks"));
        for tag in svg.split('<').filter(|e| e.contains("data-d=")) {
            let tag = tag.split('>').next().unwrap();
            assert!(!tag.contains(" stroke=") && !tag.contains(" stroke-width="), "{id}: {tag}");
        }
        let mut places = Vec::new();
        for &(_, key) in lettered.iter().filter(|(_, key)| id != "motor-none" || !key.starts_with("battery")) {
            assert!(svg.contains(&format!(r#"data-d="{key}""#)), "{id} {key}: no line on the drawing");
            let place = marks
                .split(';')
                .find_map(|m| m.strip_prefix(key)?.strip_prefix(' '))
                .unwrap_or_else(|| panic!("{id} {key}: no letter place"));
            let place: Vec<f32> = place.split(' ').map(|v| v.parse().unwrap()).collect();
            assert!(place.iter().all(|v| (0.0..=1.0).contains(v)), "{id} {key}: inside the picture");
            places.push([place[0], place[1]]);
        }
        assert_eq!(places.len(), keys, "{id}");
        assert_eq!(marks.split(';').count(), keys, "{id}: no letter without a field");
        // The marks keep 24 pt letters disjoint in a 520 x 232 pt picture; narrower
        // pictures fall back to the disjoint chip row (checked rendered below).
        for (i, a) in places.iter().enumerate() {
            for b in &places[i + 1..] {
                let (dx, dy) = ((a[0] - b[0]).abs() * 520.0, (a[1] - b[1]).abs() * 232.0);
                assert!(dx >= 24.0 || dy >= 24.0, "{id}: {a:?} and {b:?}: letters overlap");
            }
        }
    }
    for &(_, key) in &lettered {
        for lang in Lang::ALL {
            assert!(lang.has(&format!("diagram.motor.{key}")), "{key}: datum in {}", lang.code());
        }
    }
    for key in ["battery_station_pct", "battery_gap_mm"] {
        for lang in Lang::ALL {
            assert!(lang.has(&format!("diagram.motor-rack.{key}")), "rack {key}: datum in {}", lang.code());
        }
    }
    // A letter asks for its field; the drawing stays at the top of the window while the fields scroll.
    let lang = h.state().as_ref().unwrap().lang();
    let name = |i: usize| format!("{} — {}", lettered[i].0, form.field(lettered[i].1).unwrap().label);
    let top = h.get_by_role_and_label(egui::Role::Button, &name(0)).rect().min;
    for i in [1, 13] {
        h.get_by_role_and_label(egui::Role::Button, &name(i)).click();
        h.run();
        let key = lettered[i].1;
        assert!(h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", key)))), "{key} takes the focus");
        assert!(h.query_by_label(lang.t(&format!("diagram.motor.{key}"))).is_some(), "{key}: its datum is under the drawing");
        assert_eq!(h.get_by_role_and_label(egui::Role::Button, &name(0)).rect().min, top, "{key}: the drawing does not scroll away");
    }
    // The rendered card, not the marks alone: every letter target measures at least
    // 24 pt and no two targets intersect, at the default width and across the
    // supported resized widths (narrow cards use the chip row, wide ones the drawing).
    let intersects = |a: &egui::Rect, b: &egui::Rect| a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y;
    let mut prefs = h.state().as_ref().unwrap().prefs();
    for width in [304.0f32, 248.0, 360.0, 420.0, 560.0] {
        prefs.wide_card.size = Some([width, 720.0]);
        h.state_mut().as_mut().unwrap().set_prefs(prefs);
        settle(&mut h);
        let mut rects = Vec::new();
        for (i, (letter, ..)) in lettered.iter().enumerate() {
            let r = h.get_by_role_and_label(egui::Role::Button, &name(i)).rect();
            assert!(r.width() >= 24.0 && r.height() >= 24.0, "{width}: {letter} target is {:?}", r.size());
            rects.push(r);
        }
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!intersects(a, b), "{width}: {a:?} intersects {b:?}");
            }
        }
    }
}

/// Fourteen letters are not fourteen Tab stops.
#[test]
fn motor_drawing_letters_are_not_tab_stops() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    h.state_mut().as_mut().unwrap().open_command("power_unit");
    settle(&mut h);
    let mut seen = Vec::new();
    for _ in 0..4 {
        h.key_press(Key::Tab);
        settle(&mut h);
        let form = h.state().as_ref().unwrap().form().unwrap();
        let at = form.fields.iter().find(|f| h.ctx.memory(|m| m.has_focus(Id::NULL.with(("form-field", &f.key)))));
        seen.push(at.map(|f| f.key.clone()).unwrap_or_else(|| format!("{:?}", h.ctx.memory(|m| m.focused()))));
    }
    // The number fields are consecutive, with no diagram badge in between.
    assert!(seen.windows(2).any(|fields| fields == ["rotation_deg", "housing_length_mm"]), "{seen:?}");
}

/// With no battery the battery letters leave the drawing and a line says why; the drawing and
/// the caption of M follow the support.
#[test]
fn motor_drawing_follows_the_battery_support() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    h.state_mut().as_mut().unwrap().open_command("power_unit");
    settle(&mut h);
    let a = h.state_mut().as_mut().unwrap();
    a.form_instant("battery_mount", "downtube_outer");
    assert!(a.form().unwrap().diagram == Some("motor-outer"));
    a.form_instant("battery_mount", "none");
    let form = a.form().unwrap().clone();
    assert!(form.diagram == Some("motor-none"));
    assert!(form.field("battery_mount").unwrap().hint.is_some(), "it says why the battery sizes are off");
    settle(&mut h);
    let letter = |key: &str| format!("{} — {}", form.field(key).unwrap().letter.unwrap(), form.field(key).unwrap().label);
    assert!(h.query_by_role_and_label(egui::Role::Button, &letter("housing_length_mm")).is_some());
    assert!(form.field("battery_length_mm").unwrap().letter.is_none(), "no letter for an off field");
}

/// On a phone the 14 letters leave the picture for rows of chips under it (nothing covers the
/// housing or the crank axis), none outside the window and none on another.
#[test]
fn motor_drawing_letters_are_chips_on_a_phone() {
    let mut h = harness(Vec2::new(390.0, 844.0), Settings::default(), false);
    h.state_mut().as_mut().unwrap().open_command("power_unit");
    settle(&mut h);
    let form = h.state().as_ref().unwrap().form().unwrap().clone();
    let rects: Vec<egui::Rect> = form
        .fields
        .iter()
        .filter_map(|f| Some(h.get_by_role_and_label(egui::Role::Button, &format!("{} — {}", f.letter?, f.label)).rect()))
        .collect();
    assert_eq!(rects.len(), 14);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(390.0, 844.0));
    for (i, a) in rects.iter().enumerate() {
        assert!(screen.contains_rect(*a), "{a:?} is on the screen");
        assert!(rects[i + 1..].iter().all(|b| !a.intersects(*b)), "{a:?} overlaps another letter");
    }
    // A row of chips is a row: the letters are lined up, not spread over the picture.
    let rows: std::collections::BTreeSet<i32> = rects.iter().map(|r| r.center().y as i32).collect();
    assert!(rows.len() <= 3, "{rows:?}");
}

#[test]
fn motor_production_file_round_trip_matrix() {
    let configuration = custom_power_configuration();
    let mut a = app();
    assert!(a.load(example("albarda-m"), None, "opened", true));
    apply_power_configuration(&mut a, &configuration);
    let applied = a.doc().document.clone();

    // Production frame-only save -> open preserves the complete row.
    let reopened = bikecraft_host::project::open(&bikecraft_host::project::save(&applied), a.engine.resources()).unwrap();
    assert!(bikecraft_host::json::same(power_row(&reopened), power_row(&applied)));
    let mut panel = app();
    assert!(panel.load(reopened.clone(), None, "opened", true));
    panel.open_command("power_unit");
    let shown = panel.form().unwrap().field("housing_length_mm").unwrap().value.replace(',', ".").parse::<f64>().unwrap();
    assert_eq!(shown, 300.0);

    // Promotion and a second Apply inside the assembly keep the row in `frame`.
    let assembly = bikecraft_core::assembly::promote_document(&reopened).unwrap();
    let reopened_assembly = bikecraft_host::project::open(&bikecraft_host::project::save(&assembly), a.engine.resources()).unwrap();
    assert!(bikecraft_host::json::same(power_row(&reopened_assembly), power_row(&applied)));
    assert!(reopened_assembly["studies"]["power_unit"].is_null(), "no root-level duplicate");
    let mut second = configuration.clone();
    second["housing_length_mm"] = json!(333.0);
    second["source"] = json!("Assembly round-trip");
    let mut assembled = app();
    assert!(assembled.load(reopened_assembly, None, "opened", true));
    apply_power_configuration(&mut assembled, &second);
    let assembled = assembled.doc().document.clone();
    let reopened_second = bikecraft_host::project::open(&bikecraft_host::project::save(&assembled), a.engine.resources()).unwrap();
    assert!(bikecraft_host::json::same(power_row(&reopened_second), power_row(&assembled)));

    // A legacy file stays legacy until an explicit Apply; no row is fabricated.
    let legacy = example("albarda-m");
    let legacy = bikecraft_host::project::open(&bikecraft_host::project::save(&legacy), a.engine.resources()).unwrap();
    assert!(power_row(&legacy).is_null());
    let legacy = bikecraft_host::project::open(&bikecraft_host::project::save(&legacy), a.engine.resources()).unwrap();
    assert!(power_row(&legacy).is_null());

    // Malformed rows are rejected by the production opener, not normalized away.
    let mut malformed_rows = vec![json!([])];
    let mut unknown = power_row(&applied).clone();
    unknown["configuration"]["unknown_field"] = json!(1);
    malformed_rows.push(unknown);
    let mut mount = power_row(&applied).clone();
    mount["configuration"]["battery_mount"] = json!("hub_motor");
    malformed_rows.push(mount);
    let mut dimension = power_row(&applied).clone();
    dimension["configuration"]["housing_length_mm"] = json!(1);
    malformed_rows.push(dimension);
    let mut pairs = power_row(&applied).clone();
    pairs["configuration"]["mount_pairs"] = json!([{"unit_mm": [0, 0, 0], "frame_mm": [0, 0, 0]}]);
    malformed_rows.push(pairs);
    for row in malformed_rows {
        let mut malformed = applied.clone();
        power_frame_mut(&mut malformed)["studies"]["power_unit"] = row;
        assert!(bikecraft_host::project::open(&bikecraft_host::project::save(&malformed), a.engine.resources()).is_err());
    }
}

#[test]
fn motor_saved_mount_is_repairable_after_file_reopen() {
    for (fixture, invalid_mount) in [("no-downtube-study", "downtube_outer"), ("albarda-m", "rear_rack")] {
        let mut base = app();
        assert!(base.load(example(fixture), None, "opened", true));
        let mut document = base.doc().document.clone();
        let mut configuration = custom_power_configuration();
        configuration["battery_mount"] = json!(invalid_mount);
        power_frame_mut(&mut document)["studies"]["power_unit"] = json!({"configuration": configuration});
        let reopened = bikecraft_host::project::open(&bikecraft_host::project::save(&document), base.engine.resources())
            .unwrap_or_else(|error| panic!("{fixture}: host validation belongs to the study, not file parsing: {error:?}"));
        let mut a = app();
        assert!(a.load(reopened, None, "opened", true), "{fixture}");
        a.open_command("power_unit");
        let form = a.form().unwrap();
        let mount = form.field("battery_mount").unwrap();
        assert_eq!(mount.value, invalid_mount, "{fixture}");
        let Kind::Choice(options) = &mount.kind else { panic!("choice") };
        assert!(options.iter().any(|(value, _)| value == invalid_mount), "{fixture}: invalid current mount is visible");
        let repair = a.lang().t("diagram.pu.repairMount");
        assert!(form.notes.iter().any(|note| note == repair), "{fixture}: {form:?}", form = form.notes);

        // Invalid Apply is atomic: committed bytes and history do not move.
        let committed = a.doc().document.clone();
        let history = a.doc().history.steps().len();
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_some(), "{fixture}");
        assert_eq!(a.doc().document, committed, "{fixture}");
        assert_eq!(a.doc().history.steps().len(), history, "{fixture}");

        // Choosing a valid support repairs the candidate; Apply then commits it.
        a.form_instant("battery_mount", "none");
        assert!(a.panel().unwrap().error.is_none(), "{fixture}: {:?}", a.panel().unwrap().error);
        let geometry = power_frame(&a.doc().document)["geometry"].clone();
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_none(), "{fixture}: {:?}", a.panel().unwrap().error);
        assert_eq!(power_row(&a.doc().document)["configuration"]["battery_mount"], json!("none"));
        assert_eq!(a.doc().history.steps().len(), history + 1, "{fixture}");
        assert_eq!(power_frame(&a.doc().document)["geometry"], geometry, "{fixture}");
    }
}

#[test]
fn motor_envelopes_follow_history_and_clear_phone_readings() {
    let mut h = harness(Vec2::new(390.0, 844.0), Settings::default(), false);
    {
        let a = h.state_mut().as_mut().unwrap();
        a.open_command("power_unit");
        set(a, "housing_length_mm", "300");
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    }
    settle(&mut h);
    let applied = h.state().as_ref().unwrap().doc().history.current();
    {
        let a = h.state().as_ref().unwrap();
        assert_eq!(a.probe.power_unit.len(), 2, "housing and battery");
        assert!(a.probe.power_unit_legend.is_some());
        for key in ["diagram.pu.motorLegend", "diagram.pu.batteryLegend"] {
            assert!(h.query_by_role_and_label(egui::Role::Image, a.lang().t(key)).is_some(), "{key}");
        }
    }
    h.state_mut().as_mut().unwrap().go_to(applied - 1);
    settle(&mut h);
    assert!(h.state().as_ref().unwrap().probe.power_unit.is_empty(), "Undo removes the envelopes");
    h.state_mut().as_mut().unwrap().go_to(applied);
    settle(&mut h);
    assert_eq!(h.state().as_ref().unwrap().probe.power_unit.len(), 2, "Redo restores them");
    h.state_mut().as_mut().unwrap().close_panel();
    settle(&mut h);
    let a = h.state().as_ref().unwrap();
    assert_eq!(a.probe.power_unit.len(), 2, "the closed panel leaves the saved envelopes");
    let legend = a.probe.power_unit_legend.expect("legend");
    for (_, reading) in &a.probe.readings {
        assert!(!reading.intersects(legend), "reading overlaps the legend");
        assert!(a.probe.power_unit.iter().all(|envelope| !reading.intersects(*envelope)), "reading overlaps an envelope");
    }
}

#[test]
fn motor_envelope_without_down_tube_draws_housing_only() {
    let mut h = harness(Vec2::new(1280.0, 800.0), Settings::default(), false);
    {
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(example("no-downtube-study"), None, "opened", true));
        a.open_command("power_unit");
        assert_eq!(a.form().unwrap().field("battery_mount").unwrap().value, "none");
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    }
    settle(&mut h);
    let a = h.state().as_ref().unwrap();
    assert_eq!(a.probe.power_unit.len(), 1, "only the housing has an envelope");
    assert!(a.probe.power_unit_legend.is_some());
    assert_eq!(power_row(&a.doc().document)["configuration"]["battery_mount"], json!("none"));
}

#[test]
fn motor_envelope_on_applied_wheel_deck_draws_housing_only() {
    let mut h = harness(Vec2::new(1280.0, 800.0), Settings::default(), false);
    let document = {
        let a = h.state_mut().as_mut().unwrap();
        a.open_sample();
        let before = a.doc().document.clone();
        a.engine
            .operation(
                "project.special_frame.apply",
                json!({
                    "document": before, "family": "wheel_deck", "variant": "diamond", "change_type": true,
                    "configuration": {"deck_length_mm": 830, "deck_height_mm": 605, "front_bsd": 406, "head_angle": 74.9}
                }),
            )
            .unwrap()
    };
    {
        let a = h.state_mut().as_mut().unwrap();
        assert!(a.load(document, None, "opened", true));
        a.open_command("power_unit");
        assert_eq!(a.form().unwrap().field("battery_mount").unwrap().value, "none");
        a.form_action(PREVIEW);
        assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    }
    settle(&mut h);
    assert_eq!(h.state().as_ref().unwrap().probe.power_unit.len(), 1, "cargo draws the housing only");
}

#[test]
fn motor_completed_save_is_a_history_boundary() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    let ctx = h.ctx.clone();
    let mut first = custom_power_configuration();
    first["housing_length_mm"] = json!(301.0);
    let original = {
        let a = h.state_mut().as_mut().unwrap();
        a.open_sample();
        apply_power_configuration(a, &first)
    };
    settle(&mut h);
    let (id, revision, saved) = {
        let a = h.state().as_ref().unwrap();
        (a.doc().id, a.doc().history.revision().to_string(), a.doc().document.clone())
    };
    #[cfg(target_family = "wasm")]
    let bytes = bikecraft_host::project::save(&saved);
    h.state()
        .as_ref()
        .unwrap()
        .tx
        .send(Msg::Saved {
            doc: id,
            request: 0,
            label: "motor.json".into(),
            path: None,
            revision,
            pending: false,

            #[cfg(target_family = "wasm")]
            bytes,
        })
        .unwrap();
    settle(&mut h);
    assert!(!h.state().as_ref().unwrap().doc().dirty(), "A is clean after Save");

    let mut second = custom_power_configuration();
    second["housing_length_mm"] = json!(302.0);
    {
        let a = h.state_mut().as_mut().unwrap();
        apply_power_configuration(a, &second);
    }
    assert!(h.state().as_ref().unwrap().doc().dirty(), "B is a new unsaved step");
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    {
        let a = h.state().as_ref().unwrap();
        assert!(bikecraft_host::json::same(&a.doc().document, &saved), "Undo returns to clean A");
        assert!(!a.doc().dirty());
    }
    h.state_mut().as_mut().unwrap().run(Action::Redo, &ctx);
    assert!(h.state().as_ref().unwrap().doc().dirty(), "Redo returns to dirty B");
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    assert!(bikecraft_host::json::same(&h.state().as_ref().unwrap().doc().document, &original), "the next Undo reaches P");
}

#[test]
fn motor_failed_and_cancelled_saves_keep_separate_applies() {
    for cancelled in [false, true] {
        let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
        let ctx = h.ctx.clone();
        let mut first = custom_power_configuration();
        first["housing_length_mm"] = json!(311.0);
        let original = {
            let a = h.state_mut().as_mut().unwrap();
            a.open_sample();
            apply_power_configuration(a, &first)
        };
        settle(&mut h);
        let id = h.state().as_ref().unwrap().doc().id;
        let history = h.state().as_ref().unwrap().doc().history.steps().len();
        if cancelled {
            h.state().as_ref().unwrap().tx.send(Msg::SaveCancelled { doc: id, request: 0 }).unwrap();
        } else {
            h.state().as_ref().unwrap().tx.send(Msg::Failed("save failed".into())).unwrap();
        }
        settle(&mut h);
        let mut second = custom_power_configuration();
        second["housing_length_mm"] = json!(312.0);
        {
            let a = h.state_mut().as_mut().unwrap();
            apply_power_configuration(a, &second);
        }
        assert_eq!(h.state().as_ref().unwrap().doc().history.steps().len(), history + 1, "B appends after {cancelled}");
        h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
        h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
        assert!(bikecraft_host::json::same(&h.state().as_ref().unwrap().doc().document, &original), "Undo reaches P after {cancelled}");
    }
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn motor_in_flight_save_preserves_clean_a_and_then_p() {
    let mut h = harness(Vec2::new(1440.0, 900.0), Settings::default(), false);
    let ctx = h.ctx.clone();
    let mut first = custom_power_configuration();
    first["housing_length_mm"] = json!(321.0);
    let original = {
        let a = h.state_mut().as_mut().unwrap();
        a.open_sample();
        apply_power_configuration(a, &first)
    };
    settle(&mut h);
    let (id, revision, saved) = {
        let a = h.state().as_ref().unwrap();
        (a.doc().id, a.doc().history.revision().to_string(), a.doc().document.clone())
    };
    let mut second = custom_power_configuration();
    second["housing_length_mm"] = json!(322.0);
    {
        let a = h.state_mut().as_mut().unwrap();
        apply_power_configuration(a, &second);
    }
    #[cfg(target_family = "wasm")]
    let bytes = bikecraft_host::project::save(&saved);
    h.state()
        .as_ref()
        .unwrap()
        .tx
        .send(Msg::Saved {
            doc: id,
            request: 0,
            label: "motor.json".into(),
            path: None,
            revision,
            pending: false,

            #[cfg(target_family = "wasm")]
            bytes,
        })
        .unwrap();
    settle(&mut h);
    let mut third = custom_power_configuration();
    third["housing_length_mm"] = json!(323.0);
    {
        let a = h.state_mut().as_mut().unwrap();
        apply_power_configuration(a, &third);
    }

    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    assert!(h.state().as_ref().unwrap().doc().dirty(), "B is dirty");
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    {
        let a = h.state().as_ref().unwrap();
        assert!(bikecraft_host::json::same(&a.doc().document, &saved), "two Undos reach A");
        assert!(!a.doc().dirty(), "A is clean");
    }
    h.state_mut().as_mut().unwrap().run(Action::Redo, &ctx);
    assert!(h.state().as_ref().unwrap().doc().dirty(), "Redo from A reaches dirty B");
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    h.state_mut().as_mut().unwrap().run(Action::Undo, &ctx);
    assert!(bikecraft_host::json::same(&h.state().as_ref().unwrap().doc().document, &original), "Undo reaches P");
}

#[test]
fn study_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    fs::create_dir_all(&dir).unwrap();
    for (name, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let mut h = harness(Vec2::new(1440.0, 900.0), Settings { theme, ..Settings::default() }, true);
        for &cmd in STUDIES {
            h.state_mut().as_mut().unwrap().open_command(cmd);
            settle(&mut h);
            h.render().expect("render").save(format!("{dir}/{cmd}-{name}.png")).unwrap();
        }
    }
}
