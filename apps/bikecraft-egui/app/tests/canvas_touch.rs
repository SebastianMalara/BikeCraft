//! Touch on the drawing canvas: the drawing is the one a mouse sees, only the
//! invisible area that answers grows, every handle with a number opens it on a
//! tap, and the gestures keep working. Headless, on the real app frame.
//!
//! egui maps touches to pointer events only through the backend, so every
//! touch helper here sends both, as a browser does.

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::i18n::Lang;
use bikecraft_egui::settings::Settings;
use bikecraft_presentation::standard_dimensions as sd;
use egui::{Event, Id, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable as _};

type State = Option<BikeCraftApp>;

/// The window sizes of the walk; the small ones are 390x844 and 844x390 at 150 %.
const SIZES: [(f32, f32); 6] = [(390.0, 844.0), (360.0, 740.0), (844.0, 390.0), (1440.0, 900.0), (260.0, 563.0), (563.0, 260.0)];

fn harness(size: Vec2, lang: Option<Lang>) -> Harness<'static, State> {
    let builder = Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12);
    builder.build_ui_state(
        move |ui, app: &mut State| {
            let app = app.get_or_insert_with(|| {
                let mut settings = Settings::default();
                if let Some(lang) = lang {
                    settings.lang = lang;
                }
                BikeCraftApp::new(ui.ctx(), settings, false)
            });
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
    let mut h = harness(size, None);
    h.step();
    app(&mut h).open_sample();
    settle(&mut h);
    h
}

fn load_example(h: &mut Harness<'static, State>, name: &str) {
    let path = format!("{}/../../../examples/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let doc = serde_json::from_slice(&std::fs::read(path).expect("example")).expect("json");
    assert!(app(h).load(doc, None, "test", true), "{name} did not load");
    settle(h);
}

/// A touch screen that has been used, without pressing anything.
fn mark_touch(h: &mut Harness<'static, State>) {
    for phase in [TouchPhase::Start, TouchPhase::End] {
        touch(h, 0, phase, pos2(4.0, 4.0));
    }
    settle(h);
}

fn touch(h: &mut Harness<'static, State>, id: u64, phase: TouchPhase, at: Pos2) {
    h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(id), phase, pos: at, force: None });
}

fn button(h: &mut Harness<'static, State>, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

/// A finger tap: touch start, pointer press, pointer release, touch end.
fn touch_tap(h: &mut Harness<'static, State>, at: Pos2) {
    touch(h, 0, TouchPhase::Start, at);
    h.event(Event::PointerMoved(at));
    h.step();
    button(h, at, true);
    h.step();
    button(h, at, false);
    touch(h, 0, TouchPhase::End, at);
    h.event(Event::PointerGone);
    settle(h);
}

/// A finger held down on `a` and moved to `b`, not yet lifted.
fn touch_hold(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    touch(h, 0, TouchPhase::Start, a);
    h.event(Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for i in 1..=6 {
        let at = a + (b - a) * (i as f32 / 6.0);
        touch(h, 0, TouchPhase::Move, at);
        h.event(Event::PointerMoved(at));
        h.step();
    }
}

fn touch_drag(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    touch_hold(h, a, b);
    button(h, b, false);
    touch(h, 0, TouchPhase::End, b);
    h.event(Event::PointerGone);
    settle(h);
}

fn click(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    button(h, at, true);
    h.step();
    button(h, at, false);
    settle(h);
}

fn drag(h: &mut Harness<'static, State>, a: Pos2, b: Pos2) {
    h.event(Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for i in 1..=6 {
        h.event(Event::PointerMoved(a + (b - a) * (i as f32 / 6.0)));
        h.step();
    }
    button(h, b, false);
    settle(h);
}

fn steps(h: &mut Harness<'static, State>) -> usize {
    app(h).doc().history.steps().len()
}

/// The handles the canvas drew this frame, by node id (debug builds record them).
fn handles(h: &Harness<'static, State>) -> Vec<(String, Pos2)> {
    h.ctx.data(|d| d.get_temp::<Vec<(String, Pos2)>>(Id::NULL.with("canvas-handle-ids"))).unwrap_or_default()
}

fn drivers(h: &mut Harness<'static, State>, id: &str) -> (Option<String>, Vec<String>) {
    let drawing = &app(h).doc().drawing;
    let node = drawing.nodes.iter().chain(&drawing.component_nodes).find(|n| n.id == id).expect("node");
    (node.component.clone(), node.drivers.clone())
}

/// The panel command and the field that must be focused for a frame node, or
/// `None` when no panel has a field for any of its values.
fn expected(drivers: &[String]) -> Option<(&'static str, Id)> {
    drivers.iter().find_map(|d| {
        let key = d.strip_prefix("v/").unwrap_or(d);
        let field = |key: &str| Id::NULL.with(("form-field", key));
        if let Some(label) = sd::LABELS.iter().find(|l| l.0 == key) {
            let primary = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"].contains(&label.0);
            let id = |scope: &str| Id::NULL.with((scope, label.0));
            return Some(if primary { ("primary", id("primary-field")) } else { ("dimension", id("reading-field")) });
        }
        if key == "seat_stay_drop" {
            return Some(("seatstays", field(key)));
        }
        if let Some(key) = key.strip_prefix("longtail/") {
            return Some(("longtail", field(key)));
        }
        let parts: Vec<&str> = key.split('/').collect();
        match parts[..] {
            ["topology", "extra_tubes", _, end, "fraction"] => Some(("add_tube", field(&format!("{end}_fraction")))),
            ["tube_overrides", _, "bends", i, leaf] => Some(("profile", field(&format!("b{i}.{leaf}")))),
            ["rear_triangle", "stays", role, "bends", i, leaf] => {
                Some((if role.starts_with("chain") { "chainstays" } else { "seatstays" }, field(&format!("bend:{i}:{leaf}"))))
            }
            _ => None,
        }
    })
}

/// What a tap on the handle `id` must have done.
fn check_opened(h: &mut Harness<'static, State>, id: &str, what: &str) {
    let (component, drivers) = drivers(h, id);
    let cmd = app(h).panel().map(|p| p.cmd);
    if component.is_some() {
        assert!(cmd.is_some(), "{what} {id}: the component opened no panel");
        return;
    }
    let Some((want, field)) = expected(&drivers) else {
        assert_eq!(cmd, None, "{what} {id} {drivers:?}: has no field anywhere, yet a panel opened");
        return;
    };
    assert_eq!(cmd, Some(want), "{what} {id} {drivers:?}");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{what} {id} {drivers:?}: its field is not focused");
}

fn close(h: &mut Harness<'static, State>) {
    app(h).close_panel();
    app(h).doc_mut().selected = None;
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    settle(h);
}

// ----- the drawing is main's drawing ---------------------------------------------

#[test]
fn touch_draws_exactly_what_the_mouse_draws() {
    for (w, height) in SIZES {
        for panel in [None, Some("primary"), Some("kinematics")] {
            let drawn = |finger: bool| {
                let mut h = with_project(vec2(w, height));
                if let Some(cmd) = panel {
                    app(&mut h).open_command(cmd);
                    settle(&mut h);
                }
                if finger {
                    mark_touch(&mut h);
                }
                let p = &app(&mut h).probe;
                (p.handles.clone(), p.readings.clone(), p.grips.clone())
            };
            let (mouse, finger) = (drawn(false), drawn(true));
            assert_eq!(mouse.0, finger.0, "{w}x{height} {panel:?}: handles moved");
            assert_eq!(mouse.1, finger.1, "{w}x{height} {panel:?}: labels moved");
            assert_eq!(mouse.2, finger.2, "{w}x{height} {panel:?}: dimension lines moved");
        }
    }
}

// ----- a tap on every handle -------------------------------------------------------

#[test]
fn every_handle_with_a_number_opens_it() {
    let mut h = with_project(vec2(1440.0, 900.0));
    for name in ["albarda-m", "advanced-tubing", "mixte-curved-host-study", "longtail-wizard-project"] {
        load_example(&mut h, name);
        mark_touch(&mut h);
        app(&mut h).doc_mut().views[0] = None;
        close(&mut h);
        let ids: Vec<String> = handles(&h).into_iter().map(|(id, _)| id).collect();
        assert!(!ids.is_empty(), "{name}: no handles");
        for id in ids {
            let Some(at) = handles(&h).into_iter().find(|(i, _)| *i == id).map(|(_, p)| p) else { continue };
            // A handle without a field gives way to a neighbour in reach that opens
            // something; only alone does it open nothing.
            let (component, fields) = drivers(&mut h, &id);
            let near = |q: Pos2| (q.x - at.x).abs() <= 12.0 && (q.y - at.y).abs() <= 12.0;
            let idle = component.is_none() && expected(&fields).is_none();
            let crowded = idle
                && (handles(&h).into_iter().any(|(other, q)| {
                    let (component, fields) = drivers(&mut h, &other);
                    near(q) && (component.is_some() || expected(&fields).is_some())
                }) || app(&mut h).probe.readings.iter().any(|(_, r)| r.distance_to_pos(at) <= 12.0));
            touch_tap(&mut h, at);
            if crowded {
                assert!(app(&mut h).panel().is_some(), "{name} {id}: the neighbour did not answer");
            } else {
                check_opened(&mut h, &id, name);
            }
            close(&mut h);
        }
    }
}

#[test]
fn off_centre_taps_answer_for_the_nearest_handle() {
    for (w, height) in [(390.0, 844.0), (844.0, 390.0), (1440.0, 900.0)] {
        let mut h = with_project(vec2(w, height));
        mark_touch(&mut h);
        close(&mut h);
        let all = handles(&h);
        let labels: Vec<Rect> = app(&mut h).probe.readings.iter().map(|(_, r)| *r).collect();
        let work = app(&mut h).probe.canvas.expect("canvas");
        let mut tried = 0;
        for (id, at) in &all {
            for off in [vec2(11.0, 0.0), vec2(-11.0, 0.0), vec2(0.0, 11.0), vec2(0.0, -11.0)] {
                let p = *at + off;
                // Only where nothing else is nearer than this handle.
                if !work.contains(p)
                    || all.iter().any(|(other, q)| other != id && q.distance(p) <= 11.5)
                    || labels.iter().any(|r| r.distance_to_pos(p) <= 11.5)
                {
                    continue;
                }
                // A handle without a field gives way to any neighbour in reach that
                // opens something; that case has its own test.
                let (component, fields) = drivers(&mut h, id);
                let near = |q: Pos2| (q.x - p.x).abs() <= 12.0 && (q.y - p.y).abs() <= 12.0;
                if component.is_none()
                    && expected(&fields).is_none()
                    && (all.iter().any(|(other, q)| other != id && near(*q)) || labels.iter().any(|r| r.distance_to_pos(p) <= 12.0))
                {
                    continue;
                }
                touch_tap(&mut h, p);
                check_opened(&mut h, id, &format!("{w}x{height} {off:?}"));
                close(&mut h);
                tried += 1;
            }
        }
        assert!(tried > 8, "{w}x{height}: only {tried} free points");
    }
}

/// The junction handles have no field; a tap beside them must not go to waste
/// while a handle or label that opens something is within reach.
#[test]
fn a_tap_beside_a_handle_without_a_field_opens_the_neighbour() {
    for (w, height) in [(390.0, 844.0), (360.0, 740.0), (844.0, 390.0), (1440.0, 900.0)] {
        let mut h = with_project(vec2(w, height));
        mark_touch(&mut h);
        close(&mut h);
        let work = app(&mut h).probe.canvas.expect("canvas");
        for id in ["head", "seat_top", "head_bottom"] {
            for x in [-11.0, 0.0, 11.0] {
                for y in [-11.0, 0.0, 11.0] {
                    let at = handles(&h).into_iter().find(|(i, _)| i == id).unwrap_or_else(|| panic!("{w}x{height}: no {id}")).1;
                    let p = at + vec2(x, y);
                    if !work.contains(p) {
                        continue;
                    }
                    touch_tap(&mut h, p);
                    assert!(app(&mut h).panel().is_some(), "{w}x{height} {id} {x},{y}: the tap opened nothing");
                    close(&mut h);
                }
            }
        }
    }
}

/// The tap also lands outside the field that had the focus; that must not take
/// the focus away from the field the tap asked for.
#[test]
fn a_tap_with_the_panel_already_open_moves_the_focus() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    for id in ["head", "seat_top", "head", "head"] {
        let at = handles(&h).into_iter().find(|(i, _)| i == id).expect("node").1;
        touch_tap(&mut h, at);
        check_opened(&mut h, id, "panel open");
    }
    // The same for a label's own panel, tapped twice.
    for _ in 0..2 {
        let at = app(&mut h).probe.readings.iter().find(|(i, _)| *i == "head_length").expect("head tube length placed").1.center();
        touch_tap(&mut h, at);
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("reading-field", "head_length"))));
    }
}

#[test]
fn a_view_moved_by_touch_stays_when_the_width_changes() {
    for gesture in ["one finger", "two fingers"] {
        let mut h = with_project(vec2(844.0, 390.0));
        mark_touch(&mut h);
        let work = app(&mut h).probe.canvas.expect("canvas");
        let free = pos2(work.right() - 60.0, work.center().y);
        let before = app(&mut h).doc().views[0].expect("view");
        if gesture == "one finger" {
            touch_drag(&mut h, free, free + vec2(-40.0, 30.0));
        } else {
            pinch(&mut h, free - vec2(120.0, 0.0), vec2(-40.0, 30.0));
        }
        let moved = app(&mut h).doc().views[0].expect("view");
        assert!(moved != before, "{gesture}: the view did not move");
        h.set_size(vec2(700.0, 390.0));
        settle(&mut h);
        assert!(app(&mut h).doc().views[0] == Some(moved), "{gesture}: a moved view was fitted again");
    }
}

#[test]
fn a_tap_on_a_reading_opens_its_number_from_the_edge_of_its_box() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let rect = app(&mut h).probe.readings.iter().find(|(id, _)| *id == "wheelbase").map(|(_, r)| *r).expect("wheelbase placed");
    // Outside the drawn box, inside 24 pt around its centre.
    touch_tap(&mut h, pos2(rect.center().x, rect.center().y + 11.5));
    assert_eq!(app(&mut h).panel().map(|p| (p.cmd, p.target)), Some(("dimension", Some("wheelbase"))));
}

#[test]
fn a_handle_under_the_panel_never_answers() {
    let mut h = with_project(vec2(390.0, 844.0));
    mark_touch(&mut h);
    app(&mut h).open_command("primary");
    settle(&mut h);
    let panel = app(&mut h).probe.layout.and_then(|l| l.params).expect("panel");
    let at = handles(&h).into_iter().map(|(_, p)| p).find(|p| panel.shrink(2.0).contains(*p)).expect("a handle under the panel");
    let before = app(&mut h).doc().document.clone();
    touch_drag(&mut h, at, at + vec2(30.0, 0.0));
    assert_eq!(app(&mut h).doc().document, before, "a covered handle changed the document");
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("primary"), "a covered handle moved the panel");
}

#[test]
fn a_handle_at_the_canvas_edge_does_not_answer_above_it() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let work = app(&mut h).probe.canvas.expect("canvas");
    let (id, at) = handles(&h).into_iter().min_by(|a, b| a.1.y.total_cmp(&b.1.y)).expect("handles");
    let shift = at.y - (work.top() + 2.0);
    app(&mut h).doc_mut().views[0].as_mut().expect("view").pan(vec2(0.0, -shift));
    settle(&mut h);
    let at = handles(&h).into_iter().find(|(i, _)| *i == id).expect("the panned handle").1;
    assert!((at.y - (work.top() + 2.0)).abs() < 1.0, "the pan missed: {at:?}");
    let before = app(&mut h).doc().document.clone();
    let above = pos2(at.x, work.top() - 6.0);
    touch_drag(&mut h, above, above + vec2(30.0, 0.0));
    assert_eq!(app(&mut h).doc().document, before, "{id} answered above the canvas");
}

// ----- a drag opens nothing ------------------------------------------------------

#[test]
fn a_drag_on_a_handle_opens_nothing_and_is_one_undo_step() {
    for finger in [true, false] {
        let mut h = with_project(vec2(1440.0, 900.0));
        if finger {
            mark_touch(&mut h);
        }
        let at = handles(&h).into_iter().find(|(i, _)| i == "head").expect("head node").1;
        let before = steps(&mut h);
        let view = app(&mut h).doc().views[0].map(|v| v.center);
        if finger {
            touch_drag(&mut h, at, at + vec2(30.0, 0.0));
        } else {
            drag(&mut h, at, at + vec2(30.0, 0.0));
        }
        assert_eq!(steps(&mut h), before + 1, "finger {finger}");
        assert_eq!(app(&mut h).doc().history.steps().last().map(|s| s.kind.clone()).as_deref(), Some("node"));
        assert!(app(&mut h).panel().is_none(), "finger {finger}: a drag opened a panel");
        assert_eq!(app(&mut h).doc().views[0].map(|v| v.center), view, "finger {finger}: a handle drag panned");
    }
}

#[test]
fn a_mouse_click_on_a_node_opens_its_field() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let at = handles(&h).into_iter().find(|(i, _)| i == "head").expect("head node").1;
    click(&mut h, at);
    check_opened(&mut h, "head", "mouse");
}

#[test]
fn a_cancelled_touch_drag_goes_back() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let at = handles(&h).into_iter().find(|(i, _)| i == "head").expect("head node").1;
    let before = app(&mut h).doc().document.clone();
    let count = steps(&mut h);
    touch_hold(&mut h, at, at + vec2(30.0, 0.0));
    assert!(app(&mut h).doc().document != before, "the drag changed nothing");
    touch(&mut h, 0, TouchPhase::Cancel, at + vec2(30.0, 0.0));
    h.event(Event::PointerGone);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document, before, "the cancelled drag kept its value");
    assert_eq!(steps(&mut h), count);
    assert!(app(&mut h).drag.is_none());
}

// ----- a moved dimension line ------------------------------------------------------

#[test]
fn a_moved_line_survives_taps_near_it_and_tiny_drags() {
    for finger in [true, false] {
        let mut h = with_project(vec2(390.0, 844.0));
        if finger {
            mark_touch(&mut h);
        }
        let label = |h: &mut Harness<'static, State>| app(h).probe.readings.iter().find(|(id, _)| *id == "wheelbase").expect("label").1;
        let grip = |h: &mut Harness<'static, State>| app(h).probe.grips.iter().find(|(id, _)| *id == "wheelbase").expect("grip").1.clone();
        // A point on the line, clear of the label.
        let on_line = |h: &mut Harness<'static, State>| {
            let (r, g) = (label(h), grip(h));
            g.windows(2)
                .flat_map(|w| (1..10).map(move |i| w[0] + (w[1] - w[0]) * (i as f32 / 10.0)))
                .find(|p| !r.expand(14.0).contains(*p) && handles(h).iter().all(|(_, q)| q.distance(*p) > 14.0))
                .expect("a free point on the line")
        };
        let at = on_line(&mut h);
        if finger {
            touch_drag(&mut h, at, at + vec2(0.0, 44.0));
        } else {
            drag(&mut h, at, at + vec2(0.0, 44.0));
        }
        let pinned = sd::layout(&app(&mut h).doc().document);
        assert!(pinned.contains_key("wheelbase"), "finger {finger}: the drag moved no line");
        let (document, count) = (app(&mut h).doc().document.clone(), steps(&mut h));
        let (r, line) = (label(&mut h), on_line(&mut h));
        for p in [pos2(r.left() - 2.0, r.center().y), pos2(r.left() - 10.0, r.center().y), line, line + vec2(0.0, 10.0)] {
            if finger {
                touch_tap(&mut h, p);
                touch_tap(&mut h, p);
            } else {
                click(&mut h, p);
            }
            close(&mut h);
            assert_eq!(app(&mut h).doc().document, document, "finger {finger}: a tap at {p:?} changed the project");
        }
        for travel in [3.0, 5.0] {
            let line = on_line(&mut h);
            if finger {
                touch_drag(&mut h, line, line + vec2(0.0, travel));
            } else {
                drag(&mut h, line, line + vec2(0.0, travel));
            }
            assert_eq!(app(&mut h).doc().document, document, "finger {finger}: a {travel} pt drag changed the project");
        }
        assert_eq!(steps(&mut h), count, "finger {finger}");
    }
}

// ----- moving the view -----------------------------------------------------------

/// Two fingers 80 px apart around `centre`, moved together by `delta`.
fn pinch(h: &mut Harness<'static, State>, centre: Pos2, delta: Vec2) {
    for (phase, c) in [(TouchPhase::Start, centre), (TouchPhase::Move, centre), (TouchPhase::Move, centre + delta), (TouchPhase::End, centre + delta)] {
        touch(h, 0, phase, c - vec2(40.0, 0.0));
        touch(h, 1, phase, c + vec2(40.0, 0.0));
        h.event(Event::PointerMoved(c - vec2(40.0, 0.0)));
        h.step();
    }
    h.event(Event::PointerGone);
    settle(h);
}

#[test]
fn two_fingers_pan_and_zoom() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let c = app(&mut h).probe.canvas.expect("canvas").center();
    let view = app(&mut h).doc().views[0].expect("view");
    let two = |h: &mut Harness<'static, State>, phase, centre: Pos2, half: f32| {
        touch(h, 0, phase, centre - vec2(half, 0.0));
        touch(h, 1, phase, centre + vec2(half, 0.0));
        h.event(Event::PointerMoved(centre - vec2(half, 0.0)));
        h.step();
    };
    two(&mut h, TouchPhase::Start, c, 40.0);
    two(&mut h, TouchPhase::Move, c, 40.0);
    two(&mut h, TouchPhase::Move, c + vec2(80.0, 50.0), 40.0);
    let panned = app(&mut h).doc().views[0].expect("view");
    assert!(panned.center != view.center, "two fingers did not pan");
    assert!((panned.scale - view.scale).abs() < 1e-3, "a pan changed the zoom");
    two(&mut h, TouchPhase::Move, c + vec2(80.0, 50.0), 90.0);
    let zoomed = app(&mut h).doc().views[0].expect("view");
    assert!(zoomed.scale > view.scale * 1.2, "pinch did not zoom: {} -> {}", view.scale, zoomed.scale);
    two(&mut h, TouchPhase::End, c, 90.0);
}

#[test]
fn one_finger_pans_the_empty_canvas() {
    let mut h = with_project(vec2(1440.0, 900.0));
    mark_touch(&mut h);
    let work = app(&mut h).probe.canvas.expect("canvas");
    let empty = pos2(work.center().x, work.bottom() - 90.0);
    let view = app(&mut h).doc().views[0].expect("view");
    let document = app(&mut h).doc().document.clone();
    touch_drag(&mut h, empty, empty - vec2(60.0, 40.0));
    let panned = app(&mut h).doc().views[0].expect("view");
    assert!(panned.center != view.center, "one finger did not pan");
    assert_eq!(app(&mut h).doc().document, document);
    // A mouse drag on empty canvas still does nothing to the view.
    let mut h = with_project(vec2(1440.0, 900.0));
    let view = app(&mut h).doc().views[0].expect("view");
    drag(&mut h, empty, empty - vec2(60.0, 40.0));
    assert_eq!(app(&mut h).doc().views[0].expect("view").center, view.center);
}

// ----- words -----------------------------------------------------------------------

#[test]
fn a_mouse_is_told_to_click_a_node() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let at = handles(&h).into_iter().find(|(i, _)| i == "head").expect("head node").1;
    h.event(Event::PointerMoved(at));
    for _ in 0..90 {
        h.step();
    }
    let lang = app(&mut h).lang();
    assert!(h.query_by_label_contains(lang.t("node_click_hint")).is_some(), "no click hint");
    assert!(h.query_by_label_contains(lang.t("node_tap_hint")).is_none(), "a mouse was told to tap");
}

#[test]
fn canvas_hint_keys_exist_in_all_six_languages() {
    for key in ["node_tap_hint", "node_click_hint"] {
        for lang in Lang::ALL {
            assert!(lang.has(key), "{key} missing in {lang:?}");
            assert!(!lang.t(key).is_empty(), "{key} empty in {lang:?}");
        }
    }
    assert!(!Lang::En.has("reading_line_tap_hint"), "the reset tap is gone, so is its hint");
}

/// Title rows as laid out in the header, whether they were cut, and the size.
type Titles = std::collections::BTreeMap<String, (Vec<String>, bool, f32)>;

#[test]
fn every_panel_title_is_whole() {
    let mut broken = Vec::new();
    // A 390x844 phone at 100 % and at 150 %.
    for (w, height) in [(390.0, 844.0), (260.0, 563.0)] {
        for lang in Lang::ALL {
            let mut h = harness(vec2(w, height), Some(lang));
            h.step();
            app(&mut h).open_sample();
            settle(&mut h);
            let ctx = h.ctx.clone();
            let mut seen = Titles::new();
            let panels = bikecraft_egui::commands::COMMANDS.iter().filter(|c| matches!(c.run, bikecraft_egui::commands::Run::Panel { .. }));
            for cmd in panels {
                app(&mut h).close_panel();
                app(&mut h).answer_pending(Some(false));
                ctx.data_mut(|d| d.remove::<Titles>(Id::NULL.with("panel-titles")));
                app(&mut h).run_command(cmd.id, &ctx);
                settle(&mut h);
                seen.extend(ctx.data(|d| d.get_temp::<Titles>(Id::NULL.with("panel-titles"))).unwrap_or_default());
            }
            assert!(seen.len() > 20, "{lang:?}: only {} titles", seen.len());
            for (title, (rows, elided, size)) in seen {
                let whole = rows.iter().map(|r| r.trim()).collect::<Vec<_>>().join(" ") == title.trim();
                if elided || !whole || size < 12.0 {
                    broken.push(format!("{w} {lang:?} {title:?} -> {rows:?} elided={elided} {size}"));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn touch_tap_on_a_plan_bend_opens_its_number() {
    let mut h = harness(vec2(1650.0, 962.0), None);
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
    // A second tap, with the number already focused, must not take the focus away.
    let at = app(&mut h).probe.handles[0].center();
    touch_tap(&mut h, at);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "the second tap lost the bend's number");
}
