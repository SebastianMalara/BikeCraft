//! Check reports on real projects and undo/redo of the mass editors.

use bikecraft_egui::app::{BikeCraftApp, PRIMARY};
use bikecraft_egui::commands::{self, Env};
use bikecraft_egui::forms::Kind;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::{Settings, ThemeMode};
use egui::Vec2;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::{json, Value};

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
    assert!(app.panel().unwrap().error.as_deref().is_some_and(|e| e.contains("angle_deg")));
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
