//! U2b drawing checks on the real app frame, headless: Studio's standard readings
//! on the uncovered canvas, scrubbing a reading, clicking one to edit it in the
//! panel, dragging a node, selecting a tube, and the tree's eye toggles. Every
//! gesture is one undo step.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::engine::Engine;
use bikecraft_egui::settings::Settings;
use egui::{Event, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;

type State = Option<BikeCraftApp>;

fn harness(size: Vec2) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), Settings::default(), false));
            app.ui(ui);
        },
        None,
    )
}

fn settle(h: &mut Harness<'static, State>) {
    for _ in 0..4 {
        h.step();
    }
}

fn app<'a>(h: &'a mut Harness<'static, State>) -> &'a mut BikeCraftApp {
    h.state_mut().as_mut().expect("app")
}

fn with_project() -> Harness<'static, State> {
    let mut h = harness(Vec2::new(1366.0, 768.0));
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

fn drag(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    h.event(Event::PointerMoved(a));
    h.step();
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 6.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(h);
}

fn click(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(h);
}

fn reading(h: &mut Harness<'static, State>, id: &str) -> egui::Rect {
    app(h).probe.readings.iter().find(|(r, _)| *r == id).unwrap_or_else(|| panic!("{id} not placed")).1
}

fn steps(h: &mut Harness<'static, State>) -> Vec<(String, String)> {
    app(h).doc().history.steps().iter().map(|s| (s.kind.clone(), s.detail.clone())).collect()
}

#[test]
fn the_sample_shows_every_reading_off_the_bb_drop_legacy() {
    let mut h = with_project();
    let a = app(&mut h);
    assert_eq!(a.probe.readings.len(), 16, "unplaced {:?}", a.probe.unplaced);
    // The readings replace the core's own BB-drop dimension (Studio does the same).
    assert!(a.raster.key.5, "legacy dimension hidden");
    a.settings.readings = false;
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.probe.readings.is_empty() && !a.raster.key.5);
    a.settings.readings = true;
    a.toggle_reading("stack");
    settle(&mut h);
    let a = app(&mut h);
    assert_eq!(a.probe.readings.len(), 15);
    assert!(a.probe.readings.iter().all(|(id, _)| *id != "stack"));
    assert_eq!(a.settings.hidden_readings, ["stack"], "remembered in the settings");
}

#[test]
fn scrubbing_a_reading_is_one_undo_step() {
    let mut h = with_project();
    let before = app(&mut h).reading_value("stack").unwrap();
    let scale = app(&mut h).doc().views[0].unwrap().scale;
    let r = reading(&mut h, "stack");
    drag(&mut h, r.center(), r.center() + egui::vec2(20.0, 0.0));
    let after = app(&mut h).reading_value("stack").unwrap();
    let expected = before + ((20.0 / scale) as f64 * 2.0).round() / 2.0;
    assert!((after - expected).abs() < 0.01, "stack {before} -> {after}, expected {expected}");
    let s = steps(&mut h);
    assert_eq!(s.len(), 2, "{s:?}");
    assert_eq!(s[1].0, "dimension");
    assert!(s[1].1.starts_with("Stack "), "{s:?}");
    assert!(app(&mut h).drag.is_none());
    app(&mut h).go_to(0);
    settle(&mut h);
    assert!((app(&mut h).reading_value("stack").unwrap() - before).abs() < 1e-9);
    // Past what the solver can reach (stack ~ +80 mm here) the last valid value
    // stays and the user is told once.
    let r = reading(&mut h, "stack");
    drag(&mut h, r.center(), r.center() + egui::vec2(200.0, 0.0));
    let a = app(&mut h);
    let limited = a.reading_value("stack").unwrap();
    assert!(limited > before + 20.0 && limited < before + 200.0 / scale as f64, "{limited}");
    assert!(a.toasts.iter().any(|t| t.text == a.lang().t("dim_limited")));
    assert_eq!(a.doc().history.steps().len(), 2, "still one step for the gesture");
}

#[test]
fn clicking_a_reading_opens_its_field() {
    let mut h = with_project();
    // A primary dimension opens the lettered panel on its field.
    let r = reading(&mut h, "reach");
    click(&mut h, r.center());
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("primary"));
    app(&mut h).close_panel();
    settle(&mut h);
    // Any other reading opens a one-field panel; Apply edits it and adds a step.
    let r = reading(&mut h, "head_length");
    click(&mut h, r.center());
    let a = app(&mut h);
    let p = a.panel().expect("panel");
    assert_eq!((p.cmd, p.target), ("dimension", Some("head_length")));
    assert_eq!(p.draft, ["155.0"]);
    a.panel_mut().unwrap().draft[0] = "160".into();
    assert!(a.panel_pending());
    assert!(a.apply_panel());
    assert!((a.reading_value("head_length").unwrap() - 160.0).abs() < 0.01);
    assert_eq!(steps(&mut h).last().unwrap(), &("dimension".to_string(), "HT 160.0".to_string()));
    // A result (wheelbase) opens read-only and cannot be applied.
    settle(&mut h);
    let r = reading(&mut h, "wheelbase");
    click(&mut h, r.center());
    let a = app(&mut h);
    assert_eq!(a.panel().unwrap().target, Some("wheelbase"));
    assert!(!Engine::editable(&a.doc().drawing.scene, &a.doc().document, "wheelbase"));
}

#[test]
fn pending_changes_ask_before_another_reading() {
    let mut h = with_project();
    let a = app(&mut h);
    a.open_reading("head_length");
    a.panel_mut().unwrap().draft[0] = "150".into();
    a.open_reading("seat_length");
    assert_eq!(a.pending_cmd, Some("dimension"));
    assert_eq!(a.panel().unwrap().target, Some("head_length"));
    // Discard (as the dialog does): the asked reading opens.
    a.doc_mut().panel = None;
    a.open_pending("dimension");
    assert_eq!(a.panel().unwrap().target, Some("seat_length"));
}

#[test]
fn dragging_a_node_moves_it_in_one_step() {
    let mut h = with_project();
    let scale = app(&mut h).doc().views[0].unwrap().scale;
    let head = app(&mut h).doc().drawing.nodes.iter().find(|n| n.id == "head").unwrap().xy;
    let i = app(&mut h).doc().drawing.nodes.iter().position(|n| n.id == "head").unwrap();
    let at = app(&mut h).probe.handles[i].center();
    drag(&mut h, at, at + egui::vec2(30.0, 0.0));
    let moved = app(&mut h).doc().drawing.nodes.iter().find(|n| n.id == "head").unwrap().xy;
    assert!((moved[0] - head[0] - 30.0 / scale).abs() < 0.2, "{head:?} -> {moved:?} (scale {scale})");
    assert!((moved[1] - head[1]).abs() < 0.2);
    let s = steps(&mut h);
    assert_eq!(s.len(), 2);
    assert_eq!(s[1].0, "node");
}

#[test]
fn clicking_a_tube_selects_it() {
    let mut h = with_project();
    let pts = app(&mut h).probe.parts.iter().find(|(id, _)| id == "down_tube").unwrap().1.clone();
    let mid = pts[0] + (pts[1] - pts[0]) * 0.5;
    click(&mut h, mid);
    assert_eq!(app(&mut h).doc().selected.as_deref(), Some("down_tube"));
    // The top tube also opens its own dimension.
    let pts = app(&mut h).probe.parts.iter().find(|(id, _)| id == "top_tube").unwrap().1.clone();
    click(&mut h, pts[0] + (pts[1] - pts[0]) * 0.5);
    let a = app(&mut h);
    assert_eq!(a.doc().selected.as_deref(), Some("top_tube"));
    assert_eq!(a.panel().and_then(|p| p.target), Some("top_tube"));
}

/// With `BIKECRAFT_SHOTS=<dir>`: the U2 proof shots (light and dark, 1366 × 768
/// and 1024 × 768): Progetto with the tree and the primary panel after Fit view,
/// a reading's own panel with a tube selected, and the readings hidden. Needs a GPU.
#[test]
fn u2_screenshots() {
    use bikecraft_egui::settings::ThemeMode;
    let Ok(dir) = std::env::var("BIKECRAFT_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (w, hgt) in [(1366.0, 768.0), (1024.0, 768.0)] {
        for dark in [false, true] {
            let theme = if dark { ThemeMode::Dark } else { ThemeMode::Light };
            let name = format!("{}x{}-{}", w as u32, hgt as u32, if dark { "dark" } else { "light" });
            let settings = Settings { theme, ..Settings::default() };
            let mut h =
                Harness::builder().with_size(Vec2::new(w, hgt)).with_pixels_per_point(1.0).with_max_steps(12).wgpu().build_ui_state(
                    move |ui, app: &mut State| {
                        let app = app.get_or_insert_with(|| BikeCraftApp::new(ui.ctx(), settings.clone(), false));
                        app.ui(ui);
                    },
                    None,
                );
            h.step();
            app(&mut h).open_sample();
            app(&mut h).open_command("primary");
            app(&mut h).doc_mut().views = [None; 2];
            settle(&mut h);
            let mut shots = vec![(format!("{dir}/u2-progetto-{name}.png"), h.render().expect("render"))];
            app(&mut h).doc_mut().selected = Some("top_tube".into());
            app(&mut h).open_reading("top_tube");
            settle(&mut h);
            shots.push((format!("{dir}/u2-reading-panel-{name}.png"), h.render().expect("render")));
            let a = app(&mut h);
            a.close_panel();
            a.doc_mut().selected = None;
            a.settings.readings = false;
            settle(&mut h);
            shots.push((format!("{dir}/u2-readings-off-{name}.png"), h.render().expect("render")));
            for (path, img) in shots {
                img.save(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            }
        }
    }
}
