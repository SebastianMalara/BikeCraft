//! D1/D3 wave: touch targets on the drawing canvas, a tap for every drag, and
//! the gestures that must keep working. Headless, on the real app frame.
//!
//! egui maps touches to pointer events only through the backend, so every
//! touch helper here sends both, as a browser does. `mark_touch` flips
//! `has_touch_screen` without pressing anything.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_presentation::standard_dimensions as sd;
use egui::{Event, Id, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2};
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

fn with_project(size: Vec2) -> Harness<'static, State> {
    let mut h = harness(size);
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

/// A touch screen that has been used, without pressing anything.
fn mark_touch(h: &mut Harness<'static, State>) {
    for phase in [TouchPhase::Start, TouchPhase::End] {
        h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase, pos: pos2(4.0, 4.0), force: None });
    }
    h.step();
}

fn touch(h: &mut Harness<'static, State>, id: u64, phase: TouchPhase, at: Pos2) {
    h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(id), phase, pos: at, force: None });
}

/// A finger tap: touch start, pointer press, pointer release, touch end.
fn touch_tap(h: &mut Harness<'static, State>, at: Pos2) {
    touch(h, 0, TouchPhase::Start, at);
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    touch(h, 0, TouchPhase::End, at);
    settle(h);
}

fn touch_drag(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    touch(h, 0, TouchPhase::Start, a);
    h.event(Event::PointerMoved(a));
    h.step();
    h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for i in 1..=6 {
        let at = a + (b - a) * (i as f32 / 6.0);
        touch(h, 0, TouchPhase::Move, at);
        h.event(Event::PointerMoved(at));
        h.step();
    }
    h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    touch(h, 0, TouchPhase::End, b);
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

fn steps(h: &mut Harness<'static, State>) -> Vec<(String, String)> {
    app(h).doc().history.steps().iter().map(|s| (s.kind.clone(), s.detail.clone())).collect()
}

/// The interact areas the canvas registered this frame (D1 exposes them so the
/// sizes and the disjointness can be measured, not assumed).
fn handle_hits(h: &Harness<'static, State>) -> Vec<Rect> {
    h.ctx.data(|d| d.get_temp::<Vec<Rect>>(Id::NULL.with("canvas-handle-hits"))).unwrap_or_default()
}

fn label_hits(h: &Harness<'static, State>) -> Vec<Rect> {
    h.ctx.data(|d| d.get_temp::<Vec<Rect>>(Id::NULL.with("canvas-label-hits"))).unwrap_or_default()
}

/// A handle whose 24 pt box touches no other target and no canvas edge.
fn isolated_handle(h: &mut Harness<'static, State>) -> Pos2 {
    let work = app(h).probe.canvas.expect("canvas");
    let handles = app(h).probe.handles.clone();
    let labels: Vec<Rect> = app(h).probe.readings.iter().map(|(_, r)| *r).collect();
    handles
        .iter()
        .map(|r| r.center())
        .find(|c| {
            let box24 = Rect::from_center_size(*c, vec2(26.0, 26.0));
            work.expand(-14.0).contains_rect(box24)
                && handles.iter().all(|r| (r.center() - *c).length() > 30.0 || r.center() == *c)
                && labels.iter().all(|r| !r.expand(14.0).contains(*c))
        })
        .expect("an isolated handle")
}

// ----- D1: target sizes -------------------------------------------------------

#[test]
fn touch_handles_answer_in_at_least_24_css_px() {
    // A phone width marks the touch context even before the first finger.
    let mut h = with_project(vec2(390.0, 844.0));
    let work = app(&mut h).probe.canvas.expect("canvas");
    let hits = handle_hits(&h);
    let labels = label_hits(&h);
    assert!(!hits.is_empty(), "no handle hits registered");
    assert!(!labels.is_empty(), "no label hits registered");
    // Every handle's own box is at least 24x24.
    for r in &hits {
        assert!(r.width() >= 24.0 - 0.01 && r.height() >= 24.0 - 0.01, "handle target {r:?} under 24x24");
    }
    // Every label box grows to 24x24 too, unless the canvas edge clamps it.
    for l in &labels {
        let full = l.width() >= 24.0 - 0.01 && l.height() >= 24.0 - 0.01;
        assert!(full || !work.contains_rect(*l), "label target {l:?} under 24x24 inside the canvas");
    }
}

#[test]
fn a_touch_tap_at_the_edge_of_the_24px_box_answers() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let at = isolated_handle(&mut h);
    let before = steps(&mut h).len();
    // 11 pt from the centre: outside the old 16 pt hit (half 8), inside 24 (half 12).
    touch_tap(&mut h, at + vec2(11.0, 0.0));
    let a = app(&mut h);
    assert!(a.drag.is_some() || a.panel().is_some() || steps(&mut h).len() > before, "the edge tap found no target");
}

#[test]
fn mouse_handles_keep_their_16px_minimum() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let hits = handle_hits(&h);
    assert!(!hits.is_empty(), "no handle hits registered");
    let at = isolated_handle(&mut h);
    let hit = hits.iter().find(|r| r.center() == at).expect("the isolated handle's hit");
    assert_eq!(hit.width(), 16.0, "mouse hit grew: {hit:?}");
    assert_eq!(hit.height(), 16.0, "mouse hit grew: {hit:?}");
}

#[test]
fn touch_targets_never_overlap() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    settle(&mut h);
    let handles = handle_hits(&h);
    let labels = label_hits(&h);
    assert!(!handles.is_empty() && !labels.is_empty(), "nothing registered: {handles:?} {labels:?}");
    let all: Vec<Rect> = handles.iter().chain(labels.iter()).copied().collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let overlap = a.intersect(*b);
            assert!(overlap.width() <= 0.01 || overlap.height() <= 0.01, "overlapping targets: {a:?} x {b:?}");
        }
    }
}

#[test]
fn a_handle_under_the_panel_never_answers() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    app(&mut h).open_command("primary");
    settle(&mut h);
    let panel = app(&mut h).probe.layout.and_then(|l| l.params).expect("panel");
    let covered = app(&mut h).probe.handles.iter().map(|r| r.center()).find(|c| panel.contains(*c));
    let Some(at) = covered else { return };
    let before = app(&mut h).doc().document.clone();
    let cmd = app(&mut h).panel().map(|p| p.cmd);
    touch_tap(&mut h, at);
    let a = app(&mut h);
    assert!(a.drag.is_none(), "a covered handle started a drag");
    assert_eq!(a.doc().document, before, "a covered handle changed the document");
    assert_eq!(a.panel().map(|p| p.cmd), cmd, "a covered handle moved the panel");
}

#[test]
fn a_handle_at_the_canvas_edge_does_not_answer_above_it() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let work = app(&mut h).probe.canvas.expect("canvas");
    // Put the topmost handle 2 pt under the canvas edge with one exact pan.
    let top = app(&mut h).probe.handles.iter().map(|r| r.center().y).fold(f32::INFINITY, f32::min);
    let at_x = app(&mut h).probe.handles.iter().map(|r| r.center()).fold(None, |best: Option<Pos2>, c| {
        if (c.y - top).abs() < 0.01 { Some(c) } else { best }
    });
    let Some(at) = at_x else { return };
    let shift = at.y - (work.top() + 2.0);
    if let Some(v) = app(&mut h).doc_mut().views[0].as_mut() {
        v.pan(vec2(0.0, -shift));
    }
    settle(&mut h);
    let at = app(&mut h).probe.handles.iter().map(|r| r.center()).fold(None, |best: Option<Pos2>, c| {
        if (c.y - (work.top() + 2.0)).abs() < 1.0 { Some(c) } else { best }
    });
    let at = at.expect("the pan did not put a handle at the canvas edge");
    // A press 6 pt above the canvas: inside the old overhanging hit box (and its
    // 5 pt egui slop), outside the clipped box plus slop. egui's universal
    // 5 pt interact_radius slop is accepted; the overhang is not.
    let above = pos2(at.x, work.top() - 6.0);
    h.event(Event::PointerMoved(above));
    h.step();
    h.event(Event::PointerButton { pos: above, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerMoved(above + vec2(30.0, 0.0)));
    settle(&mut h);
    let target = app(&mut h).drag.as_ref().map(|d| format!("{:?}", d.target));
    assert!(app(&mut h).drag.is_none(), "something answered above the canvas edge: {target:?}");
    h.event(Event::PointerButton { pos: above, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(&mut h);
}

// ----- A tap for every drag ----------------------------------------------------

#[test]
fn tap_on_a_reading_opens_its_number() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let rect = app(&mut h).probe.readings.iter().find(|(id, _)| *id == "wheelbase").map(|(_, r)| *r).expect("wheelbase placed");
    touch_tap(&mut h, rect.center());
    let a = app(&mut h);
    let p = a.panel().expect("the tap opened no panel");
    assert_eq!(p.cmd, "dimension");
    assert_eq!(p.target, Some("wheelbase"));
}

#[test]
fn tap_on_a_plain_node_opens_its_driving_dimension() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    // A movable frame node with a standard driver; the tap opens the panel of
    // its FIRST standard driver, exactly as the canvas resolves it.
    let primary = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"];
    let found = {
        let a = app(&mut h);
        a.doc()
            .drawing
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.component.is_none() && !n.drivers.is_empty())
            .find_map(|(i, n)| {
                n.drivers.iter().find_map(|d| {
                    let key = d.strip_prefix("v/").unwrap_or(d);
                    sd::LABELS.iter().find(|l| l.0 == key).map(|l| (i, l.0))
                })
            })
    };
    let Some((i, driver)) = found else { return };
    let at = app(&mut h).probe.handles[i].center();
    touch_tap(&mut h, at);
    let a = app(&mut h);
    let p = a.panel().expect("the tap opened no panel");
    if primary.contains(&driver) {
        assert_eq!(p.cmd, "primary", "driver {driver}");
    } else {
        assert_eq!(p.cmd, "dimension", "driver {driver}");
        assert_eq!(p.target, Some(driver), "driver {driver}");
    }
}

#[test]
fn tap_on_a_component_node_opens_its_panel() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let found = {
        let a = app(&mut h);
        a.doc().drawing.component_nodes.iter().enumerate().find_map(|(i, n)| n.component.as_ref().map(|c| (i, c.clone())))
    };
    let Some((i, component)) = found else { return };
    let nodes = app(&mut h).doc().drawing.nodes.len();
    let at = app(&mut h).probe.handles[nodes + i].center();
    touch_tap(&mut h, at);
    assert!(app(&mut h).panel().is_some(), "component {component}: the tap opened no panel");
}

#[test]
fn a_tap_on_a_moved_dimension_line_sends_it_back() {
    let mut h = with_project(vec2(1366.0, 768.0));
    let grip = app(&mut h).probe.grips.iter().find(|(id, _)| *id == "stack").expect("stack grip").1.clone();
    let rects: Vec<Rect> = app(&mut h).probe.readings.iter().map(|(_, r)| *r).collect();
    let handles = app(&mut h).probe.handles.clone();
    let free = |grip: &[Pos2]| {
        grip.windows(2)
            .flat_map(|w| (1..10).map(move |i| w[0] + (w[1] - w[0]) * (i as f32 / 10.0)))
            .find(|p| !rects.iter().any(|r| r.expand(6.0).contains(*p)) && !handles.iter().any(|r| r.expand(6.0).contains(*p)))
    };
    let at = free(&grip).expect("a free point on the stack line");
    drag(&mut h, at, at + vec2(46.0, 0.0));
    assert!(sd::layout(&app(&mut h).doc().document).contains_key("stack"), "the drag pinned no lane");
    let moved = app(&mut h).probe.grips.iter().find(|(id, _)| *id == "stack").unwrap().1.clone();
    let back = free(&moved).expect("a free point on the moved line");
    let before = steps(&mut h).len();
    click(&mut h, back);
    let value = app(&mut h).reading_value("stack");
    assert!(!sd::layout(&app(&mut h).doc().document).contains_key("stack"), "the tap left the lane pinned");
    assert_eq!(steps(&mut h).len(), before + 1, "the tap was not one undo step");
    assert_eq!(app(&mut h).reading_value("stack"), value, "the value moved");
}

#[test]
fn touch_tap_on_a_plan_bend_opens_its_number() {
    let mut h = harness(vec2(1650.0, 962.0));
    h.step();
    {
        let a = app(&mut h);
        let doc = serde_json::from_str(include_str!("../../../../tests/fixtures/rear_clearance_assumed_29.json")).unwrap();
        assert!(a.load(doc, None, "test", false));
    }
    settle(&mut h);
    let ctx = h.ctx.clone();
    app(&mut h).run_command("chainstays", &ctx);
    settle(&mut h);
    {
        let a = app(&mut h);
        a.form_action("add_bend");
        assert!(a.apply_panel(), "commit the fixture bend");
        a.close_panel();
        a.open_command("chainstays");
        a.form_select("diagram_view", "plan".into());
    }
    settle(&mut h);
    assert_eq!(app(&mut h).probe.handles.len(), 1, "no bend handle");
    mark_touch(&mut h);
    let at = app(&mut h).probe.handles[0].center();
    touch_tap(&mut h, at);
    let field = Id::NULL.with(("form-field", "bend:0:offset_y_mm"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "the tap did not open the bend's number");
}

// ----- Gestures -----------------------------------------------------------------

#[test]
fn pinch_zooms_the_drawing() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let work = app(&mut h).probe.canvas.expect("canvas");
    let c = work.center();
    let scale = app(&mut h).doc().views[0].map(|v| v.scale).unwrap_or(0.0);
    touch(&mut h, 0, TouchPhase::Start, c - vec2(20.0, 0.0));
    touch(&mut h, 1, TouchPhase::Start, c + vec2(20.0, 0.0));
    h.event(Event::PointerMoved(c));
    h.step();
    touch(&mut h, 0, TouchPhase::Move, c - vec2(60.0, 0.0));
    touch(&mut h, 1, TouchPhase::Move, c + vec2(60.0, 0.0));
    h.event(Event::PointerMoved(c));
    settle(&mut h);
    let zoomed = app(&mut h).doc().views[0].map(|v| v.scale).unwrap_or(0.0);
    assert!(zoomed > scale * 1.2, "pinch did not zoom: {scale} -> {zoomed}");
    for id in [0, 1] {
        touch(&mut h, id, TouchPhase::End, c);
    }
    settle(&mut h);
}

#[test]
fn space_drag_pans_and_a_double_tap_is_two_taps() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let work = app(&mut h).probe.canvas.expect("canvas");
    let empty = pos2(work.right() - 60.0, work.top() + 60.0);
    let center = app(&mut h).doc().views[0].map(|v| v.center).unwrap_or([0.0; 2]);
    // Space + primary drag pans (mouse).
    h.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    drag(&mut h, empty, empty - vec2(40.0, 30.0));
    h.event(Event::Key { key: egui::Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    let panned = app(&mut h).doc().views[0].map(|v| v.center).unwrap_or([0.0; 2]);
    assert!(panned != center, "space-drag did not pan");
    // A double tap on a reading is two taps: the panel opens, nothing drags.
    let rect = app(&mut h).probe.readings.iter().find(|(id, _)| *id == "wheelbase").map(|(_, r)| *r).expect("wheelbase");
    let before = steps(&mut h).len();
    touch_tap(&mut h, rect.center());
    touch_tap(&mut h, rect.center());
    assert!(app(&mut h).drag.is_none(), "a double tap started a drag");
    assert_eq!(steps(&mut h).len(), before, "a double tap edited the document");
    assert!(app(&mut h).panel().is_some(), "the double tap closed the panel");
}

#[test]
fn a_touch_drag_is_one_undo_step_and_escape_cancels_it() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let i = app(&mut h).doc().drawing.nodes.iter().position(|n| n.id == "head").expect("head node");
    let at = app(&mut h).probe.handles[i].center();
    let before = steps(&mut h).len();
    // Half a drag, then Escape: the document goes back and no step is kept.
    touch(&mut h, 0, TouchPhase::Start, at);
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    for k in 1..=3 {
        let p = at + vec2(10.0 * k as f32, 0.0);
        touch(&mut h, 0, TouchPhase::Move, p);
        h.event(Event::PointerMoved(p));
        h.step();
    }
    assert!(app(&mut h).drag.is_some(), "the touch drag never started");
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    settle(&mut h);
    h.event(Event::PointerButton { pos: at + vec2(30.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    touch(&mut h, 0, TouchPhase::End, at + vec2(30.0, 0.0));
    settle(&mut h);
    let a = app(&mut h);
    assert!(a.drag.is_none(), "Escape left the drag running");
    assert_eq!(steps(&mut h).len(), before, "the cancelled drag kept an undo step");
    // A whole touch drag is exactly one undo step.
    touch_drag(&mut h, at, at + vec2(30.0, 0.0));
    let s = steps(&mut h);
    assert_eq!(s.len(), before + 1, "{s:?}");
    assert_eq!(s.last().unwrap().0, "node");
}

// ----- Labels ---------------------------------------------------------------------

#[test]
fn canvas_hint_keys_exist_in_all_six_languages() {
    for key in ["node_tap_hint", "reading_line_tap_hint"] {
        for lang in Lang::ALL {
            assert!(lang.has(key), "{key} missing in {lang:?}");
            assert!(!lang.t(key).is_empty(), "{key} empty in {lang:?}");
        }
    }
}
