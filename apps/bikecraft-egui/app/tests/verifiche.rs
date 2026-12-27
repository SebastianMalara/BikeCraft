//! Check reports on real projects and undo/redo of the mass editors.

use bikecraft_egui::app::{BikeCraftApp, PRIMARY};
use bikecraft_egui::commands::{self, Env};
use bikecraft_egui::forms::Kind;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::Vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type State = Option<BikeCraftApp>;

const EXAMPLES: [&str; 2] =
    [include_str!("../../../../examples/gravel-mass.json"), include_str!("../../../../examples/gravel-drivetrain.json")];

fn app() -> BikeCraftApp {
    let settings = Settings { lang: Lang::En, ..Settings::default() };
    let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
    assert!(app.load(serde_json::from_str(EXAMPLES[0]).unwrap(), None, "opened", true));
    app
}

fn core(app: &BikeCraftApp, op: &str, mut args: Value) -> Value {
    args["document"] = app.doc().document.clone();
    let reply = bikecraft_core::execute(&json!({"contract_version":1,"operation":op,"payload":args}), app.engine.resources());
    assert_eq!(reply["ok"], true, "{op}: {}", reply["errors"]);
    reply["result"].clone()
}

fn rows(app: &BikeCraftApp, key: &str) -> Vec<Vec<String>> {
    let form = app.form().expect("form");
    match &form.field(key).unwrap_or_else(|| panic!("missing {key}: {:?}", form.notes)).kind {
        Kind::Table { rows, .. } => rows.clone(),
        _ => panic!("missing table {key}"),
    }
}

fn set(app: &mut BikeCraftApp, field: &str, text: &str) {
    let i = app.form().unwrap().fields.iter().position(|f| f.key == field).unwrap_or_else(|| panic!("missing {field}"));
    app.panel_mut().unwrap().draft[i] = text.into();
}

fn run(app: &mut BikeCraftApp, action: &str) {
    app.form_action(action);
    assert!(app.panel().unwrap().error.is_none(), "{:?}", app.panel().unwrap().error);
}

fn suspended(app: &mut BikeCraftApp, document: Value, travel: f64) {
    let next = app
        .engine
        .operation(
            "assembly.front_end",
            json!({"document":document,"changes":{
                "suspension":{"travel_mm":travel,"compression_mm":23.5}
            }}),
        )
        .unwrap();
    assert!(app.load(next, None, "opened", true));
}

fn assert_clearance(app: &BikeCraftApp, key: &str, source: &Value) {
    let table = rows(app, key);
    let source = source.as_object().unwrap();
    assert_eq!(table.len(), source.values().filter(|v| v.is_object()).count());
    let mut expected = Vec::new();
    for row in source.values().filter(|v| v.is_object()) {
        let fmt = |field: &str| format!("{} mm", app.settings.units.format(row[field].as_f64().unwrap(), app.lang()));
        let status = app.lang().t(&format!("steering.state.{}", row["status"].as_str().unwrap())).to_string();
        expected.push(vec![status, fmt("lower_mm"), fmt("upper_mm")]);
    }
    let mut actual: Vec<_> = table.iter().map(|row| row[1..4].to_vec()).collect();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
}

#[test]
fn study_tables_match_the_core_on_two_examples() {
    let mut app = app();
    let mut failed = 0;
    for example in EXAMPLES {
        suspended(&mut app, serde_json::from_str(example).unwrap(), 100.);
        let before = app.doc().history.revision().to_string();

        app.open_command("steering");
        app.form_select("analysis", "front".into());
        set(&mut app, "angle_deg", "12");
        run(&mut app, "pose");
        let result = core(&app, "project.steering", json!({"analysis":"front","angle_deg":12}));
        assert_clearance(&app, "pose_results", &result["front_clearances"]);

        app.open_command("lean");
        set(&mut app, "angle_deg", "80");
        run(&mut app, "pose");
        let result = core(&app, "project.lean", json!({"angle_deg":80,"phase":"lowest","side":"right"}));
        let lean_rows = rows(&app, "clearance");
        let values = result["part_clearances_mm"].as_object().unwrap();
        assert_eq!(lean_rows.len(), values.len() + 1);
        for (part, distance) in values {
            let d = distance.as_f64().unwrap();
            let status = if d < -0.001 {
                failed += 1;
                "p4.fail"
            } else if d <= 0.001 {
                "p4.touching"
            } else {
                "p4.pass"
            };
            assert!(lean_rows.iter().any(|row| row[0] == app.lang().t(&format!("lean.{part}"))
                && row[1] == app.lang().t(status)
                && row[2] == format!("{} mm", app.settings.units.format(d, app.lang()))));
        }

        app.open_command("fork_travel");
        set(&mut app, "max_step_mm", "25");
        run(&mut app, "run");
        let result = core(&app, "project.fork_travel", json!({"max_step_mm":25,"steering_angle_deg":0,"tolerance_mm":1}));
        assert_clearance(&app, "travel", &result["clearances"]);
        app.form_select("domain", "domain".into());
        set(&mut app, "from_deg", "-10");
        set(&mut app, "to_deg", "10");
        set(&mut app, "max_step_mm", "25");
        run(&mut app, "run");
        let result = core(
            &app,
            "project.fork_steering_envelope",
            json!({"from_deg":-10,"to_deg":10,"max_step_mm":25,"max_step_deg":15,"tolerance_mm":1}),
        );
        assert_clearance(
            &app,
            "envelope",
            &json!({"crown_to_tire":result["crown_to_tire"],"tire_to_down_tube":result["tire_to_down_tube"]}),
        );

        app.open_command("uci");
        set(&mut app, "bar_width", "350");
        run(&mut app, "run");
        let result = core(&app, "project.uci", json!({"profile":"uci-road-mass-2026-02","measurements":{"bar_width":350}}));
        let uci = rows(&app, "rules");
        assert_eq!(uci.len(), result["checks"].as_array().unwrap().len());
        for (displayed, row) in uci.iter().zip(result["checks"].as_array().unwrap()) {
            let status = row["status"].as_str().unwrap();
            failed += usize::from(status == "outside_limits");
            assert_eq!(displayed[0], app.lang().t(&format!("uci.field.{}", row["id"].as_str().unwrap())));
            assert_eq!(displayed[1], app.lang().t(&format!("uci.state.{status}")));
        }

        app.open_command("connections");
        let report = core(&app, "project.connectivity", json!({"kind":"frame"}));
        assert_eq!(rows(&app, "groups").len(), report["graph"]["components"].as_array().unwrap().len());
        let datums = report["graph"]["anchors"].as_array().unwrap().iter().filter(|row| row["host_kind"] == "abstract_datum").count();
        if datums > 0 {
            assert_eq!(rows(&app, "anchors").len(), datums);
        } else {
            assert!(app.form().unwrap().field("anchors").is_none());
        }

        app.open_command("project_checks");
        let findings = app.doc().drawing.scene["project_review"]["findings"].as_array().unwrap();
        let table = rows(&app, "findings");
        assert_eq!(table.len(), findings.len().max(1));
        if findings.is_empty() {
            assert_eq!(table[0], [app.lang().t("p4.noFindings"), "—"]);
        }
        for (row, finding) in table.iter().zip(findings) {
            let status = if finding["severity"] == "advisory" { "p4.advisory" } else { "p4.fail" };
            assert_eq!(row[1], app.lang().t(status));
        }
        assert_eq!(app.doc().history.revision(), before);
        assert_eq!(app.doc().history.steps().len(), 1);
    }
    assert!(failed > 0);
}

#[test]
fn disconnected_starter_reports_groups_and_their_abstract_references() {
    let mut app = app();
    app.new_from_starter("metal_aluminium_gravel_m");
    assert_eq!(app.doc().drawing.scene["project_review"]["findings"], json!([]));
    app.open_command("connections");
    let groups = rows(&app, "groups");
    assert_eq!(groups.len(), 3);
    assert!(groups.iter().all(|row| row.len() == 2));
    let anchors = rows(&app, "anchors");
    for group in ["2", "3"] {
        assert!(anchors.iter().any(|row| row.len() == 3 && row[0] == group));
    }
    let form = app.form().unwrap();
    assert!(form.fields.iter().any(|field| field.label == app.lang().t("connectivity.separateGroups")));
    assert!(form.notes.iter().any(|note| note.contains("Project checks")));
}

#[test]
fn invalid_report_inputs_surface_the_core_error_without_a_document_edit() {
    let mut app = app();
    let before = app.doc().history.revision().to_string();
    app.open_command("lean");
    set(&mut app, "angle_deg", "81");
    app.form_action("pose");
    // The field and its limit, not the request's name for it.
    assert!(app.panel().unwrap().error.as_deref().is_some_and(|e| e.contains("80°") && !e.contains('_')));
    assert_eq!(app.doc().history.revision(), before);
    assert_eq!(app.doc().history.steps().len(), 1);
}

fn edit_roundtrip(app: &mut BikeCraftApp, before: &Value, expected: &Value, index: usize) {
    let save = bikecraft_host::project::save;
    assert_eq!(app.doc().history.current(), index + 1);
    assert_eq!(save(&app.doc().document), save(expected));
    app.go_to(index);
    assert_eq!(save(&app.doc().document), save(before));
    app.go_to(index + 1);
    assert_eq!(save(&app.doc().document), save(expected));
}

#[test]
fn mass_loads_and_tolerances_match_the_studio_edit_and_undo() {
    let mut app = app();
    let before = app.doc().document.clone();
    let mut loads = before["mass_properties"]["loads"].as_array().cloned().unwrap_or_default();
    loads.push(json!({"id":"load_1","label":"Test cargo","category":"cargo","record":{
        "basis":"declared","source":"Test scale","quantity":1,"variant":null,"mass_g":1500,
        "mass_uncertainty_g":null,"center_basis":null
    }}));
    let expected = app.engine.operation("project.geometry", json!({"document":before,"mass_properties_changes":{"loads":loads}})).unwrap();
    app.open_command("mass");
    set(&mut app, "label", "Test cargo");
    set(&mut app, "category", "cargo");
    set(&mut app, "mass_g", "1500");
    set(&mut app, "source", "Test scale");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    edit_roundtrip(&mut app, &before, &expected, 0);
    assert!(rows(&app, "inventory").iter().any(|row| row[0] == "Test cargo"));

    let before = app.doc().document.clone();
    let uncertainty = json!({"front_axle_xz_mm":[1,2],"rear_axle_xz_mm":[3,4],"front_radius_mm":5,"rear_radius_mm":6,"source":"Axle jig"});
    let expected = app
        .engine
        .operation("project.geometry", json!({"document":before,"mass_properties_changes":{"ground_uncertainty":uncertainty}}))
        .unwrap();
    app.open_command("tolerances");
    for (field, text) in [
        ("front_x", "1"),
        ("front_z", "2"),
        ("rear_x", "3"),
        ("rear_z", "4"),
        ("front_radius", "5"),
        ("rear_radius", "6"),
        ("source", "Axle jig"),
    ] {
        set(&mut app, field, text);
    }
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    edit_roundtrip(&mut app, &before, &expected, 1);
    let support = &app.doc().drawing.scene["mass_properties"]["ground_support"];
    assert_eq!(support["status"], "bounded");
    assert!(
        rows(&app, "support")[0][1].contains(&app.settings.units.format(support["wheelbase_interval_mm"][0].as_f64().unwrap(), app.lang()))
    );
}

#[test]
fn p4_check_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for (mode, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let settings = Settings { theme, lang: Lang::It, ..Settings::default() };
        let mut h =
            Harness::builder().with_size(Vec2::new(1440., 900.)).with_pixels_per_point(1.).with_max_steps(12).wgpu().build_ui_state(
                move |ui, state: &mut State| {
                    state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
                },
                None,
            );
        h.step();
        suspended(h.state_mut().as_mut().unwrap(), serde_json::from_str(EXAMPLES[0]).unwrap(), 100.);
        for cmd in ["mass", "tolerances", "steering", "lean", "fork_travel", "uci", "project_checks", "connections"] {
            let app = h.state_mut().as_mut().unwrap();
            app.close_panel();
            app.tabs[0] = commands::tabs(Env::Progetto).iter().position(|tab| *tab == "verifiche").unwrap();
            app.open_command(cmd);
            if cmd == "steering" {
                app.form_select("analysis", "front".into());
            }
            if cmd == "lean" {
                set(app, "angle_deg", "60");
                run(app, "pose");
            }
            for _ in 0..3 {
                h.step();
            }
            h.render().expect("render").save(format!("{dir}/{cmd}-{mode}.png")).unwrap();
        }
    }
}

#[test]
fn p4_panels_fit_at_both_scales_and_in_both_themes() {
    use bikecraft_egui::forms::{ciclista, verifiche};

    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        for ui_scale in [1.0, 1.5] {
            let settings = Settings { theme, ui_scale, ..Settings::default() };
            let mut h = Harness::builder().with_size(Vec2::new(1650., 962.)).build_ui_state(
                move |ui, state: &mut State| {
                    state.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false)).ui(ui);
                },
                None,
            );
            h.step();
            let app = h.state_mut().as_mut().unwrap();
            assert!(app.load(serde_json::from_str(EXAMPLES[0]).unwrap(), None, "opened", true));
            h.step();
            for panel in ciclista::PANELS.iter().chain(verifiche::PANELS) {
                h.state_mut().as_mut().unwrap().open_command(panel.cmd);
                for _ in 0..3 {
                    h.step();
                }
                let app = h.state().as_ref().unwrap();
                let layout = app.probe.layout.unwrap();
                assert_eq!(app.panel().unwrap().cmd, panel.cmd);
                assert!(layout.free_share() >= 0.55 - 1e-4);
                if let Some(rect) = layout.params {
                    assert!(layout.work.contains_rect(rect), "{}", panel.cmd);
                    assert!((247.9..=360.1).contains(&rect.width()), "{}: {rect:?}", panel.cmd);
                } else {
                    assert!(app.form().unwrap().window, "{}", panel.cmd);
                }
            }
        }
    }
}

#[test]
fn extreme_road_geometry_surfaces_advisories() {
    let mut h = Harness::builder().with_size(Vec2::new(1650., 962.)).build_ui_state(
        |ui, app: &mut State| {
            let settings = Settings { lang: Lang::En, ..Settings::default() };
            app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings, false)).ui(ui);
        },
        None,
    );
    h.step();
    let app = h.state_mut().as_mut().unwrap();
    app.new_from_starter("road");
    app.open_command("primary");
    for (key, value) in [("reach", "300"), ("stack", "400"), ("head_angle", "59.5"), ("seat_angle", "60")] {
        let index = PRIMARY.iter().position(|field| field.key == key).unwrap();
        app.panel_mut().unwrap().draft[index] = value.into();
    }
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let scene = &app.doc().drawing.scene;
    let trail = scene["metrics"]["trail_mm"].as_f64().unwrap();
    assert!((trail - 147.5).abs() < 0.1, "trail: {trail}");
    let drop = scene["metrics"]["bb_drop_mm"].as_f64().unwrap();
    assert!((drop + 26.0).abs() < 0.1, "BB drop: {drop}");
    let findings = scene["project_review"]["findings"].as_array().unwrap();
    for kind in ["negative_bb_drop", "unusual_trail"] {
        assert!(findings.iter().any(|f| f["kind"] == kind), "{kind}: {findings:?}");
    }
    let summary = format!("{} {}", findings.len(), app.lang().t("warnings"));
    h.run_steps(3);
    h.get_by_label(&summary).click();
    h.run_steps(3);
    let app = h.state().as_ref().unwrap();
    assert_eq!(app.panel().unwrap().cmd, "project_checks");
    assert_eq!(rows(app, "findings").iter().filter(|row| row[1] == app.lang().t("p4.advisory")).count(), 2);
    assert!(app.form().unwrap().notes.iter().any(|note| note == app.lang().t("p4.projectChecksScope")));
}

/// #242: finished-frame readings save with the measured revision, keep that
/// revision's design values after a design edit, undo, reopen from the saved
/// file and the archive, and reach the workshop CSV.
#[test]
fn finished_frame_readings_keep_their_revision_and_reach_the_workshop_export() {
    use bikecraft_egui::forms::{ispezione, officina};
    let mut app = app();
    let design = core(&app, "frame.workshop", json!({}))["inspection"]["design"].clone();
    let value = |id: &str| design.as_array().unwrap().iter().find(|r| r["id"] == id).unwrap()["value"].as_f64().unwrap();
    let measured_revision = ispezione::design_revision(&app.doc().document);
    let (head, left, right) = (value("head_angle"), value("rear_left"), value("rear_right"));
    assert_eq!(left, right);
    app.open_command("inspection");
    let trimmed = |v: f64| format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string();
    assert_eq!(rows(&app, "readings")[2][1], format!("{} mm", trimmed(value("reach"))));
    set(&mut app, "measured_on", "2026-12-10");
    set(&mut app, "m:head_angle", &format!("{}", head - 0.5));
    set(&mut app, "t:head_angle", "0.5");
    set(&mut app, "m:rear_left", &format!("{}", left - 0.4));
    set(&mut app, "m:rear_right", &format!("{}", right + 0.9));
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let saved = app.doc().document.clone();
    let record = &saved["frame"]["inspection"]["records"][0];
    assert_eq!(record["id"], "m1");
    assert_eq!(record["revision"], measured_revision.as_str());
    assert_eq!(ispezione::design_revision(&saved), measured_revision, "readings are not a design change");
    assert_eq!(record["readings"].as_array().unwrap().len(), 3);
    let table = rows(&app, "readings");
    let (pass, fail) = (app.lang().t("p4.pass").to_string(), app.lang().t("p4.fail").to_string());
    assert_eq!(table[0][3], "-0.5°");
    assert_eq!(table[0][5], pass, "the tolerance boundary is within");
    assert_eq!((table[6][3].as_str(), table[6][5].as_str()), ("-0.4 mm", pass.as_str()));
    assert_eq!((table[7][3].as_str(), table[7][5].as_str()), ("+0.9 mm", fail.as_str()));
    assert_eq!(table[2][2], "—");

    // Undo removes the record; redo brings it back.
    app.go_to(0);
    assert!(app.doc().document["frame"].get("inspection").is_none());
    app.go_to(1);
    assert_eq!(app.doc().document, saved);

    // The saved file and the archive reopen it unchanged, bound to the same
    // design revision. Canonical JSON writes 71.0 as 71, as files do.
    use bikecraft_host::json::canonical;
    let reopened = bikecraft_host::project::open(&bikecraft_host::project::save(&saved), app.engine.resources()).unwrap();
    assert_eq!(canonical(&reopened), canonical(&saved));
    assert_eq!(ispezione::design_revision(&reopened), measured_revision);
    let mut store = bikecraft_egui::store::Memory::default();
    let (row, _) = bikecraft_egui::archive::save(&mut store, &saved, "", "2026-12-10T00:00:00.000Z".into()).unwrap();
    assert_eq!(canonical(&bikecraft_egui::archive::get(&store, &row.revision).unwrap().1), canonical(&saved));

    // A design edit keeps the record's design values and marks it as earlier.
    let edited = app.engine.set_reading(&saved, &app.doc().drawing.scene, "reach", value("reach") + 5.).unwrap();
    app.commit(edited, "params", "reach");
    assert_ne!(ispezione::design_revision(&app.doc().document), measured_revision);
    assert_eq!(app.doc().document["frame"]["inspection"], saved["frame"]["inspection"]);
    app.open_command("inspection");
    let after = rows(&app, "readings");
    assert_eq!([&after[0], &after[6], &after[7]], [&table[0], &table[6], &table[7]]);
    assert_eq!(after[2][1], "—", "an earlier record has no design value for readings it lacks");
    let note = app.form().unwrap().notes[0].clone();
    assert!(note.contains(&measured_revision[..12]) && note.contains("earlier"), "{note}");
    assert!(!app.form().unwrap().field("m:reach").unwrap().enabled, "an earlier record cannot gain readings");
    let reach = core(&app, "frame.workshop", json!({}))["inspection"]["design"][2].clone();
    assert_eq!(reach["id"], "reach");
    // The direct-edit solver converges to its own tolerance (399.985 for 400 here).
    assert!((reach["value"].as_f64().unwrap() - value("reach") - 5.).abs() < 0.05, "{reach} vs {}", value("reach") + 5.);

    // Workshop export: the Inspection view lists the readings and downloads them as CSV.
    app.open_command("cut_list");
    app.form_select("view", "inspection".into());
    assert_eq!(rows(&app, "inspection.rows").len(), 3);
    let (name, bytes) = officina::export_bytes(&mut app, "download").unwrap().unwrap();
    assert_eq!(name, "frame-inspection.csv");
    let csv = String::from_utf8(bytes).unwrap();
    assert_eq!(csv.lines().count(), 4);
    assert!(csv.lines().nth(3).unwrap().contains(&format!("\"m1\",\"{measured_revision}\",\"2026-12-10\",\"rear_right\",\"mm\"")));
    assert!(csv.lines().nth(3).unwrap().ends_with("\"0.900000\",\"0.500000\",\"false\""));

    // Deleting the record is one more undoable step.
    app.open_command("inspection");
    run(&mut app, "remove");
    assert!(app.doc().document["frame"].get("inspection").is_none());
    assert_eq!(app.doc().history.current(), 2);
    assert!(app.apply_panel());
    assert_eq!(app.doc().history.current(), 3);
}

#[test]
fn inspection_rejects_a_record_without_readings() {
    let mut app = app();
    app.open_command("inspection");
    set(&mut app, "note", "Nothing measured");
    assert!(!app.apply_panel());
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(app.lang().t("inspection.empty")));
    set(&mut app, "m:reach", "abc");
    assert!(!app.apply_panel());
    assert_eq!(app.doc().history.steps().len(), 1);
}

/// Editing only the note keeps the stored readings: the fields show them rounded.
#[test]
fn inspection_keeps_untouched_readings_exact() {
    let mut app = app();
    app.open_command("inspection");
    set(&mut app, "m:reach", "380.155");
    set(&mut app, "t:reach", "0.125");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let reading = |app: &BikeCraftApp| app.doc().document["frame"]["inspection"]["records"][0]["readings"][0].clone();
    assert_eq!((reading(&app)["measured"].as_f64(), reading(&app)["tolerance"].as_f64()), (Some(380.155), Some(0.125)));
    app.open_command("inspection");
    set(&mut app, "note", "Typo fixed");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().document["frame"]["inspection"]["records"][0]["note"], "Typo fixed");
    assert_eq!((reading(&app)["measured"].as_f64(), reading(&app)["tolerance"].as_f64()), (Some(380.155), Some(0.125)));
}

#[test]
fn sc2_checks_diagrams_letters_ctas_and_calculated_mass_unit_conversion() {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::It, ..Settings::default() }, false);
    app.new_from_starter("road");

    // Disabled mass still attaches its Rule Zero diagram with zero orphaned field letters.
    app.open_command("mass");
    let f = app.form().unwrap();
    assert_eq!(f.diagram, Some("check_mass"));
    assert!(f.fields.iter().all(|field| field.letter.is_none()));

    // Enable and add the calculated load in one confirmation.
    let before_mass = app.doc().document.clone();
    run(&mut app, "enable");
    let f = app.form().unwrap();
    assert_eq!(f.fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABICDEFGHJKLM");
    set(&mut app, "label", "Cube");
    set(&mut app, "category", "cargo");
    set(&mut app, "basis", "calculated");
    set(&mut app, "quantity", "2");
    set(&mut app, "source", "Spec");
    set(&mut app, "qualified", "true");
    set(&mut app, "volume_mm3", "1000");
    set(&mut app, "volume_source", "CAD");
    set(&mut app, "material_name", "Water");
    set(&mut app, "material_source", "ISO");
    set(&mut app, "density_g_cm3", "1");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let report_load =
        app.doc().drawing.scene["mass_properties"]["loads"].as_array().unwrap().iter().find(|r| r["label"] == "Cube").unwrap();
    assert!((report_load["unit_mass_g"].as_f64().unwrap() - 1.0).abs() < 1e-6, "1000 mm^3 * 1 g/cm^3 / 1000 = 1 g");
    assert!((report_load["known_mass_g"].as_f64().unwrap() - 2.0).abs() < 1e-6, "qty 2 * 1 g = 2 g");
    let first_mass = app.doc().document.clone();
    // The following quantity change has its own confirmation.
    app.form_select("item", "load:load_1".into());
    set(&mut app, "quantity", "3");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), 3);
    let after_mass = app.doc().document.clone();
    app.go_to(0);
    assert_eq!(app.doc().document, before_mass);
    app.go_to(1);
    assert_eq!(app.doc().document, first_mass);
    app.go_to(2);
    assert_eq!(app.doc().document, after_mass);

    // Built-in component omits quantity (letter I) so zero orphaned mark exists.
    app.form_select("item", "component:frame".into());
    let comp_letters: String = app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect();
    assert!(!comp_letters.contains('I') && comp_letters == "ABCDEFGHJKLM", "{comp_letters}");

    // Tolerances shows all six letters. Clearing the confirmed tolerances is independently undoable.
    app.close_panel();
    app.open_command("tolerances");
    assert_eq!(app.form().unwrap().diagram, Some("check_tolerances"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDEF");
    let steps_before_tol = app.doc().history.steps().len();
    for (k, v) in [
        ("front_x", "1"),
        ("front_z", "1"),
        ("rear_x", "1"),
        ("rear_z", "1"),
        ("front_radius", "2"),
        ("rear_radius", "2"),
        ("source", "Jig"),
    ] {
        set(&mut app, k, v);
    }
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), steps_before_tol + 1);
    run(&mut app, "remove");
    assert_eq!(app.doc().history.steps().len(), steps_before_tol + 1);
    assert!(app.apply_panel());
    assert_eq!(app.doc().history.steps().len(), steps_before_tol + 2);

    // Steering on a bare frame offers the Configure drivetrain CTA. The angle is local to the analysis.
    app.close_panel();
    app.open_command("steering");
    let f = app.form().unwrap();
    assert_eq!(f.diagram, Some("check_steering-toe"));
    assert!(f.field("open_drivetrain").is_some(), "bare frame without drivetrain offers Configure drivetrain CTA");
    let before_steering = app.doc().document.clone();
    set(&mut app, "angle_deg", "15");
    app.form_action("open_drivetrain");
    assert_eq!(app.pending_cmd, Some(bikecraft_egui::app::DRIVE_CONFIG), "the analysis footer has an enabled Apply");
    app.answer_pending(Some(false));
    assert_eq!(app.panel().unwrap().cmd, bikecraft_egui::app::DRIVE_CONFIG);
    assert_eq!(app.doc().document, before_steering);

    // On a project with a drivetrain but no shoes, Steering offers Configure shoes CTA.
    let mut with_drive = BikeCraftApp::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false);
    let mut doc: Value = serde_json::from_str(EXAMPLES[1]).unwrap();
    if let Some(d) = doc.get_mut("drivetrain").and_then(Value::as_object_mut) {
        d.remove("pedal_fit");
    }
    assert!(with_drive.load(doc, None, "opened", true));
    with_drive.open_command("steering");
    assert!(with_drive.form().unwrap().field("open_shoes").is_some(), "drivetrain without shoes offers Configure shoes CTA");
    with_drive.form_action("open_shoes");
    assert_eq!(with_drive.panel().unwrap().cmd, "shoes");

    // Steering modes switch diagrams cleanly.
    app.open_command("steering");
    app.form_select("analysis", "front".into());
    assert_eq!(app.form().unwrap().diagram, Some("check_steering-front"));
    app.form_select("analysis", "mounted".into());
    assert_eq!(app.form().unwrap().diagram, Some("check_steering-mounted"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDEFG");

    // Lean: missing drivetrain shows CTA; clean click opens drive config; calculation error hides CTA.
    app.open_command("lean");
    assert_eq!(app.form().unwrap().diagram, Some("check_lean"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABC");
    assert!(app.form().unwrap().field("open_drivetrain").is_some());
    app.form_action("open_drivetrain");
    assert_eq!(app.panel().unwrap().cmd, bikecraft_egui::app::DRIVE_CONFIG);

    // Fork travel & domain diagrams + letters.
    app.open_command("fork_travel");
    assert_eq!(app.form().unwrap().diagram, Some("check_fork_travel"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABC");
    app.form_select("domain", "domain".into());
    assert_eq!(app.form().unwrap().diagram, Some("check_fork_domain"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDE");

    // UCI Feb (16 letters A..K + P..T) vs Oct (20 letters A..T).
    app.open_command("uci");
    assert_eq!(app.form().unwrap().diagram, Some("check_uci"));
    let feb: String = app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect();
    assert_eq!(feb, "ABCDEFGHIJKPQRST");
    app.form_select("profile", "uci-road-mass-2026-10-19".into());
    let oct: String = app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect();
    assert_eq!(oct, "ABCDEFGHIJKLMNOPQRST");

    // Each changed inspection Apply records an independently undoable reading.
    app.open_command("inspection");
    assert_eq!(app.form().unwrap().diagram, Some("check_inspection"));
    assert_eq!(app.form().unwrap().fields.iter().filter_map(|field| field.letter).collect::<String>(), "ABCDEFGH");
    let steps_before_insp = app.doc().history.steps().len();
    set(&mut app, "m:reach", "384");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let first = app.doc().document.clone();
    set(&mut app, "m:reach", "384.5");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), steps_before_insp + 2);
    app.go_to(steps_before_insp);
    assert_eq!(app.doc().document, first);
    app.go_to(steps_before_insp + 1);
    app.close_panel();
    app.open_command("inspection");
    set(&mut app, "m:stack", "554");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(app.doc().history.steps().len(), steps_before_insp + 3, "the reopened inspection adds one more confirmation");
}

#[test]
fn inspection_refuses_impossible_measurements_and_keeps_legacy_records() {
    // E4: an impossible angle or length is refused with a localized reason
    // beside its field; the document and history stay byte-identical. A true
    // out-of-tolerance result still records; a legacy record edited only in
    // its note keeps its old readings.
    let mut app = app();
    let before = app.doc().document.clone();
    app.open_command("inspection");

    // Impossible head angle: 9999999 degrees.
    set(&mut app, "m:head_angle", "9999999");
    assert!(!app.apply_panel(), "impossible angle refused");
    let err = app.panel().unwrap().error.clone().expect("error shown");
    assert!(!err.contains("9999999") || err.contains("180"), "reason names the rule, not the raw value: {err}");
    assert_eq!(bikecraft_host::project::save(&app.doc().document), bikecraft_host::project::save(&before), "document unchanged");
    assert_eq!(app.doc().history.steps().len(), 1, "no commit");

    // Impossible (negative) reach.
    set(&mut app, "m:head_angle", "");
    set(&mut app, "m:reach", "-5");
    assert!(!app.apply_panel(), "negative length refused");
    assert!(app.panel().unwrap().error.is_some(), "reason shown");
    assert_eq!(bikecraft_host::project::save(&app.doc().document), bikecraft_host::project::save(&before), "document unchanged");

    // A true out-of-tolerance result still records: head angle 10° off design.
    set(&mut app, "m:reach", "");
    set(&mut app, "m:head_angle", "80");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    // Assembly document: inspection lives under "frame".
    let frame = if app.doc().document.get("assembly_version").is_some() { &app.doc().document["frame"] } else { &app.doc().document };
    let records = &frame["inspection"]["records"];
    assert!(records.is_array() && !records.as_array().unwrap().is_empty(), "record saved");
    let measured = records[0]["readings"].as_array().unwrap().iter().find(|r| r["id"] == "head_angle").unwrap()["measured"].as_f64().unwrap();
    assert_eq!(measured, 80.0, "out-of-tolerance value recorded as measured");

    // A record from before the rule holds a value that would be refused today.
    let mut legacy = app.doc().document.clone();
    let root = if legacy.get("assembly_version").is_some() { &mut legacy["frame"] } else { &mut legacy };
    let reading = root["inspection"]["records"][0]["readings"].as_array_mut().unwrap().iter_mut().find(|r| r["id"] == "head_angle").unwrap();
    reading["measured"] = 999.0.into();
    let readings = root["inspection"]["records"][0]["readings"].clone();
    app.close_panel();
    assert!(app.load(legacy, None, "opened", true));
    app.open_command("inspection");
    set(&mut app, "note", "checked again");
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    let saved = &app.doc().document;
    let root = if saved.get("assembly_version").is_some() { &saved["frame"] } else { saved };
    assert_eq!(root["inspection"]["records"][0]["note"], "checked again");
    assert_eq!(root["inspection"]["records"][0]["readings"], readings, "the old readings are kept");
}

#[test]
fn inspection_refusal_messages_are_localized_in_all_six_languages() {
    // E4: the impossible-value reason is localized, never raw engine text.
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        let settings = Settings { lang, ..Settings::default() };
        let mut app = BikeCraftApp::new(&egui::Context::default(), settings, false);
        assert!(app.load(serde_json::from_str(EXAMPLES[0]).unwrap(), None, "opened", true));
        app.open_command("inspection");
        set(&mut app, "m:head_angle", "9999999");
        assert!(!app.apply_panel(), "{lang:?}: refused");
        let err = app.panel().unwrap().error.clone().expect("error");
        for raw in ["is out of bounds", "are out of bounds", "Invalid frame specification", "invalid type: null", "does not match the", "differs from the"] {
            assert!(!err.contains(raw), "{lang:?}: raw engine text in refusal: {err}");
        }
    }
}
