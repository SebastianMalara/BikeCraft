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
use bikecraft_ui_kit::panels::TreeMode;
use egui::{Event, Id, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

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

/// Component handles whose panel has no field for the number: the saddle handle
/// reports the post's exposed length, the stem handle the spacers under it.
const NO_FIELD: [(&str, &str); 2] = [("saddle", "exposed_length_mm"), ("stem", "spacer_stack_mm")];

/// The tube of a handle that no panel has a field for: a finger's tap opens the tube's panel,
/// where it is the nearest handle.
fn tube_of(id: &str) -> Option<&str> {
    match id.split(':').collect::<Vec<_>>()[..] {
        ["top_head_joint" | "top_seat_joint"] => Some("top_tube"),
        ["down_head_joint"] => Some("down_tube"),
        ["bend", tube @ "seat_tube", _] => Some(tube),
        _ => None,
    }
}

/// A panel and, when it has one, the field of the number.
type Want = (&'static str, Option<Id>);

/// What the handle `id` opens: a component its own panel, on the field of the
/// handle's number (the last part of its id).
fn wanted(h: &mut Harness<'static, State>, id: &str) -> Option<Want> {
    let (component, drivers) = drivers(h, id);
    let Some(component) = component else { return expected(&drivers).map(|(cmd, field)| (cmd, Some(field))) };
    let kind = component.split(':').next().unwrap_or_default();
    let cmd = match kind {
        "fork" => "fork",
        "headset" => "headset",
        "stem" => "stem",
        "handlebar" => "handlebar",
        "saddle" => "saddle",
        "post" => "seatpost",
        "wheel.front" | "wheel.rear" => "wheels",
        "brake" => "brakes",
        "crankset" => "cranks",
        "chain" => "chain",
        "pedals" => "pedals",
        "chainring" | "cassette" => "chainrings",
        other => panic!("{id}: no panel listed here for {other}"),
    };
    let key = id.rsplit('/').next().unwrap_or_default();
    Some((cmd, (!NO_FIELD.contains(&(kind, key))).then(|| Id::NULL.with(("form-field", key)))))
}

/// The open panel and focused field are `want`, and the field is in view.
fn check_panel(h: &mut Harness<'static, State>, want: Want, what: &str) {
    let (cmd, field) = want;
    assert_eq!(app(h).panel().map(|p| p.cmd), Some(cmd), "{what}: wrong panel");
    let Some(field) = field else { return };
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{what}: its field is not focused");
    let panel = app(h).probe.layout.and_then(|l| l.params).expect("panel");
    let rect = h.ctx.read_response(field).expect("the focused field is drawn").rect;
    assert!(panel.expand(1.0).contains_rect(rect), "{what}: the field {rect:?} is outside the panel {panel:?}");
}

/// What a tap on the handle `id` must have done.
fn check_opened(h: &mut Harness<'static, State>, id: &str, what: &str) {
    match wanted(h, id) {
        Some(want) => check_panel(h, want, &format!("{what} {id}")),
        None => match tube_of(id) {
            Some(tube) => {
                assert_eq!(app(h).panel().map(|p| p.cmd), Some("dimension"), "{what} {id}");
                assert_eq!(app(h).doc().selected.as_deref(), Some(tube), "{what} {id}");
                assert!(!h.ctx.text_edit_focused(), "{what} {id}: a field took the focus");
            }
            None => assert_eq!(app(h).panel().map(|p| p.cmd), None, "{what} {id}: has no field anywhere, yet a panel opened"),
        },
    }
}

/// The nearest things in reach of a finger at `p` that open something: handles
/// (from their drawn edge) and labels, more than one when they are as near.
fn openers(h: &mut Harness<'static, State>, p: Pos2) -> Vec<Want> {
    let mut found: Vec<(f32, f32, Want)> = Vec::new();
    let discs = app(h).probe.handles.clone();
    for ((id, at), disc) in handles(h).into_iter().zip(discs) {
        let (radius, d) = (disc.width() / 2.0, p - at);
        if d.x.abs() > radius.max(12.0) || d.y.abs() > radius.max(12.0) {
            continue;
        }
        if let Some(want) = wanted(h, &id).or_else(|| tube_of(&id).map(|_| ("dimension", None))) {
            found.push(((d.length() - radius).max(0.0), d.length(), want));
        }
    }
    for (id, r) in app(h).probe.readings.clone() {
        if Rect::from_center_size(r.center(), r.size().max(Vec2::splat(24.0))).contains(p) {
            let (cmd, field) = expected(&[id.to_owned()]).expect("a label opens its number");
            found.push((r.distance_to_pos(p), r.center().distance(p), (cmd, Some(field))));
        }
    }
    let Some(best) = found.iter().map(|f| (f.0, f.1)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))) else {
        return Vec::new();
    };
    found.into_iter().filter(|f| (f.0 - best.0).abs() < 0.5 && (f.1 - best.1).abs() < 0.5).map(|f| f.2).collect()
}

/// The open panel and focused field are one of `want`.
fn check_one_of(h: &mut Harness<'static, State>, want: &[Want], what: &str) {
    let cmd = app(h).panel().map(|p| p.cmd);
    let focused = h.ctx.memory(|m| m.focused());
    let hit = want.iter().find(|w| Some(w.0) == cmd && (w.1.is_none() || w.1 == focused));
    assert!(hit.is_some(), "{what}: opened {cmd:?} {focused:?}, the nearest are {want:?}");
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

/// Where the drawing stands beside the fields, a tap shows its field and, inside
/// the panel, the letters under the drawing; focusing the field again moves nothing,
/// and brings the letters back once the drawing has been scrolled away.
#[test]
fn a_tap_beside_the_fields_shows_the_field_and_its_letter() {
    // The last is 844x390 with text at 150 %, where a column beside the fields scrolls.
    for size in [vec2(844.0, 390.0), vec2(667.0, 375.0), vec2(667.0, 340.0), vec2(563.0, 260.0)] {
        let mut beside = 0;
        let mut sample = with_project(size);
        mark_touch(&mut sample);
        let ids: Vec<String> = handles(&sample).into_iter().map(|(id, _)| id).collect();
        for id in ids {
            let Some(want @ (_, Some(_))) = wanted(&mut sample, &id) else { continue };
            // A fresh app each time: a Primary panel scrolled by an earlier case can
            // scroll past the field, with or without a tap.
            let mut h = with_project(size);
            mark_touch(&mut h);
            for turn in ["first", "second"] {
                // A panel as wide as the canvas leaves no handle to tap a second time.
                if turn == "second" && app(&mut h).probe.layout.expect("layout").free.width() < 24.0 {
                    break;
                }
                // An open panel may cover the handle: the user pans it into the free strip.
                let at = reveal(&mut h, &id);
                if turn == "first" {
                    // The first tap is on a drawing fitted beside the rail.
                    assert_eq!(app(&mut h).probe.layout.expect("layout").tree_mode, TreeMode::Rail, "{size:?} {id}");
                }
                touch_tap(&mut h, at);
                let what = format!("{size:?} {turn} {id}");
                // Every handle here answers for itself: none is expected to give way to a neighbour.
                check_panel(&mut h, want, &what);
                let layout = app(&mut h).probe.layout.expect("layout");
                if !layout.params_columns {
                    continue;
                }
                beside += 1;
                // A side-by-side panel takes the rail's height too: the rail is away while it scrolls.
                assert_eq!(layout.tree_mode, TreeMode::Hidden, "{what}");
                let panel = layout.params.expect("panel");
                let field = want.1.expect("field");
                // The letters in the drawing's column, left of the fields.
                let letters = |h: &Harness<'static, State>| {
                    let edge = h.ctx.read_response(field).expect("field").rect.left();
                    h.query_all(
                        egui_kittest::kittest::By::new()
                            .predicate(|n| n.label().is_some_and(|l| ('A'..='Z').any(|c| l.starts_with(&format!("{c} \u{2014} "))))),
                    )
                    .map(|n| n.rect())
                    .filter(|r| r.right() < edge)
                    .collect::<Vec<Rect>>()
                };
                // Under the panel's header and above its lower edge.
                let shown = |found: &[Rect], when: &str| {
                    assert!(!found.is_empty(), "{what} {when}: no letter beside the fields");
                    for r in found {
                        assert!(
                            r.top() >= panel.top() + 36.0 && r.bottom() <= panel.bottom(),
                            "{what} {when}: letter at {r:?}, panel {panel:?}"
                        );
                    }
                };
                let refocus = |h: &mut Harness<'static, State>| {
                    h.ctx.memory_mut(|m| m.surrender_focus(field));
                    settle(h);
                    h.ctx.memory_mut(|m| m.request_focus(field));
                    settle(h);
                };
                let tapped = letters(&h);
                shown(&tapped, "after the tap");
                refocus(&mut h);
                assert_eq!(tapped, letters(&h), "{what}: focusing the field again moves the letters, panel {panel:?}");
                for scroll in [-400.0, 400.0] {
                    h.event(Event::PointerMoved(pos2(panel.left() + panel.width() * 0.2, panel.center().y)));
                    h.event(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0.0, scroll),
                        phase: TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: Modifiers::NONE,
                    });
                    settle(&mut h);
                    refocus(&mut h);
                    shown(&letters(&h), &format!("after a scroll of {scroll}"));
                }
            }
        }
        assert!(beside > 0, "{size:?}: nothing was checked");
    }
}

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
            let neighbours = if wanted(&mut h, &id).is_none() && tube_of(&id).is_none() { openers(&mut h, at) } else { Vec::new() };
            touch_tap(&mut h, at);
            if neighbours.is_empty() {
                check_opened(&mut h, &id, name);
            } else {
                check_one_of(&mut h, &neighbours, &format!("{name} beside {id}"));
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

/// A tap near the junction handles opens the nearest of what is in reach, a number or a tube.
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
                    let want = openers(&mut h, p);
                    assert!(!want.is_empty(), "{w}x{height} {id} {x},{y}: nothing to open in reach");
                    touch_tap(&mut h, p);
                    check_one_of(&mut h, &want, &format!("{w}x{height} {id} {x},{y}"));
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
    // The last two sizes are phones; 260x563 is 390x844 at 150 %.
    for (w, height) in [(1440.0, 900.0), (360.0, 740.0), (260.0, 563.0)] {
        let mut h = with_project(vec2(w, height));
        mark_touch(&mut h);
        // The headset stack is a low field in its panel.
        for id in ["head", "seat_top", "component/headset/lower_headset_stack", "head", "head", "component/fork/fork_offset", "seat_top"] {
            let at = reveal(&mut h, id);
            touch_tap(&mut h, at);
            check_opened(&mut h, id, &format!("{w}x{height} panel open"));
        }
        // The same for a label's own panel, tapped twice.
        close(&mut h);
        for _ in 0..2 {
            let at = app(&mut h).probe.readings.iter().find(|(i, _)| *i == "head_length").map(|(_, r)| r.center());
            let Some(at) = at.filter(|at| app(&mut h).probe.layout.and_then(|l| l.params).is_none_or(|p| !p.contains(*at))) else { break };
            touch_tap(&mut h, at);
            assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("reading-field", "head_length"))), "{w}x{height}");
        }
    }
}

/// Where the handle `id` is, panned into the uncovered part of the canvas first
/// if the tree or a panel lies over it.
fn reveal(h: &mut Harness<'static, State>, id: &str) -> Pos2 {
    let at =
        |h: &Harness<'static, State>| handles(h).into_iter().find(|(i, _)| i == id).map(|(_, p)| p).unwrap_or_else(|| panic!("no {id}"));
    let layout = app(h).probe.layout.expect("layout");
    let free = layout.free;
    // In a low window the rail's further columns lie over the free canvas, and win the tap.
    let rail = layout.tree.filter(|_| layout.tree_mode == TreeMode::Rail).map_or(Rect::NOTHING, |r| r.expand(12.0));
    let p = at(h);
    // A low strip has the view bar over its lower part: keep to its top.
    let mut spot = pos2(free.center().x, free.top() + free.height().min(120.0) / 4.0);
    if rail.contains(spot) {
        spot.x = rail.right() + 12.0;
    }
    if free.shrink(12.0).contains(p) && !rail.contains(p) && (free.height() >= 120.0 || p.y <= spot.y + 8.0) {
        return p;
    }
    let delta = spot - p;
    app(h).doc_mut().views[0].as_mut().expect("view").pan(delta);
    settle(h);
    at(h)
}

/// The mouse click and the finger tap, once and again, on every component handle.
#[test]
fn a_component_handle_focuses_its_number_by_finger_and_mouse() {
    for finger in [true, false] {
        let mut h = with_project(vec2(1440.0, 900.0));
        for name in ["albarda-m", "advanced-tubing", "longtail-wizard-project"] {
            load_example(&mut h, name);
            if finger {
                mark_touch(&mut h);
            }
            app(&mut h).doc_mut().views[0] = None;
            close(&mut h);
            let ids: Vec<String> = handles(&h).into_iter().map(|(id, _)| id).filter(|id| id.starts_with("component/")).collect();
            assert!(!ids.is_empty(), "{name}: no component handles");
            for id in ids {
                for turn in ["first", "second"] {
                    let at = reveal(&mut h, &id);
                    if finger {
                        touch_tap(&mut h, at);
                    } else {
                        click(&mut h, at);
                    }
                    check_opened(&mut h, &id, &format!("{name} finger {finger} {turn}"));
                }
                close(&mut h);
            }
        }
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
    // The chainstay plan keeps its own view.
    let size = vec2(1650.0, 962.0);
    let turned = vec2(1100.0, 962.0);
    for gesture in ["none", "one finger", "two fingers", "wheel", "off screen"] {
        let mut h = open_plan(size);
        if gesture != "wheel" {
            mark_touch(&mut h);
        }
        let work = app(&mut h).probe.canvas.expect("canvas");
        let free = pos2(work.left() + 260.0, work.bottom() - 160.0);
        let fitted = app(&mut h).doc().plan_view.expect("plan view");
        match gesture {
            "one finger" => touch_drag(&mut h, free, free + vec2(60.0, -40.0)),
            "two fingers" => pinch(&mut h, free, vec2(60.0, -40.0)),
            "wheel" => {
                h.event(Event::PointerMoved(free));
                h.event(Event::Zoom(1.3));
                settle(&mut h);
            }
            "off screen" => {
                app(&mut h).doc_mut().plan_view.as_mut().expect("plan view").pan(vec2(9000.0, 0.0));
                settle(&mut h);
            }
            _ => {}
        }
        let moved = app(&mut h).doc().plan_view.expect("plan view");
        assert_eq!(moved != fitted, gesture != "none", "plan {gesture}: moved");
        for (turn, size) in [("turned", turned), ("turned back", size)] {
            h.set_size(size);
            settle(&mut h);
            let after = app(&mut h).doc().plan_view.expect("plan view");
            match gesture {
                "none" => assert_eq!(after == fitted, turn == "turned back", "plan nobody moved, {turn}: not refitted"),
                "off screen" => assert!(after != moved, "plan off screen, {turn}: not refitted"),
                _ => assert!(after == moved, "plan {gesture}, {turn}: a moved view was fitted again"),
            }
        }
    }
}

/// The chainstay plan of a project with one bend.
fn open_plan(size: Vec2) -> Harness<'static, State> {
    let mut h = harness(size, None);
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
    h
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
    for (phase, c) in
        [(TouchPhase::Start, centre), (TouchPhase::Move, centre), (TouchPhase::Move, centre + delta), (TouchPhase::End, centre + delta)]
    {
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
    let mut h = open_plan(vec2(1650.0, 962.0));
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

/// Type into the first field of the main dimensions: the next panel must ask first.
fn typed_primary(h: &mut Harness<'static, State>, value: &str) {
    close(h);
    app(h).open_command("primary");
    settle(h);
    app(h).panel_mut().expect("primary").draft[0] = value.to_owned();
    settle(h);
}

/// The question keeps the old panel; Discard and Apply open the new one on the tapped number.
#[test]
fn a_number_tapped_over_typed_values_opens_on_its_field_after_the_answer() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let mut kinds = std::collections::BTreeSet::new();
    for name in ["albarda-m", "advanced-tubing", "longtail-wizard-project"] {
        load_example(&mut h, name);
        mark_touch(&mut h);
        app(&mut h).doc_mut().views[0] = None;
        close(&mut h);
        // One handle for each panel that is not the typed one, and one label.
        let mut targets: Vec<(String, Option<&'static str>)> = Vec::new();
        for (id, _) in handles(&h) {
            if let Some((cmd, Some(_))) = wanted(&mut h, &id) {
                if cmd != "primary" && !targets.iter().any(|t| t.1 == Some(cmd)) {
                    targets.push((id, Some(cmd)));
                }
            }
        }
        targets.push(("head_length".into(), None));
        for (id, _) in targets {
            for answer in [Some(false), Some(true), None] {
                let what = format!("{name} {id} {answer:?}");
                load_example(&mut h, name);
                mark_touch(&mut h);
                typed_primary(&mut h, "401");
                let label = app(&mut h).probe.readings.iter().find(|(i, _)| *i == id).map(|(_, r)| r.center());
                if label.is_none() && !handles(&h).iter().any(|(i, _)| *i == id) {
                    continue;
                }
                let at = label.unwrap_or_else(|| reveal(&mut h, &id));
                let near = openers(&mut h, at);
                let before = app(&mut h).panel().map(|p| (p.cmd, p.opened, p.draft.clone(), p.focus));
                touch_tap(&mut h, at);
                // A handle beside a label may answer for one the panel already holds.
                if app(&mut h).pending_cmd.is_none() {
                    continue;
                }
                assert_eq!(app(&mut h).panel().map(|p| (p.cmd, p.opened, p.draft.clone(), p.focus)), before, "{what}: asked");
                app(&mut h).answer_pending(answer);
                settle(&mut h);
                settle(&mut h);
                assert!(app(&mut h).pending_cmd.is_none(), "{what}: still asking");
                if answer.is_none() {
                    assert_eq!(app(&mut h).panel().map(|p| (p.cmd, p.opened, p.draft.clone(), p.focus)), before, "{what}");
                } else {
                    check_one_of(&mut h, &near, &what);
                    kinds.insert(app(&mut h).panel().map(|p| p.cmd));
                }
            }
        }
    }
    assert!(kinds.len() >= 4, "only {kinds:?} were opened through the question");
}

/// The junctions and the seat tube's bend have no field: alone, a tap opens their tube.
#[test]
fn a_handle_without_a_field_opens_its_tube() {
    let mut h = with_project(vec2(1440.0, 900.0));
    let mut seen = std::collections::BTreeSet::new();
    for name in ["albarda-m", "advanced-tubing", "mixte-curved-host-study", "longtail-wizard-project"] {
        load_example(&mut h, name);
        mark_touch(&mut h);
        app(&mut h).doc_mut().views[0] = None;
        close(&mut h);
        // Zoomed in, clear of the labels and the panels.
        for id in handles(&h).into_iter().map(|(id, _)| id).filter(|id| tube_of(id).is_some()) {
            let at = handles(&h).into_iter().find(|(i, _)| *i == id).expect("handle").1;
            let view = app(&mut h).doc_mut().views[0].expect("view");
            app(&mut h).doc_mut().views[0].as_mut().expect("view").pan(pos2(600.0, 450.0) - at);
            let canvas = app(&mut h).probe.canvas.expect("canvas");
            app(&mut h).doc_mut().views[0].as_mut().expect("view").zoom_at(canvas, pos2(600.0, 450.0), 6.0);
            settle(&mut h);
            let at = handles(&h).into_iter().find(|(i, _)| *i == id).expect("handle").1;
            // In some of the examples a seat tube bend has a number of its own.
            if wanted(&mut h, &id).is_some() {
                app(&mut h).doc_mut().views[0] = Some(view);
                settle(&mut h);
                continue;
            }
            let what = format!("{name} {id}");
            touch_tap(&mut h, at);
            assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("dimension"), "{what}");
            assert_eq!(app(&mut h).doc().selected.as_deref(), tube_of(&id), "{what}");
            assert!(!h.ctx.text_edit_focused(), "{what}: a field took the focus");
            seen.insert(tube_of(&id).map(str::to_owned));
            close(&mut h);
            app(&mut h).doc_mut().views[0] = Some(view);
            settle(&mut h);
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// The first touch of a session, as a browser delivers it: the touch and its press in one
/// frame, before the app has seen any finger. A handle with no field answers it too.
#[test]
fn the_first_touch_opens_a_handle_without_a_field() {
    for size in [vec2(390.0, 844.0), vec2(844.0, 390.0)] {
        let mut h = with_project(size);
        let at = handles(&h).into_iter().find(|(id, _)| id == "top_head_joint").expect("handle").1;
        // eframe's order, with no pointer move before the press.
        button(&mut h, at, true);
        touch(&mut h, 0, TouchPhase::Start, at);
        h.step();
        button(&mut h, at, false);
        h.event(Event::PointerGone);
        touch(&mut h, 0, TouchPhase::End, at);
        settle(&mut h);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("dimension"), "{size}");
        assert_eq!(app(&mut h).doc().selected.as_deref(), Some("top_tube"), "{size}");
    }
}

/// A tap opens the panel of the nearest handle, one with a field or not.
#[test]
fn a_tap_means_the_nearest_centre() {
    let mut h = with_project(vec2(390.0, 844.0));
    mark_touch(&mut h);
    let all = handles(&h);
    let at = |id: &str| all.iter().find(|(i, _)| i == id).expect("handle").1;
    // Both are in reach of the point; the handle with no field is the nearer.
    let (joint, numbered) = (at("top_head_joint"), at("head"));
    let p = joint + (numbered - joint) * 0.3;
    assert!((p - numbered).abs().max_elem() <= 12.0, "{p:?} {numbered:?}");
    touch_tap(&mut h, p);
    assert_eq!(app(&mut h).doc().selected.as_deref(), Some("top_tube"));
}

/// For a finger, a handle with no number of its own is a smaller dot than one that opens a
/// field. A mouse sees what it saw.
#[test]
fn a_finger_sees_a_smaller_dot_where_no_number_stands() {
    let dot = |h: &Harness<'static, State>, at: Pos2| {
        h.output().shapes.iter().fold(0.0_f32, |r, s| match &s.shape {
            egui::Shape::Circle(c) if c.center.distance(at) < 0.1 => r.max(c.radius),
            _ => r,
        })
    };
    let mut tubes = 0;
    for name in [None, Some("advanced-tubing"), Some("mixte-curved-host-study")] {
        let drawn = |finger: bool| {
            let mut h = with_project(vec2(1440.0, 900.0));
            if let Some(name) = name {
                load_example(&mut h, name);
            }
            if finger {
                mark_touch(&mut h);
            }
            h
        };
        let (mouse, mut finger) = (drawn(false), drawn(true));
        for (id, at) in handles(&finger) {
            let want = wanted(&mut finger, &id);
            let fieldless = match want {
                Some((_, field)) => field.is_none(),
                None => tube_of(&id).is_some(),
            };
            let (before, after) = (dot(&mouse, at), dot(&finger, at));
            assert!(before > 0.0, "{name:?} {id}: no dot");
            if fieldless {
                tubes += usize::from(want.is_none());
                assert!(after < before * 0.8, "{name:?} {id}: {after} under a finger, {before} under a mouse");
            } else {
                assert_eq!(after, before, "{name:?} {id}");
            }
        }
    }
    assert!(tubes > 0, "no tube handle was seen");
}

/// A mouse click does nothing on a tube's handle, so assistive tools are not told it can be
/// clicked; a finger's tap opens the tube, and there they are.
#[test]
fn a_handle_a_mouse_only_drags_offers_no_click() {
    for finger in [false, true] {
        let mut h = with_project(vec2(1440.0, 900.0));
        if finger {
            mark_touch(&mut h);
        }
        let (_, at) = handles(&h).into_iter().find(|(id, _)| id == "top_head_joint").expect("handle");
        let clicks: Vec<bool> = h
            .query_all_by_role(egui::accesskit::Role::Slider)
            .filter(|n| n.rect().center().distance(at) < 1.0)
            .map(|n| n.accesskit_node().data().supports_action(egui::accesskit::Action::Click))
            .collect();
        assert_eq!(clicks, [finger], "finger {finger}");
    }
}
