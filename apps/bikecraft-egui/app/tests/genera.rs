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
    assert!(app.doc().drawing.prims.len() > paths, "text must reach the canvas paths");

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
    assert!(matches!(rx.try_recv(), Ok(Msg::Action(bikecraft_egui::io::Action::PickPanelFile(IMPORT)))));
    app.tx = host;
    app.tx.send(Msg::Opened { purpose: Purpose::Panel(IMPORT), label: "logo.json".into(), path: None, bytes: bytes.to_vec() }).unwrap();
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
        ("colours", "base", "#f60", "Invalid color, part or number of decals"),
        ("decals", "decal-1:station_pct", "101", "Invalid decal identifier, tube, placement or color"),
        ("decals", "decal-1:text", "", "Text decals require one line of up to 40 characters"),
    ] {
        app.close_panel();
        app.open_command(cmd);
        if cmd == "decals" {
            app.form_action(TEXT);
        }
        set(&mut app, field, invalid);
        assert!(!app.apply_panel());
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
