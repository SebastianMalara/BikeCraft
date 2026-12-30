//! Studio appearance payloads, drawing and CAD propagation, and undo.

use bikecraft_egui::{
    app::BikeCraftApp,
    engine,
    i18n::Lang,
    io::{Msg, Purpose},
    settings::{Settings, ThemeMode},
};
use egui::Vec2;
use egui_kittest::Harness;
use serde_json::{json, Value};

const TEXT: &str = "appearance.addText";
const IMPORT: &str = "appearance.import";
const LOGO: &[u8] = br#"{"polygons":[[[-0.5,-0.5],[0.5,0],[0,0.5]]]}"#;

fn app() -> BikeCraftApp {
    let mut app = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
    app.open_sample();
    app
}

fn harness(size: Vec2, theme: ThemeMode, scale: f32, render: bool) -> Harness<'static, Option<BikeCraftApp>> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0);
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, state: &mut Option<BikeCraftApp>| {
            let app = state.get_or_insert_with(|| {
                let mut app =
                    BikeCraftApp::new(ui.ctx(), Settings { theme, lang: Lang::It, ui_scale: scale, ..Settings::default() }, false);
                app.open_sample();
                app
            });
            app.ui(ui);
        },
        None,
    );
    h.step();
    h
}

fn set(app: &mut BikeCraftApp, key: &str, value: &str) {
    let i = app.form().unwrap().fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("missing field {key}"));
    app.panel_mut().unwrap().draft[i] = value.to_owned();
}

fn studio_document(app: &BikeCraftApp, appearance: Value) -> Value {
    // frame-appearance.js submits colors and marks together, with an optional base.
    let response = bikecraft_core::execute(
        &json!({
            "contract_version": 1, "operation": "project.appearance",
            "payload": {"document": app.doc().document, "appearance": appearance},
        }),
        app.engine.resources(),
    );
    assert_eq!(response["ok"], true, "{}", response["errors"]);
    bikecraft_presentation::preview(&response["result"]["document"], "side", app.engine.resources()).unwrap()["document"].clone()
}

fn bytes(app: &BikeCraftApp) -> Vec<u8> {
    bikecraft_host::project::save(&app.doc().document)
}

fn apply_one(app: &mut BikeCraftApp, expected: Value) {
    let prior = bytes(app);
    let history = app.doc().history.steps().len();
    assert!(app.apply_panel(), "{:?}", app.panel().unwrap().error);
    assert_eq!(bytes(app), bikecraft_host::project::save(&expected));
    assert_eq!(app.doc().history.steps().len(), history + 1);
    assert!(!app.panel_pending());
    app.go_to(history - 1);
    assert_eq!(bytes(app), prior);
    assert!(!app.panel_pending());
    app.go_to(history);
    assert_eq!(app.doc().document, expected);
}

fn colour_of<'a>(result: &'a Value, key: &str, part: &str) -> &'a Value {
    let body = result["bodies"].as_array().unwrap().iter().find(|body| body[key] == part).unwrap();
    &body["color"]
}

#[test]
fn part_colours_use_studio_payload_and_reach_cad_plan_and_mesh() {
    let mut app = app();
    // C1/C2's Albarda fixture uses tubular stays and can produce both outputs.
    let tubular = serde_json::from_str(include_str!("../../../../examples/albarda-custom-m.json")).unwrap();
    assert!(app.load(tubular, None, "opened", true));
    let before = app.doc().document.clone();
    app.open_command("colours");
    set(&mut app, "base", "#275583");
    set(&mut app, "top_tube", "#D87530");
    set(&mut app, "fork", "#ffffff");
    let expected = studio_document(&app, json!({"base":"#275583","colors":{"top_tube":"#d87530","fork":"#ffffff"},"marks":[]}));
    apply_one(&mut app, expected);
    for (operation, key) in [("project.cad_plan", "name"), ("project.cad_mesh", "id")] {
        let unpainted = app.engine.query(operation, json!({"document":before})).unwrap();
        let painted = app.engine.query(operation, json!({"document":app.doc().document})).unwrap();
        for (part, color) in [("top_tube", "#d87530"), ("seat_tube", "#275583")] {
            assert_ne!(colour_of(&unpainted, key, part), color);
            assert_eq!(colour_of(&painted, key, part), color);
        }
    }

    set(&mut app, "base", "");
    set(&mut app, "top_tube", "");
    set(&mut app, "fork", "");
    let expected = studio_document(&app, json!({"colors":{},"marks":[]}));
    apply_one(&mut app, expected);
    assert!(engine::frame(&app.doc().document).get("appearance").is_none());
}

/// #211: blank colour fields say what they inherit (the theme's frame colour,
/// then the frame colour) and the base field shows the accepted format.
#[test]
fn colour_fields_show_the_format_and_the_inherited_colour() {
    let mut app = app();
    app.settings.lang = Lang::En;
    app.open_command("colours");
    let hint = |app: &BikeCraftApp, key: &str| app.form().unwrap().fields.iter().find(|f| f.key == key).unwrap().hint.clone();
    let [r, g, b, _] = app.tokens.model_materials()[0].to_array();
    let theme = format!("#{r:02x}{g:02x}{b:02x}");
    assert_eq!(hint(&app, "base").unwrap(), format!("Format: #RRGGBB. Blank: theme colour {theme}."));
    assert_eq!(hint(&app, "top_tube").unwrap(), format!("Blank: theme colour {theme}."));
    set(&mut app, "base", "#c0392b");
    assert!(app.apply_panel());
    assert_eq!(hint(&app, "base").unwrap(), "Format: #RRGGBB");
    assert_eq!(hint(&app, "top_tube").unwrap(), "Blank: frame colour #c0392b.");
    set(&mut app, "top_tube", "#112233");
    assert!(app.apply_panel());
    assert_eq!(hint(&app, "top_tube"), None);
}

#[test]
fn assembly_paint_edits_preserve_existing_artwork() {
    let mut app = app();
    let mut assembly: Value = serde_json::from_str(include_str!("../../../../examples/albarda-custom-assembly.json")).unwrap();
    let mark = json!({
        "id":"legacy-logo","tube":"seat_tube","station_pct":50.1234,"offset_mm":0.07,
        "size_mm":16.088,"rotation_deg":0.01,"color":"#121212",
        "art":{"kind":"vector","polygons":[[[-0.5,-0.5],[0.5,0],[0,0.5]]]}
    });
    assembly["frame"]["appearance"] = json!({"marks":[mark]});
    assert!(app.load(assembly, None, "opened", true));
    let stored_mark = app.doc().document["frame"]["appearance"]["marks"][0].clone();
    app.open_command("colours");
    set(&mut app, "down_tube", "#a32250");
    let expected = studio_document(&app, json!({"colors":{"down_tube":"#a32250"},"marks":[mark]}));
    apply_one(&mut app, expected);
    assert_eq!(app.doc().document["frame"]["appearance"]["marks"][0], stored_mark);
}

#[test]
fn text_decal_add_edit_and_remove_match_studio_and_redraw_the_artwork() {
    let mut app = app();
    app.open_command("decals");
    let before = bytes(&app);
    let paths = app.doc().drawing.prims.len();
    app.form_action(TEXT);
    assert!(app.panel_pending());
    assert_eq!(bytes(&app), before);
    assert_eq!(app.doc().history.steps().len(), 1);
    set(&mut app, "decal-1:text", "  Albarda <&>  ");
    set(&mut app, "decal-1:station_pct", "100");
    set(&mut app, "decal-1:offset_mm", "-60");
    set(&mut app, "decal-1:rotation_deg", "180");

    let mut mark = json!({
        "id":"decal-1","art":{"kind":"text","text":"  Albarda <&>  "},
        "tube":"down_tube","station_pct":100,"offset_mm":-60,"size_mm":20,
        "rotation_deg":180,"color":"#ffffff",
    });
    let expected = studio_document(&app, json!({"colors":{},"marks":[mark]}));
    apply_one(&mut app, expected);
    let preview = bikecraft_presentation::preview(&app.doc().document, "side", app.engine.resources()).unwrap();
    let svg = preview["svg"].as_str().unwrap();
    assert!(svg.contains(r#"data-artwork="decal-1" data-artwork-tube="down_tube""#));
    assert!(svg.contains("Albarda &lt;&amp;&gt;"));
    let form = app.form().unwrap();
    let preview = form.field("appearance.preview").expect("Aspetto preview");
    let bikecraft_egui::forms::Kind::Svg { svg, .. } = &preview.kind else {
        panic!("Appearance SVG");
    };
    let svg = bikecraft_egui::preview::themed_svg(svg, &app.tokens, false, true).unwrap();
    assert!(svg.contains("Albarda &lt;&amp;&gt;") && svg.contains("fill=\"#ffffff\""));
    assert_eq!(app.doc().drawing.prims.len(), paths, "Progetto keeps the technical drawing");

    set(&mut app, "decal-1:tube", "top_tube");
    set(&mut app, "decal-1:size_mm", "4");
    mark["tube"] = json!("top_tube");
    mark["size_mm"] = json!(4);
    let expected = studio_document(&app, json!({"colors":{},"marks":[mark]}));
    apply_one(&mut app, expected);

    set(&mut app, "decal-1:remove", "true");
    let expected = studio_document(&app, json!({"colors":{},"marks":[]}));
    apply_one(&mut app, expected);
    assert_eq!(app.doc().drawing.prims.len(), paths);
}

fn chosen(app: &mut BikeCraftApp, bytes: &[u8]) {
    // Capture the picker request instead of opening a system dialog.
    let (tx, rx) = std::sync::mpsc::channel();
    let host = std::mem::replace(&mut app.tx, tx);
    app.form_action(IMPORT);
    let Ok(Msg::Action(bikecraft_egui::io::Action::PickPanelFile(IMPORT, id))) = rx.try_recv() else {
        panic!("logo file picker did not start");
    };
    app.tx = host;
    app.tx.send(Msg::Opened { purpose: Purpose::Panel(IMPORT, id), label: "logo.json".into(), path: None, bytes: bytes.to_vec() }).unwrap();
}

#[test]
fn logo_picker_stages_normalized_vectors_and_reports_invalid_files() {
    let mut h = harness(Vec2::new(1650.0, 962.0), ThemeMode::Light, 1.0, false);
    let app = h.state_mut().as_mut().unwrap();
    app.open_command("decals");
    let before = bytes(app);

    chosen(app, br#"{"polygons":[[[0,0],[0,0],[0,0.501]]]}"#);
    h.step();
    let app = h.state_mut().as_mut().unwrap();
    assert_eq!(app.panel().unwrap().error.as_deref(), Some(app.lang().t("appearance.invalidLogo")));
    assert_eq!(bytes(app), before);
    assert_eq!(app.doc().history.steps().len(), 1);

    chosen(app, LOGO);
    h.step();
    let app = h.state_mut().as_mut().unwrap();
    assert!(app.panel_pending());
    assert_eq!(bytes(app), before);
    let expected = studio_document(
        app,
        json!({"colors":{},"marks":[{
            "id":"decal-1","tube":"head_tube","station_pct":50,"offset_mm":0,
            "size_mm":16,"rotation_deg":0,"color":"#ffffff",
            "art":{"kind":"vector","polygons":[[[-0.5,-0.5],[0.5,0],[0,0.5]]]}
        }]}),
    );
    apply_one(app, expected);
    let preview = bikecraft_presentation::preview(&app.doc().document, "side", app.engine.resources()).unwrap();
    assert!(preview["svg"].as_str().unwrap().contains(r#"<polygon points="-8.000,-8.000 8.000,0.000 0.000,8.000"/>"#));
}

#[test]
fn appearance_core_errors_stay_in_the_panel_and_leave_the_document_alone() {
    let mut app = app();
    let before = bytes(&app);
    for (cmd, field, invalid, error) in [
        ("colours", "base", "#f60", "appearance.badColour"),
        ("decals", "decal-1:station_pct", "101", "Invalid decal identifier, tube, placement or color"),
        ("decals", "decal-1:text", "", ""),
    ] {
        app.close_panel();
        app.open_command(cmd);
        if cmd == "decals" {
            app.form_action(TEXT);
        }
        set(&mut app, field, invalid);
        assert!(!app.apply_panel());
        // A placement outside its range is told with the box and its limits, never in the core's English.
        // The text rule is the form's own, in the panel's language.
        let label = app.form().unwrap().field(field).map(|f| f.label.clone()).unwrap_or_default();
        let station = app.lang().f("geometry.range.closed", &[("field", label.as_str()), ("min", "0%"), ("max", "100%")]);
        let error = match field {
            "decal-1:station_pct" => &station,
            "decal-1:text" => app.lang().t("refusal.decalText"),
            _ => app.lang().t(error),
        };
        assert_eq!(app.panel().unwrap().error.as_deref(), Some(error));
        assert_eq!(bytes(&app), before);
        assert_eq!(app.doc().history.steps().len(), 1);
    }
}

#[test]
fn appearance_panels_fit_at_both_scales_and_themes() {
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        for scale in [1.0, 1.5] {
            let mut h = harness(Vec2::new(1440.0, 900.0), theme, scale, false);
            let app = h.state_mut().as_mut().unwrap();
            app.open_command("decals");
            app.form_action(TEXT);
            assert!(app.apply_panel());
            for cmd in ["colours", "decals"] {
                h.state_mut().as_mut().unwrap().open_command(cmd);
                for _ in 0..3 {
                    h.step();
                }
                let app = h.state().as_ref().unwrap();
                let layout = app.probe.layout.unwrap();
                let params = layout.params.unwrap();
                assert!(layout.work.contains_rect(params), "{cmd} at {scale}");
                assert!(layout.free_share() >= 0.55 - 1e-4);
                assert!(params.width() <= 360.0);
                assert!(params.height() <= layout.work.height());
                if let Some(tree) = layout.tree {
                    assert!(!params.intersects(tree));
                }
            }
        }
    }
}

#[test]
fn appearance_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (name, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let mut h = harness(Vec2::new(1440.0, 900.0), theme, 1.0, true);
        let app = h.state_mut().as_mut().unwrap();
        app.open_command("colours");
        set(app, "base", "#275583");
        set(app, "top_tube", "#d87530");
        assert!(app.apply_panel());
        app.open_command("decals");
        app.form_action(TEXT);
        set(app, "decal-1:text", "Albarda");
        assert!(app.apply_panel());
        for cmd in ["colours", "decals"] {
            let app = h.state_mut().as_mut().unwrap();
            app.open_command(cmd);
            app.send(bikecraft_egui::io::Action::FitView);
            for _ in 0..3 {
                h.step();
            }
            h.render().expect("render").save(format!("{dir}/{cmd}-{name}.png")).unwrap();
        }
    }
}

// ----- Genera, Esporta 3D, Open in (P6 part two) ------------------------------------------

use bikecraft_egui::forms::genera::{self, Opener, Program, State};
use std::path::{Path, PathBuf};

fn example(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../examples/{name}.json"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn loaded(name: &str) -> BikeCraftApp {
    let mut app = app();
    assert!(app.load(example(name), None, "opened", true));
    app
}

fn core(app: &BikeCraftApp, operation: &str, payload: Value) -> Value {
    let response =
        bikecraft_core::execute(&json!({"contract_version": 1, "operation": operation, "payload": payload}), app.engine.resources());
    assert_eq!(response["ok"], true, "{operation}: {}", response["errors"]);
    response["result"].clone()
}

/// What Studio's viewer reads from an OBJ (`cad-preview.js: parseCadMesh`): one
/// object per body, its vertex count and bounding box.
fn parse_obj(text: &str) -> Vec<(String, usize, [f64; 6])> {
    let mut bodies: Vec<(String, usize, [f64; 6])> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("o ") {
            bodies.push((name.to_owned(), 0, [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN]));
        } else if let Some(v) = line.strip_prefix("v ") {
            // The OBJ prints f32 positions.
            let p: Vec<f64> = v.split(' ').map(|n| n.parse::<f32>().unwrap() as f64).collect();
            let body = bodies.last_mut().unwrap();
            body.1 += 1;
            for i in 0..3 {
                body.2[i] = body.2[i].min(p[i]);
                body.2[i + 3] = body.2[i + 3].max(p[i]);
            }
        } else if let Some(f) = line.strip_prefix("f ") {
            for corner in f.split(' ') {
                seen.insert(corner.split("//").next().unwrap().parse::<usize>().unwrap());
            }
        }
    }
    assert!(seen.iter().all(|&i| i >= 1 && i <= bodies.iter().map(|b| b.1).sum::<usize>()));
    bodies
}

fn step_without_header(step: &str) -> String {
    // The STEP header carries the write time.
    step.lines().filter(|line| !line.starts_with("FILE_NAME(")).collect::<Vec<_>>().join("\n")
}

fn assert_verified_cad_body(output: &genera::Output, name: &str) {
    assert!(output.mesh.bodies.iter().any(|body| body.id == name && !body.indices.is_empty()), "{name} mesh");
    let report = output.report.as_ref().unwrap();
    let body = report["bodies"].as_array().unwrap().iter().find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("{name} missing from STEP validation"));
    assert!(body["reopened_volume_mm3"].as_f64().unwrap() > 0.0, "{name} STEP solid");
    assert!(output.body_steps.iter().any(|(id, step)| id == name && step.contains("MANIFOLD_SOLID_BREP")), "{name} body STEP");
}

/// A program that only records the file it was asked to open.
fn fake_program(dir: &Path) -> PathBuf {
    let script = dir.join("fake-cad.sh");
    std::fs::write(&script, "#!/bin/sh\nprintf '%s' \"$1\" > \"$(dirname \"$0\")/opened.txt\"\n").unwrap();
    std::process::Command::new("chmod").arg("+x").arg(&script).status().unwrap();
    script
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bikecraft-p6-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn generate_matches_c3_solids_and_volumes_on_three_examples() {
    for name in ["albarda-custom-m", "advanced-tubing", "albarda-custom-assembly"] {
        let mut app = loaded(name);
        let before = bytes(&app);
        let steps = app.doc().history.steps().len();
        app.open_command("generate_step");
        assert_eq!(genera::state(&app), State::Idle);
        app.form_action("genera.generate");
        assert!(matches!(genera::state(&app), State::Running { .. }), "{name}");
        genera::wait(&app);
        let Some(built) = genera::built(&app) else { panic!("{name}: {:?}", genera::state(&app)) };
        assert_eq!(genera::state(&app), State::Complete { current: true, bodies: built.output.bodies.len() });
        let built = genera::built(&app).unwrap();

        // C3: the same operation and payload as project.cad_step, same solids and volumes.
        let direct = core(&app, "project.cad_step", json!({"document": app.doc().document}));
        let report = built.output.report.as_ref().unwrap();
        assert_eq!(report["solid_count"], direct["report"]["solid_count"], "{name}");
        assert_eq!(report["solid_count"].as_u64().unwrap() as usize, built.output.bodies.len());
        for (mine, theirs) in report["bodies"].as_array().unwrap().iter().zip(direct["report"]["bodies"].as_array().unwrap()) {
            assert_eq!(mine["name"], theirs["name"]);
            for key in ["volume_mm3", "reopened_volume_mm3", "expected_volume_mm3"] {
                assert_eq!(mine[key], theirs[key], "{name} {} {key}", mine["name"]);
            }
            let (v, e) = (mine["reopened_volume_mm3"].as_f64().unwrap(), mine["expected_volume_mm3"].as_f64().unwrap());
            assert!((v - e).abs() <= e * mine["volume_relative_tolerance"].as_f64().unwrap() + 1e-9, "{name}");
        }
        let file = genera::encode(&app, genera::DOWNLOAD_STEP).unwrap();
        assert_eq!(file.name, "frame.step");
        assert_eq!(step_without_header(std::str::from_utf8(&file.bytes).unwrap()), step_without_header(direct["step"].as_str().unwrap()));
        assert_eq!(std::str::from_utf8(&file.bytes).unwrap().matches("MANIFOLD_SOLID_BREP(").count(), built.output.bodies.len());

        // One STEP per body, each with one named solid.
        assert_eq!(built.output.body_steps.len(), built.output.bodies.len());
        let (body, step) = &built.output.body_steps[0];
        let single = core(&app, "project.cad_step", json!({"document": app.doc().document, "body_name": body}));
        assert_eq!(step_without_header(step), step_without_header(single["step"].as_str().unwrap()));
        assert_eq!(single["report"]["solid_count"], 1);

        // The preview mesh is C2's, and its OBJ reopens with the same bodies.
        let mesh: bikecraft_core::cad::PreviewMesh =
            serde_json::from_value(core(&app, "project.cad_mesh", json!({"document": app.doc().document}))).unwrap();
        assert_eq!(*built.output.mesh, mesh);
        let obj = genera::encode(&app, genera::DOWNLOAD_OBJ).unwrap();
        assert!(obj.name.starts_with("bikecraft-preview-") && obj.name.ends_with(".obj"));
        let mut expected = Vec::new();
        bikecraft_core::cad::write_obj(&mesh, &mut expected).unwrap();
        assert_eq!(obj.bytes, expected);
        let parsed = parse_obj(std::str::from_utf8(&obj.bytes).unwrap());
        assert_eq!(parsed.iter().map(|b| b.0.clone()).collect::<Vec<_>>(), built.output.bodies, "{name}");
        for ((_, _, bbox), body) in parsed.iter().zip(&mesh.bodies) {
            // The viewer's box comes from the vertices; within C2's 0.5 mm of the body's.
            for axis in 0..3 {
                let values = body.vertices.iter().map(|v| v[axis] as f64);
                let (lo, hi) = values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
                assert_eq!((bbox[axis], bbox[axis + 3]), (lo, hi), "{name} {}", body.id);
                assert!((lo - body.bbox_mm[0][axis]).abs() <= 0.5 && (hi - body.bbox_mm[1][axis]).abs() <= 0.5, "{name} {}", body.id);
            }
        }

        // A build and its exports never change the document or the history.
        assert_eq!(bytes(&app), before);
        assert_eq!(app.doc().history.steps().len(), steps);
        assert!(app.panel().unwrap().error.is_none());
    }
}

#[test]
fn single_bodies_reports_and_names_follow_studio() {
    let mut app = loaded("albarda-custom-m");
    app.open_command("export_bodies");
    let form = app.form().unwrap();
    let names: Vec<String> = match &form.field("genera.body").unwrap().kind {
        bikecraft_egui::forms::Kind::Choice(options) => options.iter().map(|(v, _)| v.clone()).collect(),
        other => panic!("{other:?}"),
    };
    assert!(names.contains(&"seat_tube".to_string()));
    // Before a build: the body mesh works, the body STEP waits for Generate.
    assert!(!form.field(genera::DOWNLOAD_BODY_STEP).unwrap().enabled);
    app.form_select("genera.body", "seat_tube".into());
    let obj = genera::encode(&app, genera::DOWNLOAD_BODY_OBJ).unwrap();
    assert_eq!(obj.name, "seat_tube.obj");
    assert_eq!(parse_obj(std::str::from_utf8(&obj.bytes).unwrap()).len(), 1);
    assert!(genera::encode(&app, genera::DOWNLOAD_BODY_STEP).is_err());

    app.form_action("genera.generate");
    genera::wait(&app);
    let form = app.form().unwrap();
    assert!(form.field(genera::DOWNLOAD_BODY_STEP).unwrap().enabled);
    let file = genera::encode(&app, genera::DOWNLOAD_BODY_STEP).unwrap();
    assert_eq!(file.name, "seat_tube.step");
    let text = String::from_utf8(file.bytes).unwrap();
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1);
    assert!(text.contains("MANIFOLD_SOLID_BREP('seat_tube',"));

    // build_jobs.py: re.sub(r'[^A-Za-z0-9._-]+', '-', body).strip('.-')[:100] + '.step'
    assert_eq!(genera::body_file_name("front wheel / rim", "step"), "front-wheel-rim.step");
    assert_eq!(genera::body_file_name("..-a--b ++c-.", "step"), "a--b-c.step");
    assert_eq!(genera::body_file_name("ünï", "step"), "n.step");
    assert_eq!(genera::body_file_name("ü", "step"), "body.step");
    assert_eq!(genera::body_file_name(&"x".repeat(150), "obj").len(), 104);

    // The validation report is C3's report, pretty printed.
    let report = genera::encode(&app, genera::DOWNLOAD_VALIDATION).unwrap();
    assert_eq!(report.name, "validation.json");
    let parsed: Value = serde_json::from_slice(&report.bytes).unwrap();
    let report = genera::built(&app).unwrap().output.report.clone().unwrap();
    assert_eq!(parsed, serde_json::from_str::<Value>(&bikecraft_host::json::pretty(&report)).unwrap());
    assert_eq!(parsed["solid_count"], 9);
}

/// The export bodies panel shows the preview's omission note as one visible
/// warning directly above the single-body OBJ download — for the default body,
/// for a bridge and for any other body (the note and the file header share the
/// mesh's model-wide meaning) — and none for a complete mesh. A built STEP that
/// omits the same thing adds no second warning; a stale build's different
/// omission still shows on its revision row.
#[test]
fn bodies_panel_shows_one_visible_warning_above_the_obj_download() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    let note = "Not in this model: Sliding dropout plates (left and right), Bridge brake holes and nut recesses.";
    let stale_note = "Not in this model: Sliding dropout plates (left and right).";
    let obj_button = "Download body mesh (OBJ)";
    let mut h = harness(Vec2::new(1650.0, 962.0), ThemeMode::Light, 1.0, false);
    let drilled = |app: &mut BikeCraftApp| {
        let mut frame = example("albarda-custom-m");
        frame["geometry"]["rear_triangle"] = example("mixte-rear-stay-study")["rear_triangle"].take();
        frame["geometry"]["rear_triangle"]["dropouts"]["mode"] = json!("slider");
        frame["geometry"]["rear_triangle"]["bridges"] = json!({
            "chain_bridge":{"axle_to_hole_face_xz_mm":310,"diameter_mm":14,"wall_mm":1,"brake_hole_diameter_mm":6}
        });
        assert!(app.load(frame, None, "opened", true));
        app.settings.lang = Lang::En;
        app.open_command("export_bodies");
    };
    let settle = |h: &mut Harness<'static, Option<BikeCraftApp>>| {
        for _ in 0..4 {
            h.step();
        }
    };
    // One visible warning, rendered above the OBJ button.
    let warning_above_button = |h: &Harness<'static, Option<BikeCraftApp>>, text: &str| {
        let warnings: Vec<_> = h.query_all_by_label(text).collect();
        assert_eq!(warnings.len(), 1, "expected exactly one visible warning {text:?}");
        let button = h.get_by_role_and_label(Role::Button, obj_button);
        assert!(warnings[0].rect().bottom() <= button.rect().top(),
            "warning {:?} not above the OBJ button {:?}", warnings[0].rect(), button.rect());
    };

    drilled(h.state_mut().as_mut().unwrap());
    settle(&mut h);
    // Default body: one warning above the button, and the file header agrees.
    warning_above_button(&h, note);
    {
        let app = h.state_mut().as_mut().unwrap();
        let mesh = genera::current_mesh(app).unwrap();
        assert_eq!(mesh.omitted, ["sliding_dropouts", "bridge_brake_holes"]);
        let file = genera::encode(app, genera::DOWNLOAD_BODY_OBJ).unwrap();
        let text = String::from_utf8(file.bytes).unwrap();
        assert!(text.contains("# Not included: sliding_dropouts, bridge_brake_holes"), "{text}");
    }
    // A bridge and any other body keep the same single model-wide warning.
    for body in ["rear_chain_bridge", "seat_tube"] {
        h.state_mut().as_mut().unwrap().form_select("genera.body", body.into());
        settle(&mut h);
        warning_above_button(&h, note);
    }
    // A complete mesh shows no warning.
    {
        let app = h.state_mut().as_mut().unwrap();
        assert!(app.load(example("albarda-custom-m"), None, "opened", true));
        app.open_command("export_bodies");
    }
    settle(&mut h);
    assert_eq!(h.query_all_by_label(note).count(), 0, "complete mesh must show no warning");
    h.get_by_role_and_label(Role::Button, obj_button);

    // The double case: a current build whose STEP report omits the same thing
    // adds no second warning — the revision row's hint is deduplicated away.
    drilled(h.state_mut().as_mut().unwrap());
    settle(&mut h);
    {
        let app = h.state_mut().as_mut().unwrap();
        app.form_action("genera.generate");
        genera::wait(app);
    }
    settle(&mut h);
    warning_above_button(&h, note);
    {
        let app = h.state_mut().as_mut().unwrap();
        let form = app.form().unwrap();
        assert!(form.field("genera.revisionRow").unwrap().hint.is_none(), "deduplicated revision hint");
    }
    // A stale build's different omission still shows, once, on its revision row.
    {
        let app = h.state_mut().as_mut().unwrap();
        app.commit(example("albarda-custom-m"), "edit", "");
        app.open_command("export_bodies");
    }
    settle(&mut h);
    assert_eq!(h.query_all_by_label(note).count(), 0, "the current mesh is complete now");
    assert_eq!(h.query_all_by_label(stale_note).count(), 1, "the stale STEP omission still shows");
}

#[test]
fn mass_report_and_bom_use_assembly_mass_properties_and_p4_writer() {
    for name in ["gravel-mass", "albarda-custom-m"] {
        let mut app = loaded(name);
        let before = bytes(&app);
        app.open_command("export_reports");
        let mass = genera::encode(&app, genera::DOWNLOAD_MASS).unwrap();
        assert_eq!(mass.name, "mass-report.json");
        let report: Value = serde_json::from_slice(&mass.bytes).unwrap();
        assert_eq!(report["schema_version"], 1);
        assert_eq!(report["engine_metadata"]["engine"]["id"], "rust-native");
        let scene = &app.doc().drawing.scene;
        let expected = if scene["mass_properties"].is_null() {
            // No mass data yet: assembly.mass_properties on a copy, then the preview.
            let attached = core(&app, "assembly.mass_properties", json!({"document": app.doc().document}));
            bikecraft_presentation::preview_in_language(&attached["document"], "side", app.engine.resources(), Some(&json!("it")), None)
                .unwrap()["mass_properties"]
                .clone()
        } else {
            scene["mass_properties"].clone()
        };
        // The file prints numbers as JavaScript does (2600, not 2600.0).
        let printed: Value = serde_json::from_str(&bikecraft_host::json::pretty(&expected)).unwrap();
        assert_eq!(report["mass_properties"], printed, "{name}");
        let bom = genera::encode(&app, genera::DOWNLOAD_BOM).unwrap();
        assert_eq!(bom.name, "BOM.csv");
        let evidence = report["catalog_evidence"].as_array().cloned().unwrap_or_default();
        let named = bikecraft_egui::forms::esporta::named_report(&app, &expected);
        assert_eq!(bom.bytes, bikecraft_egui::forms::esporta::mass_csv(&named, &evidence).into_bytes());
        if name == "gravel-mass" {
            // With mass data, the BOM is byte for byte P4's Studio massCsv export.
            assert_eq!(bom.bytes, bikecraft_egui::forms::esporta::encode(&app, "download_bom").unwrap().bytes);
        }
        assert_eq!(bytes(&app), before);
        assert_eq!(app.doc().history.steps().len(), 1);
    }
}

#[test]
fn cancel_stops_a_build_and_leaves_no_file() {
    let dir = scratch("cancel");
    let mut app = loaded("albarda-custom-m");
    let opener = Opener { program: Program::SolidCraft, path: fake_program(&dir), dir: dir.join("out") };
    app.open_command("open_solidcraft");
    genera::open_with(&mut app, opener).unwrap();
    assert!(matches!(genera::state(&app), State::Running { .. }));
    let form = app.form().unwrap();
    assert!(form.notes.iter().any(|n| n.contains("SolidCraft")), "{:?}", form.notes);
    app.form_action("genera.cancel");
    assert!(matches!(genera::state(&app), State::Running { cancelling: true, .. } | State::Cancelled));
    genera::wait(&app);
    assert_eq!(genera::state(&app), State::Cancelled);
    assert!(genera::built(&app).is_none());
    assert!(genera::encode(&app, genera::DOWNLOAD_STEP).is_err());
    assert!(!dir.join("out").exists(), "a cancelled build writes nothing");
    assert!(!dir.join("opened.txt").exists());
    assert!(genera::tree(&app)[0].rows.len() == 1 || genera::tree(&app)[0].rows.iter().all(|r| r.cmd != "export_step"));

    // Retry builds again and Open in then writes the STEP and hands it over.
    app.open_command("generate_step");
    let form = app.form().unwrap();
    assert_eq!(form.field("genera.generate").unwrap().label, app.lang().t("build.retry"));
    let opener = Opener { program: Program::SolidCraft, path: fake_program(&dir), dir: dir.join("out") };
    genera::open_with(&mut app, opener).unwrap();
    genera::wait(&app);
    assert!(matches!(genera::state(&app), State::Complete { current: true, .. }));
    let written: Vec<_> = std::fs::read_dir(dir.join("out")).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].extension().unwrap(), "step");
    let step = std::fs::read_to_string(&written[0]).unwrap();
    assert_eq!(step, genera::built(&app).unwrap().output.step.clone().unwrap());
    let marker = dir.join("opened.txt");
    let expected = written[0].display().to_string();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let observed = std::fs::read_to_string(&marker);
        if observed.as_deref().is_ok_and(|contents| contents == expected) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "launcher marker did not reach {expected:?}; last read: {observed:?}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edits_make_the_build_stale_and_step_errors_stay_in_the_panel() {
    let mut app = loaded("albarda-custom-m");
    app.open_command("export_step");
    let form = app.form().unwrap();
    assert!(!form.field(genera::DOWNLOAD_STEP).unwrap().enabled);
    assert!(form.field("genera.generate").is_some());
    app.form_action("genera.generate");
    genera::wait(&app);
    assert!(app.form().unwrap().field(genera::DOWNLOAD_STEP).unwrap().enabled);
    let current = app.lang().t("build.currentResults").to_owned();
    assert!(app.form().unwrap().notes.contains(&current));

    // An edit: the results stay, marked as from an earlier revision.
    app.open_command("colours");
    set(&mut app, "top_tube", "#d87530");
    assert!(app.apply_panel());
    app.open_command("export_step");
    assert_eq!(genera::state(&app), State::Complete { current: false, bodies: 9 });
    assert!(app.form().unwrap().notes.contains(&app.lang().t("build.staleResults").to_owned()));
    let tree = genera::tree(&app);
    assert_eq!(tree[0].rows[0].value, app.lang().t("genera.earlier"));

    // A front-cargo project whose steering pivots the CAD planner cannot build.
    let mut unsupported = example("albarda-custom-m");
    unsupported["geometry"]["front_cargo"] = json!({"family": "long_john", "variant": "diamond"});
    assert!(app.load(unsupported, None, "opened", true));
    let before = bytes(&app);
    app.open_command("generate_step");
    app.form_action("genera.generate");
    genera::wait(&app);
    let State::Failed(message) = genera::state(&app) else { panic!("{:?}", genera::state(&app)) };
    let refusal = app.engine.query("project.cad_plan", json!({"document": app.doc().document})).unwrap_err();
    assert_eq!(message, refusal);
    assert!(app.form().unwrap().notes.contains(&message));
    assert!(genera::built(&app).is_none());
    assert_eq!(bytes(&app), before);
    assert_eq!(app.doc().history.steps().len(), 1);

    let mut app = loaded("gravel-drivetrain");
    let before = bytes(&app);
    app.open_command("generate_step");
    app.form_action("genera.generate");
    genera::wait(&app);
    assert_eq!(genera::state(&app), State::Complete { current: true, bodies: 87 });
    let built = genera::built(&app).unwrap();
    assert!(built.output.mesh.omitted.is_empty());
    assert!(built.output.report.as_ref().unwrap()["omitted"].is_null());
    for id in ["seating_saddle", "drivetrain_chainring_0", "drivetrain_cog_0", "drivetrain_crank_left", "drivetrain_pedal_left"] {
        assert_verified_cad_body(&built.output, id);
    }
    assert_eq!(bytes(&app), before);
    assert_eq!(app.doc().history.steps().len(), 1);
}

#[test]
fn native_only_commands_and_the_web_mesh_export() {
    use bikecraft_egui::commands::{find, When};
    for id in ["generate_step", "open_solidcraft", "open_freecad", "export_step"] {
        assert_eq!(find(id).unwrap().when, When::Native, "{id}");
    }
    for id in ["export_mesh", "export_bodies", "export_reports"] {
        assert_eq!(find(id).unwrap().when, When::Document, "{id}");
    }
    // The mesh export needs no build (the web has none): straight from C2.
    let mut app = loaded("advanced-tubing");
    app.open_command("export_mesh");
    let form = app.form().unwrap();
    assert!(form.field(genera::DOWNLOAD_OBJ).unwrap().enabled);
    assert_eq!(genera::state(&app), State::Idle);
    let file = genera::encode(&app, genera::DOWNLOAD_OBJ).unwrap();
    assert!(!parse_obj(std::str::from_utf8(&file.bytes).unwrap()).is_empty());
    assert!(genera::tree(&app).is_empty(), "no Generated group before a build");
}

#[test]
fn open_in_finds_installed_programs_only() {
    for program in [Program::SolidCraft, Program::FreeCad] {
        let found = program.locate();
        let mut app = app();
        app.open_command(if program == Program::SolidCraft { "open_solidcraft" } else { "open_freecad" });
        let form = app.form().unwrap();
        let key = if program == Program::SolidCraft { "genera.open.solidcraft" } else { "genera.open.freecad" };
        let missing = app.lang().f("genera.openIn.missing", &[("program", program.name())]);
        assert_eq!(form.field(key).unwrap().enabled, found.is_some());
        assert_eq!(form.notes.contains(&missing), found.is_none());
        if found.is_none() {
            app.form_action(key);
            assert_eq!(app.panel().unwrap().error.as_deref(), Some(missing.as_str()));
        }
    }
}

#[test]
fn generate_panels_fit_at_both_scales_and_themes() {
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        for scale in [1.0, 1.5] {
            let mut h = harness(Vec2::new(1440.0, 900.0), theme, scale, false);
            let app = h.state_mut().as_mut().unwrap();
            assert!(app.load(example("albarda-custom-m"), None, "opened", true));
            app.workspace = 2;
            app.open_command("generate_step");
            app.form_action("genera.generate");
            genera::wait(app);
            for cmd in ["generate_step", "open_solidcraft", "open_freecad", "export_step", "export_bodies", "export_mesh", "export_reports"]
            {
                h.state_mut().as_mut().unwrap().open_command(cmd);
                for _ in 0..3 {
                    h.step();
                }
                let app = h.state().as_ref().unwrap();
                let layout = app.probe.layout.unwrap();
                let params = layout.params.unwrap();
                assert!(layout.work.contains_rect(params), "{cmd} at {scale}");
                assert!(layout.free_share() >= 0.55 - 1e-4, "{cmd} at {scale}");
                assert!(params.width() <= 360.0);
                if let Some(tree) = layout.tree {
                    assert!(!params.intersects(tree));
                }
            }
        }
    }
}

#[test]
fn generate_screenshots() {
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (name, theme) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        let mut h = harness(Vec2::new(1440.0, 900.0), theme, 1.0, true);
        let app = h.state_mut().as_mut().unwrap();
        assert!(app.load(example("albarda-custom-m"), None, "opened", true));
        app.workspace = 2;
        app.open_command("generate_step");
        app.form_action("genera.generate");
        // While it runs.
        for _ in 0..3 {
            h.step();
        }
        h.render().expect("render").save(format!("{dir}/generate_running-{name}.png")).unwrap();
        genera::wait(h.state().as_ref().unwrap());
        for cmd in ["generate_step", "open_solidcraft", "open_freecad", "export_step", "export_bodies", "export_mesh", "export_reports"] {
            h.state_mut().as_mut().unwrap().open_command(cmd);
            for _ in 0..3 {
                h.step();
            }
            h.render().expect("render").save(format!("{dir}/{cmd}-{name}.png")).unwrap();
        }
    }
}

#[test]
fn a_finished_build_survives_more_edits_than_the_history_keeps() {
    // Ponytail audit #254: builds were keyed by the first history step, which the
    // 200-step history drops, so a finished build vanished after 200 edits.
    let mut app = loaded("albarda-custom-m");
    app.open_command("export_step");
    app.form_action("genera.generate");
    genera::wait(&app);
    assert!(matches!(genera::state(&app), State::Complete { current: true, .. }));
    let mut document = app.doc().history.document().clone();
    for i in 0..205 {
        document["geometry"]["name"] = json!(format!("edit {i}"));
        assert!(app.doc_mut().history.commit(document.clone(), "edit", ""));
    }
    assert!(matches!(genera::state(&app), State::Complete { current: false, .. }), "{:?}", genera::state(&app));
    assert!(genera::built(&app).is_some());
}

#[test]
fn partial_step_warns_about_the_built_revision_even_after_an_edit() {
    let mut app = app();
    let mut frame = example("albarda-custom-m");
    frame["geometry"]["rear_triangle"] = example("mixte-rear-stay-study")["rear_triangle"].take();
    frame["geometry"]["rear_triangle"]["dropouts"]["mode"] = json!("slider");
    frame["geometry"]["rear_triangle"]["bridges"] = json!({
        "chain_bridge":{"axle_to_hole_face_xz_mm":310,"diameter_mm":14,"wall_mm":1,"brake_hole_diameter_mm":6}
    });
    frame["geometry"]["seat_sleeve_lower"] = json!({"length_mm":40,"wall_mm":1.5,"setback_mm":8,"radial_gap_mm":0.2});
    assert!(app.load(frame, None, "opened", true));
    app.settings.lang = Lang::En;
    app.open_command("export_step");
    app.form_action("genera.generate");
    genera::wait(&app);
    let built = genera::built(&app).unwrap();
    assert_verified_cad_body(&built.output, "seat_sleeve_lower");
    assert_verified_cad_body(&built.output, "rear_chain_bridge");
    assert_eq!(built.output.mesh.omitted, ["sliding_dropouts", "bridge_brake_holes"]);
    assert_eq!(built.output.report.as_ref().unwrap()["omitted"], json!(["sliding_dropouts"]));
    assert!(built.output.body_steps.iter().all(|(_, step)| step.contains("Omitted: sliding_dropouts")));
    let file = genera::encode(&app, genera::DOWNLOAD_STEP).unwrap();
    assert!(String::from_utf8(file.bytes).unwrap().contains("Partial model. Omitted: sliding_dropouts"));
    app.open_command("export_mesh");
    assert!(app.form().unwrap().notes.contains(&"Not in this model: Sliding dropout plates (left and right), Bridge brake holes and nut recesses.".into()));
    app.commit(example("albarda-custom-m"), "edit", "");
    assert!(genera::current_mesh(&app).unwrap().omitted.is_empty());
    app.open_command("export_step");
    let form = app.form().unwrap();
    assert_eq!(
        form.field("genera.revisionRow").unwrap().hint.as_deref(),
        Some("Not in this model: Sliding dropout plates (left and right)."),
    );
    assert!(!form.field(genera::DOWNLOAD_STEP).unwrap().enabled);
    assert!(genera::encode(&app, genera::DOWNLOAD_STEP).is_err());
}

/// #265: one Cope tube ends switch, off by default, in the View panel and every
/// 3D export panel. It re-meshes the view, marks a build stale, and a new build
/// cuts the top and down tubes in STEP; off again, both are plain.
#[test]
fn cope_tube_ends_switch_drives_the_view_and_the_exports() {
    use bikecraft_egui::model3d;
    let mut app = loaded("albarda-custom-m");
    for cmd in ["orbit", "generate_step", "export_step", "export_bodies", "export_mesh"] {
        app.open_command(cmd);
        let form = app.form().unwrap();
        let field = form.field(genera::COPE).unwrap_or_else(|| panic!("{cmd}: no switch"));
        assert_eq!(field.value, "false", "{cmd}");
    }
    let view_span = |app: &mut BikeCraftApp| {
        model3d::load(app);
        let model = app.doc().model.model.as_ref().unwrap();
        let top = model.bodies.iter().find(|b| b.id == "top_tube").unwrap();
        top.max[0] - top.min[0]
    };
    let export_span = |app: &BikeCraftApp| {
        let mesh = genera::current_mesh(app).unwrap();
        let top = mesh.bodies.iter().find(|b| b.id == "top_tube").unwrap();
        top.bbox_mm[1][0] - top.bbox_mm[0][0]
    };
    let volumes = |app: &mut BikeCraftApp| {
        app.open_command("generate_step");
        app.form_action("genera.generate");
        genera::wait(app);
        let built = genera::built(app).unwrap();
        let report = built.output.report.as_ref().unwrap();
        ["top_tube", "down_tube"].map(|name| {
            let body = report["bodies"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap();
            body["reopened_volume_mm3"].as_f64().unwrap()
        })
    };
    let (plain_view, plain_export) = (view_span(&mut app), export_span(&app));
    let plain = volumes(&mut app);

    app.open_command("orbit");
    assert_eq!(app.panel().unwrap().cmd, "orbit");
    app.form_instant(genera::COPE, "true");
    assert!(!app.panel_pending());
    assert!(genera::cope(&app));
    assert_eq!(genera::state(&app), State::Complete { current: false, bodies: 9 });
    for key in [genera::DOWNLOAD_STEP, genera::DOWNLOAD_BODY_STEP] {
        assert!(genera::encode(&app, key).is_err(), "stale {key}");
    }
    let coped_view = view_span(&mut app);
    assert!(coped_view < plain_view - 1., "{coped_view} vs {plain_view}");
    assert!((f64::from(coped_view) - export_span(&app)).abs() < 1e-3, "the view and the OBJ disagree");
    let coped = volumes(&mut app);
    for (c, p) in coped.iter().zip(plain) {
        assert!(*c < p - 100., "{c} vs {p}");
    }

    // Off again, from an export panel: the view and the exports are plain.
    app.open_command("export_mesh");
    assert_eq!(app.panel().unwrap().cmd, "export_mesh");
    assert_eq!(app.form().unwrap().field(genera::COPE).unwrap().value, "true");
    app.form_instant(genera::COPE, "false");
    assert_eq!(genera::state(&app), State::Complete { current: false, bodies: 9 });
    assert_eq!(view_span(&mut app), plain_view);
    assert_eq!(export_span(&app), plain_export);
    assert_eq!(volumes(&mut app), plain);
    assert_eq!(app.doc().history.steps().len(), 1, "the switch is not an edit");
}
