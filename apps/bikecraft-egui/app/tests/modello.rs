//! U4 P5: the 3D view (`model3d.rs`) and 3D › Vista's panels (`forms/modello.rs`),
//! against Studio's CAD preview (`cad-preview.js`, `cad-section.js`).
//!
//! The mesh fixture `fixtures/mesh/albarda-custom-m.obj` is the core's
//! `project.cad_mesh` for `examples/albarda-custom-m.json` written with
//! `cad::write_obj`; `albarda-custom-m.studio.json` is what Studio's own code
//! reads from it (`studio-golden.mjs`). `BIKECRAFT_UPDATE_FIXTURES=1` rewrites the
//! OBJ when the core's mesh changes; then run the script again.

use std::path::PathBuf;

use bikecraft_egui::app::{BikeCraftApp, Screen};
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::io::Action;
use bikecraft_egui::model3d::{self, Model, Overlay, Pick, View, mesh};
use bikecraft_egui::settings::{Settings, ThemeMode};
use bikecraft_ui_kit::panels;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Vec2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::Value;

type State = Option<BikeCraftApp>;

const EXAMPLE: &str = "albarda-custom-m";

fn harness(size: Vec2, settings: Settings, render: bool) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    let builder = if render { builder.wgpu() } else { builder };
    builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
            app.ui(ui);
        },
        None,
    )
}

fn settings(theme: ThemeMode, scale: f32) -> Settings {
    Settings { lang: Lang::En, theme, ui_scale: scale, ..Settings::default() }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().unwrap()
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mesh")
}

fn example(name: &str) -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../../examples/{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn golden() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixtures().join(format!("{EXAMPLE}.studio.json"))).unwrap()).unwrap()
}

/// Open `name` in a new tab, in the 3D workspace, no panel.
fn open_3d(h: &mut Harness<'static, State>, name: &str) {
    open_document(h, example(name));
}

fn open_document(h: &mut Harness<'static, State>, document: Value) {
    h.step();
    let a = app(h);
    assert!(a.load(document, None, "example", true));
    a.screen = Screen::Work;
    a.workspace = 2;
    a.close_panel();
    settle(h);
}

fn model(a: &BikeCraftApp) -> std::sync::Arc<Model> {
    a.doc().model.model.clone().unwrap_or_else(|| panic!("no mesh: {:?}", a.doc().model.error))
}

fn work(a: &BikeCraftApp) -> Rect {
    a.probe.canvas.unwrap()
}

/// `workspace.rs`'s Fit area: the uncovered area above the view bar's band.
fn fit_area(a: &BikeCraftApp) -> Rect {
    let mut r = a.probe.layout.unwrap().drawing_area();
    r.max.y -= 34.0;
    r
}

fn view(a: &BikeCraftApp) -> View {
    View::new(&a.doc().model.camera.unwrap(), work(a))
}

fn click(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(h);
}

fn drag(h: &mut Harness<'static, State>, from: Pos2, by: Vec2, button: PointerButton, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerMoved(from));
    h.step();
    h.event(Event::PointerButton { pos: from, button, pressed: true, modifiers });
    h.step();
    for k in 1..=4 {
        h.event(Event::PointerMoved(from + by * (k as f32 / 4.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: from + by, button, pressed: false, modifiers });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    settle(h);
}

fn wheel(h: &mut Harness<'static, State>, at: Pos2, dy: f32) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    settle(h);
}

fn form_text(a: &BikeCraftApp) -> String {
    let f = a.form().expect("form panel");
    let mut out: Vec<String> = f.fields.iter().map(|f| format!("{} {}", f.label, f.value)).collect();
    out.extend(f.notes.iter().cloned());
    out.join("\n")
}

// ----- fixture and Studio parity ---------------------------------------------------------------

/// The OBJ fixture is the engine's mesh for the example as the app holds it.
#[test]
fn the_fixture_is_the_engines_mesh() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let a = app(&mut h);
    let result = a.engine.query("project.cad_mesh", serde_json::json!({"document": a.doc().document})).unwrap();
    let preview: bikecraft_core::cad::PreviewMesh = serde_json::from_value(result).unwrap();
    let mut obj = Vec::new();
    bikecraft_core::cad::write_obj(&preview, &mut obj).unwrap();
    let path = fixtures().join(format!("{EXAMPLE}.obj"));
    if std::env::var_os("BIKECRAFT_UPDATE_FIXTURES").is_some() {
        std::fs::write(&path, &obj).unwrap();
    }
    let fixture = std::fs::read(&path).unwrap();
    assert!(
        fixture == obj,
        "the core's mesh changed: rerun with BIKECRAFT_UPDATE_FIXTURES=1, then studio-golden.mjs with the historical assets"
    );
    // The canvas shows the same bodies, in plan order, with their triangles.
    let m = model(a);
    assert_eq!(m.bodies.len(), preview.bodies.len());
    for (b, p) in m.bodies.iter().zip(&preview.bodies) {
        assert_eq!(b.id, p.id);
        assert_eq!(b.count, p.indices.len());
    }
}

/// Acceptance: the fixture draws with the same body count and bounding box as
/// Studio's viewer reports (`parseCadMesh`), and the canvas shows that box.
#[test]
fn the_fixture_has_studios_bodies_box_and_extremes() {
    let g = golden();
    let src = std::fs::read_to_string(fixtures().join(format!("{EXAMPLE}.obj"))).unwrap();
    let m = Model::parse_obj(&src).unwrap();
    let names: Vec<&str> = g["bodies"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect();
    let ours: Vec<&str> = m.bodies.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ours, names, "body count and order");
    assert_eq!(m.triangles() as u64, g["triangles"].as_u64().unwrap());
    let arr3 = |v: &Value| -> [f64; 3] { [0, 1, 2].map(|i| v[i].as_f64().unwrap()) };
    assert_eq!(m.first, arr3(&g["first"]));
    assert_eq!(m.last, arr3(&g["last"]));
    let ext = |v: &Value| -> Vec<[f32; 3]> { v.as_array().unwrap().iter().map(|p| arr3(p).map(|x| x as f32)).collect() };
    assert_eq!(m.extrema.to_vec(), ext(&g["extrema"]));
    for (b, gb) in m.bodies.iter().zip(g["bodies"].as_array().unwrap()) {
        assert_eq!(b.extrema.to_vec(), ext(&gb["extrema"]), "{}", b.id);
    }
    // The engine's mesh on the canvas: the same bodies and box (single-precision
    // vertices against the OBJ's decimals) and a fitted, visible frame.
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let a = app(&mut h);
    let e = model(a);
    assert_eq!(e.bodies.len(), names.len());
    for i in 0..3 {
        assert!((e.first[i] - m.first[i]).abs() < 1e-3 && (e.last[i] - m.last[i]).abs() < 1e-3, "box axis {i}");
    }
    assert_eq!(e.extrema, m.extrema, "the OBJ keeps single-precision vertices exactly");
    let shown = a.probe.sheet.unwrap();
    let area = fit_area(a);
    assert!(area.expand(0.5).contains_rect(shown), "fitted {shown:?} inside {area:?}");
    assert!(shown.width() > area.width() * 0.5 || shown.height() > area.height() * 0.5, "fills the area");
}

/// Acceptance: the section outline equals `sectionSegments` on the fixture for
/// three planes, and the engine's mesh gives the same segments.
#[test]
fn the_section_outline_equals_studios_on_three_planes() {
    let g = golden();
    let src = std::fs::read_to_string(fixtures().join(format!("{EXAMPLE}.obj"))).unwrap();
    let m = Model::parse_obj(&src).unwrap();
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let e = model(app(&mut h));
    for s in g["sections"].as_array().unwrap() {
        let axis = s["axis"].as_u64().unwrap() as usize;
        let position = s["position"].as_f64().unwrap();
        let ours = m.section(axis, position, |_| true);
        let floats: Vec<f32> = ours.iter().flatten().copied().collect();
        assert_eq!(floats.len() as u64, s["floats"].as_u64().unwrap(), "axis {axis} at {position}");
        assert!(!floats.is_empty(), "the plane cuts the frame");
        assert_eq!(format!("{:016x}", mesh::fnv64(floats.iter().copied())), s["fnv64"].as_str().unwrap(), "axis {axis} at {position}");
        assert_eq!(e.section(axis, position, |_| true), ours, "engine mesh, axis {axis}");
    }
}

/// Studio's measurement for three pairs of extremes, through the Measure panel.
#[test]
fn the_measure_panel_gives_studios_extremes_and_distance() {
    let g = golden();
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    for pair in g["measurements"].as_array().unwrap() {
        let a = app(&mut h);
        a.open_command("measure3d");
        for side in ["a", "b"] {
            a.form_instant(&format!("{side}_body"), pair[side]["body"].as_str().unwrap());
            a.form_instant(&format!("{side}_which"), &pair[side]["vertex"].to_string());
        }
        settle(&mut h);
        let a = app(&mut h);
        let m = model(a);
        let (pa, pb) = a.doc().model.measure.points(&m);
        let f = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap() as f32);
        assert_eq!(pa.unwrap(), f(&pair["pa"]));
        assert_eq!(pb.unwrap(), f(&pair["pb"]));
        let (d, dist) = model3d::distance(pa.unwrap(), pb.unwrap());
        for i in 0..3 {
            assert_eq!(d[i], pair["differences"][i].as_f64().unwrap());
        }
        assert!((dist - pair["distance"].as_f64().unwrap()).abs() < 1e-9);
        let text = form_text(a);
        let want = a.lang().f("cadPreview.measure.distance", &[("distance", &a.lang().number(dist, 2))]);
        assert!(text.contains(&want), "{want} in\n{text}");
    }
}

/// Acceptance: a measurement between two known vertices equals their distance.
/// Each click lands on a vertex's projected position (the nearest vertex of the
/// whole mesh in Y, seen from each side); the picked vertices are those.
#[test]
fn a_measurement_between_two_picked_vertices_equals_their_distance() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let mut picked = Vec::new();
    for (view_id, extreme) in [("right", 2usize), ("left", 3usize)] {
        let a = app(&mut h);
        a.open_command("orbit");
        a.form_instant("view", view_id);
        a.open_command("measure3d");
        settle(&mut h);
        let a = app(&mut h);
        let m = model(a);
        let v = view(a);
        let target = m.extrema[extreme];
        let at = v.project(target).0;
        // The vertex the canvas picks there: on screen at the click, and a real vertex.
        let (_, vertex) = model3d::pick(&m, &a.doc().model, &v, at).expect("something under the pointer");
        assert!(v.project(vertex).0.distance(at) < 0.5, "{view_id}: picked {vertex:?} for {target:?}");
        assert!(m.vertices.iter().any(|p| [p[0], p[1], p[2]] == vertex));
        click(&mut h, at);
        picked.push(vertex);
    }
    let a = app(&mut h);
    let st = &a.doc().model;
    assert!(matches!(st.measure.a, Some(Pick::Vertex { .. })) && matches!(st.measure.b, Some(Pick::Vertex { .. })));
    let (pa, pb) = st.measure.points(&model(a));
    assert_eq!((pa.unwrap(), pb.unwrap()), (picked[0], picked[1]));
    let want = ((0..3).map(|i| (f64::from(picked[1][i]) - f64::from(picked[0][i])).powi(2)).sum::<f64>()).sqrt();
    let (_, dist) = model3d::distance(pa.unwrap(), pb.unwrap());
    assert!((dist - want).abs() < 1e-9);
    assert!(form_text(a).contains(&a.lang().number(dist, 2)));
    // Esc in the canvas clears the measurement and leaves its card available.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().model.measure, model3d::Measure::default());
    assert_eq!(a.panel().map(|p| p.cmd), Some("measure3d"));
}

/// #216: a quick tap whose key-down and key-up reach the same frame still
/// clears the measured points, as the Measure panel says.
#[test]
fn a_quick_escape_tap_clears_the_measurement() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let a = app(&mut h);
    a.open_command("measure3d");
    a.doc_mut().model.measure.a = Some(Pick::Extreme { body: None, which: 0 });
    settle(&mut h);
    assert!(app(&mut h).doc().model.measure.a.is_some());
    // Both into one frame's input: `Harness::event` would run one frame per event.
    for pressed in [true, false] {
        let key = Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        h.input_mut().events.push(key);
    }
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().model.measure, model3d::Measure::default());
    assert_eq!(a.panel().map(|p| p.cmd), Some("measure3d"));
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(app(&mut h).panel().is_none());
}

fn body_rows(a: &BikeCraftApp) -> Vec<(String, String)> {
    let groups = bikecraft_egui::forms::output_tree_groups(a, bikecraft_egui::commands::Env::Model);
    groups[0].rows.iter().map(|r| (r.label.clone(), r.value.clone())).collect()
}

/// #205: native draws the attachments. When the target leaves them out, the
/// Bodies group and View panel still list them.
#[test]
fn attached_geometry_keeps_the_preview_and_names_what_it_leaves_out() {
    let mut document = example("gravel-mass");
    document["cargo"] = serde_json::json!({"frame_bag": {"width_mm": 64, "gap_mm": 12}});
    let mut native = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_document(&mut native, document.clone());
    let a = app(&mut native);
    let m = model(a);
    assert!(m.omitted.is_empty());
    for id in ["seating_saddle", "seating_seatpost_body", "drivetrain_chainring_0", "drivetrain_pedal_left", "cargo_frame_bag"] {
        assert!(m.bodies.iter().any(|body| body.id == id && body.count >= 3), "{id}");
    }
    assert_eq!(body_rows(a).len(), m.bodies.len());

    bikecraft_core::cad::with_modelled_sections(&[], || {
        let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
        open_document(&mut h, document);
        let a = app(&mut h);
        let m = model(a);
        assert_eq!(m.omitted, ["seating", "drivetrain", "cargo"]);
        for prefix in ["top_tube", "front_wheel_", "rear_wheel_", "front_end_fork"] {
            assert!(m.bodies.iter().any(|b| b.id.starts_with(prefix)), "{prefix}");
        }
        let rows = body_rows(a);
        assert_eq!(rows.len(), m.bodies.len() + 3);
        assert_eq!(
            rows[m.bodies.len()..],
            [("Seating", "not shown"), ("Drivetrain", "not shown"), ("Cargo", "not shown")].map(|(l, v)| (l.to_string(), v.to_string()))
        );
        a.open_command("orbit");
        settle(&mut h);
        let text = form_text(app(&mut h));
        assert!(text.contains("Not shown in the 3D preview or the OBJ file: Seating, Drivetrain, Cargo."), "{text}");

        let st = &mut app(&mut h).doc_mut().model;
        st.model = None;
        st.error = Some("CAD planning requires tubular chainstays".into());
        assert_eq!(body_rows(app(&mut h)), [("3D preview unavailable".to_string(), String::new())]);
    });
}

/// #231: frame features are bodies of the preview, not a left-out section;
/// the cable route the model only marks is listed with its reason, and each
/// cut hole has an outline on its tube.
#[test]
fn frame_features_are_bodies_and_marked_items_are_listed() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    h.step();
    let document: Value = serde_json::from_str(include_str!("../../../../tests/fixtures/cad_features/feature-frame.json")).unwrap();
    let a = app(&mut h);
    assert!(a.load(document, None, "example", true));
    a.screen = Screen::Work;
    a.workspace = 2;
    a.close_panel();
    settle(&mut h);
    let a = app(&mut h);
    let m = model(a);
    assert!(m.omitted.is_empty(), "{:?}", m.omitted);
    for id in ["feature_bottle_boss_1", "feature_guide-bolt_boss_1", "feature_stop_1_stop", "envelope_bottle_cage_1"] {
        assert!(m.bodies.iter().any(|b| b.id == id), "{id}");
    }
    let rows = body_rows(a);
    assert_eq!(rows.last().unwrap(), &("Cable route · rear-brake".to_string(), "housing not modelled".to_string()));
    // Two bosses and the shell bolt as circles, three ports as openings.
    assert_eq!(bikecraft_egui::forms::features::outlines(a).len(), 6);
}

// ----- navigation --------------------------------------------------------------------------------

/// Acceptance: orbit, pan and zoom never move the 2D views; switching 2D/3D keeps
/// each view. None of it is an undo step or changes the document.
#[test]
fn orbit_pan_and_zoom_leave_the_2d_views_and_the_document_alone() {
    let mut h = harness(vec2(1650.0, 962.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    // Fit both 2D views once: Progetto, then Disegno.
    for ws in [0, 1] {
        app(&mut h).workspace = ws;
        settle(&mut h);
    }
    let a = app(&mut h);
    let views = a.doc().views;
    assert!(views.iter().all(Option::is_some));
    let doc = a.doc().document.clone();
    let steps = a.doc().history.steps().len();
    // Progetto's 2D/3D switch shows the same 3D view.
    a.workspace = 0;
    a.view3d = true;
    settle(&mut h);
    let a = app(&mut h);
    let centre = fit_area(a).center();
    let cam0 = a.doc().model.camera.unwrap();
    drag(&mut h, centre, vec2(120.0, 40.0), PointerButton::Primary, Modifiers::NONE);
    let cam1 = app(&mut h).doc().model.camera.unwrap();
    assert!((cam1.yaw - cam0.yaw - 120.0 * model3d::ORBIT_RATE).abs() < 1e-4, "orbit at Studio's rate");
    assert!((cam1.pitch - cam0.pitch - 40.0 * model3d::ORBIT_RATE).abs() < 1e-4);
    drag(&mut h, centre, vec2(-60.0, 25.0), PointerButton::Middle, Modifiers::NONE);
    let cam2 = app(&mut h).doc().model.camera.unwrap();
    assert!((cam2.offset - cam1.offset - vec2(-60.0, 25.0)).length() < 1e-3, "middle-button pan");
    drag(&mut h, centre, vec2(30.0, 0.0), PointerButton::Primary, Modifiers::SHIFT);
    assert!((app(&mut h).doc().model.camera.unwrap().offset - cam2.offset - vec2(30.0, 0.0)).length() < 1e-3, "Shift + drag pans");
    // The wheel zooms around the pointer: the pivot's distance to it scales.
    let a = app(&mut h);
    let before = a.doc().model.camera.unwrap();
    let pivot = work(a).center() + before.offset;
    let at = centre + vec2(80.0, -30.0);
    wheel(&mut h, at, 1.0);
    let a = app(&mut h);
    let after = a.doc().model.camera.unwrap();
    assert!(after.ppm > before.ppm);
    let k = after.ppm / before.ppm;
    let pivot_after = work(a).center() + after.offset;
    assert!(((pivot_after - at) - (pivot - at) * k).length() < 1e-2, "zoom keeps the point under the pointer");
    assert_eq!(a.doc().views, views, "the 2D views never move");
    // Back to 2D: Progetto's view as it was; back to 3D: the camera as it was.
    a.view3d = false;
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().views, views);
    a.view3d = true;
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().model.camera.unwrap(), after);
    a.workspace = 2;
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().model.camera.unwrap(), after, "the 3D workspace shares the tab's camera");
    assert_eq!(a.doc().history.steps().len(), steps);
    assert_eq!(a.doc().document, doc);
}

/// Fit view (⌘0 or the canvas's own button) refits the 3D view after it moved;
/// the compass turns the view to an axis.
#[test]
fn fit_view_and_the_compass() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Dark, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let fitted = app(&mut h).doc().model.camera.unwrap();
    // Leave a 2D view fitted so the app's Fit view has something to reset.
    app(&mut h).workspace = 0;
    settle(&mut h);
    app(&mut h).workspace = 2;
    settle(&mut h);
    let centre = fit_area(app(&mut h)).center();
    wheel(&mut h, centre + vec2(100.0, 0.0), 3.0);
    drag(&mut h, centre, vec2(80.0, 0.0), PointerButton::Middle, Modifiers::NONE);
    assert_ne!(app(&mut h).doc().model.camera.unwrap().offset, fitted.offset);
    let ctx = h.ctx.clone();
    app(&mut h).run(Action::FitView, &ctx);
    settle(&mut h);
    let a = app(&mut h);
    let cam = a.doc().model.camera.unwrap();
    assert!((cam.ppm - fitted.ppm).abs() < 1e-4 && (cam.offset - fitted.offset).length() < 1e-3, "{cam:?} vs {fitted:?}");
    // The canvas's own Fit button too.
    wheel(&mut h, centre, 2.0);
    let fit = app(&mut h).lang().t("fit_view");
    h.get_by_label(fit).click();
    settle(&mut h);
    let cam = app(&mut h).doc().model.camera.unwrap();
    assert!((cam.ppm - fitted.ppm).abs() < 1e-4);
    // The compass: Z looks from above.
    let label = app(&mut h).lang().f("m3d_look_along", &[("axis", "Z")]);
    h.get_by_label(&label).click();
    settle(&mut h);
    let a = app(&mut h);
    let cam = a.doc().model.camera.unwrap();
    assert!((cam.pitch - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    assert_eq!(a.doc().model.standard_view(), Some("top"));
}

// ----- panels and tree -----------------------------------------------------------------------------

/// The Bodies group lists every body; a row opens the View panel on it, which
/// selects and frames it; hiding it from the panel says so in the tree. No step.
#[test]
fn the_bodies_tree_selects_frames_and_hides() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let a = app(&mut h);
    let m = model(a);
    let groups = bikecraft_egui::forms::output_tree_groups(a, bikecraft_egui::commands::Env::Model);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].rows.len(), m.bodies.len());
    let steps = a.doc().history.steps().len();
    let fitted = a.doc().model.camera.unwrap();
    let pick = m.bodies.iter().position(|b| b.id.contains("top_tube")).unwrap_or(1);
    let label = groups[0].rows[pick].label.clone();
    h.get_by_label(&format!("{label} ")).click();
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().cmd, "orbit");
    let id = m.bodies[pick].id.clone();
    assert_eq!(a.doc().model.selected.as_deref(), Some(id.as_str()));
    let cam = a.doc().model.camera.unwrap();
    assert_eq!(cam.target, m.bodies[pick].center(), "framed on the body");
    assert!(cam.ppm > fitted.ppm, "closer than the whole bike");
    // Hide it: the tree says so; Show all brings it back.
    a.form_instant("visible", "false");
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.doc().model.hidden.contains(&id));
    let groups = bikecraft_egui::forms::output_tree_groups(a, bikecraft_egui::commands::Env::Model);
    assert_eq!(groups[0].rows[pick].value, a.lang().t("m3d_hidden"));
    a.form_action("show_all");
    assert!(a.doc().model.hidden.is_empty());
    assert_eq!(a.doc().history.steps().len(), steps);
}

/// The Section panel: Studio's start (Z through the middle), axis changes re-centre,
/// a typed position is clamped to the model; the canvas slider and outline follow.
#[test]
fn the_section_panel_and_slider() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    open_3d(&mut h, EXAMPLE);
    let a = app(&mut h);
    let doc = a.doc().document.clone();
    a.open_command("section");
    a.form_instant("on", "true");
    settle(&mut h);
    let a = app(&mut h);
    let m = model(a);
    let s = a.doc().model.section;
    assert!(s.on && s.axis == 2);
    assert_eq!(s.position, ((m.first[2] + m.last[2]) / 2.0) as f32);
    assert!(!a.doc_mut().model.outline().unwrap().is_empty());
    a.form_instant("axis", "0");
    let s = a.doc().model.section;
    assert_eq!(s.position, ((m.first[0] + m.last[0]) / 2.0) as f32);
    // Type a position beyond the model: Apply clamps it on the next frame.
    let i = a.form().unwrap().fields.iter().position(|f| f.key == "position").unwrap();
    a.panel_mut().unwrap().draft[i] = "99999".into();
    assert!(a.apply_panel());
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.doc().model.section.position, m.last[0] as f32);
    a.form_instant("reversed", "true");
    let (n, w) = a.doc().model.section.plane().unwrap();
    assert_eq!((n, w), ([-1.0, 0.0, 0.0], -(m.last[0] as f32)));
    settle(&mut h);
    // The slider in the canvas is there and labelled.
    let label = app(&mut h).lang().t("cadPreview.section.title");
    let _ = h.get_by_label(label);
    let a = app(&mut h);
    a.form_instant("on", "false");
    assert!(a.doc_mut().model.outline().is_none());
    assert_eq!(a.doc().document, doc);
    assert_eq!(a.doc().history.steps().len(), 1);
}

/// Core errors (a project the CAD planner refuses) show on the canvas and in the
/// panels, and change nothing.
#[test]
fn core_errors_show_and_change_nothing() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    let mut document = example(EXAMPLE);
    document["geometry"]["front_cargo"] = serde_json::json!({"family": "long_john", "variant": "diamond"});
    open_document(&mut h, document);
    let a = app(&mut h);
    let err = "Front cargo CAD requires modeled steering linkage pivots";
    assert_eq!(a.doc().model.error.as_deref(), Some(err));
    assert!(a.doc().model.model.is_none());
    let doc = a.doc().document.clone();
    h.get_by_label(err);
    for cmd in ["orbit", "section", "measure3d"] {
        let a = app(&mut h);
        a.open_command(cmd);
        settle(&mut h);
        let a = app(&mut h);
        assert!(a.form().unwrap().notes.iter().any(|n| n == err), "{cmd} shows the core refusal");
        assert_eq!(a.doc().document, doc);
        assert_eq!(a.doc().history.steps().len(), 1);
    }
    assert_eq!(body_rows(app(&mut h)), [("3D preview unavailable".to_string(), String::new())], "Bodies says so");
}

#[test]
fn drilled_bridge_preview_keeps_the_body_and_names_the_missing_cut() {
    let mut h = harness(vec2(1440.0, 900.0), settings(ThemeMode::Light, 1.0), false);
    let mut document = example("mixte-mounted-assembly-study");
    document["frame"]["geometry"]["rear_triangle"]["bridges"] = serde_json::json!({
        "chain_bridge":{"axle_to_hole_face_xz_mm":310,"diameter_mm":14,"wall_mm":1,"brake_hole_diameter_mm":6}
    });
    open_document(&mut h, document);
    let a = app(&mut h);
    let m = model(a);
    assert!(a.doc().model.error.is_none());
    assert_eq!(m.omitted, ["bridge_brake_holes"]);
    assert!(m.bodies.iter().any(|b| b.id == "rear_chain_bridge" && b.count >= 3));
    let label = "Bridge brake holes and nut recesses";
    assert_eq!(body_rows(a).last(), Some(&(label.to_owned(), "not shown".into())));
    let doc = a.doc().document.clone();
    let note = "Not in this model: Bridge brake holes and nut recesses.";
    h.get_by_label(note);
    h.get_by_label("Open Rear triangle").click();
    settle(&mut h);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("rear_triangle"));
    app(&mut h).open_command("orbit");
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.form().unwrap().notes.iter().any(|n| n == note));
    assert_eq!(a.doc().document, doc);
    assert_eq!(a.doc().history.steps().len(), 1);
}

// ----- §3.7 and screenshots ----------------------------------------------------------------------

const SIZES: &[(f32, f32)] = &[(1280.0, 800.0), (1440.0, 900.0), (1650.0, 962.0), (1920.0, 1080.0), (1024.0, 768.0), (1366.0, 1024.0)];

/// §3.7 with the 3D view at the six sizes, 100 and 150 %, with each P5 panel:
/// the compass, the view controls and the section slider stay on the uncovered
/// canvas, clear of the panels and of each other; Fit view keeps the bike there.
#[test]
fn the_3d_view_keeps_the_layout_rules_at_six_sizes() {
    for &(w, hgt) in SIZES {
        for scale in [1.0, 1.5] {
            for panel in [None, Some("orbit"), Some("section"), Some("measure3d")] {
                let label = format!("{w}x{hgt} @{scale} {panel:?}");
                let mut h = harness(vec2(w, hgt), settings(ThemeMode::Light, scale), false);
                open_3d(&mut h, EXAMPLE);
                let a = app(&mut h);
                if let Some(cmd) = panel {
                    a.open_command(cmd);
                    if cmd == "section" {
                        a.form_instant("on", "true");
                    }
                }
                a.doc_mut().model.request_fit();
                settle(&mut h);
                let a = app(&mut h);
                let layout = a.probe.layout.unwrap();
                let area = fit_area(a);
                let canvas = work(a);
                let o = Overlay::layout(area, a.doc().model.section.on);
                let mut covered = layout.panels();
                if let Some(vb) = a.probe.view_bar {
                    covered.push(vb);
                }
                let rects = o.rects();
                for (i, r) in rects.iter().enumerate() {
                    assert!(area.contains_rect(*r), "{label}: control {i} {r:?} outside {area:?}");
                    assert!(canvas.contains_rect(*r));
                    for p in &covered {
                        assert!(!p.intersects(*r), "{label}: panel {p:?} covers control {i} {r:?}");
                    }
                    for (j, q) in rects.iter().enumerate().skip(i + 1) {
                        assert!(!q.intersects(*r), "{label}: controls {i} and {j} overlap");
                    }
                }
                let bike = a.probe.sheet.unwrap();
                assert!(area.expand(0.5).contains_rect(bike), "{label}: fitted bike {bike:?} outside {area:?}");
                if let Some(c) = o.compass {
                    assert!(!bike.intersects(c), "{label}: the bike under the compass");
                }
                if w >= 1280.0 && scale == 1.0 {
                    assert!(o.compass.is_some() && o.controls.is_some(), "{label}: compass and controls shown");
                }
                for p in layout.panels() {
                    assert!(!p.intersects(bike), "{label}: panel over the fitted bike");
                }
                let rule = canvas.width() * panels::MIN_FREE_SHARE;
                assert!(layout.free.width() + 0.5 >= rule, "{label}: uncovered {} < {rule}", layout.free.width());
            }
        }
    }
}

/// U4 acceptance screenshots with the tree and section panel open after Fit.
#[test]
fn ergonomics_screenshots() {
    let Some(dir) = std::env::var_os("BIKECRAFT_SHOTS") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        for &(width, height) in SIZES {
            let mut h = harness(vec2(width, height), settings(theme, 1.0), true);
            open_3d(&mut h, EXAMPLE);
            let a = app(&mut h);
            a.open_command("section");
            a.doc_mut().model.request_fit();
            settle(&mut h);
            h.render().unwrap().save(dir.join(format!("model-ergonomics-{width}x{height}-{name}.png"))).unwrap();
            if (width, height) == (1920.0, 1080.0) {
                let a = app(&mut h);
                let before = a.doc().model.camera;
                let mut prefs = a.prefs();
                prefs.tree_width = panels::TREE.max;
                prefs.params_width = panels::PARAMS.max;
                a.set_prefs(prefs);
                settle(&mut h);
                assert_eq!(app(&mut h).doc().model.camera, before);
                h.render().unwrap().save(dir.join(format!("model-wide-panels-{name}.png"))).unwrap();
            }
        }
    }
}

/// Screenshots for the report (`BIKECRAFT_SHOTS=<dir>`): every P5 panel at
/// 1440 × 900, light and dark, plus Progetto's 2D/3D switch and the core's refusal.
#[test]
fn screenshots() {
    let Some(dir) = std::env::var_os("BIKECRAFT_SHOTS") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, name) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        let shot = |h: &mut Harness<'static, State>, what: &str| {
            let img = h.render().expect("render");
            img.save(dir.join(format!("p5-{what}-1440x900-{name}.png"))).unwrap();
        };
        let mut h = harness(vec2(1440.0, 900.0), settings(theme, 1.0), true);
        open_3d(&mut h, "albarda-custom-assembly");
        shot(&mut h, "3d-workspace");
        let a = app(&mut h);
        let m = model(a);
        a.open_command("orbit");
        let id = m.bodies.iter().find(|b| b.id.contains("down_tube")).map_or(m.bodies[0].id.clone(), |b| b.id.clone());
        a.form_select("body", id);
        settle(&mut h);
        shot(&mut h, "view-panel-body");
        let a = app(&mut h);
        a.form_select("body", String::new());
        a.form_instant("view", "iso");
        a.open_command("section");
        a.form_instant("on", "true");
        a.form_instant("axis", "1");
        let c = (m.first[1] + m.last[1]) / 2.0;
        a.doc_mut().model.set_position(c as f32 + 20.0);
        a.doc_mut().model.request_fit();
        settle(&mut h);
        shot(&mut h, "section-panel");
        let a = app(&mut h);
        a.form_instant("on", "false");
        a.open_command("measure3d");
        a.form_instant("a_body", "");
        a.form_instant("a_which", "0");
        a.form_instant("b_body", "");
        a.form_instant("b_which", "1");
        settle(&mut h);
        shot(&mut h, "measure-panel");
        let a = app(&mut h);
        a.close_panel();
        a.workspace = 0;
        a.view3d = true;
        settle(&mut h);
        shot(&mut h, "progetto-3d-switch");
        let mut h = harness(vec2(1440.0, 900.0), settings(theme, 1.0), true);
        open_3d(&mut h, "albarda-m");
        shot(&mut h, "core-refusal");
    }
}

#[test]
fn partial_frame_banner_tracks_edits_in_a_narrow_view() {
    let mut h = harness(vec2(390.0, 844.0), Settings { lang: Lang::It, ..Settings::default() }, false);
    let mut document = example(EXAMPLE);
    let g = &mut document["geometry"];
    g["rear_triangle"] = example("mixte-rear-stay-study")["rear_triangle"].take();
    g["rear_triangle"]["dropouts"]["mode"] = serde_json::json!("slider");
    g["seat_sleeve"] = serde_json::json!({"length_mm":60,"wall_mm":1.5,"setback_mm":8,"radial_gap_mm":0.2});
    open_document(&mut h, document);
    let m = model(app(&mut h));
    assert_eq!(m.omitted, ["sliding_dropouts"]);
    assert!(m.bodies.iter().any(|b| b.id == "seat_sleeve" && b.count >= 3));
    assert!(m.bodies.iter().all(|b| !b.id.starts_with("rear_dropout_")));
    let note = "Esclusi dal modello: Piastre dei forcellini scorrevoli (sinistra e destra).";
    h.get_by_label(note);
    let panel = bikecraft_egui::commands::find("rear_triangle").unwrap().label(Lang::It);
    h.get_by_label(&Lang::It.f("cad.open", &[("panel", panel)])).click();
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().cmd, "rear_triangle");
    assert_eq!(app(&mut h).workspace, 2);
    app(&mut h).close_panel();
    settle(&mut h);
    app(&mut h).commit(example(EXAMPLE), "edit", "");
    settle(&mut h);
    assert!(model(app(&mut h)).omitted.is_empty());
    assert!(model(app(&mut h)).bodies.iter().all(|b| b.id != "seat_sleeve"));
    assert!(h.query_by_label(note).is_none());
}

#[test]
fn mounted_preview_body_labels_use_each_language() {
    use bikecraft_egui::{forms::modello::body_label, i18n::Lang};

    let ids = [
        "front_wheel_tire",
        "front_wheel_rim",
        "front_wheel_hub",
        "rear_wheel_tire",
        "rear_wheel_rim",
        "rear_wheel_hub",
        "front_end_fork_steerer",
        "front_end_fork_crown",
        "front_end_fork_blade_left",
        "front_end_fork_blade_right",
        "front_end_headset_lower",
        "front_end_headset_upper",
        "front_end_spacers",
        "front_end_stem_steerer_clamp",
        "front_end_stem_extension",
        "front_end_stem_bar_clamp",
        "front_end_handlebar_left",
        "front_end_handlebar_right",
    ];
    for lang in [Lang::It, Lang::En, Lang::De, Lang::Es, Lang::Fr, Lang::Pt] {
        for id in ids {
            let key = format!("m3d.body.{id}");
            assert!(lang.has(&key), "{lang:?}: {id}");
            assert_eq!(body_label(lang, &Default::default(), &Default::default(), &Default::default(), id), lang.t(&key));
            assert_eq!(body_label(lang, &Default::default(), &Default::default(), &Default::default(), &format!("{id}#2")), lang.t(&key));
            if id.contains("_handlebar_") {
                assert_eq!(body_label(lang, &Default::default(), &Default::default(), &Default::default(), &format!("{id}_03")), format!("{} · 03", lang.t(&key)));
            }
        }
    }
}
