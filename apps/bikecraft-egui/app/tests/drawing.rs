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
    assert_eq!(p.draft, ["155"]);
    a.panel_mut().unwrap().draft[0] = "160".into();
    assert!(a.panel_pending());
    assert!(a.apply_panel());
    assert!((a.reading_value("head_length").unwrap() - 160.0).abs() < 0.01);
    assert_eq!(steps(&mut h).last().unwrap(), &("dimension".to_string(), "HT 160".to_string()));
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

/// Clicking the empty drawing leaves an open tube panel with its highlight.
#[test]
fn clicking_the_empty_drawing_keeps_the_open_tubes_highlight() {
    let mut h = with_project();
    let pts = app(&mut h).probe.parts.iter().find(|(id, _)| id == "down_tube").unwrap().1.clone();
    click(&mut h, pts[0] + (pts[1] - pts[0]) * 0.5);
    assert_eq!(app(&mut h).doc().selected.as_deref(), Some("down_tube"));
    let empty = Pos2::new(1330.0, 200.0);
    assert!(
        app(&mut h).probe.parts.iter().all(|(_, p)| p.windows(2).all(|w| (w[0] - empty).length() > 40.0 && (w[1] - empty).length() > 40.0))
    );
    click(&mut h, empty);
    let a = app(&mut h);
    assert_eq!(a.doc().selected.as_deref(), Some("down_tube"), "the highlight stays");
    assert!(a.panel().is_some_and(|p| p.cmd == "dimension"), "the panel stays");
    // With no panel open, an empty click still clears a selection.
    a.close_panel();
    a.doc_mut().selected = Some("down_tube".into());
    click(&mut h, empty);
    assert_eq!(app(&mut h).doc().selected, None, "no panel: the empty click clears it");
}

/// The stays panels keep their own stay highlighted when the empty drawing is clicked.
#[test]
fn clicking_the_empty_drawing_keeps_an_open_stays_highlight() {
    let mut h = with_project();
    for (cmd, stay) in [("chainstays", "chainstay_drive"), ("seatstays", "seatstay_drive")] {
        app(&mut h).open_command(cmd);
        assert_eq!(app(&mut h).doc().selected.as_deref(), Some(stay));
        click(&mut h, Pos2::new(1330.0, 200.0));
        let a = app(&mut h);
        assert_eq!(a.doc().selected.as_deref(), Some(stay), "{cmd}: the highlight stays");
        assert!(a.panel().is_some_and(|p| p.cmd == cmd), "{cmd}: the panel stays");
    }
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

fn component_handle(h: &mut Harness<'static, State>, id: &str) -> (Pos2, [f32; 2]) {
    let a = app(h);
    let drawing = &a.doc().drawing;
    let index = drawing.component_nodes.iter().position(|node| node.id == id).unwrap_or_else(|| panic!("missing {id}"));
    (a.probe.handles[drawing.nodes.len() + index].center(), drawing.component_nodes[index].xy)
}

#[test]
fn every_openable_example_draws_component_nodes() {
    let mut h = harness(Vec2::new(1440.0, 900.0));
    h.step();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples");
    let mut opened = 0;
    let mut components = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let a = app(&mut h);
        let Ok(document) = bikecraft_host::project::open(&bytes, a.engine.resources()) else { continue };
        assert!(a.load(document, Some(path.clone()), "opened", true), "{path:?}");
        a.settings.flags.insert("show_rider".into(), true);
        settle(&mut h);
        let a = app(&mut h);
        let drawing = &a.doc().drawing;
        for node in &drawing.component_nodes {
            components.insert(node.component.clone().unwrap());
        }
        assert_eq!(a.probe.handles.len(), drawing.nodes.len() + drawing.component_nodes.len(), "{path:?}");
        assert!(a.probe.handles.iter().all(|r| r.is_finite()), "{path:?}");
        let active = a.active;
        a.close_doc(active);
        opened += 1;
    }
    assert!(opened >= 20, "only {opened} examples opened");
    for id in ["wheel.front", "wheel.rear", "fork", "headset"] {
        assert!(components.contains(id), "{id} not covered by the examples");
    }
}

#[test]
fn component_drag_matches_studio_and_round_trips_one_step() {
    use serde_json::json;
    let mut h = with_project();
    let id = "component/wheel.front/front_bsd";
    let (at, xy) = component_handle(&mut h, id);
    let a = app(&mut h);
    let before = bikecraft_host::project::save(&a.doc().document);
    let scale = a.doc().views[0].unwrap().scale;
    let delta = 9.0;
    let controls = &a.doc().drawing.scene["controls"];
    let values = json!({"reach":controls["reach"], "stack":controls["stack"],
                        "chainstay":controls["chainstay"], "bb_drop":controls["bb_drop"]});
    // Studio drawing-handles.js `move`: source anchor plus unsnapped pointer
    // displacement in SVG coordinates, with the current active controls.
    let target = [(xy[0] + ((at.x + delta) - at.x) / scale) as f64, xy[1] as f64];
    let input = json!({"document": a.doc().document, "view": "side", "node": id,
                       "target": target, "values": values, "snap": false});
    let expected = bikecraft_presentation::direct_edit::preview(&input, a.engine.resources()).expect("Studio's move");
    drag(&mut h, at, at + egui::vec2(delta, 0.0));
    let a = app(&mut h);
    let after = bikecraft_host::project::save(&a.doc().document);
    assert_ne!(before, after);
    assert_eq!(a.doc().document, expected["document"]);
    assert_eq!(a.doc().history.steps().len(), 2);
    a.go_to(0);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
    a.go_to(1);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), after);
}

#[test]
fn component_click_routes_to_the_panel_and_side() {
    let mut h = with_project();
    for (node, cmd, side) in [
        ("component/fork/fork_offset", "fork", None),
        ("component/headset/lower_headset_stack", "headset", None),
        ("component/wheel.front/front_bsd", "wheels", Some("front")),
        ("component/wheel.rear/rear_bsd", "wheels", Some("rear")),
    ] {
        app(&mut h).close_panel();
        settle(&mut h);
        let (point, _) = component_handle(&mut h, node);
        click(&mut h, point);
        let a = app(&mut h);
        let panel = a.panel().unwrap_or_else(|| panic!("no panel for {node}"));
        assert_eq!(panel.cmd, cmd);
        assert_eq!(panel.sel.get("side").map(String::as_str), side);
        assert_eq!(a.doc().history.steps().len(), 1);
    }
}

#[test]
fn rejected_component_drag_keeps_the_document() {
    let mut h = with_project();
    let (at, _) = component_handle(&mut h, "component/wheel.front/front_bsd");
    // All attempted moves exceed the safe range for the rim diameter.
    let a = app(&mut h);
    let before = bikecraft_host::project::save(&a.doc().document);
    drag(&mut h, at, at - egui::vec2(1800.0, 0.0));
    let a = app(&mut h);
    assert_eq!(a.doc().history.steps().len(), 1);
    assert_eq!(bikecraft_host::project::save(&a.doc().document), before);
    assert!(a.toasts.iter().any(|t| t.text.contains(a.lang().t("drawingLayers.part.front-wheel"))));
}

#[test]
fn locked_component_can_open_its_panel_and_cannot_drag() {
    let mut h = with_project();
    let a = app(&mut h);
    a.open_command("lock");
    a.form_instant("frame_locked", "true");
    assert!(a.apply_panel());
    a.close_panel();
    settle(&mut h);
    let (point, _) = component_handle(&mut h, "component/wheel.front/front_bsd");
    let before = bikecraft_host::project::save(&app(&mut h).doc().document);
    drag(&mut h, point, point + egui::vec2(15.0, 0.0));
    assert_eq!(bikecraft_host::project::save(&app(&mut h).doc().document), before);
    click(&mut h, point);
    assert_eq!(app(&mut h).panel().unwrap().cmd, "wheels");
}

#[test]
fn accepting_a_component_after_a_pending_edit_preserves_its_selector() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_project();
    let a = app(&mut h);
    let cancel = a.lang().t("cancel");
    let discard = a.lang().t("discard");
    a.open_command("primary");
    a.panel_mut().unwrap().draft[0] = "390".into();
    settle(&mut h);
    let (at, _) = component_handle(&mut h, "component/wheel.rear/rear_bsd");
    click(&mut h, at);
    assert_eq!(app(&mut h).pending_cmd, Some("wheels"));
    h.query_all_by_label(cancel).last().unwrap().click();
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().cmd, "primary");
    assert!(app(&mut h).panel_pending());
    click(&mut h, at);
    h.get_by_label(discard).click();
    settle(&mut h);
    let panel = app(&mut h).panel().unwrap();
    assert_eq!(panel.cmd, "wheels");
    assert_eq!(panel.sel.get("side").map(String::as_str), Some("rear"));
}

/// Studio's lane drag: dragging a reading's dimension line moves it to another
/// lane (`dimension_layout`, one undo step, the value unchanged); the tree's reset
/// puts every reading back, one more step.
#[test]
fn dragging_a_dimension_line_changes_its_lane_in_one_step() {
    let mut h = with_project();
    let before = app(&mut h).reading_value("stack").unwrap();
    let a = app(&mut h);
    let rects: Vec<egui::Rect> = a.probe.readings.iter().map(|(_, r)| *r).collect();
    let grip = a.probe.grips.iter().find(|(id, _)| *id == "stack").expect("stack grip").1.clone();
    // A point on the line clear of every label and handle.
    let at = grip
        .windows(2)
        .flat_map(|w| (1..10).map(move |i| w[0] + (w[1] - w[0]) * (i as f32 / 10.0)))
        .find(|p| !rects.iter().any(|r| r.expand(6.0).contains(*p)) && !a.probe.handles.iter().any(|r| r.expand(6.0).contains(*p)))
        .expect("a free point on the stack line");
    // Stack is vertical: its lanes are side by side, 22 pt apart.
    drag(&mut h, at, at + egui::vec2(46.0, 0.0));
    let a = app(&mut h);
    let layout = bikecraft_presentation::standard_dimensions::layout(&a.doc().document);
    assert!(layout.get("stack").and_then(|v| v.as_i64()).is_some(), "stack pinned: {layout:?}");
    assert_eq!(a.reading_value("stack").unwrap(), before, "moving a line never changes the value");
    let s = steps(&mut h);
    assert_eq!(s.len(), 2, "{s:?}");
    assert_eq!(s[1], ("dimension_layout".to_string(), "Stack".to_string()));
    let moved = app(&mut h).probe.grips.iter().find(|(id, _)| *id == "stack").unwrap().1.clone();
    assert!(moved[0].x > grip[0].x + 30.0, "line moved right: {:?} -> {:?}", grip[0], moved[0]);

    app(&mut h).reset_reading_layout();
    settle(&mut h);
    assert!(bikecraft_presentation::standard_dimensions::layout(&app(&mut h).doc().document).is_empty());
    assert_eq!(steps(&mut h).len(), 3);
    let back = app(&mut h).probe.grips.iter().find(|(id, _)| *id == "stack").unwrap().1.clone();
    assert!((back[0].x - grip[0].x).abs() < 0.5, "reset puts it back");
    // Undo brings the moved lane back.
    app(&mut h).go_to(1);
    settle(&mut h);
    assert!(!bikecraft_presentation::standard_dimensions::layout(&app(&mut h).doc().document).is_empty());
}

#[test]
fn switching_tabs_during_a_drag_keeps_the_shown_and_saved_document_equal() {
    // Ponytail audit #255: switching tab mid-drag dropped the drag but kept its
    // live geometry, which Save (the history's document) never had.
    let mut h = with_project();
    app(&mut h).open_sample();
    settle(&mut h);
    let i = app(&mut h).doc().drawing.nodes.iter().position(|n| n.id == "head").unwrap();
    let a = app(&mut h).probe.handles[i].center();
    h.event(Event::PointerMoved(a));
    h.step();
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(a + egui::vec2(5.0 * i as f32, 0.0)));
        h.step();
    }
    let d = app(&mut h);
    assert!(d.drag.is_some());
    assert_ne!(d.doc().document, *d.doc().history.document(), "the drag moved the live document");
    app(&mut h).switch_to(0);
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    app(&mut h).switch_to(1);
    settle(&mut h);
    let d = app(&mut h).doc();
    assert_eq!(d.document, *d.history.document(), "what is shown is what Save writes");
    assert!(!d.dirty());
}

#[test]
fn section_handle_stages_one_step_and_invalid_wall_stays_in_draft() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_project();
    let a = app(&mut h);
    a.new_from_starter("road");
    a.open_command("profile");
    a.form_select("member", "down_tube".into());
    a.form_select("station", "s1".into());
    settle(&mut h);
    let count = steps(&mut h).len();
    let width = app(&mut h).form().unwrap().field("s1.width_mm").unwrap().label.clone();
    let handle = format!("W — {}", app(&mut h).lang().f("diagram.tube_profile.drag_handle", &[("field", &width)]));
    h.get_by_label(&handle).focus();
    settle(&mut h);
    let at = h.get_by_label(&handle).rect().center();
    let before = app(&mut h).form().unwrap().field("s1.width_mm").unwrap().value.clone();
    drag(&mut h, at, at + egui::vec2(-16., 0.));
    assert_eq!(steps(&mut h).len(), count);
    assert!(app(&mut h).panel_pending());
    assert!(app(&mut h).apply_panel());
    assert_eq!(steps(&mut h).len(), count + 1);
    let a = app(&mut h);
    a.open_command("profile");
    a.form_select("member", "down_tube".into());
    a.form_select("station", "s1".into());
    let f = a.form().unwrap();
    let width = f.field("s1.width_mm").unwrap().value.parse::<f64>().unwrap();
    assert_eq!(width, (before.parse::<f64>().unwrap() * 2.).round() / 2. - 4.);
    let i = f.fields.iter().position(|f| f.key == "s1.wall_mm").unwrap();
    let reason = a.lang().t("section.last");
    a.panel_mut().unwrap().draft[i] = "20".into();
    settle(&mut h);
    assert!(width < 40., "{width}");
    h.get_by_label(reason);
    app(&mut h).close_panel();
    assert_eq!(steps(&mut h).len(), count + 1);
}

#[test]
fn escape_cancels_a_side_canvas_drag_before_dismissing_the_panel() {
    let mut h = with_project();
    app(&mut h).open_command("primary");
    settle(&mut h);
    let a = app(&mut h);
    let i = a.doc().drawing.nodes.iter().position(|n| n.id == "head").unwrap();
    let origin = a.probe.handles[i].center();
    let before = a.doc().document.clone();
    h.event(Event::PointerMoved(origin));
    h.step();
    h.event(Event::PointerButton { pos: origin, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    let at = origin - egui::vec2(30.0, 0.0);
    h.event(Event::PointerMoved(at));
    settle(&mut h);
    assert!(app(&mut h).drag.is_some());
    assert_ne!(app(&mut h).doc().document, before);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.drag.is_none());
    assert_eq!(a.doc().document, before);
    assert_eq!(a.doc().history.steps().len(), 1);
    assert_eq!(a.panel().unwrap().cmd, "primary");
}
