//! P2 edits use Studio's core payloads and the real parameter panel's history.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::engine;
use bikecraft_egui::forms::{self, Kind, componenti};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::{Map, Value, json};

type State = Option<BikeCraftApp>;

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn harness(theme: ThemeMode, scale: f32, render: bool) -> Harness<'static, State> {
    let settings = Settings { theme, ui_scale: scale, lang: Lang::En, ..Settings::default() };
    let builder = Harness::builder().with_size(Vec2::new(1440.0, 900.0)).with_pixels_per_point(1.0).with_max_steps(12);
    let mut h = if render { builder.wgpu() } else { builder }.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    let document = serde_json::from_str(include_str!("../../../../examples/gravel-mass.json")).unwrap();
    assert!(app(&mut h).load(document, None, "opened", true));
    h
}

fn set(a: &mut BikeCraftApp, key: &str, value: &str) {
    let index = a.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("missing field {key}"));
    a.panel_mut().unwrap().draft[index] = value.into();
}

fn core(a: &BikeCraftApp, operation: &str, payload: Value) -> Value {
    let result = bikecraft_core::execute(&json!({"contract_version":1,"operation":operation,"payload":payload}), a.engine.resources());
    assert_eq!(result["ok"], true, "{operation}: {}", result["errors"]);
    result["result"].clone()
}

fn solved(a: &BikeCraftApp, operation: &str, mut payload: Value) -> Value {
    payload["document"] = a.doc().document.clone();
    let value = core(a, operation, payload);
    bikecraft_presentation::preview(&value["document"], "side", a.engine.resources()).unwrap()["document"].clone()
}

fn assert_undo(a: &mut BikeCraftApp, expected: &Value, edit: impl FnOnce(&mut BikeCraftApp)) {
    let before = bikecraft_host::project::save(&a.doc().document);
    let steps = a.doc().history.steps().len();
    let index = a.doc().history.current();
    edit(a);
    assert_eq!(a.doc().history.steps().len(), steps + 1, "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document, *expected);
    let after = bikecraft_host::project::save(&a.doc().document);
    a.go_to(index);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
    a.go_to(index + 1);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), after);
}

fn choose(a: &mut BikeCraftApp, key: &str, value: &str) {
    a.form_select(key, value.into());
}

fn assert_apply(a: &mut BikeCraftApp, expected: &Value) {
    assert_undo(a, expected, |a| assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error));
}

fn add_brake(a: &mut BikeCraftApp, side: &str) {
    a.open_command("brakes");
    choose(a, "side", side);
    a.form_action("add");
    assert!(a.doc().document["brakes"][side].is_object(), "{:?}", a.panel().unwrap().error);
    assert!(a.apply_panel());
}

fn assert_accessory_diagram(a: &BikeCraftApp) {
    let mut diagram = None;
    let mut letters = std::collections::BTreeSet::new();
    for field in &a.form().unwrap().fields {
        if let Kind::PanelDiagram(id) = field.kind {
            diagram = Some(id);
            if id == "acc_vertex" {
                letters.remove(&'X');
                letters.remove(&'Z');
            }
        }
        if field.unit().is_none() && field.letter.is_none() {
            continue;
        }
        let id = diagram.expect("numeric field without a diagram");
        let letter = field.letter.expect("numeric field without a letter");
        assert!(letters.insert(letter), "{id}: duplicate {letter}");
        let key = match (id, field.key.ends_with("_0")) {
            ("acc_vertex", true) => "vertex_x",
            ("acc_vertex", false) => "vertex_z",
            _ => &field.key,
        };
        for lang in Lang::ALL {
            for part in ["view", key] {
                assert!(lang.has(&format!("diagram.{id}.{part}")), "{id}: {part} missing for {lang:?}");
            }
            let svg = lang.t(&format!("diagram.{id}.svg"));
            assert!(svg.contains(&format!("data-d=\"{key}\"")), "{id}: {key}");
            let marks = lang.t(&format!("diagram.{id}.marks"));
            assert!(marks.split(';').any(|mark| mark.starts_with(&format!("{key} "))), "{id}: {key}");
        }
    }
}

#[test]
fn accessory_numbers_have_a_lazy_diagram_and_distinct_letters() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    prepare_showcase(a);
    for command in ["bottles", "fenders", "pump", "rack", "bags", "brakes"] {
        a.open_command(command);
        assert_accessory_diagram(a);
    }

    a.close_panel();
    a.open_command("brakes");
    choose(a, "side", "rear");
    choose(a, "kind", "rim");
    a.form_action("add");
    set(a, "mount_family", "cantilever");
    assert!(a.apply_panel());
    assert_eq!(a.form().unwrap().field("boss_spacing_mm").unwrap().letter, Some('E'));
    assert_accessory_diagram(a);
    set(a, "mount_family", "central");
    assert!(a.apply_panel());
    a.form_instant("bridge", "seat_bridge");
    assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.form().unwrap().field("bore_diameter_mm").unwrap().letter, Some('S'));
    assert_accessory_diagram(a);

    assert!(a.apply_panel());
    a.open_command("bags");
    choose(a, "outline_editor", "custom");
    assert_eq!(a.form().unwrap().field("vertex_0_0").unwrap().letter, Some('X'));
    assert_accessory_diagram(a);
    for cargo in ["rack_load", "pannier_right"] {
        choose(a, "cargo", cargo);
        assert_eq!(a.form().unwrap().field("width_mm").unwrap().letter, Some('B'));
        assert_accessory_diagram(a);
    }

    a.open_command("features");
    choose(a, "item", "m:attacco-1");
    set(a, "boss_height_mm", "7");
    assert!(a.apply_panel());
    a.open_command("bottles");
    choose(a, "mount", "attacco-1");
    let form = a.form().unwrap();
    assert!(form.field("placement").is_some() && form.field("distance_mm").is_none());
    assert_accessory_diagram(a);

    let cargo = a.engine.operation("project.special_frame.apply", json!({"family":"long_john"})).unwrap();
    assert_eq!(cargo["geometry"]["front_cargo"]["family"], "long_john");
    assert!(a.load(cargo, None, "opened", true));
    a.open_command("bags");
    assert_eq!(a.form().unwrap().field("wheelbase_mm").unwrap().letter, Some('D'));
    assert_accessory_diagram(a);
}

#[test]
fn accessory_add_and_each_changed_apply_are_separate_confirmations() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("pump");
    let opening = a.doc().history.current();
    let before = a.doc().document.clone();
    a.form_action("add");
    assert!(a.doc().document["pump"].is_object());
    assert_eq!(a.doc().history.current(), opening);
    assert!(a.apply_panel());
    let mounted = a.doc().document.clone();
    for (extra, length) in ["370", "375"].into_iter().enumerate() {
        set(a, "extended_length_mm", length);
        assert!(a.apply_panel());
        assert_eq!(a.doc().history.current(), opening + 2 + extra);
    }
    assert_eq!(a.doc().document["pump"]["extended_length_mm"], 375.);
    a.go_to(opening + 2);
    assert_eq!(a.doc().document["pump"]["extended_length_mm"], 370.);
    a.go_to(opening + 1);
    assert_eq!(a.doc().document, mounted);
    a.go_to(opening);
    assert_eq!(a.doc().document, before);
}

#[test]
fn frame_bag_percent_round_trips_as_percentage_points() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("bags");
    set(a, "area_percent", "72.125");
    assert!(a.apply_panel());
    assert_eq!(a.doc().document["cargo"]["frame_bag"]["area_percent"], 72.125);
    let form = a.form().unwrap();
    let field = form.field("area_percent").unwrap();
    assert_eq!(field.value, "72.125");
    assert_eq!(forms::unit_text(a.settings.units, field.unit().unwrap()), "%");
    assert!(a.doc().history.steps().last().unwrap().detail.contains("72.125%"));
    set(a, "area_percent", "");
    assert!(a.apply_panel());
    assert!(a.doc().document["cargo"]["frame_bag"]["area_percent"].is_null());
}

#[test]
fn mounted_panels_match_studio_and_round_trip_history() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    add_brake(a, "rear");
    let cases = [
        ("fork", "fork_blade_diameter_mm", "28", json!({"front_end_changes":{"fork_blade_diameter_mm":28.0}})),
        ("headset", "spacer_stack_mm", "18", json!({"front_end_changes":{"spacer_stack_mm":18.0}})),
        ("stem", "stem_length_mm", "102", json!({"front_end_changes":{"stem_length_mm":102.0}})),
        ("handlebar", "drop_width_mm", "435", json!({"front_end_changes":{"drop_width_mm":435.0}})),
        ("saddle", "saddle_tilt_deg", "2", json!({"seating_changes":{"saddle_tilt_deg":2.0}})),
        ("seatpost", "post_setback_mm", "18", json!({"seating_changes":{"post_setback_mm":18.0}})),
        ("brakes", "rotor_diameter_mm", "180", json!({"brake_changes":{"rear":{"rotor_diameter_mm":180.0}}})),
        ("wheels", "tire_width_mm", "45", json!({"wheel_changes":{"rear":{"tire_width_mm":45.0}}})),
    ];
    for (command, key, text, mut payload) in cases {
        a.open_command(command);
        if matches!(command, "wheels" | "brakes") {
            choose(a, "side", "rear");
        }
        let scene = &a.doc().drawing.scene;
        payload["changes"] = json!({});
        // Studio solves active controls on a wheel edit. Other component-only
        // changes send no mode in the ordinary reach/stack example.
        if command == "wheels" {
            payload["mode"] = scene["constraints"]["mode"].clone();
            let controls =
                engine::active_controls(scene).into_iter().map(|k| (k.into(), scene["controls"][k].clone())).collect::<Map<_, _>>();
            payload["values"] = json!(controls);
        } else {
            payload["wheel_changes"] = json!({});
        }
        let expected = solved(a, "project.geometry", payload);
        set(a, key, text);
        assert_apply(a, &expected);
    }
}

#[test]
fn accessories_use_studio_payloads() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    for (cmd, key, text, op, payload) in [
        (
            "bottles",
            "distance_mm",
            "145",
            "assembly.accessories",
            json!({"mounts":[{"id":"attacco-1","tube":"down_tube",
            "equipment":"bottle","count":2,"reference":"start","distance_mm":145.0,"clock_deg":90,"spacing_mm":64,"boss_diameter_mm":10,
            "boss_height_mm":6,"bottle_diameter_mm":74,"bottle_height_mm":190,"bottle_offset_mm":-20}]}),
        ),
        (
            "fenders",
            "inner_width_mm",
            "65",
            "assembly.fenders",
            json!({"changes":{"front":{"gap_mm":10,"inner_width_mm":65.0,
            "start_deg":35,"sweep_deg":150,"lip_depth_mm":12,"thickness_mm":1.5,"fixed_inner_radius_mm":null,"stay":null}}}),
        ),
        (
            "pump",
            "extended_length_mm",
            "370",
            "assembly.pump",
            json!({"changes":{"tube":"top_tube","reference":"start",
            "distance_mm":40,"offset_mm":6,"extended_length_mm":370.0,"compression_mm":10,"travel_mm":30,"barrel_diameter_mm":26,
            "clock_deg":-90,"tilt_deg":0,"head_roll_deg":0,"head_at_anchor":true}}),
        ),
        (
            "rack",
            "deck_width_mm",
            "140",
            "assembly.rack",
            json!({"changes":{"deck_height_mm":380,"deck_offset_mm":-55,
            "deck_length_mm":300,"deck_width_mm":140.0,"lower_reference":"dropout","lower_radius_mm":16,"lower_angle_deg":135,
            "lower_outboard_mm":4,"upper_fraction":0.32,"upper_outboard_mm":5,"rod_diameter_mm":10,"deck_thickness_mm":6,"deck_pitch_deg":0}}),
        ),
        (
            "bags",
            "width_mm",
            "70",
            "assembly.cargo",
            json!({"changes":{"frame_bag":{"width_mm":70.0,"gap_mm":12,"offset_x_mm":0,
            "offset_z_mm":0,"outline_mm":null,"area_percent":null}}}),
        ),
    ] {
        a.open_command(cmd);
        let expected = solved(a, op, payload);
        set(a, key, text);
        assert_apply(a, &expected);
    }
    a.close_panel();
    a.open_command("bags");
    choose(a, "cargo", "pannier_right");
    let expected = solved(
        a,
        "assembly.cargo",
        json!({"changes":{"pannier_right":{"length_mm":250.0,"width_mm":110,
        "height_mm":300,"offset_mm":-15,"drop_mm":25,"rail_gap_mm":12}}}),
    );
    set(a, "length_mm", "250");
    assert_apply(a, &expected);
    let group = componenti::tree(a).pop().unwrap();
    let target: Vec<_> = group.rows.iter().map(|r| (r.cmd, r.sel.first().map(|(k, v)| (k.as_str(), v.as_str())))).collect();
    for row in [
        ("fork", None),
        ("stem", None),
        ("headset", None),
        ("handlebar", None),
        ("saddle", None),
        ("seatpost", None),
        ("wheels", Some(("side", "front"))),
        ("wheels", Some(("side", "rear"))),
        ("fenders", Some(("side", "front"))),
        ("bottles", Some(("mount", "attacco-1"))),
        ("pump", None),
        ("rack", None),
        ("bags", Some(("cargo", "frame_bag"))),
        ("bags", Some(("cargo", "pannier_right"))),
    ] {
        assert!(target.contains(&row), "{row:?}");
    }
    assert_eq!(target.len(), 14);
}

#[test]
fn core_errors_leave_document_unchanged() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("pump");
    let before = a.doc().document.clone();
    let history = a.doc().history.steps().len();
    set(a, "compression_mm", "50");
    assert!(!a.apply_panel());
    assert!(a.panel().unwrap().error.as_deref().is_some_and(|e| e.contains("Pump compression")));
    assert_eq!(a.doc().document, before);
    assert_eq!(a.doc().history.steps().len(), history);
    set(a, "compression_mm", "15");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(a.panel().unwrap().error.is_none());
}

fn options(a: &BikeCraftApp, key: &str) -> Vec<(String, String)> {
    let form = a.form().unwrap();
    let Kind::Choice(options) = &form.field(key).unwrap().kind else { panic!("{key}: expected choice") };
    options.clone()
}

fn catalog_selection(a: &mut BikeCraftApp) -> String {
    a.open_command("from_catalog");
    choose(a, "slot", "stem");
    choose(a, "brand", "Ritchey");
    options(a, "catalog_part")
        .into_iter()
        .find(|(id, name)| !id.is_empty() && name.contains("WCS C220 84D") && name.contains("90 mm") && name.contains("1-1/8"))
        .expect("Ritchey stem")
        .0
}

#[test]
fn catalog_applies_and_restores_the_studio_snapshot() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let part = catalog_selection(a);
    choose(a, "catalog_part", &part);
    assert!(a.form().unwrap().window);
    let registry = core(a, "component.library", json!({}));
    // Studio's fromLibrary binds the cited Ritchey preset with its unchanged
    // model parameters. Use the resulting snapshot to check the exact core path.
    let presets = registry["presets"].as_array().unwrap();
    let expected_preset = presets.iter().find(|v| v["id"] == "ritchey-31055427036").unwrap();
    let before = bikecraft_host::project::save(&a.doc().document);
    let index = a.doc().history.current();
    a.form_action("catalog_apply");
    assert_eq!(a.doc().history.current(), index + 1, "{:?}", a.panel().unwrap().error);
    let snapshot = a.doc().document["component_presets"]["stem"].clone();
    assert_eq!(snapshot["parameters"], expected_preset["parameters"]);
    assert_eq!(snapshot["id"], expected_preset["id"]);
    let after = bikecraft_host::project::save(&a.doc().document);
    a.go_to(index);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
    let expected = solved(a, "component.catalog_apply", json!({"slot":"stem","snapshot":snapshot}));
    assert_eq!(bikecraft_host::project::save(&expected), after);
    a.go_to(index + 1);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), after);
    a.open_command("stem");
    set(a, "stem_length_mm", "105");
    assert!(a.apply_panel());
    let form = a.form().unwrap();
    assert!(matches!(form.field("binding").unwrap().kind, Kind::Table { .. }));
    a.open_command("from_catalog");
    choose(a, "slot", "stem");
    assert!(a.form().unwrap().field("catalog_restore").is_some());
    let expected = solved(a, "component.catalog_apply", json!({"slot":"stem","snapshot":snapshot}));
    assert_undo(a, &expected, |a| a.form_action("catalog_restore"));
}

#[test]
fn library_applies_and_extracts_a_part() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("parts_library");
    assert!(a.form().unwrap().window);
    choose(a, "family", "stem");
    let registry = core(a, "component.library", json!({}));
    let preset = registry["presets"].as_array().unwrap().iter().find(|p| p["family"] == "stem").unwrap();
    let preset_key = format!("{}:{}", preset["id"].as_str().unwrap(), preset["revision"]);
    choose(a, "preset", &preset_key);
    let expected = solved(a, "component.apply", json!({"slot":"stem","preset":preset}));
    a.form_action("library_review");
    assert!(a.form().unwrap().field("library_apply").is_some(), "{:?}", a.panel().unwrap().error);
    assert_undo(a, &expected, |a| a.form_action("library_apply"));

    choose(a, "library_mode", "placement");
    set(a, "roll_deg", "30");
    set(a, "offset_mm", "5");
    let at = a.doc().history.current();
    a.form_action("library_place");
    assert!(a.form().unwrap().field("placement_matrix").is_some(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.current(), at);

    // Check extraction through the actual library form in an isolated data
    // directory. The regular workspace gate also verifies the core result.
    let extracted = core(
        a,
        "component.extract",
        json!({"document":a.doc().document,"slot":"stem","id":"p2-test-stem","name":"P2 test stem","revision":1}),
    );
    assert_eq!(extracted["preset"]["parameters"], preset["parameters"]);
    if std::env::var_os("BIKECRAFT_LIBRARY_TEST").is_some() {
        choose(a, "library_mode", "extract");
        set(a, "name", "P2 test stem");
        set(a, "id", "p2-test-stem");
        a.form_action("library_extract");
        assert!(a.panel().unwrap().error.is_none(), "{:?}", a.panel().unwrap().error);
        assert!(options(a, "preset").iter().any(|(id, _)| id == "p2-test-stem:1"));
        assert_eq!(a.doc().history.current(), at);
    }
}

fn prepare_showcase(a: &mut BikeCraftApp) {
    add_brake(a, "front");
    for cmd in ["bottles", "fenders", "pump", "rack", "bags"] {
        a.open_command(cmd);
        a.form_action("add");
        assert!(a.panel().unwrap().error.is_none(), "{cmd}: {:?}", a.panel().unwrap().error);
        assert!(a.apply_panel());
    }
    a.close_panel();
    a.tabs[0] =
        bikecraft_egui::commands::tabs(bikecraft_egui::commands::Env::Progetto).iter().position(|tab| *tab == "componenti").unwrap();
    a.doc_mut().views = [None; 2];
}

fn show(a: &mut BikeCraftApp, cmd: &'static str) {
    a.open_command(cmd);
    match cmd {
        "from_catalog" => {
            let part = catalog_selection(a);
            choose(a, "catalog_part", &part);
        }
        "parts_library" => {
            choose(a, "family", "stem");
            let first = options(a, "preset").into_iter().find(|(id, _)| !id.is_empty()).unwrap().0;
            choose(a, "preset", &first);
            a.form_action("library_review");
        }
        "bottles" => choose(a, "mount", "attacco-1"),
        _ => {}
    }
}

#[test]
fn all_component_panels_draw_in_both_themes_and_scales() {
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        for scale in [1.0, 1.5] {
            let mut h = harness(theme, scale, false);
            prepare_showcase(app(&mut h));
            for cmd in componenti::PANELS.iter().map(|panel| panel.cmd).chain(["parts_library"]) {
                show(app(&mut h), cmd);
                for _ in 0..3 {
                    h.step();
                }
                let a = app(&mut h);
                let layout = a.probe.layout.unwrap();
                assert!(layout.free_share() >= 0.55 - 1e-4, "{} {scale}", cmd);
                if let Some(panel_rect) = layout.params {
                    assert!((248.0..=360.0).contains(&panel_rect.width()), "{} {scale}", cmd);
                    assert!(layout.work.contains_rect(panel_rect), "{} {scale}", cmd);
                    assert!(a.probe.readings.iter().all(|(_, reading)| !reading.intersects(panel_rect)), "{} {scale}", cmd);
                } else {
                    assert!(a.form().unwrap().window, "{} has no visible panel at {scale}", cmd);
                }
                assert!(forms::has_form(a.panel().unwrap().cmd));
            }
        }
    }
}

#[test]
fn component_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let mut h = harness(theme, 1.0, true);
        prepare_showcase(app(&mut h));
        for cmd in componenti::PANELS.iter().map(|panel| panel.cmd).chain(["parts_library"]) {
            show(app(&mut h), cmd);
            for _ in 0..5 {
                h.step();
            }
            let shot = h.render().expect("render");
            shot.save(format!("{dir}/{cmd}-{name}.png")).unwrap();
        }
    }
}

#[test]
fn wheel_size_presets_update_the_selected_wheel_and_allow_custom_bsd() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("wheels");
    let front_height = a.doc().document["wheels"]["front"]["tire_height_mm"].clone();
    let rear = a.doc().document["wheels"]["rear"].clone();
    set(a, "wheel_size", "584");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let front = &a.doc().document["wheels"]["front"];
    assert_eq!(front["rim_bsd_mm"], 584.0);
    assert_eq!(front["tire_bsd_mm"], 584.0);
    assert_eq!(front["tire_height_mm"], front_height);
    assert_eq!(a.doc().document["wheels"]["rear"], rear);

    a.new_from_starter("blank");
    a.open_command("wheels");
    choose(a, "side", "rear");
    let front = a.doc().drawing.scene["effective_geometry"]["front_bsd"].clone();
    set(a, "wheel_size", "584");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().drawing.scene["effective_geometry"]["rear_bsd"], 584.0);
    set(a, "wheel_size", "custom");
    set(a, "rear_bsd", "590");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let geometry = &a.doc().drawing.scene["effective_geometry"];
    assert_eq!(geometry["front_bsd"], front);
    assert_eq!(geometry["rear_bsd"], 590.0);
}

#[test]
fn bore_type_without_bridge_hardware_applies_instead_of_panicking() {
    // Ponytail audit #250: a rear rim bridge with a face but no hardware (new, or
    // after "Clear hardware") still offers Bore type; Apply used to unwrap Null.
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("brakes");
    choose(a, "side", "rear");
    choose(a, "kind", "rim");
    a.form_action("add");
    assert_eq!(a.doc().document["brakes"]["rear"]["kind"], "rim", "{:?}", a.panel().unwrap().error);
    a.form_instant("bridge", "seat_bridge");
    let bridge = &a.doc().document["brakes"]["rear"]["bridge_mount"];
    assert!(bridge["body_side"].is_string() && bridge["hardware"].is_null(), "{bridge}");
    let before = a.doc().document.clone();
    set(a, "bore_kind", "through");
    // No hardware yet: Apply names the dimensions the core needs and changes nothing.
    assert!(!a.apply_panel());
    let error = a.panel().unwrap().error.clone().unwrap_or_default();
    assert!(error.contains(a.lang().t("brake.studDiameter")), "{error}");
    assert_eq!(a.doc().document, before);
}

#[test]
fn component_inspection_runs_once_per_document_not_per_repaint() {
    // Ponytail audit #258: inspect and validate ran on every repaint.
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("parts_library");
    choose(a, "family", "stem");
    let registry = core(a, "component.library", json!({}));
    let preset = registry["presets"].as_array().unwrap().iter().find(|p| p["family"] == "stem").unwrap();
    choose(a, "preset", &format!("{}:{}", preset["id"].as_str().unwrap(), preset["revision"]));
    a.form_action("library_review");
    a.form_action("library_apply");
    assert!(a.doc().document["component_presets"].get("stem").is_some(), "{:?}", a.panel().unwrap().error);
    a.open_command("stem");
    assert!(a.form().unwrap().field("binding").is_some());
    let before = componenti::inspections();
    for _ in 0..6 {
        h.step();
        let _ = app(&mut h).form();
    }
    assert_eq!(componenti::inspections(), before, "repaints reran the core");
    set(app(&mut h), "stem_length_mm", "104");
    assert!(app(&mut h).apply_panel());
    let _ = app(&mut h).form();
    assert_eq!(componenti::inspections(), before + 1, "an edit inspects again");
}

#[test]
fn saved_shapes_alias_preserves_the_panel_and_each_project_confirmation() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let part = catalog_selection(a);
    choose(a, "catalog_part", &part);
    let initial = a.doc().document.clone();
    let at = a.doc().history.current();
    let opened = a.panel().unwrap().opened;
    a.form_action("catalog_apply");
    assert_eq!(a.doc().history.current(), at + 1);

    let catalog_doc = a.doc().document.clone();
    a.open_command("parts_library");
    assert_eq!(a.panel().unwrap().cmd, "from_catalog");
    assert_eq!(a.panel().unwrap().opened, opened);
    assert_eq!(a.form().unwrap().field("view").unwrap().value, "shapes");
    choose(a, "family", "fork");
    choose(a, "library_slot", "fork");
    let preset = options(a, "preset").into_iter().find(|(key, _)| !key.is_empty()).unwrap().0;
    choose(a, "preset", &preset);
    a.form_action("library_review");
    assert_eq!(a.doc().history.current(), at + 1);
    a.form_action("library_apply");
    let final_doc = a.doc().document.clone();
    assert!(final_doc["component_presets"]["stem"].is_object());
    assert!(final_doc["component_presets"]["fork"].is_object());
    assert_eq!(a.doc().history.current(), at + 2);
    choose(a, "view", "catalog");
    assert_eq!(a.form().unwrap().field("catalog_part").unwrap().value, part);
    assert_eq!(a.form().unwrap().field("slot").unwrap().value, "stem");
    a.go_to(at);
    assert_eq!(a.doc().document, initial);
    a.go_to(at + 1);
    assert_eq!(a.doc().document, catalog_doc);
    a.go_to(at + 2);
    assert_eq!(a.doc().document, final_doc);
}

#[test]
fn frame_only_shape_review_labels_the_wheels_added_by_assembly_promotion() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let frame = serde_json::from_str(include_str!("../../../../examples/albarda-m.json")).expect("frame-only fixture");
    assert!(a.load(frame, None, "opened", true));
    assert!(a.doc().document["assembly_version"].is_null());
    let at = a.doc().history.current();
    a.open_command("parts_library");
    choose(a, "family", "fork");
    choose(a, "library_slot", "fork");
    let preset = options(a, "preset").into_iter().find(|(key, _)| !key.is_empty()).unwrap().0;
    choose(a, "preset", &preset);
    a.form_action("library_review");
    for lang in Lang::ALL {
        a.settings.lang = lang;
        let form = a.form().unwrap();
        assert!(form.field("library_apply").is_some(), "{:?}", a.panel().unwrap().error);
        for side in ["front", "rear"] {
            let group = form.fields.iter().position(|f| matches!(f.kind, Kind::PanelDiagram("wheels")) && f.value == side).unwrap();
            let rows = &form.fields[group + 1..];
            for key in [
                "axle_diameter_mm",
                "hub_diameter_mm",
                "hub_old_mm",
                "rim_bsd_mm",
                "rim_depth_mm",
                "rim_internal_width_mm",
                "rim_width_mm",
                "tire_bsd_mm",
                "tire_height_mm",
                "tire_width_mm",
            ] {
                let field = rows
                    .iter()
                    .take_while(|f| matches!(f.kind, Kind::Info))
                    .find(|f| f.key == format!("part:review/wheels/{side}/{key}:{key}"))
                    .expect("wheel dimension row in its own group");
                assert!(field.letter.is_some() && field.value.ends_with(" mm"), "{}", field.key);
                if key == "tire_bsd_mm" {
                    assert_eq!(field.letter, Some('H'));
                }
            }
        }
        let spacers = form.field("part:review/front_end/spacer_stack_mm:spacer_stack_mm").unwrap();
        assert_eq!(spacers.letter, Some('A'));
        assert_eq!(spacers.label, lang.t("parts.review.spacerStack"));
        assert!(spacers.value.ends_with("20 mm"));
        assert_ne!(lang.t("diagram.handlebar-flat.view"), lang.t("diagram.handlebar-drop.view"));
        assert!(form.fields.iter().any(|field| field.label == lang.t("parts.review.assumedWheels")));
        assert!(form.fields.iter().any(|field| field.label == lang.t("parts.review.assumedFrontEnd")));
        assert!(
            form.fields
                .iter()
                .filter(|f| f.key.starts_with("review/") || f.key.starts_with("part:review/"))
                .all(|f| !f.label.contains('?') && !f.value.contains("Generic assumed tire"))
        );
        assert!(
            form.fields
                .iter()
                .filter(|f| f.key.starts_with("part:review/frame/"))
                .all(|f| f.value.ends_with(" mm") || f.value.ends_with('°'))
        );
        assert!(!form.fields.iter().any(|field| field.key.starts_with("part:review/geometry/")));
    }
    assert_eq!(a.doc().history.current(), at);
}

fn draft(a: &BikeCraftApp, key: &str) -> String {
    let p = a.panel().unwrap();
    let i = p.draft_keys.iter().position(|candidate| candidate == key).unwrap_or_else(|| panic!("missing draft {key}"));
    p.draft[i].clone()
}

fn shis_option(a: &BikeCraftApp, code: &str) -> String {
    options(a, "headset_preset").into_iter().find(|(_, label)| label.contains(code)).unwrap_or_else(|| panic!("missing SHIS {code}")).0
}

#[test]
fn shis_changed_confirmations_add_steps_and_unchanged_reapply_does_not() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.doc_mut().document["frame"]["geometry"]["lower_headset_stack"] = json!(12);
    a.doc_mut().document["front_end"]["upper_headset_stack_mm"] = json!(8);
    let opening = a.doc().history.current();
    a.open_command("headset");
    assert_eq!(a.form().unwrap().field("headset_preset").unwrap().value, "custom", "equal heights without a snapshot are Custom");
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["component_presets"]["headset"]["id"], "cane-creek-hellbender-70-baa1187r");
    assert_eq!(engine::geometry(&a.doc().document)["lower_headset_stack"], 12.0);
    assert_eq!(a.doc().document["front_end"]["upper_headset_stack_mm"], 8.0);
    let committed = a.doc().history.steps().len();
    set(a, "spacer_stack_mm", "25");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), committed + 1, "the spacer Apply is independently undoable");
    assert_eq!(a.form().unwrap().field("headset_preset").unwrap().value, cane, "C does not change preset identity");
    assert!(a.apply_panel(), "same-preset reapply must not hit the empty-edit return");
    assert_eq!(a.doc().history.steps().len(), committed + 1);
    assert_eq!(a.doc().document["front_end"]["spacer_stack_mm"], 25.0);

    set(a, "headset_preset", "custom");
    set(a, "upper_headset_stack_mm", "9");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.form().unwrap().field("headset_preset").unwrap().value, "custom", "edited A/B loses preset identity");
    let ritchey = shis_option(a, "IS42/28.6 | IS42/30");
    set(a, "headset_preset", &ritchey);
    assert!(a.finish_panel(), "Fatto runs the pending SHIS transaction: {:?}", a.panel().unwrap().error);
    assert!(a.panel().is_none());
    assert_eq!(a.doc().document["component_presets"]["headset"]["id"], "ritchey-comp-integrated-is-straight");
    assert_eq!(a.doc().history.current(), opening + 4);
}

#[test]
fn headset_mount_and_apply_have_independent_undo_steps() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    let before = a.doc().document.clone();
    let opening = a.doc().history.current();
    a.open_command("headset");
    a.form_action("mount_front");
    assert!(a.doc().document["front_end"].is_object());
    let mounted = a.doc().document.clone();
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    set(a, "spacer_stack_mm", "22");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.current(), opening + 2);
    assert_eq!(a.doc().document["front_end"]["spacer_stack_mm"], 22.0);
    a.go_to(opening + 1);
    assert_eq!(a.doc().document, mounted);
    a.go_to(opening);
    assert_eq!(a.doc().document, before);
}

#[test]
fn headset_fatto_keeps_an_incompatible_pick_open_with_its_draft() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.doc_mut().document["front_end"]["steerer_diameter_mm"] = json!(31.8);
    a.doc_mut().document["front_end"]["stem_steerer_clamp_diameter_mm"] = json!(31.8);
    a.open_command("headset");
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    let before = a.doc().document.clone();
    assert!(!a.finish_panel());
    assert_eq!(a.panel().unwrap().cmd, "headset");
    assert_eq!(draft(a, "headset_preset"), cane);
    assert_eq!(a.doc().document, before);
    assert!(a.panel().unwrap().error.as_deref().unwrap_or_default().contains("headset standard"), "{:?}", a.panel().unwrap().error);
}

// ----- SC2-19 manual headset declaration ------------------------------------

fn fork_snapshot(steerer: f64, seat: f64) -> Value {
    json!({"catalog_version": 1, "id": "test-fork", "brand": "Test", "model": "Test fork",
        "variant": "Test", "parameters": {"steerer_diameter_mm": steerer},
        "interfaces": {"upper_steerer": steerer, "crown_race_seat": seat}})
}

/// Bind a catalogue fork whose published dimensions match the modelled steerer.
fn bind_fork(a: &mut BikeCraftApp, steerer: f64, seat: f64) {
    let doc = &mut a.doc_mut().document;
    doc["component_presets"] = json!({"fork": fork_snapshot(steerer, seat)});
    doc["front_end"]["steerer_diameter_mm"] = json!(steerer);
    doc["front_end"]["stem_steerer_clamp_diameter_mm"] = json!(steerer);
}

fn frame_standard(a: &BikeCraftApp) -> Value {
    let doc = &a.doc().document;
    let frame = if doc.get("frame").is_some() { &doc["frame"] } else { doc };
    frame["headset_standard"].clone()
}

#[test]
fn frame_only_panel_offers_the_pickers_and_the_first_paint_sentence() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    let form = a.form().unwrap();
    assert!(form.field("lower_headset_stack").is_some(), "A stays editable frame-only");
    assert!(form.field("mount_front").is_some(), "exactly one mount button");
    assert!(form.field("headset_declare_hint").is_some(), "the startup sentence is on first paint");
    assert!(form.field("headset_upper").is_some() && form.field("headset_lower").is_some());
    assert!(form.field("headset_preset").is_none(), "no catalogue picker without a fork");
    assert!(form.field("upper_headset_stack_mm").is_none(), "B waits for the fork");
    assert_eq!(form.field("headset_upper").unwrap().letter, Some('D'));
    assert_eq!(form.field("headset_lower").unwrap().letter, Some('E'));
    let upper = options(a, "headset_upper");
    assert_eq!(upper[0].0, "none", "Non dichiarato is always offered");
    assert!(upper.iter().any(|(v, _)| v == "ZS56/28.6"), "ZS56/28.6 moved to the upper end (D8)");
    let lower = options(a, "headset_lower");
    assert!(lower.iter().any(|(v, _)| v == "EC49/30"), "EC49/30 added to the lower end (D8)");
    assert!(!lower.iter().any(|(v, _)| v == "ZS56/28.6"));
    // Every lettered field keeps its mark on the drawing (D7).
    for lang in Lang::ALL {
        let marks = lang.t("diagram.headset.marks");
        for key in ["headset_upper", "headset_lower", "lower_headset_stack"] {
            assert!(marks.split(';').any(|m| m.starts_with(&format!("{key} "))), "{lang:?}: {key}");
        }
    }
}

#[test]
fn manual_declaration_applies_on_a_bare_frame_and_survives_save_and_reopen() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    set(a, "headset_upper", "ZS44/28.6");
    set(a, "headset_lower", "EC44/30");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(frame_standard(a), json!({"upper": "ZS44/28.6", "lower": "EC44/30"}));
    // Save and reopen: the declaration rides through the host save and the load normalize.
    let saved = bikecraft_host::project::save(&a.doc().document);
    let saved_text = String::from_utf8_lossy(&saved);
    assert!(saved_text.contains("headset_standard"), "the key is saved");
    let reopened: Value = serde_json::from_slice(&saved).unwrap();
    assert!(a.load(reopened, None, "reopened", true), "the old reader accepts the new key");
    assert_eq!(frame_standard(a), json!({"upper": "ZS44/28.6", "lower": "EC44/30"}));
    // Clearing both ends removes the key (an empty declaration is not saved).
    a.open_command("headset");
    set(a, "headset_upper", "none");
    set(a, "headset_lower", "none");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(frame_standard(a).is_null(), "clearing both ends drops the key");
}

#[test]
fn manual_declaration_refuses_a_known_steerer_mismatch_with_focus_on_the_selector() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    bind_fork(a, 31.8, 30.0);
    a.open_command("headset");
    set(a, "headset_upper", "ZS44/28.6");
    let before = a.doc().document.clone();
    assert!(!a.apply_panel(), "a published 31.8 mm steerer refuses the /28.6 declaration");
    let p = a.panel().unwrap();
    let focus = p.focus.expect("the selector takes the focus");
    assert_eq!(p.draft_keys[focus], "headset_upper");
    assert!(p.error.as_deref().unwrap_or_default().contains("28.6"), "{:?}", p.error);
    assert_eq!(a.doc().document, before, "a refusal keeps document and history");
    assert_eq!(draft(a, "headset_upper"), "ZS44/28.6", "and the draft");
}

#[test]
fn verified_39_8_seat_accepts_the_40_code_and_bore_disagreement_only_warns() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    bind_fork(a, 28.6, 39.8);
    a.open_command("headset");
    // /40 against a verified 39.8 mm seat: inside the shared 0.25 mm band (D9).
    set(a, "headset_lower", "IS52/40");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(frame_standard(a)["lower"], "IS52/40");
    // Bore disagreement (IS52 bore 52 vs head_id 44) warns but never blocks.
    assert_eq!(a.doc().document["frame"]["geometry"]["head_id"], json!(44.0));
    set(a, "headset_upper", "ZS44/28.6");
    set(a, "headset_lower", "ZS56/40");
    assert!(a.apply_panel(), "bore disagreement never blocks Apply: {:?}", a.panel().unwrap().error);
    assert_eq!(frame_standard(a), json!({"upper": "ZS44/28.6", "lower": "ZS56/40"}));
}

#[test]
fn missing_fork_data_names_the_datum_and_never_blocks() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    // gravel-mass has a generic front end: no bound fork, no crown-race datum.
    a.open_command("headset");
    set(a, "headset_lower", "IS52/40");
    let form = a.form().unwrap();
    let hint = form.field("headset_lower").unwrap().hint.clone().unwrap_or_default();
    assert!(hint.contains("crown-race"), "the missing datum is named: {hint}");
    assert!(a.apply_panel(), "missing data never blocks Apply: {:?}", a.panel().unwrap().error);
    assert_eq!(frame_standard(a)["lower"], "IS52/40");
}

#[test]
fn catalogue_and_manual_declarations_replace_each_other_on_each_apply() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("headset");
    // Manual first, then a catalogue pick replaces it (D3, core removes the key).
    set(a, "headset_upper", "ZS44/28.6");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(frame_standard(a)["upper"].is_string());
    let manual = a.doc().document.clone();
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    let steps = a.doc().history.steps().len();
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.steps().len(), steps + 1);
    assert!(frame_standard(a).is_null(), "the catalogue apply removed the manual key");
    assert!(a.doc().document["component_presets"]["headset"]["id"].is_string());
    let catalogue = a.doc().document.clone();
    // Catalogue first, then a manual pick removes the binding; A/B values stay.
    let lower = a.doc().document["frame"]["geometry"]["lower_headset_stack"].clone();
    let upper = a.doc().document["front_end"]["upper_headset_stack_mm"].clone();
    set(a, "headset_lower", "EC44/30");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(a.doc().document["component_presets"]["headset"].is_null(), "the binding is removed");
    assert_eq!(frame_standard(a)["lower"], "EC44/30");
    assert_eq!(a.doc().document["frame"]["geometry"]["lower_headset_stack"], lower, "A stays");
    assert_eq!(a.doc().document["front_end"]["upper_headset_stack_mm"], upper, "B stays");
    a.go_to(steps);
    assert_eq!(a.doc().document, catalogue);
    a.go_to(steps - 1);
    assert_eq!(a.doc().document, manual);
}

#[test]
fn last_touched_mode_wins_and_resets_the_other_pending_choice() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("headset");
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    h.step();
    {
        let a = app(&mut h);
        set(a, "headset_upper", "ZS44/28.6");
    }
    h.step();
    let a = app(&mut h);
    assert_eq!(draft(a, "headset_preset"), "custom", "touching manual resets the catalogue pending pick");
    assert_eq!(a.panel().unwrap().sel.get("headset_mode").map(String::as_str), Some("manual"));
    assert!(a.panel().unwrap().sel.contains_key("headset_note"), "the one-line note is shown");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(frame_standard(a)["upper"], "ZS44/28.6", "the manual declaration won");
    assert!(a.doc().document["component_presets"]["headset"].is_null());
    // Catalogue last wins the other way round; the saved manual value is not a
    // pending choice, so it stays displayed until Apply replaces it.
    let ritchey = shis_option(a, "IS42/28.6 | IS42/30");
    set(a, "headset_preset", &ritchey);
    h.step();
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().sel.get("headset_mode").map(String::as_str), Some("catalog"));
    assert_eq!(draft(a, "headset_upper"), "ZS44/28.6", "the saved value is not a pending choice");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(frame_standard(a).is_null(), "the catalogue apply removed the declaration");
    assert!(a.doc().document["component_presets"]["headset"]["id"].is_string());
}

#[test]
fn mount_keeps_the_pending_stack_and_declaration_draft() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    set(a, "lower_headset_stack", "15");
    set(a, "headset_upper", "ZS44/28.6");
    a.form_action("mount_front");
    assert!(a.doc().document["front_end"].is_object(), "the mount worked");
    assert_eq!(draft(a, "lower_headset_stack"), "15", "pending A survives the mount (D6)");
    assert_eq!(draft(a, "headset_upper"), "ZS44/28.6", "the pending picker survives the mount");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["frame"]["geometry"]["lower_headset_stack"], json!(15.0));
    assert_eq!(frame_standard(a)["upper"], "ZS44/28.6");
}

#[test]
fn cli_normalize_and_drawing_export_accept_the_declaration() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    set(a, "headset_upper", "ZS44/28.6");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let document = a.doc().document.clone();
    // CLI Normalize (the bare branch of documents::normalize).
    let normalized = core(a, "document.normalize", json!({"document": document}));
    let doc = &normalized["document"];
    let frame = if doc.get("frame").is_some() { &doc["frame"] } else { doc };
    assert_eq!(frame["headset_standard"]["upper"], "ZS44/28.6");
    // Drawing export (presentation::preview normalizes the bare document too).
    let preview = bikecraft_presentation::preview(&document, "side", a.engine.resources());
    assert!(preview.is_ok(), "drawing export accepts the declaration: {:?}", preview.err());
    // An old file without the key opens unchanged.
    let mut old = document.clone();
    if old.get("frame").is_some() {
        old["frame"].as_object_mut().unwrap().remove("headset_standard");
    } else {
        old.as_object_mut().unwrap().remove("headset_standard");
    }
    assert!(a.load(old, None, "old", true), "old files open unchanged");
    assert!(frame_standard(a).is_null(), "no declaration appears from nowhere");
}

#[test]
fn undo_after_reopen_and_apply_mount_undo_restore_the_frame() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    set(a, "headset_upper", "ZS44/28.6");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let declared = bikecraft_host::project::save(&a.doc().document);
    // Reopen the saved bare frame, mount, and Undo restores the saved declaration.
    let reopened: Value = serde_json::from_slice(&declared).unwrap();
    assert!(a.load(reopened, None, "reopened", true));
    let opening = a.doc().history.current();
    let before = a.doc().document.clone();
    a.open_command("headset");
    a.form_action("mount_front");
    assert!(a.doc().document["front_end"].is_object());
    a.go_to(opening);
    assert_eq!(a.doc().document, before, "one Undo removes the mount and keeps the declaration");
    assert_eq!(frame_standard(a)["upper"], "ZS44/28.6");
    // Apply and mount each have their own Undo step.
    a.new_from_starter("blank");
    let pre = a.doc().document.clone();
    let opening = a.doc().history.current();
    a.open_command("headset");
    set(a, "headset_lower", "EC44/30");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let bare = a.doc().document.clone();
    a.form_action("mount_front");
    assert!(a.doc().document["front_end"].is_object());
    assert_eq!(a.doc().history.current(), opening + 2);
    a.go_to(opening + 1);
    assert_eq!(a.doc().document, bare);
    a.go_to(opening);
    assert_eq!(a.doc().document, pre);
}

#[test]
fn road_drop_default_survives_rename_save_and_assembly_promotion() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    for id in ["road", "metal_endurance_road_s", "metal_endurance_road_m", "metal_endurance_road_l"] {
        a.new_from_starter(id);
        assert!(a.doc().document["front_end"].is_null(), "Home remains frame-only for {id}");
        if id == "road" {
            let document = &mut a.doc_mut().document;
            if document.get("frame").is_some() {
                document["frame"]["geometry"]["name"] = json!("Renamed road");
            } else {
                document["geometry"]["name"] = json!("Renamed road");
            }
            let bytes = bikecraft_host::project::save(&a.doc().document);
            let reopened = bikecraft_host::project::open(&bytes, a.engine.resources()).unwrap();
            assert!(a.load(reopened, None, "opened", true));
            a.open_command("saddle");
            a.form_action("mount_seat");
        }
        assert_eq!(engine::geometry(&a.doc().document)["source_id"], if id == "road" { "road" } else { id });
        a.open_command("handlebar");
        a.form_action("mount_front");
        assert_eq!(a.doc().document["front_end"]["handlebar_kind"], "drop", "{id}");
    }
    a.new_from_starter("blank");
    a.open_command("handlebar");
    a.form_action("mount_front");
    assert_eq!(a.doc().document["front_end"]["handlebar_kind"], "flat");
}

#[test]
fn flat_rise_and_upsweep_are_linked_with_width_and_grip_precedence() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.doc_mut().document["front_end"]["handlebar_kind"] = json!("flat");
    a.open_command("handlebar");
    let form = a.form().unwrap();
    assert_eq!(form.diagram, Some("handlebar-flat-upsweep"));
    for (key, letter) in [
        ("handlebar_width_mm", 'A'),
        ("handlebar_sweep_deg", 'B'),
        ("handlebar_rise_mm", 'C'),
        ("handlebar_upsweep_deg", 'D'),
        ("handlebar_clamp_diameter_mm", 'E'),
        ("hand_offset_x_mm", 'F'),
        ("hand_offset_z_mm", 'G'),
    ] {
        assert_eq!(form.field(key).unwrap().letter, Some(letter), "{key}");
    }
    set(a, "handlebar_upsweep_deg", "10");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let expected = 360.0 * 10_f64.to_radians().tan();
    assert!((a.doc().document["front_end"]["handlebar_rise_mm"].as_f64().unwrap() - expected).abs() < 1e-6);
    let grip_rise = |a: &BikeCraftApp| {
        let datums = &a.doc().drawing.scene["front_end"]["datums"];
        datums["handlebar_left"][2].as_f64().unwrap() - datums["handlebar_center"][2].as_f64().unwrap()
    };
    assert!(
        (grip_rise(a) - expected).abs() < 0.01,
        "scene grip datum: {} expected {} delta {}",
        grip_rise(a),
        expected,
        grip_rise(a) - expected
    );
    set(a, "handlebar_width_mm", "800");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!((a.doc().document["front_end"]["handlebar_rise_mm"].as_f64().unwrap() - expected).abs() < 1e-6, "width-only preserves Rise");
    assert!((grip_rise(a) - expected).abs() < 0.01);
    set(a, "handlebar_rise_mm", "50");
    set(a, "handlebar_upsweep_deg", "20");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["front_end"]["handlebar_rise_mm"], 50.0, "Rise wins when both are edited");
    let before = a.doc().document.clone();
    set(a, "handlebar_upsweep_deg", "100");
    assert!(!a.apply_panel());
    assert_eq!(a.doc().document, before);
}

#[test]
fn etrto_quickfill_preserves_height_and_honors_size_then_manual_precedence() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let rear = a.doc().document["wheels"]["rear"].clone();
    a.open_command("wheels");
    set(a, "etrto", "45-584");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let front = &a.doc().document["wheels"]["front"];
    assert_eq!(front["tire_width_mm"], 45.0);
    assert_eq!(front["tire_bsd_mm"], 584.0);
    assert_eq!(front["rim_bsd_mm"], 584.0);
    assert_eq!(front["tire_height_mm"], 42.0, "mounted height is independent");
    assert_eq!(a.doc().document["wheels"]["rear"], rear);

    set(a, "etrto", "50-622");
    set(a, "wheel_size", "559");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["wheels"]["front"]["tire_width_mm"], 50.0);
    assert_eq!(a.doc().document["wheels"]["front"]["rim_bsd_mm"], 559.0, "size beats ETRTO for BSD");
    set(a, "etrto", "55-622");
    set(a, "wheel_size", "584");
    set(a, "tire_bsd_mm", "507");
    set(a, "rim_bsd_mm", "507");
    set(a, "tire_height_mm", "47");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let front = &a.doc().document["wheels"]["front"];
    assert_eq!(front["tire_width_mm"], 55.0);
    assert_eq!(front["tire_bsd_mm"], 507.0);
    assert_eq!(front["rim_bsd_mm"], 507.0);
    assert_eq!(front["tire_height_mm"], 47.0, "manual dimensions win last");
    let before = a.doc().document.clone();
    let steps = a.doc().history.steps().len();
    set(a, "etrto", "42-622-x");
    assert!(!a.apply_panel());
    assert_eq!(a.doc().document, before);
    assert_eq!(a.doc().history.steps().len(), steps);
}

fn pending_wheel_scenario(a: &mut BikeCraftApp) {
    let front = a.doc().document["wheels"]["front"].clone();
    a.open_command("wheels");
    set(a, "etrto", "45-584");
    a.form_select("side", "rear".into());
    set(a, "etrto", "50-559");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["wheels"]["front"], front, "rear Apply never commits front");
    assert_eq!(a.doc().document["wheels"]["rear"]["rim_bsd_mm"], 559.0);
}

fn assert_returns_to_pending_front(a: &mut BikeCraftApp) {
    assert_eq!(a.panel().unwrap().cmd, "wheels");
    assert_eq!(a.panel().unwrap().sel.get("side").map(String::as_str), Some("front"));
    assert_eq!(draft(a, "etrto"), "45-584");
    assert!(a.panel().unwrap().error.is_some());
}

#[test]
fn fatto_and_panel_replacement_return_to_the_other_pending_wheel_side() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    pending_wheel_scenario(a);
    assert!(!a.finish_panel());
    assert_returns_to_pending_front(a);
    a.open_command("fork");
    assert_returns_to_pending_front(a);
    let front = a.doc().document["wheels"]["front"].clone();
    a.close_panel();
    assert!(a.panel().is_none());
    assert_eq!(a.doc().document["wheels"]["front"], front, "Cancel discards only the pending draft");

    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    pending_wheel_scenario(a);
    a.open_command("fork");
    assert_eq!(a.pending_cmd, Some("fork"));
    a.answer_pending(Some(true));
    assert_returns_to_pending_front(a);
    assert_eq!(a.pending_cmd, Some("fork"));
    assert!(!a.finish_panel());
    assert_eq!(a.panel().map(|p| p.cmd), Some("fork"));
    assert!(a.pending_cmd.is_none());
    assert_eq!(a.doc().document["wheels"]["front"]["rim_bsd_mm"], 584.0);
    assert_eq!(a.doc().document["wheels"]["rear"]["rim_bsd_mm"], 559.0);
}

#[test]
fn frame_only_front_etrto_has_a_read_only_width_datum_and_no_hidden_width_commit() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("wheels");
    let form = a.form().unwrap();
    assert_eq!(form.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABC");
    assert!(matches!(form.field("tire_width_mm").unwrap().kind, Kind::Info));
    assert_eq!(form.field("tire_width_mm").unwrap().letter, Some('C'));
    set(a, "etrto", "42-584");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let geometry = engine::geometry(&a.doc().document);
    assert_eq!(geometry["front_bsd"], 584.0);
    assert_eq!(geometry["front_tire_height"], 42.0);
    assert!(a.form().unwrap().field("tire_width_mm").unwrap().value.contains("42"));
    set(a, "etrto", "50-622");
    set(a, "front_tire_height", "45");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(engine::geometry(&a.doc().document)["front_tire_height"], 45.0, "manual height overrides the estimate");
    a.open_command("fork");
    a.form_action("mount_front");
    assert_eq!(a.doc().document["wheels"]["front"]["tire_width_mm"], 35.0, "frame-only front width is not carried into assembly");
}

#[test]
fn upsweep_rejects_angles_beyond_the_width_bound() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.doc_mut().document["front_end"]["handlebar_kind"] = json!("flat");
    a.open_command("handlebar");
    // At 720 mm the bound is atan(150/360) ~ 22.6°; 195° used to wrap through
    // the tangent and silently commit a 96.5 mm rise displayed as 15°.
    let before = a.doc().document.clone();
    set(a, "handlebar_upsweep_deg", "195");
    assert!(!a.apply_panel(), "195° must be refused, not wrapped through tan");
    assert_eq!(a.doc().document, before);
    assert!(a.panel().unwrap().error.as_deref().unwrap_or_default().contains("Upsweep"), "{:?}", a.panel().unwrap().error);
    set(a, "handlebar_upsweep_deg", "370");
    assert!(!a.apply_panel(), "360° + 10° must not sneak through either");
    assert_eq!(a.doc().document, before);
    let max = (150.0f64 / 360.0).atan().to_degrees();
    set(a, "handlebar_upsweep_deg", &format!("{:.4}", max - 0.01));
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let rise = a.doc().document["front_end"]["handlebar_rise_mm"].as_f64().unwrap();
    assert!((149.0..150.0).contains(&rise), "{rise}");
    let before = a.doc().document.clone();
    set(a, "handlebar_upsweep_deg", &format!("{:.4}", max + 0.01));
    assert!(!a.apply_panel(), "past the bound the rise would exceed 150 mm");
    assert_eq!(a.doc().document, before);
}

#[test]
fn shis_picker_offers_only_documented_interfaces_with_both_codes() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("headset");
    for (value, label) in options(a, "headset_preset") {
        if value == "custom" {
            continue;
        }
        let (upper, lower) = label.split_once(" | ").unwrap_or_else(|| panic!("option without both SHIS codes: {label:?}"));
        assert!(!upper.is_empty() && !lower.is_empty(), "meaningless SHIS label: {label:?}");
        assert!(upper.contains('/') && lower.contains('/'), "meaningless SHIS label: {label:?}");
    }
    shis_option(a, "ZS44/28.6 | EC44/40");
    shis_option(a, "IS42/28.6 | IS42/30");
}

#[test]
fn shis_saved_interface_conflict_shows_custom() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.doc_mut().document["frame"]["geometry"]["lower_headset_stack"] = json!(12);
    a.doc_mut().document["front_end"]["upper_headset_stack_mm"] = json!(8);
    a.open_command("headset");
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.form().unwrap().field("headset_preset").unwrap().value, cane, "matching snapshot, interfaces and A/B identify the preset");
    a.close_panel();
    // Same id, version and A/B stacks, but a conflicting saved upper SHIS code.
    a.doc_mut().document["component_presets"]["headset"]["interfaces"]["upper_shis"] = json!("ZS44/30");
    a.open_command("headset");
    assert_eq!(
        a.form().unwrap().field("headset_preset").unwrap().value,
        "custom",
        "a saved interface that conflicts with the catalogue entry is Custom"
    );
}

#[test]
fn etrto_preview_shows_the_effective_values_the_apply_commits() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("wheels");
    // Mounted front (default side): ETRTO 50-622 with the 559 preset picked.
    set(a, "etrto", "50-622");
    set(a, "wheel_size", "559");
    let preview = a.form().unwrap().field("etrto_preview").unwrap().value.clone();
    assert!(preview.contains("559"), "the preset BSD must win in the preview: {preview}");
    assert!(!preview.contains("622"), "the preview must not show the superseded ETRTO BSD: {preview}");
    assert!(preview.contains("50"), "{preview}");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["wheels"]["front"]["rim_bsd_mm"], 559.0);
    assert_eq!(a.doc().document["wheels"]["front"]["tire_width_mm"], 50.0);
    // Manual dimensions win last, in the preview exactly as in the commit.
    set(a, "etrto", "55-622");
    set(a, "tire_bsd_mm", "507");
    set(a, "rim_bsd_mm", "507");
    let preview = a.form().unwrap().field("etrto_preview").unwrap().value.clone();
    assert!(preview.contains("507"), "{preview}");
    assert!(!preview.contains("622"), "{preview}");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["wheels"]["front"]["tire_bsd_mm"], 507.0);
    assert_eq!(a.doc().document["wheels"]["front"]["rim_bsd_mm"], 507.0);
}

#[test]
fn frame_only_preview_shows_the_effective_height_and_nominal_width() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("wheels");
    // A manual height override B with the ETRTO field untouched.
    set(a, "front_tire_height", "46");
    let form = a.form().unwrap();
    let preview = form.field("etrto_preview").unwrap().value.clone();
    assert!(preview.contains("46"), "a manual B override must appear in the preview: {preview}");
    let datum = form.field("tire_width_mm").unwrap().value.clone();
    assert!(datum.contains("46"), "the C datum follows the effective B: {datum}");
    // ETRTO typed with a size preset: the preset BSD wins in the preview.
    let base = a.form().unwrap().field("wheel_size").unwrap().value.clone();
    let pick = if base == "584" { "559" } else { "584" };
    set(a, "etrto", "42-622");
    set(a, "wheel_size", pick);
    let preview = a.form().unwrap().field("etrto_preview").unwrap().value.clone();
    assert!(preview.contains(pick), "the preset BSD must win in the preview: {preview}");
    assert!(!preview.contains("622"), "the preview must not show the superseded ETRTO BSD: {preview}");
    assert!(preview.contains("42"), "{preview}");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    let geometry = engine::geometry(&a.doc().document);
    assert_eq!(geometry["front_bsd"], pick.parse::<f64>().unwrap());
    assert_eq!(geometry["front_tire_height"], 46.0, "manual B beats the ETRTO estimate");
}

#[test]
fn etrto_cleared_is_an_invalid_live_draft_and_apply_refuses_it() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.open_command("wheels");
    let before = a.doc().document.clone();
    // Another draft in flight must survive the refused blank.
    set(a, "tire_width_mm", "55");
    // Explicit blank input: the live preview must show the format error at
    // once, the same refusal Apply gives, not the saved dimensions.
    set(a, "etrto", "");
    let preview = a.form().unwrap().field("etrto_preview").unwrap().value.clone();
    assert!(preview.contains("two positive numbers"), "a cleared ETRTO must show the format error in the live preview: {preview}");
    assert!(!a.apply_panel(), "Apply must refuse a cleared ETRTO");
    assert_eq!(a.doc().document, before, "a refused blank keeps the saved dimensions");
    assert!(a.panel().unwrap().error.is_some(), "the refusal is shown");
    assert_eq!(draft(a, "etrto"), "", "the blank draft is kept for correction");
    assert_eq!(draft(a, "tire_width_mm"), "55", "other drafts survive the failure");
}

#[test]
fn catalogue_binding_wins_the_state_line_over_empty_manual_pickers() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    a.form_action("mount_front");
    let cane = shis_option(a, "ZS44/28.6 | EC44/40");
    set(a, "headset_preset", &cane);
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().document["component_presets"]["headset"]["id"], "cane-creek-hellbender-70-baa1187r");
    // D3 removed any manual declaration, so both pickers are empty; the state
    // line must still name the catalogue provenance (plan state 3), not
    // "no standard declared".
    let form = a.form().unwrap();
    assert_eq!(form.field("headset_upper").unwrap().value, "none");
    assert_eq!(form.field("headset_lower").unwrap().value, "none");
    let expected = a.lang().t("diagram.cockpit.fromCatalog").to_string();
    let status = form.field("headset_status").unwrap().label.clone();
    assert_eq!(status, expected, "a bound catalogue headset must own the state line: {status}");
    let not_declared = a.lang().t("diagram.cockpit.notDeclared").to_string();
    assert_ne!(status, not_declared, "the bound state must not read as undeclared");
    // A manual declaration applied on top removes the binding (D3) and the
    // state line returns to the manual provenance.
    set(a, "headset_upper", "IS42/28.6");
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert!(a.doc().document["component_presets"].get("headset").is_none(), "D3 removes the catalogue binding");
    let expected = a.lang().t("diagram.cockpit.ownValues").to_string();
    let status = a.form().unwrap().field("headset_status").unwrap().label.clone();
    assert_eq!(status, expected, "the manual declaration owns the state line: {status}");
}

/// D13 MUST 1/3: the frame-only card opens with the no-fork notice and the
/// mount action first, and the SHIS legend sits at the pickers.
#[test]
fn frame_only_card_opens_with_notice_mount_and_shis_legend() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    a.new_from_starter("blank");
    a.open_command("headset");
    let form = a.form().unwrap();
    let keys: Vec<&str> = form.fields.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(keys.first(), Some(&"headset_declare_hint"), "the notice comes first: {keys:?}");
    assert_eq!(keys.get(1), Some(&"mount_front"), "the mount action comes second: {keys:?}");
    assert!(keys.contains(&"headset_shis_legend"), "the SHIS legend sits at the pickers: {keys:?}");
    assert!(keys.contains(&"headset_upper") && keys.contains(&"headset_lower"), "pickers present: {keys:?}");
    assert!(keys.contains(&"lower_headset_stack"), "A present: {keys:?}");
    // The legend text is the six-language SHIS explanation, not a raw key.
    let legend = form.field("headset_shis_legend").unwrap().label.clone();
    assert!(legend.contains("SHIS") && !legend.contains("diagram."), "legend text: {legend}");
}

fn special_doc(a: &BikeCraftApp, family: &str, config: Value) -> Value {
    a.engine
        .operation("project.special_frame.apply", json!({"family": family, "variant": "diamond", "configuration": config}))
        .unwrap_or_else(|e| panic!("{family}: {e}"))
}

fn tandem_doc(a: &BikeCraftApp) -> Value {
    let cfg: Value = serde_json::from_str(include_str!("../../../../examples/tandem-two-station-study.json")).unwrap();
    special_doc(a, "tandem", cfg)
}

fn long_john_doc(a: &BikeCraftApp) -> Value {
    special_doc(a, "long_john", json!({"front_offset_x_mm": 720.0}))
}

fn drag_via_move_node(a: &BikeCraftApp, before: &Value, part: &str, key: &str, delta: f64) -> (Value, f64) {
    let scene = bikecraft_presentation::preview(before, "side", a.engine.resources()).unwrap();
    let node = format!("component/{part}/{key}");
    // Compute a valid pointer target along the handle's real motion by shifting the document once.
    let shifted = bikecraft_presentation::component_edit::change(
        &json!({"document": before, "view": "side", "part": part, "field": key, "value": scene["editable_parts"][part]["primary"].as_array().unwrap().iter().find(|r| r["key"] == key).unwrap()["value"].as_f64().unwrap() + delta}),
        a.engine.resources(),
    )
    .unwrap();
    let xy = shifted["drawing_nodes"][&node]["xy"].as_array().unwrap();
    let target = [xy[0].as_f64().unwrap() as f32, xy[1].as_f64().unwrap() as f32];
    let dragged = a.engine.move_node(before, &a.doc().drawing.scene, &node, [target[0] as f64, target[1] as f64]).unwrap();
    let preview = bikecraft_presentation::preview(&dragged, "side", a.engine.resources()).unwrap();
    let resolved = preview["editable_parts"][part]["primary"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == key)
        .unwrap()["value"]
        .as_f64()
        .unwrap();
    (dragged, resolved)
}

#[test]
fn special_frame_fork_and_wheel_fields_match_drag_and_undo() {
    let mut h = harness(ThemeMode::Light, 1.0, false);
    let a = app(&mut h);
    let tandem = tandem_doc(a);
    let long_john = long_john_doc(a);

    // Marker-based tandem: fork (fork_length, fork_offset) and both wheels (bsd, tire_height).
    assert!(tandem["special_frame"].is_object());
    assert!(a.load(tandem.clone(), None, "tandem", true));
    for (cmd, side, part, want_keys) in [
        ("fork", None, "fork", vec![("fork_length", 'A'), ("fork_offset", 'B')]),
        ("wheels", Some("front"), "wheel.front", vec![("front_bsd", 'A'), ("front_tire_height", 'B')]),
        ("wheels", Some("rear"), "wheel.rear", vec![("rear_bsd", 'A'), ("rear_tire_height", 'B')]),
    ] {
        a.open_command(cmd);
        if let Some(side) = side {
            choose(a, "side", side);
        }
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some(cmd), "{cmd} {side:?}");
        assert!(form.notes.iter().all(|n| n != a.lang().t("componenti.special")), "{cmd} {side:?}");
        let shown: Vec<(&str, char)> = form
            .fields
            .iter()
            .filter(|f| f.unit().is_some())
            .map(|f| (f.key.as_str(), f.letter.expect("letter")))
            .collect();
        assert_eq!(shown, want_keys, "{cmd} {side:?}");
        for (key, _) in &want_keys {
            let before = a.doc().document.clone();
            let (dragged, resolved) = drag_via_move_node(a, &before, part, key, 2.0);
            set(a, key, &resolved.to_string());
            assert_undo(a, &dragged, |a| assert!(a.apply_panel(), "{part}/{key}: {:?}", a.panel().unwrap().error));
        }
    }

    // Two edits in one Apply = one Undo step; mixed valid + refused leaves document and history unchanged.
    a.open_command("fork");
    let before = a.doc().document.clone();
    let idx = a.doc().history.current();
    let fl = a.doc().drawing.scene["editable_parts"]["fork"]["primary"][0]["value"].as_f64().unwrap();
    let fo = a.doc().drawing.scene["editable_parts"]["fork"]["primary"][1]["value"].as_f64().unwrap();
    set(a, "fork_length", &(fl + 2.0).to_string());
    set(a, "fork_offset", "150");
    assert!(!a.apply_panel(), "mixed Apply must refuse second field");
    assert_eq!(a.doc().document, before);
    assert_eq!(a.doc().history.current(), idx);
    set(a, "fork_offset", &(fo + 2.0).to_string());
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.current(), idx + 1);
    a.go_to(idx);
    assert_eq!(a.doc().document, before);
    a.close_panel();

    // Decimal comma in inches works; overflow in inches gives invalid, never "empty" (S1); empty gives empty.
    a.settings.units = bikecraft_egui::settings::Units::Inches;
    a.open_command("fork");
    set(a, "fork_length", "15,75");
    assert!(a.apply_panel(), "decimal comma in inches: {:?}", a.panel().unwrap().error);
    let fl_mm = a.doc().drawing.scene["editable_parts"]["fork"]["primary"][0]["value"].as_f64().unwrap();
    assert!((fl_mm - 15.75 * 25.4).abs() < 0.05, "{fl_mm}");
    let label = a.form().unwrap().field("fork_length").unwrap().label.clone();
    let before = a.doc().document.clone();
    set(a, "fork_length", "1e308");
    assert!(!a.apply_panel(), "overflow in inches must refuse");
    let err = a.panel().unwrap().error.clone().unwrap_or_default();
    let empty_msg = a.lang().f("refusal.empty", &[("field", &label)]);
    assert_ne!(err, empty_msg, "S1: overflow must not report empty: {err}");
    assert!(err.contains(&label), "overflow names field: {err}");
    assert_eq!(a.doc().document, before);
    set(a, "fork_length", "");
    assert!(!a.apply_panel(), "empty must refuse");
    let err = a.panel().unwrap().error.clone().unwrap_or_default();
    assert_eq!(err, empty_msg, "genuinely empty gives required message: {err}");
    assert_eq!(a.doc().document, before);
    a.close_panel();
    a.settings.units = bikecraft_egui::settings::Units::Millimetres;

    // Range refusals name the field and limit on special frames.
    for (cmd, side, key, bad, limit_text) in [
        ("fork", None, "fork_length", "100", "200"),
        ("wheels", Some("front"), "front_bsd", "50", "100"),
    ] {
        a.open_command(cmd);
        if let Some(side) = side {
            choose(a, "side", side);
        }
        let label = a.form().unwrap().field(key).unwrap().label.clone();
        let before = a.doc().document.clone();
        set(a, key, bad);
        assert!(!a.apply_panel(), "{key} should refuse {bad}");
        let err = a.panel().unwrap().error.clone().unwrap_or_default();
        assert!(err.contains(&label) && err.contains(limit_text), "{key}: {err}");
        assert_eq!(a.doc().document, before);
        a.close_panel();
    }

    // Locked tandem demonstrably has numeric fields and disables all of them.
    let mut locked_tandem = tandem;
    locked_tandem["constraints"]["frame_locked"] = json!(true);
    assert!(a.load(locked_tandem, None, "tandem-locked", true));
    for (cmd, side) in [("fork", None), ("wheels", Some("front")), ("wheels", Some("rear"))] {
        a.open_command(cmd);
        if let Some(side) = side {
            choose(a, "side", side);
        }
        let form = a.form().unwrap();
        let nums: Vec<_> = form.fields.iter().filter(|f| f.unit().is_some()).collect();
        assert!(!nums.is_empty(), "{cmd} {side:?} locked must still show its fields");
        assert!(nums.iter().all(|f| !f.enabled), "{cmd} {side:?} must disable when locked");
    }

    // Marker-based long john: Wheels has NO front/rear selector (M1), opens on Rear,
    // names the Long John study (S2), and matches Engine::move_node.
    assert!(long_john["special_frame"].is_object());
    assert!(a.load(long_john.clone(), None, "long-john", true));
    let study_name = a.lang().t("cmd.long_john").to_string();
    a.open_command("fork");
    let form = a.form().unwrap();
    assert_eq!(form.diagram, None);
    assert!(form.notes.iter().any(|n| n.contains(&study_name)), "S2 fork names {study_name}: {:?}", form.notes);
    assert!(form.fields.iter().all(|f| f.unit().is_none()));
    a.open_command("wheels");
    let form = a.form().unwrap();
    assert!(form.field("side").is_none(), "M1: long john wheels has no front/rear selector");
    assert_eq!(form.diagram, Some("wheels"));
    assert!(form.notes.iter().any(|n| n.contains(&study_name)), "S2 wheels names {study_name}: {:?}", form.notes);
    let shown: Vec<(&str, char)> = form
        .fields
        .iter()
        .filter(|f| f.unit().is_some())
        .map(|f| (f.key.as_str(), f.letter.expect("letter")))
        .collect();
    assert_eq!(shown, vec![("rear_bsd", 'A'), ("rear_tire_height", 'B')]);
    for key in ["rear_bsd", "rear_tire_height"] {
        let before = a.doc().document.clone();
        let (dragged, resolved) = drag_via_move_node(a, &before, "wheel.rear", key, 2.0);
        set(a, key, &resolved.to_string());
        assert_undo(a, &dragged, |a| assert!(a.apply_panel(), "long_john/{key}: {:?}", a.panel().unwrap().error));
    }
    let label = a.form().unwrap().field("rear_tire_height").unwrap().label.clone();
    let before = a.doc().document.clone();
    set(a, "rear_tire_height", "5");
    assert!(!a.apply_panel());
    let err = a.panel().unwrap().error.clone().unwrap_or_default();
    assert!(err.contains(&label) && err.contains("10"), "long_john rear_tire_height: {err}");
    assert_eq!(a.doc().document, before);
    a.close_panel();

    // M1: pending rear draft guards leaving via Close, another command, tab switch, and Undo.
    a.open_command("wheels");
    let current_bsd = a.doc().drawing.scene["editable_parts"]["wheel.rear"]["primary"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "rear_bsd")
        .unwrap()["value"]
        .as_f64()
        .unwrap();
    let edited_bsd = format!("{}", current_bsd + 2.0);
    set(a, "rear_bsd", &edited_bsd);
    assert!(a.panel_pending(), "pending rear draft recognized");
    a.dismiss_panel();
    assert!(a.pending_cmd.is_some(), "Close asks before discarding rear draft");
    a.answer_pending(None);
    assert_eq!(a.panel().map(|p| p.cmd), Some("wheels"));
    assert_eq!(draft(a, "rear_bsd"), edited_bsd);
    a.open_command("fork");
    assert_eq!(a.pending_cmd, Some("fork"), "another command asks before discarding rear draft");
    a.answer_pending(None);
    assert_eq!(a.panel().map(|p| p.cmd), Some("wheels"));
    assert_eq!(draft(a, "rear_bsd"), edited_bsd);
    let before_doc = a.doc().document.clone();
    let prev_hist = a.doc().history.current();
    let lj_tab = a.active;
    a.open_sample();
    assert!(a.docs.len() >= 2, "tab switch opens second project");
    assert_ne!(a.active, lj_tab);
    a.active = lj_tab;
    assert_eq!(a.panel().map(|p| p.cmd), Some("wheels"), "tab keeps rear wheels panel open");
    assert_eq!(draft(a, "rear_bsd"), edited_bsd, "tab keeps pending rear draft");
    // Apply commits one step; Undo restores.
    assert!(a.apply_panel(), "{:?}", a.panel().unwrap().error);
    assert_eq!(a.doc().history.current(), prev_hist + 1);
    a.go_to(prev_hist);
    assert_eq!(a.doc().document, before_doc);
    a.close_panel();

    // Locked long john demonstrably has rear wheel fields and disables all of them.
    let mut locked_lj = long_john;
    locked_lj["constraints"]["frame_locked"] = json!(true);
    assert!(a.load(locked_lj, None, "long-john-locked", true));
    a.open_command("wheels");
    let form = a.form().unwrap();
    let nums: Vec<_> = form.fields.iter().filter(|f| f.unit().is_some()).collect();
    assert!(!nums.is_empty(), "locked long john wheels must still show its fields");
    assert!(nums.iter().all(|f| !f.enabled));

    // S5: ordinary-geometry controls (no special_frame marker): wheel_deck, material tandem, material long_john.
    let wheel_deck = special_doc(a, "wheel_deck", json!({}));
    let material_tandem = special_doc(a, "tandem", json!({}));
    let material_long_john = special_doc(a, "long_john", json!({}));
    for (name, doc) in [("wheel_deck", wheel_deck), ("material_tandem", material_tandem), ("material_long_john", material_long_john)] {
        assert!(doc["special_frame"].is_null(), "{name} must have no special_frame marker");
        assert!(a.load(doc, None, name, true));
        a.open_command("fork");
        let form = a.form().unwrap();
        assert_eq!(form.diagram, Some("fork"), "{name} fork");
        assert!(form.field("steerer_diameter_mm").is_some(), "{name} fork keeps its normal form");
        a.open_command("wheels");
        for side in ["front", "rear"] {
            choose(a, "side", side);
            let form = a.form().unwrap();
            assert_eq!(form.diagram, Some("wheels"), "{name} wheels {side}");
            assert!(form.field("wheel_size").is_some(), "{name} wheels {side} keeps its normal form");
        }
        a.close_panel();
    }
}

/// The ways out with an unapplied rear number, on a normal frame (the reference)
/// and on a marker-based long john, where they must behave the same.
#[test]
fn special_frame_pending_rear_draft_behaves_like_a_normal_frame() {
    use bikecraft_egui::io::{Msg, Purpose};
    fn steps(h: &mut Harness<'static, State>) {
        for _ in 0..4 {
            h.step();
        }
    }
    fn key(h: &mut Harness<'static, State>, key: egui::Key, modifiers: egui::Modifiers) {
        for pressed in [true, false] {
            h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        steps(h);
    }
    for (name, long_john, field) in [("normal", false, "tire_height_mm"), ("long john", true, "rear_tire_height")] {
        let mut h = harness(ThemeMode::Light, 1.0, false);
        steps(&mut h);
        if long_john {
            let doc = long_john_doc(app(&mut h));
            assert!(app(&mut h).load(doc, None, "long-john", true));
        }
        let tab = app(&mut h).active;
        app(&mut h).open_sample();
        app(&mut h).switch_to(tab);
        app(&mut h).open_command("wheels");
        if !long_john {
            choose(app(&mut h), "side", "rear");
        }
        // One step of history behind the draft, so Undo has somewhere to go.
        let original = app(&mut h).doc().document.clone();
        let start: f64 = draft(app(&mut h), field).replace(',', ".").parse().unwrap();
        set(app(&mut h), field, &format!("{}", start + 2.0));
        assert!(app(&mut h).apply_panel(), "{name}");
        let applied = app(&mut h).doc().document.clone();
        assert_ne!(applied, original, "{name}");
        let typed = format!("{}", start + 4.0);
        set(app(&mut h), field, &typed);
        steps(&mut h);
        let kept = |h: &mut Harness<'static, State>, how: &str| {
            let a = app(h);
            assert_eq!(a.panel().map(|p| p.cmd), Some("wheels"), "{name}: {how}");
            assert_eq!(draft(a, field), typed, "{name}: {how}");
            assert!(a.panel_pending(), "{name}: {how}");
            assert_eq!(a.doc().document, applied, "{name}: {how}");
        };
        let asks = |h: &mut Harness<'static, State>, how: &str| {
            assert!(app(h).pending_cmd.is_some(), "{name}: {how} asks before discarding");
            app(h).answer_pending(None);
            steps(h);
            kept(h, how);
        };

        let other = 1 - tab.min(1);
        app(&mut h).switch_to(other);
        assert_eq!(app(&mut h).active, tab, "{name}: the tab waits for the answer");
        asks(&mut h, "tab switch");

        // Escape first leaves the text field, then asks.
        h.ctx.memory_mut(|m| m.request_focus(egui::Id::NULL.with(("form-field", field))));
        steps(&mut h);
        assert!(h.ctx.text_edit_focused(), "{name}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(app(&mut h).pending_cmd.is_none(), "{name}: the first Escape only leaves the field");
        kept(&mut h, "first Escape");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        asks(&mut h, "Escape");

        let tabs = app(&mut h).docs.len();
        let bytes = bikecraft_host::project::save(&original);
        app(&mut h).tx.send(Msg::Opened { purpose: Purpose::Project, label: "other.json".into(), path: None, bytes }).unwrap();
        steps(&mut h);
        assert_eq!(app(&mut h).docs.len(), tabs, "{name}: the file waits for the answer");
        asks(&mut h, "file opened");

        for size in [Vec2::new(390.0, 844.0), Vec2::new(844.0, 390.0), Vec2::new(1440.0, 900.0)] {
            h.set_size(size);
            steps(&mut h);
            kept(&mut h, "phone turned");
        }

        // Undo outside a text field undoes the applied step and drops the draft.
        h.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        steps(&mut h);
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(app(&mut h).doc().document, original, "{name}: Undo");
        assert!(!app(&mut h).panel_pending(), "{name}: Undo drops the draft");
        let shown: f64 = draft(app(&mut h), field).replace(',', ".").parse().unwrap();
        assert_eq!(shown, start, "{name}: Undo");
    }
}

#[test]
fn special_frame_phone_tap_reveals_rear_wheel_height() {
    let mut h = Harness::builder().with_size(Vec2::new(390.0, 844.0)).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings { lang: Lang::It, ..Settings::default() }, false));
            app.ui(ui);
        },
        None,
    );
    h.step();
    let lj = long_john_doc(app(&mut h));
    assert!(app(&mut h).load(lj, None, "long-john", true));
    for _ in 0..4 {
        h.step();
    }
    let pos = h
        .ctx
        .data(|d| d.get_temp::<Vec<(String, egui::Pos2)>>(egui::Id::NULL.with("canvas-handle-ids")))
        .unwrap()
        .into_iter()
        .find(|(id, _)| id == "component/wheel.rear/rear_tire_height")
        .expect("rear_tire_height handle")
        .1;
    // A true finger tap: the touch events a phone sends with its pointer events.
    let touch = |phase| egui::Event::Touch { device_id: egui::TouchDeviceId(0), id: egui::TouchId(0), phase, pos, force: None };
    h.event(touch(egui::TouchPhase::Start));
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
        h.step();
    }
    h.event(touch(egui::TouchPhase::End));
    h.event(egui::Event::PointerGone);
    for _ in 0..6 {
        h.step();
    }
    let field = egui::Id::NULL.with(("form-field", "rear_tire_height"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "tap focused rear_tire_height");
    let r = h.ctx.read_response(field).expect("rear_tire_height drawn");
    assert!(r.interact_rect.height() + 0.5 >= r.rect.height().min(25.0), "rear_tire_height scrolled into view: {r:?}");
}

#[test]
fn special_frame_fork_and_wheels_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_DRAG_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let tap = |h: &mut Harness<'static, State>, node_id: &str| {
        for _ in 0..4 {
            h.step();
        }
        let pos = h
            .ctx
            .data(|d| d.get_temp::<Vec<(String, egui::Pos2)>>(egui::Id::NULL.with("canvas-handle-ids")))
            .unwrap()
            .into_iter()
            .find(|(id, _)| id == node_id)
            .unwrap_or_else(|| panic!("no handle {node_id}"))
            .1;
        h.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            h.step();
        }
        for _ in 0..6 {
            h.step();
        }
    };
    for (lang, code) in [(Lang::It, "it"), (Lang::De, "de")] {
        for (size, tag) in [(Vec2::new(1440.0, 900.0), "1440x900"), (Vec2::new(390.0, 844.0), "390x844")] {
            let settings = Settings { theme: ThemeMode::Light, ui_scale: 1.0, lang, ..Settings::default() };
            let mut h = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).wgpu().build_ui_state(
                move |ui, app: &mut State| {
                    let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
                    app.ui(ui);
                },
                None,
            );
            h.step();
            let tandem = tandem_doc(app(&mut h));
            let long_john = long_john_doc(app(&mut h));
            for (family, doc, cases) in [
                (
                    "tandem",
                    tandem,
                    vec![
                        ("fork", Some("component/fork/fork_length")),
                        ("wheels-front", Some("component/wheel.front/front_bsd")),
                        ("wheels-rear", Some("component/wheel.rear/rear_tire_height")),
                    ],
                ),
                (
                    "long_john",
                    long_john,
                    vec![("fork", None), ("wheels-rear", Some("component/wheel.rear/rear_tire_height"))],
                ),
            ] {
                assert!(app(&mut h).load(doc, None, family, true));
                for (name, handle) in cases {
                    app(&mut h).close_panel();
                    if let Some(node) = handle {
                        tap(&mut h, node);
                    } else {
                        app(&mut h).open_command("fork");
                        for _ in 0..6 {
                            h.step();
                        }
                    }
                    let shot = h.render().expect("render");
                    shot.save(format!("{dir}/{family}-{name}-{tag}-{code}.png")).unwrap();
                }
            }
        }
    }
}
