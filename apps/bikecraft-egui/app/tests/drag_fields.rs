//! Inventory test for every handle visible on the drawing (side nodes,
//! component nodes, and plan bends).
//!
//! For each fixture in section 7 row 1 of the plan, taps every visible handle
//! and checks that the tap opens the expected panel and focuses the field that
//! writes the same number. Known gaps are listed in [`KNOWN_GAPS`] by exact
//! handle id with the plan step that closes them; `joint:extra-hosted` and
//! `joint:extra-free` are the lasting exceptions from section 3.4. A listed id
//! that no longer appears or no longer fails fails the test, and so does any
//! unlisted gap. Nothing is skipped by pattern.

use std::collections::{BTreeMap, BTreeSet};

use bikecraft_egui::app::BikeCraftApp;
use bikecraft_egui::settings::Settings;
use bikecraft_presentation::standard_dimensions as sd;
use egui::{Event, Id, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use serde_json::{Value, json};

type State = Option<BikeCraftApp>;

/// Exact handle id -> plan step that closes the gap (or "3.4 lasting").
/// A fixture-qualified key `"fixture::handle_id"` is used only when the same
/// handle id behaves differently on different frame types (e.g. special frames).
const KNOWN_GAPS: &[(&str, &str)] = &[
    // Step 4: Sections panel — tube joints and seat bend
    ("top_head_joint", "step 4 (3.1)"),
    ("down_head_joint", "step 4 (3.1)"),
    ("top_seat_joint", "step 4 (3.1)"),
    // bend:seat_tube:0 is an override bend on seat-tube-override (passes via profile);
    // on standard frames it is the seat-tube bend with no field yet (step 4).
    ("sample::bend:seat_tube:0", "step 4 (3.1)"),
    ("seat-bend::bend:seat_tube:0", "step 4 (3.1)"),
    ("two-bridges::bend:seat_tube:0", "step 4 (3.1)"),
    ("custom-joints::bend:seat_tube:0", "step 4 (3.1)"),
    // Step 2: Routing only
    ("component/saddle/exposed_length_mm", "step 2 (3.5)"),
    ("component/stem/spacer_stack_mm", "step 2 (3.5)"),
    ("step-through::top_head_joint", "step 2 (3.5)"),
    ("step-through::top_seat_joint", "step 2 (3.5)"),
    ("long-john::component/fork/fork_length_mm", "step 2 (3.5)"),
    ("long-john::component/fork/fork_offset_mm", "step 2 (3.5)"),
    ("long-john::component/wheel.front/front_tire_radius_mm", "step 2 (3.5)"),
    ("component/guide:g1/distance_mm", "step 2 (3.5)"),
    ("component/route:r1/diameter_mm", "step 2 (3.5)"),
    // Step 3: Special frames — Fork and Wheels panels
    ("tandem::component/fork/fork_length", "step 3 (3.6)"),
    ("tandem::component/fork/fork_offset", "step 3 (3.6)"),
    ("tandem::component/wheel.front/front_bsd", "step 3 (3.6)"),
    ("tandem::component/wheel.front/front_tire_height", "step 3 (3.6)"),
    ("tandem::component/wheel.rear/rear_bsd", "step 3 (3.6)"),
    ("tandem::component/wheel.rear/rear_tire_height", "step 3 (3.6)"),
    ("long-john::component/wheel.rear/rear_bsd", "step 3 (3.6)"),
    ("long-john::component/wheel.rear/rear_tire_height", "step 3 (3.6)"),
    // Step 6: Stay attachment ends.
    // On longtail/hosted-stays, chain_*:start is hosted on bb_shell and aliases to bb (passes).
    ("two-bridges::stay:chain_left:start", "step 6 (3.2)"),
    ("bridge-caliper::stay:chain_left:start", "step 6 (3.2)"),
    ("stay:chain_left:end", "step 6 (3.2)"),
    ("two-bridges::stay:chain_drive:start", "step 6 (3.2)"),
    ("bridge-caliper::stay:chain_drive:start", "step 6 (3.2)"),
    ("stay:chain_drive:end", "step 6 (3.2)"),
    ("stay:seat_left:start", "step 6 (3.2)"),
    ("stay:seat_left:end", "step 6 (3.2)"),
    ("stay:seat_drive:start", "step 6 (3.2)"),
    ("stay:seat_drive:end", "step 6 (3.2)"),
    // Step 7: Bridges
    ("bridge:chain_bridge:start", "step 7 (3.3)"),
    ("bridge:chain_bridge:end", "step 7 (3.3)"),
    ("bridge:seat_bridge:start", "step 7 (3.3)"),
    ("bridge:seat_bridge:end", "step 7 (3.3)"),
    ("bend:chain_bridge:0", "step 7 (3.3)"),
    ("bend:seat_bridge:0", "step 7 (3.3)"),
    // Bridge-mounted caliper hides mount_radius_mm in the Brakes panel (step 2)
    ("bridge-caliper::component/brake:rear/mount_radius_mm", "step 2 (3.5)"),
    // Lasting exceptions (section 3.4)
    ("joint:extra-hosted", "3.4 lasting"),
    ("joint:extra-free", "3.4 lasting"),
];

fn harness(size: Vec2) -> Harness<'static, State> {
    Harness::builder().with_size(size).with_pixels_per_point(1.0).with_max_steps(12).build_ui_state(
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

fn example(name: &str) -> Value {
    let path = format!("{}/../../../examples/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(path).expect(name)).expect("json")
}

fn rear_triangle_base() -> Value {
    json!({
        "dropouts": {
            "mode": "fixed",
            "left_reference_y_mm": 71.0,
            "drive_reference_y_mm": -71.0,
            "plate_length_mm": 45.0,
            "plate_height_mm": 30.0,
            "plate_thickness_mm": 8.0,
            "axle_diameter_mm": 12.0,
            "slider_min_mm": 0.0,
            "slider_max_mm": 0.0,
            "slider_position_mm": 0.0
        },
        "stays": {
            "chain_left": {
                "diameter_mm": 19.0,
                "wall_mm": 0.9,
                "start_offset_mm": [-15.0, 26.0, 0.0],
                "end_offset_mm": [18.0, 0.0, 0.0],
                "bends": []
            },
            "chain_drive": {
                "diameter_mm": 19.0,
                "wall_mm": 0.9,
                "start_offset_mm": [-15.0, -26.0, 0.0],
                "end_offset_mm": [18.0, 0.0, 0.0],
                "bends": []
            },
            "seat_left": {
                "diameter_mm": 16.0,
                "wall_mm": 0.8,
                "start_offset_mm": [5.0, 14.3, -20.0],
                "end_offset_mm": [18.0, 0.0, 0.0],
                "bends": []
            },
            "seat_drive": {
                "diameter_mm": 16.0,
                "wall_mm": 0.8,
                "start_offset_mm": [5.0, -14.3, -20.0],
                "end_offset_mm": [18.0, 0.0, 0.0],
                "bends": []
            }
        }
    })
}

fn load_doc(h: &mut Harness<'static, State>, doc: Value, name: &str) {
    let err = app(h).engine.validate(&doc).err();
    assert!(app(h).load(doc, None, name, true), "{name} did not load: {err:?}");
    app(h).settings.flags.remove("show_rider");
    app(h).close_panel();
    app(h).doc_mut().views = [None; 2];
    settle(h);
}

fn fixtures(engine: &bikecraft_egui::engine::Engine) -> Vec<(&'static str, Value, bool)> {
    let sample = example("albarda-m");
    let custom_m = example("albarda-custom-m");
    let gravel_mass = example("gravel-mass");
    let gravel_seating = example("gravel-seating");

    // step-through with top tube retained so step_through joint handles exist
    let mut step_through = gravel_seating["frame"].clone();
    step_through["geometry"]["seat_bend_offset"] = json!(0.0);
    step_through["geometry"]["topology"] = json!({
        "omit_top_tube": false,
        "step_through": {
            "spacing_diameters": 1.5,
            "head_offset_mm": 4.0,
            "seat_offset_mm": 8.0
        }
    });

    // longtail
    let longtail = example("longtail-wizard-project");

    // tandem
    let tandem_cfg = example("tandem-two-station-study");
    let tandem = engine
        .operation("project.special_frame.apply", json!({"family": "tandem", "variant": "diamond", "configuration": tandem_cfg}))
        .expect("tandem");

    // long john (includes bucket handles)
    let long_john = engine
        .operation(
            "project.special_frame.apply",
            json!({"family": "long_john", "variant": "diamond", "configuration": {"front_offset_x_mm": 720.0}}),
        )
        .expect("long_john");

    // two bridges with non-zero rise so both bridge ends and bend:<bridge>:0 show
    let mut two_bridges = custom_m.clone();
    let mut rt = rear_triangle_base();
    rt["bridges"] = json!({
        "chain_bridge": {"from_dropout_mm": 340.0, "diameter_mm": 14.0, "wall_mm": 1.0, "rise_mm": 6.0},
        "seat_bridge": {"from_dropout_mm": 320.0, "diameter_mm": 12.0, "wall_mm": 1.0, "rise_mm": 5.0}
    });
    two_bridges["geometry"]["rear_triangle"] = rt;

    // hosted stays (longtail allows start_host without omitting seat_tube;
    // keep a dedicated fixture asserting seat_tube/bb_shell start_host exists)
    let hosted_stays = longtail.clone();

    // seat-tube override with a bend
    let mut seat_override = custom_m.clone();
    seat_override["geometry"]["seat_bend_offset"] = json!(0.0);
    seat_override["geometry"]["tube_overrides"] = json!({
        "seat_tube": {
            "stock_length_mm": 1000.0,
            "source": "Synthetic profile for drag inventory",
            "stations": [
                {"s_mm": 0.0, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": 1.0, "corner_radius_mm": 0.0},
                {"s_mm": 1000.0, "kind": "round", "width_mm": 28.6, "height_mm": 28.6, "wall_mm": 1.0, "corner_radius_mm": 0.0}
            ],
            "bends": [{"fraction": 0.35, "offset_mm": 22.0, "radius_mm": 90.0}]
        }
    });

    // standard bent seat tube (bend:seat_tube:0)
    let mut seat_bend = custom_m.clone();
    seat_bend["geometry"]["seat_bend_height"] = json!(130.0);
    seat_bend["geometry"]["seat_bend_offset"] = json!(20.0);

    // cables (guide and route)
    let cables = engine
        .operation(
            "assembly.cables",
            json!({
                "document": gravel_seating,
                "changes": {
                    "guides": [{"id": "g1", "tube": "down_tube", "reference": "start", "distance_mm": 140.0}],
                    "routes": [{"id": "r1", "waypoints": [[0.0, -50.0, 100.0], [250.0, -20.0, 240.0]], "diameter_mm": 4.0, "bend_radius_mm": 40.0}]
                }
            }),
        )
        .expect("cables");

    // bridge-mounted caliper (rear rim brake on seat_bridge + front disc brake)
    let mut rt_bridge = rear_triangle_base();
    rt_bridge["bridges"] = json!({
        "seat_bridge": {
            "axle_to_hole_face_xz_mm": 330.0,
            "diameter_mm": 16.0,
            "wall_mm": 1.5,
            "rise_mm": 8.0,
            "brake_hole_diameter_mm": 6.0
        }
    });
    let mut bridge_base = gravel_seating.clone();
    bridge_base["frame"]["geometry"]["rear_triangle"] = rt_bridge;
    let bridge_caliper = engine
        .operation(
            "assembly.brakes",
            json!({
                "document": bridge_base,
                "changes": {
                    "front": {},
                    "rear": {"kind": "rim", "bridge_mount": {"bridge": "seat_bridge", "body_side": "positive"}}
                }
            }),
        )
        .expect("bridge_caliper");

    // custom joints: exact lasting exceptions from section 3.4
    let mut custom_joints = custom_m;
    custom_joints["geometry"]["topology"] = json!({
        "omit_top_tube": false,
        "joints": [
            {"id": "extra-hosted", "host": {"tube": "top_tube", "fraction": 0.5}},
            {"id": "extra-free", "position_mm": [200.0, 0.0, 320.0]}
        ]
    });

    // position control on (height and saddle_xy) and off
    let setup = bikecraft_presentation::preview(&gravel_seating, "side", engine.resources()).expect("gravel_seating")["seating_setup_datums"].clone();
    let ext = &setup["extended_saddle_reference"];
    let height_mm = ext
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_f64)
        .map(|v| v * v)
        .sum::<f64>()
        .sqrt();
    let pos_height = engine
        .operation(
            "project.geometry",
            json!({"document": gravel_seating, "seating_changes": {"position_control": {"mode": "height", "height_mm": height_mm}}}),
        )
        .expect("pos_height");
    let pos_xy = engine
        .operation(
            "project.geometry",
            json!({"document": gravel_seating, "seating_changes": {"position_control": {"mode": "saddle_xy", "x_mm": ext[0], "z_mm": ext[2]}}}),
        )
        .expect("pos_xy");
    let mut pos_off = gravel_seating;
    pos_off["seating"]["position_control"] = Value::Null;

    let mut rider_shown = gravel_mass.clone();
    rider_shown["rider"] = json!({});

    vec![
        ("sample", sample, false),
        ("mounted", gravel_mass, false),
        ("rider-shown", rider_shown, true),
        ("step-through", step_through, false),
        ("longtail", longtail, false),
        ("tandem", tandem, false),
        ("long-john", long_john, false),
        ("two-bridges", two_bridges, false),
        ("hosted-stays", hosted_stays, false),
        ("seat-tube-override", seat_override, false),
        ("seat-bend", seat_bend, false),
        ("cables", cables, false),
        ("bridge-caliper", bridge_caliper, false),
        ("custom-joints", custom_joints, false),
        ("position-control-height", pos_height, false),
        ("position-control-xy", pos_xy, false),
        ("position-control-off", pos_off, false),
    ]
}

fn click(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    settle(h);
}

fn touch_tap(h: &mut Harness<'static, State>, at: Pos2) {
    h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase: TouchPhase::Start, pos: at, force: None });
    h.event(Event::PointerMoved(at));
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.event(Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase: TouchPhase::End, pos: at, force: None });
    h.event(Event::PointerGone);
    settle(h);
}

fn canvas_handles(h: &Harness<'static, State>) -> Vec<(String, Pos2)> {
    h.ctx.data(|d| d.get_temp::<Vec<(String, Pos2)>>(Id::NULL.with("canvas-handle-ids"))).unwrap_or_default()
}

/// Independent expectation for the panel and focused field a handle must open.
fn expected_target(app: &BikeCraftApp, node_id: &str) -> (&'static str, Id) {
    let drawing = &app.doc().drawing;
    let node = drawing.nodes.iter().chain(&drawing.component_nodes).find(|n| n.id == node_id).expect("node");
    let field = |key: &str| Id::NULL.with(("form-field", key));
    if let Some(component) = &node.component {
        let key = node_id.rsplit('/').next().unwrap_or_default();
        let kind = component.split(':').next().unwrap_or_default();
        let special = app.doc().document["special_frame"]["family"].as_str();
        if special == Some("long_john") {
            match kind {
                "fork" | "wheel.front" | "bucket" => return ("long_john", field(key)),
                _ => {}
            }
        }
        return match (kind, key) {
            ("saddle", "exposed_length_mm") => ("seatpost", field("exposed_length_mm")),
            ("stem", "spacer_stack_mm") => ("headset", field("spacer_stack_mm")),
            ("guide", "distance_mm") => ("routing", field("g.distance_mm")),
            ("route", "diameter_mm") => ("routing", field("r.diameter_mm")),
            ("fork", _) => ("fork", field(key)),
            ("headset", _) => ("headset", field(key)),
            ("stem", _) => ("stem", field(key)),
            ("handlebar", _) => ("handlebar", field(key)),
            ("saddle", _) => ("saddle", field(key)),
            ("post", _) => ("seatpost", field(key)),
            ("wheel.front" | "wheel.rear", _) => ("wheels", field(key)),
            ("brake", _) => ("brakes", field(key)),
            ("fender", _) => ("fenders", field(key)),
            ("accessory", _) => ("bottles", field(key)),
            ("rack", _) => ("rack", field(key)),
            ("pump", _) => ("pump", field(key)),
            ("frame_bag" | "rack_load" | "pannier_left" | "pannier_right", _) => ("bags", field(key)),
            ("bucket", _) => ("long_john", field(key)),
            ("crankset", _) => ("cranks", field(key)),
            ("chain", _) => ("chain", field(key)),
            ("pedals", _) => ("pedals", field(key)),
            ("chainring" | "cassette", _) => ("chainrings", field(key)),
            ("front-derailleur" | "rear-derailleur", _) => ("derailleurs", field(key)),
            ("rider", _) => ("posture", field(key)),
            ("shoe_left" | "shoe_right", _) => ("shoes", field(key)),
            other => panic!("{node_id}: unknown component kind {other:?}"),
        };
    }
    let first = node.drivers.iter().find_map(|driver| {
        let key = driver.strip_prefix("v/").unwrap_or(driver);
        if let Some(label) = sd::LABELS.iter().find(|l| l.0 == key) {
            let primary = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"].contains(&label.0);
            return Some(if primary {
                ("primary", Id::NULL.with(("primary-field", label.0)))
            } else {
                ("dimension", Id::NULL.with(("reading-field", label.0)))
            });
        }
        match key.split('/').collect::<Vec<_>>()[..] {
            ["top_joint_inset"] | ["down_joint_inset"] | ["seat_joint_inset"] => Some(("sections", field(key))),
            ["seat_bend_height"] | ["seat_bend_offset"] => Some(("sections", field("seat_bend_height"))),
            ["seat_stay_drop"] => Some(("seatstays", field("seat_stay_drop"))),
            ["longtail", k] => Some(("longtail", field(k))),
            ["rear_triangle", "dropouts", k] => Some(("rear_triangle", field(k))),
            ["topology", "step_through", "head_offset_mm"] => Some(("topology", field("st.head"))),
            ["topology", "step_through", "seat_offset_mm"] => Some(("topology", field("st.seat"))),
            ["topology", "extra_tubes", _, end, "fraction"] => Some(("add_tube", field(&format!("{end}_fraction")))),
            ["tube_overrides", _, "bends", i, leaf] => Some(("profile", field(&format!("b{i}.{leaf}")))),
            ["rear_triangle", "stays", role, "bends", i, leaf] => {
                Some((if role.starts_with("chain") { "chainstays" } else { "seatstays" }, field(&format!("bend:{i}:{leaf}"))))
            }
            ["rear_triangle", "stays", role, "start_host", "fraction"] => {
                Some((if role.starts_with("chain") { "chainstays" } else { "seatstays" }, field("start_host.fraction")))
            }
            ["rear_triangle", "stays", role, end_key, _] if end_key == "start_offset_mm" || end_key == "end_offset_mm" => {
                let end = end_key.strip_suffix("_offset_mm").unwrap();
                Some((if role.starts_with("chain") { "chainstays" } else { "seatstays" }, field(&format!("{end}_offset_x_mm"))))
            }
            ["rear_triangle", "bridges", bridge_id, k] => Some(("rear_triangle", field(&format!("bridge:{bridge_id}:{k}")))),
            ["topology", "joints", ..] => Some(("__no_panel__", Id::NULL.with(("no-field", node_id)))),
            _ => None,
        }
    });
    first.unwrap_or_else(|| panic!("{node_id}: unhandled drivers {:?}", node.drivers))
}

fn known_key(fixture: &str, id: &str) -> Option<&'static str> {
    let qualified = format!("{fixture}::{id}");
    KNOWN_GAPS.iter().find(|(k, _)| *k == qualified).or_else(|| KNOWN_GAPS.iter().find(|(k, _)| *k == id)).map(|(k, _)| *k)
}

fn plan_bends_doc(independent: bool) -> Value {
    let mut plan_doc = example("albarda-custom-m");
    let mut rt = rear_triangle_base();
    let (chain_left, seat_left) = if independent { (16.0, 14.0) } else { (12.0, 10.0) };
    rt["stays"]["chain_left"]["bends"] = json!([{"fraction": 0.4, "offset_y_mm": chain_left, "offset_z_mm": 0.0, "radius_mm": 60.0}]);
    rt["stays"]["chain_drive"]["bends"] = json!([{"fraction": 0.4, "offset_y_mm": -12.0, "offset_z_mm": 0.0, "radius_mm": 60.0}]);
    rt["stays"]["seat_left"]["bends"] = json!([{"fraction": 0.45, "offset_y_mm": seat_left, "offset_z_mm": 0.0, "radius_mm": 60.0}]);
    rt["stays"]["seat_drive"]["bends"] = json!([{"fraction": 0.45, "offset_y_mm": -10.0, "offset_z_mm": 0.0, "radius_mm": 60.0}]);
    plan_doc["geometry"]["rear_triangle"] = rt;
    plan_doc
}

#[test]
fn fixtures_load_and_list_handles() {
    let engine = bikecraft_egui::engine::Engine::new().expect("engine");
    let mut failed = Vec::new();
    for (name, doc, show_rider) in fixtures(&engine) {
        match engine.normalize(&doc).map_err(|e| e.message).and_then(|d| engine.side(&d, "en")) {
            Ok(drawing) => {
                let mut ids: Vec<String> = drawing
                    .nodes
                    .iter()
                    .chain(&drawing.component_nodes)
                    .filter(|n| show_rider || n.component.as_deref() != Some("rider"))
                    .map(|n| n.id.clone())
                    .collect();
                ids.sort();
                println!("FIXTURE {name} ({} handles): {:?}", ids.len(), ids);
            }
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    for independent in [false, true] {
        let plan = plan_bends_doc(independent);
        if let Err(e) = engine.normalize(&plan).map_err(|e| e.message).and_then(|d| engine.side(&d, "en")) {
            failed.push(format!("plan-bends (independent={independent}): {e}"));
        }
    }
    assert!(failed.is_empty(), "fixture errors:\n{}", failed.join("\n"));
}

#[test]
fn every_handle_on_screen_opens_its_panel_and_field() {
    let mut h = harness(vec2(1440.0, 900.0));
    h.step();
    let list = fixtures(&app(&mut h).engine);

    let mut seen_known: BTreeSet<&'static str> = BTreeSet::new();
    let mut unlisted: Vec<String> = Vec::new();
    let mut fixed_known: Vec<String> = Vec::new();
    let mut checked: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut not_drawn: Vec<String> = Vec::new();

    for (name, doc, show_rider) in &list {
        load_doc(&mut h, doc.clone(), name);
        if *show_rider {
            app(&mut h).settings.flags.insert("show_rider".into(), true);
            settle(&mut h);
        }
        let all_handles = canvas_handles(&h);
        let ids: Vec<String> = all_handles.iter().map(|(id, _)| id.clone()).collect();
        let canvas = app(&mut h).probe.canvas.expect("canvas");

        for id in ids {
            // Reset view and close panel before each tap so nothing obscures the handle.
            app(&mut h).close_panel();
            app(&mut h).doc_mut().views = [None; 2];
            settle(&mut h);
            let pos = match canvas_handles(&h).into_iter().find(|(hid, _)| hid == &id) {
                Some((_, p)) if canvas.contains(p) => p,
                _ => {
                    not_drawn.push(format!("{name}::{id}"));
                    continue;
                }
            };
            let (want_cmd, want_field) = expected_target(app(&mut h), &id);
            *checked.entry(name).or_default() += 1;

            click(&mut h, pos);

            let got_cmd = app(&mut h).panel().map(|p| p.cmd);
            let got_focus = h.ctx.memory(|m| m.focused());
            let ok = got_cmd == Some(want_cmd) && got_focus == Some(want_field);

            match known_key(name, &id) {
                Some(k) => {
                    seen_known.insert(k);
                    if ok {
                        fixed_known.push(format!("{name}::{id} (listed as {k})"));
                    }
                }
                None if !ok => {
                    unlisted.push(format!(
                        "{name}::{id} -> want ({want_cmd}, {want_field:?}), got ({got_cmd:?}, {got_focus:?})"
                    ));
                }
                None => {}
            }
        }
    }

    // Plan bends (chainstay and seatstay overhead views, paired and independent)
    let paired_plan = plan_bends_doc(false);
    let independent_plan = plan_bends_doc(true);
    for (label, plan_doc, cases) in [
        (
            "plan-bends-paired",
            &paired_plan,
            vec![
                ("chainstays", "drive", "bend:chainstay_drive:0"),
                ("seatstays", "drive", "bend:seatstay_drive:0"),
            ],
        ),
        (
            "plan-bends-independent",
            &independent_plan,
            vec![
                ("chainstays", "drive", "bend:chainstay_drive:0"),
                ("chainstays", "left", "bend:chainstay_left:0"),
                ("seatstays", "drive", "bend:seatstay_drive:0"),
                ("seatstays", "left", "bend:seatstay_left:0"),
            ],
        ),
    ] {
        for (cmd, side, id) in cases {
            load_doc(&mut h, plan_doc.clone(), label);
            app(&mut h).open_command(cmd);
            app(&mut h).form_select("diagram_view", "plan".into());
            app(&mut h).form_select("side", side.into());
            settle(&mut h);
            let handle_id = Id::NULL.with(("plan-bend", app(&mut h).doc().id, id));
            let Some(pos) = h.ctx.read_response(handle_id).map(|r| r.rect.center()) else {
                panic!("{label}::{id} not drawn inside canvas");
            };
            *checked.entry(label).or_default() += 1;
            touch_tap(&mut h, pos);
            let want_field = Id::NULL.with(("form-field", "bend:0:offset_y_mm"));
            let got_cmd = app(&mut h).panel().map(|p| p.cmd);
            let got_focus = h.ctx.memory(|m| m.focused());
            let ok = got_cmd == Some(cmd) && got_focus == Some(want_field);
            match known_key(label, id) {
                Some(k) => {
                    seen_known.insert(k);
                    if ok {
                        fixed_known.push(format!("{label}::{id} (listed as {k})"));
                    }
                }
                None if !ok => {
                    unlisted.push(format!(
                        "{label}::{id} -> want ({cmd}, {want_field:?}), got ({got_cmd:?}, {got_focus:?})"
                    ));
                }
                None => {}
            }
        }
    }

    let stale_known: Vec<&str> = KNOWN_GAPS.iter().map(|(k, _)| *k).filter(|k| !seen_known.contains(k)).collect();

    println!("Checked handle counts per fixture: {checked:?}");
    if !not_drawn.is_empty() {
        println!("Not drawn inside canvas ({}):\n  {}", not_drawn.len(), not_drawn.join("\n  "));
    }
    if !unlisted.is_empty() {
        println!("UNLISTED GAPS ({}):\n  {}", unlisted.len(), unlisted.join("\n  "));
    }
    if !fixed_known.is_empty() {
        println!("KNOWN GAPS THAT NOW PASS ({}):\n  {}", fixed_known.len(), fixed_known.join("\n  "));
    }
    if !stale_known.is_empty() {
        println!("STALE KNOWN_GAPS ({}):\n  {}", stale_known.len(), stale_known.join("\n  "));
    }

    assert!(
        unlisted.is_empty() && fixed_known.is_empty() && stale_known.is_empty(),
        "inventory mismatch: {} unlisted, {} fixed, {} stale",
        unlisted.len(),
        fixed_known.len(),
        stale_known.len()
    );
}
