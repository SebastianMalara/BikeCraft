//! Study payload parity, transaction boundaries and the real window frame.

use std::{fs, path::Path};

use bikecraft_egui::{
    app::BikeCraftApp,
    engine::Engine,
    forms::{self, Kind},
    i18n::Lang,
    settings::{Settings, ThemeMode},
};
use egui::{Id, Key, Vec2};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use serde_json::{json, Value};

const STUDIES: &[&str] = &["long_john", "longtail", "tandem", "power_unit", "beam"];
const PREVIEW: &str = "window.apply";

fn example(name: &str) -> Value {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap()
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
        assert_eq!(a.doc().history.steps().len(), before + usize::from(cmd != "power_unit"));
        assert_eq!(a.doc().document["geometry"], doc["geometry"]);
        if cmd == "power_unit" {
            assert_eq!(a.doc().document, doc);
        } else {
            assert!(a.doc().document["studies"][cmd].is_object());
        }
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
                        // Esc also cancels while editing a focused field.
                        set(h.state_mut().as_mut().unwrap(), "handlebar_deg", "15");
                        h.ctx.memory_mut(|m| m.request_focus(Id::NULL.with(("form-field", "handlebar_deg"))));
                    }
                    settle(&mut h);
                    h.key_press(Key::Escape);
                    settle(&mut h);
                    let app = h.state().as_ref().unwrap();
                    assert!(app.panel().is_none(), "{cmd} did not cancel");
                    assert_eq!(app.probe.sheet, before, "{cmd} moved the drawing");
                }
            }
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
    h.get_by_label("Apply").click();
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
        assert_eq!(a.doc().history.steps().len(), 2, "{cmd}: one session");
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
    assert_eq!(a.doc().history.steps().len(), 2);
    let longtail = &a.doc().document["studies"]["longtail"];
    assert_eq!(longtail["source"], "preset");
    assert_eq!(longtail["preset"]["configuration"]["deck_length_mm"].as_f64(), Some(840.0));
    assert_eq!(longtail["project"]["configuration"]["deck_length_mm"].as_f64(), Some(830.0));
    a.form_select("study.source", "project".into());
    assert_eq!(a.form().unwrap().field("deck_length_mm").unwrap().value, "830");
    a.go_to(0);
    a.go_to(1);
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
        // 24 pt letters in a picture 520 x 232 pt (the window is at least 560 pt wide).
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
