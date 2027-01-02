//! Inventory test for every handle visible on the drawing (side nodes,
//! component nodes, and plan bends), split into parallel tests by fixture group.
//!
//! - Reconciles the handle set of the solved scene with the drawn one, pins the
//!   handles that make each fixture what it is, and runs a 390x844 finger pass
//!   (crowded, zoomed in, and no-number handles).
//! - For each distinct [`Route`] in a group, types the dragged number into the
//!   focused field and compares the whole document with the drag transaction;
//!   a refused route is not proven. Repeated occurrences verify panel, selectors,
//!   focus, and editability.
//! - Matches exact `(fixture, handle_id)` pairs against [`KNOWN_GAPS`] with what
//!   happens today and the plan step, both ways. `joint:extra-hosted` and
//!   `joint:extra-free` are the lasting §3.4 exceptions.

use std::collections::{BTreeMap, BTreeSet};

use bikecraft_egui::app::{BikeCraftApp, PRIMARY};
use bikecraft_egui::engine::{Engine, active_controls};
use bikecraft_egui::forms;
use bikecraft_egui::settings::Settings;
use bikecraft_presentation::standard_dimensions as sd;
use egui::{Event, Id, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase, Vec2, vec2};
use egui_kittest::Harness;
use serde_json::{Value, json};

type State = Option<BikeCraftApp>;

/// What happens today when a handle without a field of its own is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gap {
    OpensNothing,
    /// A panel opens and no field has the keyboard.
    NoField(&'static str),
    /// A panel opens on another field.
    Field(&'static str, &'static str),
    /// Typing the dragged number is refused with this message key.
    Refused(&'static str),
    /// Typing the dragged number changes these document paths differently.
    Differs(&'static str),
}

/// Drag writes `special_frame`; the panel's Apply saves that one study number.
const BUCKET_HEIGHT: Gap = Gap::Differs("special_frame.configuration.bucket_height_mm studies.long_john.configuration.bucket_height_mm");
const BUCKET_LENGTH: Gap = Gap::Differs("special_frame.configuration.bucket_length_mm studies.long_john.configuration.bucket_length_mm");
const LJ_FORK_LENGTH: Gap = Gap::Differs("special_frame.configuration.fork_length_mm studies.long_john.configuration.fork_length_mm");
const LJ_FORK_OFFSET: Gap = Gap::Differs("special_frame.configuration.fork_offset_mm studies.long_john.configuration.fork_offset_mm");
const LJ_TIRE_RADIUS: Gap = Gap::Differs("special_frame.configuration.front_tire_radius_mm studies.long_john.configuration.front_tire_radius_mm");
/// Drag writes the frame's deck; the panel's Apply saves that one study number.
const DECK_BACK: Gap = Gap::Differs(
    "evidence.longtail.note evidence.topology.note geometry.longtail.deck_length_mm geometry.topology.joints.2.position_mm.0 geometry.topology.joints.3.position_mm.0 studies.longtail.project.configuration.deck_length_mm",
);
const DECK_FRONT: Gap = Gap::Differs(
    "evidence.longtail.note evidence.topology.note geometry.longtail.deck_front_from_axle_mm geometry.topology.joints.0.position_mm.0 geometry.topology.joints.1.position_mm.0 geometry.topology.joints.2.position_mm.0 geometry.topology.joints.3.position_mm.0 studies.longtail.project.configuration.deck_front_from_axle_mm",
);
/// Drag writes rim and tyre size together; the rim typed alone is refused.
const RIM: Gap = Gap::Refused("diagram.refusal.mismatch");

/// Exact `(fixture, handle_id, observed_gap, plan_step)` table.
/// Compared bidirectionally against the complete observed set per fixture.
const KNOWN_GAPS: &[(&str, &str, Gap, &str)] = &[
    // sample
    ("sample", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("sample", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("sample", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("sample", "bend:seat_tube:0", Gap::OpensNothing, "step 4 (3.1)"),
    // mounted
    ("mounted", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("mounted", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("mounted", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("mounted", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("mounted", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    // rider-shown
    ("rider-shown", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("rider-shown", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("rider-shown", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("rider-shown", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("rider-shown", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    // step-through
    ("step-through", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    // longtail (also covers hosted stays on bb_shell and seat_tube)
    ("longtail", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("longtail", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("longtail", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("longtail", "stay:chain_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "stay:chain_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "stay:seat_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "stay:seat_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "stay:seat_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "stay:seat_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("longtail", "joint:longtail-back-drive", DECK_BACK, "unplanned (reported)"),
    ("longtail", "joint:longtail-back-left", DECK_BACK, "unplanned (reported)"),
    ("longtail", "joint:longtail-front-drive", DECK_FRONT, "unplanned (reported)"),
    ("longtail", "joint:longtail-front-left", DECK_FRONT, "unplanned (reported)"),
    // long-john (step 2 routed fork/front wheel to the study; write parity matches bucket)
    ("long-john", "component/fork/fork_length_mm", LJ_FORK_LENGTH, "unplanned (reported)"),
    ("long-john", "component/fork/fork_offset_mm", LJ_FORK_OFFSET, "unplanned (reported)"),
    ("long-john", "component/wheel.front/front_tire_radius_mm", LJ_TIRE_RADIUS, "unplanned (reported)"),
    ("long-john", "component/bucket/bucket_height_mm", BUCKET_HEIGHT, "unplanned (reported)"),
    ("long-john", "component/bucket/bucket_length_mm", BUCKET_LENGTH, "unplanned (reported)"),
    // two-bridges
    ("two-bridges", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("two-bridges", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("two-bridges", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("two-bridges", "bend:seat_tube:0", Gap::OpensNothing, "step 4 (3.1)"),
    ("two-bridges", "stay:chain_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:chain_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:chain_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:chain_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:seat_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:seat_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:seat_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "stay:seat_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("two-bridges", "bridge:chain_bridge:start", Gap::OpensNothing, "step 7 (3.3)"),
    ("two-bridges", "bridge:chain_bridge:end", Gap::OpensNothing, "step 7 (3.3)"),
    ("two-bridges", "bridge:seat_bridge:start", Gap::OpensNothing, "step 7 (3.3)"),
    ("two-bridges", "bridge:seat_bridge:end", Gap::OpensNothing, "step 7 (3.3)"),
    ("two-bridges", "bend:chain_bridge:0", Gap::OpensNothing, "step 7 (3.3)"),
    ("two-bridges", "bend:seat_bridge:0", Gap::OpensNothing, "step 7 (3.3)"),
    // seat-tube-override (bend:seat_tube:0 passes via profile)
    ("seat-tube-override", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("seat-tube-override", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("seat-tube-override", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    // seat-bend
    ("seat-bend", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("seat-bend", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("seat-bend", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("seat-bend", "bend:seat_tube:0", Gap::OpensNothing, "step 4 (3.1)"),
    // cables
    ("cables", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("cables", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("cables", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("cables", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("cables", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    // bridge-caliper (attached rear caliper drops dead mount_radius_mm; broken bridge keeps it)
    ("bridge-caliper-missing-hole", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper-missing-hole", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper-missing-hole", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper-missing-hole", "stay:chain_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:chain_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:chain_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:chain_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:seat_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:seat_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:seat_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "stay:seat_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper-missing-hole", "bridge:seat_bridge:start", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper-missing-hole", "bridge:seat_bridge:end", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper-missing-hole", "bend:seat_bridge:0", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper-missing-hole", "component/brake:rear/mount_radius_mm", Gap::NoField("brakes"), "follow-up (broken bridge fallback)"),
    ("bridge-caliper-missing-hole", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("bridge-caliper-missing-hole", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("bridge-caliper", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("bridge-caliper", "stay:chain_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:chain_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:chain_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:chain_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:seat_left:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:seat_left:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:seat_drive:start", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "stay:seat_drive:end", Gap::OpensNothing, "step 6 (3.2)"),
    ("bridge-caliper", "bridge:seat_bridge:start", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper", "bridge:seat_bridge:end", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper", "bend:seat_bridge:0", Gap::OpensNothing, "step 7 (3.3)"),
    ("bridge-caliper", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("bridge-caliper", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    // custom-joints (exact lasting exceptions from section 3.4)
    ("custom-joints", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("custom-joints", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("custom-joints", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("custom-joints", "bend:seat_tube:0", Gap::OpensNothing, "step 4 (3.1)"),
    ("custom-joints", "joint:extra-hosted", Gap::OpensNothing, "3.4 lasting"),
    ("custom-joints", "joint:extra-free", Gap::OpensNothing, "3.4 lasting"),
    // position-control
    ("position-control-height", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-height", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-height", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-xy", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-xy", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-xy", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-xy", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-xy", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-height", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-height", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-off", "component/wheel.front/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-off", "component/wheel.rear/rim_bsd_mm", RIM, "unplanned (reported)"),
    ("position-control-off", "top_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-off", "down_head_joint", Gap::OpensNothing, "step 4 (3.1)"),
    ("position-control-off", "top_seat_joint", Gap::OpensNothing, "step 4 (3.1)"),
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
            "chain_left": {"diameter_mm": 19.0, "wall_mm": 0.9, "start_offset_mm": [-15.0, 26.0, 0.0], "end_offset_mm": [18.0, 0.0, 0.0], "bends": []},
            "chain_drive": {"diameter_mm": 19.0, "wall_mm": 0.9, "start_offset_mm": [-15.0, -26.0, 0.0], "end_offset_mm": [18.0, 0.0, 0.0], "bends": []},
            "seat_left": {"diameter_mm": 16.0, "wall_mm": 0.8, "start_offset_mm": [5.0, 14.3, -20.0], "end_offset_mm": [18.0, 0.0, 0.0], "bends": []},
            "seat_drive": {"diameter_mm": 16.0, "wall_mm": 0.8, "start_offset_mm": [5.0, -14.3, -20.0], "end_offset_mm": [18.0, 0.0, 0.0], "bends": []}
        }
    })
}

struct Fixture {
    name: &'static str,
    /// Which parallel test taps it.
    group: u8,
    doc: Value,
    rider: bool,
    /// The handles that make it this fixture: one lost upstream fails.
    must: &'static [&'static str],
}

/// The frame with its study already saved, so a later Apply shows which number it wrote.
fn with_study(mut document: Value, family: &str) -> Value {
    document["studies"][family] = if family == "longtail" {
        json!({"source": "project", "project": {"configuration": document["geometry"]["longtail"]}})
    } else {
        json!({"configuration": document["special_frame"]["configuration"], "handlebar_deg": 0.0})
    };
    document
}

fn fixtures(engine: &Engine) -> Vec<Fixture> {
    let fixture = |group, name, doc, must| Fixture { name, group, doc, rider: false, must };
    let gravel_mass = example("gravel-mass");
    let mut rider_shown = gravel_mass.clone();
    rider_shown["rider"] = json!({});
    let gravel_seating = example("gravel-seating");
    let custom_m = example("albarda-custom-m");

    let mut step_through = gravel_seating["frame"].clone();
    step_through["geometry"]["seat_bend_offset"] = json!(0.0);
    step_through["geometry"]["topology"] = json!({
        "omit_top_tube": false,
        "step_through": {"spacing_diameters": 1.5, "head_offset_mm": 4.0, "seat_offset_mm": 8.0}
    });
    let special = |family: &str, configuration: Value| {
        engine
            .operation("project.special_frame.apply", json!({"family": family, "variant": "diamond", "configuration": configuration}))
            .expect(family)
    };
    let tandem = special("tandem", example("tandem-two-station-study"));
    let long_john = special("long_john", json!({"front_offset_x_mm": 720.0}));
    let mut custom_joints = custom_m.clone();
    custom_joints["geometry"]["topology"] = json!({
        "omit_top_tube": false,
        "joints": [
            {"id": "extra-hosted", "host": {"tube": "top_tube", "fraction": 0.5}},
            {"id": "extra-free", "position_mm": [200.0, 0.0, 320.0]}
        ]
    });

    let mut two_bridges = custom_m.clone();
    let mut rt = rear_triangle_base();
    rt["bridges"] = json!({
        "chain_bridge": {"from_dropout_mm": 340.0, "diameter_mm": 14.0, "wall_mm": 1.0, "rise_mm": 6.0},
        "seat_bridge": {"from_dropout_mm": 320.0, "diameter_mm": 12.0, "wall_mm": 1.0, "rise_mm": 5.0}
    });
    two_bridges["geometry"]["rear_triangle"] = rt;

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
    let mut seat_bend = custom_m;
    seat_bend["geometry"]["seat_bend_height"] = json!(130.0);
    seat_bend["geometry"]["seat_bend_offset"] = json!(20.0);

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

    let mut rt_missing_hole = rear_triangle_base();
    rt_missing_hole["bridges"] = json!({
        "seat_bridge": {"from_dropout_mm": 320.0, "diameter_mm": 16.0, "wall_mm": 1.5, "rise_mm": 8.0}
    });
    let mut missing_hole_base = gravel_seating.clone();
    missing_hole_base["frame"]["geometry"]["rear_triangle"] = rt_missing_hole;
    let bridge_caliper_missing_hole = engine
        .operation(
            "assembly.brakes",
            json!({"document": missing_hole_base, "changes": {"front": {}, "rear": {"kind": "rim", "bridge_mount": {"bridge": "seat_bridge", "body_side": "positive"}}}}),
        )
        .expect("bridge_caliper_missing_hole");

    let mut rt_bridge = rear_triangle_base();
    rt_bridge["bridges"] = json!({
        "seat_bridge": {"axle_to_hole_face_xz_mm": 330.0, "diameter_mm": 16.0, "wall_mm": 1.5, "rise_mm": 8.0, "brake_hole_diameter_mm": 6.0}
    });
    let mut bridge_base = gravel_seating.clone();
    bridge_base["frame"]["geometry"]["rear_triangle"] = rt_bridge;
    let bridge_caliper = engine
        .operation(
            "assembly.brakes",
            json!({"document": bridge_base, "changes": {"front": {}, "rear": {"kind": "rim", "bridge_mount": {"bridge": "seat_bridge", "body_side": "positive"}}}}),
        )
        .expect("bridge_caliper");

    let setup = bikecraft_presentation::preview(&gravel_seating, "side", engine.resources()).expect("setup")["seating_setup_datums"].clone();
    let ext = &setup["extended_saddle_reference"];
    let height_mm = ext.as_array().unwrap().iter().filter_map(Value::as_f64).map(|v| v * v).sum::<f64>().sqrt();
    let control = |control: Value| {
        engine
            .operation("project.geometry", json!({"document": gravel_seating, "seating_changes": {"position_control": control}}))
            .expect("position control")
    };
    let pos_height = control(json!({"mode": "height", "height_mm": height_mm}));
    let pos_xy = control(json!({"mode": "saddle_xy", "x_mm": ext[0], "z_mm": ext[2]}));
    let mut pos_off = gravel_seating.clone();
    pos_off["seating"]["position_control"] = Value::Null;

    vec![
        fixture(0, "sample", example("albarda-m"), &["bend:seat_tube:0", "seat_stay_joint"]),
        fixture(
            0,
            "mounted",
            gravel_mass,
            &[
                "component/cassette:0/teeth",
                "component/cassette:9/teeth",
                "component/chainring:0/teeth",
                "component/chainring:1/teeth",
                "component/chain/chain_pitch_mm",
                "component/crankset/crank_length_mm",
                "component/crankset/crank_phase_deg",
                "component/pedals/pedal_length_mm",
                "component/wheel.front/rim_bsd_mm",
                "component/wheel.rear/rim_bsd_mm",
            ],
        ),
        Fixture { rider: true, ..fixture(0, "rider-shown", rider_shown, &["component/rider/torso_deg", "component/rider/torso_mm"]) },
        fixture(1, "step-through", step_through, &["top_head_joint", "top_seat_joint"]),
        fixture(
            1,
            "longtail",
            with_study(example("longtail-wizard-project"), "longtail"),
            &[
                "joint:longtail-back-drive",
                "joint:longtail-back-left",
                "joint:longtail-front-drive",
                "joint:longtail-front-left",
                "extra:longtail-brace-drive:start",
                "extra:longtail-brace-drive:end",
                "extra:longtail-brace-left:start",
                "extra:longtail-brace-left:end",
                "stay:chain_drive:start",
                "stay:seat_left:start",
            ],
        ),
        fixture(
            1,
            "tandem",
            tandem,
            &[
                "component/fork/fork_length",
                "component/fork/fork_offset",
                "component/wheel.front/front_bsd",
                "component/wheel.front/front_tire_height",
                "component/wheel.rear/rear_bsd",
                "component/wheel.rear/rear_tire_height",
            ],
        ),
        fixture(
            1,
            "long-john",
            with_study(long_john, "long_john"),
            &[
                "component/bucket/bucket_height_mm",
                "component/bucket/bucket_length_mm",
                "component/fork/fork_length_mm",
                "component/fork/fork_offset_mm",
                "component/wheel.front/front_tire_radius_mm",
                "component/wheel.rear/rear_bsd",
                "component/wheel.rear/rear_tire_height",
            ],
        ),
        fixture(1, "custom-joints", custom_joints, &["joint:extra-hosted", "joint:extra-free"]),
        fixture(
            2,
            "two-bridges",
            two_bridges,
            &[
                "bridge:chain_bridge:start",
                "bridge:chain_bridge:end",
                "bridge:seat_bridge:start",
                "bridge:seat_bridge:end",
                "bend:chain_bridge:0",
                "bend:seat_bridge:0",
            ],
        ),
        fixture(2, "seat-tube-override", seat_override, &["bend:seat_tube:0"]),
        fixture(2, "seat-bend", seat_bend, &["bend:seat_tube:0"]),
        fixture(2, "cables", cables, &["component/guide:g1/distance_mm", "component/route:r1/diameter_mm"]),
        fixture(
            2,
            "bridge-caliper-missing-hole",
            bridge_caliper_missing_hole,
            &[
                "bridge:seat_bridge:start",
                "bridge:seat_bridge:end",
                "bend:seat_bridge:0",
                "component/brake:front/rotor_diameter_mm",
                "component/brake:rear/mount_radius_mm",
            ],
        ),
        fixture(
            2,
            "bridge-caliper",
            bridge_caliper,
            &[
                "bridge:seat_bridge:start",
                "bridge:seat_bridge:end",
                "bend:seat_bridge:0",
                "component/brake:front/rotor_diameter_mm",
            ],
        ),
        fixture(2, "position-control-height", pos_height, &["component/saddle/height_mm"]),
        fixture(2, "position-control-xy", pos_xy, &["component/saddle/x_mm", "component/saddle/z_mm"]),
        fixture(2, "position-control-off", pos_off, &["component/saddle/exposed_length_mm"]),
    ]
}

fn load_doc(h: &mut Harness<'static, State>, doc: Value, name: &str, show_rider: bool) {
    let err = app(h).engine.validate(&doc).err();
    let old = app(h).docs.len();
    assert!(app(h).load(doc, None, name, true), "{name} did not load: {err:?}");
    while app(h).docs.len() > 1 && app(h).active > 0 && old > 0 {
        app(h).close_doc(0);
    }
    if show_rider {
        app(h).settings.flags.insert("show_rider".into(), true);
    } else {
        app(h).settings.flags.remove("show_rider");
    }
    app(h).close_panel();
    app(h).doc_mut().views = [None; 2];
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

fn handle_at(h: &Harness<'static, State>, id: &str) -> Pos2 {
    canvas_handles(h).into_iter().find(|(hid, _)| hid == id).unwrap_or_else(|| panic!("{id} missing from canvas")).1
}

/// Independent expected side-view handles from solved drawing nodes, applying
/// only the two documented visibility rules in `workspace::handles`.
fn expected_side_handles(app: &BikeCraftApp, show_rider: bool) -> BTreeSet<String> {
    let drawing = &app.doc().drawing;
    drawing
        .nodes
        .iter()
        .chain(&drawing.component_nodes)
        .filter(|node| {
            if node.component.as_deref() == Some("rider") && !show_rider {
                return false;
            }
            if let Some(id) = node.component.as_deref().and_then(|c| c.strip_prefix("accessory:")) {
                if drawing.scene["accessories"]["mounts"].as_array().into_iter().flatten().any(|m| m["id"] == id && m["trunnions"].is_object()) {
                    return false;
                }
            }
            true
        })
        .map(|n| n.id.clone())
        .collect()
}

/// How the number of a route is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mode {
    Primary,
    Reading,
    Component,
    /// A component of a marker-based special frame: its panel writes on its own.
    SpecialFrame,
    Node,
}

/// One distinct way of writing a number: it is compared with the drag once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Route {
    cmd: &'static str,
    driver: Option<String>,
    part: Option<String>,
    side: Option<String>,
    row: Option<String>,
    bend: Option<String>,
    field: String,
    mode: Mode,
}

struct Target {
    cmd: &'static str,
    selectors: Vec<(&'static str, String)>,
    field_key: String,
    field_id: Id,
    /// The frame driver behind a node that is not a component handle.
    driver: Option<String>,
}

fn target(cmd: &'static str, selectors: Vec<(&'static str, String)>, key: &str, scope: &'static str) -> Target {
    Target { cmd, selectors, field_key: key.to_owned(), field_id: Id::NULL.with((scope, key)), driver: None }
}

impl Target {
    fn route(&self, component: Option<&str>, document: &Value) -> Route {
        let selector = |key| self.selectors.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
        let mode = match (component, self.cmd) {
            (Some(_), _) if document["special_frame"].is_object() => Mode::SpecialFrame,
            (Some(_), _) => Mode::Component,
            (None, "primary") => Mode::Primary,
            (None, "dimension") => Mode::Reading,
            _ => Mode::Node,
        };
        let bend = self.driver.as_deref().and_then(|d| d.split_once("/bends/")).and_then(|(_, rest)| rest.split('/').next());
        Route {
            cmd: self.cmd,
            driver: self.driver.clone(),
            part: component.map(str::to_owned),
            side: selector("side"),
            row: selector("row"),
            bend: bend.map(str::to_owned),
            field: self.field_key.clone(),
            mode,
        }
    }
}

/// The number a tap means on a node that moves two primary or reading values.
const INTENDED: &[(&str, &str)] = &[
    ("head", "reach"),
    ("head_bottom", "head_angle"),
    ("seat_top", "seat_angle"),
    ("front_axle", "fork_length"),
    ("bb", "chainstay"),
    ("rear", "chainstay"),
    ("proxy:chain_drive:start", "chainstay"),
    ("stay:chain_drive:start", "chainstay"),
    ("stay:chain_left:start", "chainstay"),
];

/// The panel field that holds one frame driver.
fn driver_target(node_id: &str, driver: &str) -> Option<Target> {
    let key = driver.strip_prefix("v/").unwrap_or(driver);
    let found = if let Some(label) = sd::LABELS.iter().find(|l| l.0 == key) {
        let primary = ["reach", "stack", "head_angle", "seat_angle", "chainstay", "bb_drop"].contains(&label.0);
        Some(if primary {
            target("primary", vec![], label.0, "primary-field")
        } else {
            target("dimension", vec![], label.0, "reading-field")
        })
    } else {
        let stays = |role: &str| {
            let (family, side) = role.split_once('_').expect("stay role");
            (if family == "chain" { "chainstays" } else { "seatstays" }, vec![("side", side.to_owned())])
        };
        match key.split('/').collect::<Vec<_>>()[..] {
            ["top_joint_inset"] | ["down_joint_inset"] | ["seat_joint_inset"] => Some(target("sections", vec![], key, "form-field")),
            ["seat_bend_height"] | ["seat_bend_offset"] => Some(target("sections", vec![], "seat_bend_height", "form-field")),
            ["seat_stay_drop"] => Some(target("seatstays", vec![], "seat_stay_drop", "form-field")),
            ["longtail", k] => Some(target("longtail", vec![], k, "form-field")),
            ["rear_triangle", "dropouts", k] => Some(target("rear_triangle", vec![], k, "form-field")),
            ["topology", "step_through", "head_offset_mm"] => Some(target("topology", vec![], "st.head", "form-field")),
            ["topology", "step_through", "seat_offset_mm"] => Some(target("topology", vec![], "st.seat", "form-field")),
            ["topology", "extra_tubes", _, end, "fraction"] => {
                let tube = node_id.split(':').nth(1).expect("extra tube id");
                Some(target("add_tube", vec![("member", tube.into())], &format!("{end}_fraction"), "form-field"))
            }
            ["tube_overrides", tube, "bends", i, leaf] => {
                Some(target("profile", vec![("member", tube.into())], &format!("b{i}.{leaf}"), "form-field"))
            }
            ["rear_triangle", "stays", role, "bends", i, leaf] => {
                let (cmd, side) = stays(role);
                Some(target(cmd, side, &format!("bend:{i}:{leaf}"), "form-field"))
            }
            ["rear_triangle", "stays", role, "start_host", "fraction"] => {
                let (cmd, side) = stays(role);
                Some(target(cmd, side, "start_host.fraction", "form-field"))
            }
            ["rear_triangle", "stays", role, end_key, axis] if end_key == "start_offset_mm" || end_key == "end_offset_mm" => {
                let (cmd, side) = stays(role);
                let end = end_key.strip_suffix("_offset_mm").unwrap();
                let axis = ["x", "y", "z"][axis.parse::<usize>().expect("axis")];
                Some(target(cmd, side, &format!("{end}_offset_{axis}_mm"), "form-field"))
            }
            ["rear_triangle", "bridges", bridge_id, k] => {
                Some(target("rear_triangle", vec![], &format!("bridge:{bridge_id}:{k}"), "form-field"))
            }
            ["topology", "joints", ..] => Some(target("__no_panel__", vec![], node_id, "no-field")),
            _ => None,
        }
    };
    found.map(|t| Target { driver: Some(driver.to_owned()), ..t })
}

fn expected_target(app: &BikeCraftApp, node_id: &str) -> Target {
    let drawing = &app.doc().drawing;
    let node = drawing.nodes.iter().chain(&drawing.component_nodes).find(|n| n.id == node_id).expect("node");
    if let Some(component) = &node.component {
        let key = node_id.rsplit('/').next().unwrap_or_default();
        let (kind, inst) = component.split_once(':').unwrap_or((component.as_str(), ""));
        let special = app.doc().document["special_frame"]["family"].as_str();
        if special == Some("long_john") && matches!(kind, "fork" | "wheel.front" | "bucket") {
            return target("long_john", vec![], key, "form-field");
        }
        return match (kind, key) {
            ("saddle", "exposed_length_mm") => target("seatpost", vec![], "exposed_length_mm", "form-field"),
            ("stem", "spacer_stack_mm") => target("headset", vec![], "spacer_stack_mm", "form-field"),
            ("guide", "distance_mm") => target("routing", vec![("view", "lines".into()), ("item", format!("g:{inst}"))], "g.distance_mm", "form-field"),
            ("route", "diameter_mm") => target("routing", vec![("view", "lines".into()), ("item", format!("r:{inst}"))], "r.diameter_mm", "form-field"),
            ("fork", _) => target("fork", vec![], key, "form-field"),
            ("headset", _) => target("headset", vec![], key, "form-field"),
            ("stem", _) => target("stem", vec![], key, "form-field"),
            ("handlebar", _) => target("handlebar", vec![], key, "form-field"),
            ("saddle", _) => target("saddle", vec![], key, "form-field"),
            ("post", _) => target("seatpost", vec![], key, "form-field"),
            ("wheel.front", _) => target("wheels", vec![("side", "front".into())], key, "form-field"),
            ("wheel.rear", _) => target("wheels", if special == Some("long_john") { vec![] } else { vec![("side", "rear".into())] }, key, "form-field"),
            ("brake", _) => target("brakes", vec![("side", inst.into())], key, "form-field"),
            ("fender", _) => target("fenders", vec![("side", inst.into())], key, "form-field"),
            ("accessory", _) => target("bottles", vec![("mount", inst.into())], key, "form-field"),
            ("rack", _) => target("rack", vec![], key, "form-field"),
            ("pump", _) => target("pump", vec![], key, "form-field"),
            ("frame_bag" | "rack_load" | "pannier_left" | "pannier_right", _) => target("bags", vec![("cargo", kind.into())], key, "form-field"),
            ("bucket", _) => target("long_john", vec![], key, "form-field"),
            ("crankset", _) => target("cranks", vec![], key, "form-field"),
            ("chain", _) => target("chain", vec![], key, "form-field"),
            ("pedals", _) => target("pedals", vec![], key, "form-field"),
            ("chainring", _) => target("chainrings", vec![("part", "chainrings".into()), ("row", inst.into())], key, "form-field"),
            ("cassette", _) => target("chainrings", vec![("part", "cassette".into()), ("row", inst.into())], key, "form-field"),
            ("front-derailleur", _) => target("derailleurs", vec![("side", "front_derailleur".into())], key, "form-field"),
            ("rear-derailleur", _) => target("derailleurs", vec![("side", "rear_derailleur".into())], key, "form-field"),
            ("rider", _) => target("posture", vec![], key, "form-field"),
            ("shoe_left", _) => target("shoes", vec![("side", "left".into())], key, "form-field"),
            ("shoe_right", _) => target("shoes", vec![("side", "right".into())], key, "form-field"),
            other => panic!("{node_id}: unknown component kind {other:?}"),
        };
    }
    let mut targets: Vec<Target> = node.drivers.iter().filter_map(|d| driver_target(node_id, d)).collect();
    assert!(!targets.is_empty(), "{node_id}: unhandled drivers {:?}", node.drivers);
    let readings = targets.iter().filter(|t| matches!(t.cmd, "primary" | "dimension")).count();
    if readings > 1 {
        let intended = INTENDED
            .iter()
            .find(|(id, _)| *id == node_id)
            .unwrap_or_else(|| panic!("{node_id}: name the intended driver among {:?}", node.drivers))
            .1;
        let index = targets.iter().position(|t| t.field_key == intended).unwrap_or_else(|| panic!("{node_id}: no driver {intended}"));
        return targets.swap_remove(index);
    }
    targets.swap_remove(0)
}

/// Document paths whose values differ; numbers within `tolerance(path, a, b)` are equal.
fn differences(a: &Value, b: &Value, path: &str, tolerance: fn(&str, f64, f64) -> f64, out: &mut Vec<String>) {
    let join = |key: &str| if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                match (x.get(key), y.get(key)) {
                    (Some(a), Some(b)) => differences(a, b, &join(key), tolerance, out),
                    _ => out.push(join(key)),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (a, b)) in x.iter().zip(y).enumerate() {
                differences(a, b, &join(&i.to_string()), tolerance, out);
            }
        }
        _ => {
            let equal = match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= tolerance(path, x, y),
                _ => a == b,
            };
            if !equal {
                out.push(path.to_owned());
            }
        }
    }
}

/// The same number given to both sides: only the solver's noise may differ.
fn exact(_: &str, _: f64, _: f64) -> f64 {
    0.001
}

/// A node drag has more decimals than its field shows: one in millimetres,
/// one of a percentage for a fraction.
fn solved(path: &str, a: f64, b: f64) -> f64 {
    if path.ends_with("fraction") || (a.abs().max(b.abs()) <= 1.0 && !path.ends_with("_mm")) { 0.001 } else { 0.051 }
}

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The message key of a refusal sentence, in any language; the sentence itself
/// when it is none of the named refusals.
fn refusal_key(error: &str) -> &'static str {
    let texts: Value = serde_json::from_str(include_str!("../assets/i18n/shell-diagram-refusal.json")).expect("refusal texts");
    let mut best: (usize, &str) = (9, error);
    for (key, row) in texts.as_object().expect("keys") {
        for text in row.as_object().into_iter().flatten().filter_map(|(_, v)| v.as_str()) {
            let mut rest = error;
            let mut length = 0;
            let found = text.split('{').map(|part| part.split_once('}').map_or(part, |(_, after)| after)).all(|literal| {
                length += literal.len();
                rest.find(literal).map(|at| rest = &rest[at + literal.len()..]).is_some()
            });
            if found && length > best.0 {
                best = (length, key);
            }
        }
    }
    leak(best.1.to_owned())
}

/// Gives the field of `want` the dragged number and compares with the drag;
/// `None` when both write the same document. Every failure of the drag side
/// fails the test.
fn write_gap(a: &mut BikeCraftApp, node_id: &str, want: &Target, what: &str) -> Option<Gap> {
    let before = a.doc().document.clone();
    let history = a.doc().history.current();
    let scene = a.doc().drawing.scene.clone();
    let node = a.doc().drawing.nodes.iter().chain(&a.doc().drawing.component_nodes).find(|n| n.id == node_id).expect(what);
    let (component, xy) = (node.component.clone(), node.xy);
    let (units, lang) = (a.settings.units, a.lang());
    let values: serde_json::Map<String, Value> =
        active_controls(&scene).into_iter().filter_map(|k| Some((k.to_owned(), scene["controls"][k].as_f64().map(Value::from)?))).collect();
    let field = |a: &BikeCraftApp, key: &str| {
        let form = a.form().unwrap_or_else(|| panic!("{what}: no form"));
        let index = form.fields.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("{what}: missing field {key}"));
        let field = &form.fields[index];
        assert!(field.enabled, "{what}: field {key} must be enabled");
        (index, field.unit().unwrap_or_else(|| panic!("{what}: {key} is no number")), field.value.clone())
    };
    let tolerance: fn(&str, f64, f64) -> f64;
    let expected = match want.route(component.as_deref(), &before).mode {
        Mode::Primary | Mode::Reading => {
            tolerance = exact;
            let old = a.reading_value(&want.field_key).unwrap_or_else(|| panic!("{what}: no reading"));
            let value = ((old + if sd::is_angle(&want.field_key) { 0.5 } else { 2.0 }) * 10.0).round() / 10.0;
            let index = if want.cmd == "primary" { PRIMARY.iter().position(|f| f.key == want.field_key).expect(what) } else { 0 };
            a.panel_mut().unwrap().draft[index] = format!("{value}");
            a.engine.set_reading(&before, &scene, &want.field_key, value).expect(what)
        }
        Mode::Component | Mode::SpecialFrame => {
            tolerance = exact;
            let part = component.expect(what);
            let key = node_id.rsplit('/').next().unwrap();
            let (index, unit, shown) = field(a, &want.field_key);
            let old = forms::parse(units, unit, &shown).unwrap_or_else(|| panic!("{what}: {shown:?} is no number"));
            let step = match unit {
                forms::Unit::Pct => 0.02,
                forms::Unit::Deg => 1.0,
                _ if key == "teeth" => 1.0,
                _ if key == "chain_pitch_mm" => 0.5,
                _ => 2.0,
            };
            let mut refused = Vec::new();
            // Upwards, or downwards where the number is already at its limit.
            let (text, dragged) = [step, -step]
                .into_iter()
                .find_map(|step| {
                    let text = forms::format(lang, units, unit, old + step);
                    let value = forms::parse(units, unit, &text).expect(what);
                    a.engine.change_component(&before, &scene, &part, key, value).map_err(|e| refused.push(e)).ok().map(|d| (text, d))
                })
                .unwrap_or_else(|| panic!("{what}: the drag accepts no other value: {refused:?}"));
            a.panel_mut().unwrap().draft[index] = text;
            dragged
        }
        Mode::Node => {
            tolerance = solved;
            let driver = want.driver.as_deref().expect(what);
            let mut refused = Vec::new();
            let drag = [[10.0, 0.0], [0.0, 10.0], [-10.0, 0.0], [0.0, -10.0]]
                .into_iter()
                .find_map(|[dx, dy]| {
                    let input = json!({"document": before, "view": "side", "node": node_id, "snap": false, "values": values,
                                       "target": [f64::from(xy[0]) + dx, f64::from(xy[1]) + dy]});
                    let result = bikecraft_presentation::direct_edit::preview(&input, a.engine.resources())
                        .map_err(|e| refused.push(e.message))
                        .ok()?;
                    result["handle_values"].get(driver).is_some().then_some(result)
                })
                .unwrap_or_else(|| panic!("{what}: no drag moves {driver}: {refused:?}"));
            for (moved, value) in drag["handle_values"].as_object().expect(what) {
                let into = driver_target(node_id, moved).unwrap_or_else(|| panic!("{what}: no field for {moved}"));
                assert_eq!((into.cmd, &into.selectors), (want.cmd, &want.selectors), "{what}: {moved} lives in another panel");
                let (index, unit, _) = field(a, &into.field_key);
                a.panel_mut().unwrap().draft[index] = forms::format(lang, units, unit, value.as_f64().expect(what));
            }
            drag["document"].clone()
        }
    };
    let mut moved = Vec::new();
    differences(&before, &expected, "", tolerance, &mut moved);
    assert!(!moved.is_empty(), "{what}: the dragged value is not really different");
    let gap = if a.apply_panel() {
        let mut paths = Vec::new();
        differences(&a.doc().document, &expected, "", tolerance, &mut paths);
        // A saved study takes the typed number, the one the drag put in the frame.
        for path in paths.iter().filter(|p| p.starts_with("studies.")) {
            let key = path.rsplit('.').next().unwrap();
            let number = |document: &Value, path: String| document.pointer(&path).and_then(Value::as_f64);
            let saved = number(&a.doc().document, format!("/{}", path.replace('.', "/")));
            let dragged = number(&expected, format!("/geometry/longtail/{key}"))
                .or_else(|| number(&expected, format!("/special_frame/configuration/{key}")));
            let (saved, dragged) = (saved.expect(what), dragged.expect(what));
            assert!((saved - dragged).abs() <= tolerance(path, saved, dragged), "{what}: {path} holds {saved}, typed {dragged}");
        }
        (!paths.is_empty()).then(|| Gap::Differs(leak(paths.join(" "))))
    } else {
        let error = a.panel().and_then(|p| p.error.clone()).unwrap_or_else(|| panic!("{what}: refused without a message"));
        Some(Gap::Refused(refusal_key(&error)))
    };
    a.go_to(history);
    gap
}

/// The field that has the keyboard in the open panel.
fn focused_field(app: &BikeCraftApp, focus: Id) -> Option<String> {
    let form = app.form();
    let form_keys = form.iter().flat_map(|f| f.fields.iter().map(|f| ("form-field", f.key.as_str())));
    let primary = PRIMARY.iter().map(|f| ("primary-field", f.key));
    let reading = app.panel().and_then(|p| p.target).map(|key| ("reading-field", key));
    form_keys.chain(primary).chain(reading).find(|(scope, key)| Id::NULL.with((*scope, *key)) == focus).map(|(_, key)| key.to_owned())
}

fn check_fixture_group(group: u8) {
    let engine = Engine::new().expect("engine");
    let mut h = harness(vec2(1440.0, 900.0));
    h.step();
    let mut proven: BTreeSet<Route> = BTreeSet::new();
    let mut wrong = Vec::new();

    for Fixture { name, doc, rider, must, .. } in fixtures(&engine).into_iter().filter(|f| f.group == group) {
        load_doc(&mut h, doc.clone(), name, rider);
        let expected_ids = expected_side_handles(app(&mut h), rider);
        let drawn_ids: BTreeSet<String> = canvas_handles(&h).into_iter().map(|(id, _)| id).collect();
        assert_eq!(drawn_ids, expected_ids, "{name}: drawn handles differ from independently expected scene handles");
        let lost: Vec<_> = must.iter().filter(|id| !drawn_ids.contains(**id)).collect();
        assert!(lost.is_empty(), "{name}: the fixture lost {lost:?}; drawn {drawn_ids:?}");

        let canvas = app(&mut h).probe.canvas.expect("canvas");
        let mut observed: BTreeMap<String, Gap> = BTreeMap::new();

        for id in &drawn_ids {
            app(&mut h).close_panel();
            app(&mut h).doc_mut().views = [None; 2];
            settle(&mut h);
            let pos = handle_at(&h, id);
            assert!(canvas.contains(pos), "{name}::{id} at {pos:?} is outside canvas {canvas:?}");
            let want = expected_target(app(&mut h), id);
            click(&mut h, pos);

            let got_cmd = app(&mut h).panel().map(|p| p.cmd);
            let got_focus = h.ctx.memory(|m| m.focused());
            if got_cmd != Some(want.cmd) || got_focus != Some(want.field_id) {
                let gap = match got_cmd {
                    None => Gap::OpensNothing,
                    Some(cmd) => match got_focus.and_then(|focus| focused_field(app(&mut h), focus)) {
                        Some(field) => Gap::Field(cmd, leak(field)),
                        None => Gap::NoField(cmd),
                    },
                };
                if gap == Gap::OpensNothing {
                    // A handle that opens nothing must still be one the pointer can reach.
                    let target = h.ctx.read_response(Id::NULL.with(("node", id.as_str())));
                    assert!(target.is_some_and(|r| r.contains_pointer()), "{name}::{id}: no hit target under the pointer");
                }
                observed.insert(id.clone(), gap);
                continue;
            }
            if let Some(panel) = app(&mut h).panel() {
                for (k, v) in &want.selectors {
                    assert_eq!(panel.sel.get(*k), Some(v), "{name}::{id}: selector {k}");
                }
            }
            let what = format!("{name}::{id}");
            let component = {
                let drawing = &app(&mut h).doc().drawing;
                drawing.component_nodes.iter().find(|n| n.id == *id).and_then(|n| n.component.clone())
            };
            let route = want.route(component.as_deref(), &app(&mut h).doc().document);
            // A listed handle is checked even when another one proved its route.
            let listed = KNOWN_GAPS.iter().any(|(f, i, ..)| *f == name && *i == id);
            if listed || !proven.contains(&route) {
                let snap = app(&mut h).doc().document.clone();
                match write_gap(app(&mut h), id, &want, &what) {
                    Some(gap) => {
                        observed.insert(id.clone(), gap);
                    }
                    None => {
                        proven.insert(route);
                    }
                }
                if rider {
                    app(&mut h).settings.flags.insert("show_rider".into(), true);
                }
                if app(&mut h).doc().document != snap {
                    load_doc(&mut h, snap, name, rider);
                }
            } else if matches!(route.mode, Mode::Primary | Mode::Reading) {
                let doc = app(&mut h).doc();
                assert!(Engine::editable(&doc.drawing.scene, &doc.document, &want.field_key), "{what}: {} locked", want.field_key);
            } else {
                let form = app(&mut h).form().unwrap_or_else(|| panic!("{what}: no form"));
                let field = form.field(&want.field_key).unwrap_or_else(|| panic!("{what}: missing field {}", want.field_key));
                assert!(field.enabled, "{what}: repeated route field {} must be enabled", want.field_key);
            }
        }

        let expected: BTreeMap<String, Gap> =
            KNOWN_GAPS.iter().filter(|(f, ..)| *f == name).map(|(_, id, gap, _)| ((*id).to_owned(), *gap)).collect();
        if observed != expected {
            let new: Vec<_> = observed.iter().filter(|(id, gap)| expected.get(*id) != Some(gap)).collect();
            let gone: Vec<_> = expected.iter().filter(|(id, gap)| observed.get(*id) != Some(gap)).collect();
            wrong.push(format!("{name}: observed {new:?}; listed {gone:?}"));
        }
    }
    assert!(wrong.is_empty(), "gaps differ from KNOWN_GAPS:\n{}", wrong.join("\n"));
}

/// A row that names no fixture, or twice the same handle, is checked by nobody.
#[test]
fn inventory_table_rows_are_all_exercised() {
    let engine = Engine::new().expect("engine");
    let fixtures = fixtures(&engine);
    let names: BTreeSet<&str> = fixtures.iter().map(|f| f.name).collect();
    assert_eq!(names.len(), fixtures.len(), "duplicate fixture");
    assert!(fixtures.iter().all(|f| f.group < 3), "a fixture no test taps");
    let mut rows = BTreeSet::new();
    for (fixture, id, ..) in KNOWN_GAPS {
        assert!(names.contains(fixture), "unknown fixture {fixture}");
        assert!(rows.insert((fixture, id)), "duplicate row {fixture}::{id}");
    }
}

#[test]
fn inventory_sample_and_mounted() {
    check_fixture_group(0);
}

#[test]
fn inventory_special_and_topology() {
    check_fixture_group(1);
}

#[test]
fn inventory_rear_cables_and_position_control() {
    check_fixture_group(2);
}

fn plan_bends_doc(independent: bool) -> Value {
    let mut plan_doc = example("albarda-custom-m");
    let mut rt = rear_triangle_base();
    let (chain_left, seat_left) = if independent { (16.0, 14.0) } else { (12.0, 10.0) };
    // Two bends per stay so index 1 is verified alongside index 0 (M3).
    rt["stays"]["chain_left"]["bends"] = json!([
        {"fraction": 0.35, "offset_y_mm": chain_left, "offset_z_mm": 0.0, "radius_mm": 50.0},
        {"fraction": 0.65, "offset_y_mm": chain_left + 4.0, "offset_z_mm": 0.0, "radius_mm": 50.0}
    ]);
    rt["stays"]["chain_drive"]["bends"] = json!([
        {"fraction": 0.35, "offset_y_mm": -12.0, "offset_z_mm": 0.0, "radius_mm": 50.0},
        {"fraction": 0.65, "offset_y_mm": -16.0, "offset_z_mm": 0.0, "radius_mm": 50.0}
    ]);
    rt["stays"]["seat_left"]["bends"] = json!([
        {"fraction": 0.35, "offset_y_mm": seat_left, "offset_z_mm": 0.0, "radius_mm": 50.0},
        {"fraction": 0.65, "offset_y_mm": seat_left + 4.0, "offset_z_mm": 0.0, "radius_mm": 50.0}
    ]);
    rt["stays"]["seat_drive"]["bends"] = json!([
        {"fraction": 0.35, "offset_y_mm": -10.0, "offset_z_mm": 0.0, "radius_mm": 50.0},
        {"fraction": 0.65, "offset_y_mm": -14.0, "offset_z_mm": 0.0, "radius_mm": 50.0}
    ]);
    plan_doc["geometry"]["rear_triangle"] = rt;
    plan_doc
}

#[test]
fn inventory_plan_bends() {
    let mut h = harness(vec2(1440.0, 900.0));
    h.step();
    for (label, independent, sides) in [
        ("plan-bends-paired", false, vec!["drive"]),
        ("plan-bends-independent", true, vec!["drive", "left"]),
    ] {
        let doc = plan_bends_doc(independent);
        for (cmd, family) in [("chainstays", "chain"), ("seatstays", "seat")] {
            for side in &sides {
                let open = |h: &mut Harness<'static, State>| {
                    load_doc(h, doc.clone(), label, false);
                    app(h).open_command(cmd);
                    app(h).form_select("diagram_view", "plan".into());
                    app(h).form_select("side", (*side).into());
                    settle(h);
                };
                open(&mut h);
                // Derive expected bends independently from solved stay geometry (M3).
                let role = format!("{family}_{side}");
                let bends = app(&mut h).doc().drawing.scene["effective_geometry"]["rear_triangle"]["stays"][&role]["bends"]
                    .as_array()
                    .expect("bends")
                    .clone();
                let expected: Vec<usize> = bends
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b["offset_y_mm"].as_f64().unwrap_or(0.0) != 0.0)
                    .map(|(i, _)| i)
                    .collect();
                assert_eq!(expected, vec![0, 1], "{label}::{role} should expose both bends");
                // Every handle the plan view registered is one of them, whatever its index.
                assert_eq!(app(&mut h).probe.handles.len(), expected.len(), "{label}::{role}: registered handles");
                // Exactly those bends, of this family and side.
                let doc_id = app(&mut h).doc().id;
                for (other_family, other_side) in [("chain", "drive"), ("chain", "left"), ("seat", "drive"), ("seat", "left")] {
                    for index in 0..4 {
                        let id = format!("bend:{other_family}stay_{other_side}:{index}");
                        assert_eq!(
                            h.ctx.read_response(Id::NULL.with(("plan-bend", doc_id, &id))).is_some(),
                            other_family == family && other_side == *side && expected.contains(&index),
                            "{label}::{role}: handle {id}"
                        );
                    }
                }
                for index in expected {
                    open(&mut h);
                    let id = format!("bend:{family}stay_{side}:{index}");
                    let handle_id = Id::NULL.with(("plan-bend", app(&mut h).doc().id, &id));
                    let pos = h.ctx.read_response(handle_id).unwrap_or_else(|| panic!("{label}::{id} not drawn")).rect.center();
                    touch_tap(&mut h, pos);
                    let key = format!("bend:{index}:offset_y_mm");
                    let want_field = Id::NULL.with(("form-field", key.as_str()));
                    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some(cmd), "{label}::{id}");
                    assert_eq!(h.ctx.memory(|m| m.focused()), Some(want_field), "{label}::{id}");
                    // Write parity against Engine::move_plan_bend (M2).
                    let before = app(&mut h).doc().document.clone();
                    let scene = app(&mut h).doc().drawing.scene.clone();
                    let old = bends[index]["offset_y_mm"].as_f64().unwrap();
                    let new_val = if old > 0.0 { old + 1.5 } else { old - 1.5 };
                    let view = if id.starts_with("bend:seatstay_") { "seat_plan" } else { "top" };
                    let values: serde_json::Map<String, Value> = active_controls(&scene)
                        .into_iter()
                        .filter_map(|k| Some((k.to_owned(), scene["controls"][k].as_f64().map(Value::from)?)))
                        .collect();
                    let dragged = bikecraft_presentation::direct_edit::preview(
                        &json!({"document": before, "view": view, "node": id, "target": [0.0, 0.0], "lateral_offset_mm": new_val, "values": values}),
                        app(&mut h).engine.resources(),
                    )
                    .expect("move_plan_bend")["document"]
                        .clone();
                    assert_ne!(dragged, before, "{label}::{id}");
                    let form = app(&mut h).form().unwrap();
                    let fi = form.fields.iter().position(|f| f.key == key).expect("bend field");
                    app(&mut h).panel_mut().unwrap().draft[fi] = forms::format(app(&mut h).lang(), app(&mut h).settings.units, forms::Unit::Mm, new_val);
                    assert!(app(&mut h).apply_panel(), "{label}::{id}: {:?}", app(&mut h).panel().unwrap().error);
                    assert_eq!(app(&mut h).doc().document, dragged, "{label}::{id}: typed bend differs from move_plan_bend");
                }
            }
        }
    }
}

#[test]
fn inventory_phone_finger_pass() {
    let engine = Engine::new().expect("engine");
    let doc = |name: &str| fixtures(&engine).into_iter().find(|f| f.name == name).expect("fixture").doc;
    let mut h = harness(vec2(390.0, 844.0));
    h.step();

    // 1. Crowded (mounted): finger tap opens headset lower stack.
    load_doc(&mut h, doc("mounted"), "mounted-phone", false);
    let pos = handle_at(&h, "component/headset/lower_headset_stack");
    touch_tap(&mut h, pos);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("headset"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "lower_headset_stack"))));

    // 2. Zoomed in (sample) about the fork handle: it stays put, the rest spreads.
    load_doc(&mut h, doc("sample"), "sample-zoom", false);
    let work = app(&mut h).probe.canvas.expect("canvas");
    let fork = handle_at(&h, "component/fork/fork_length");
    let span = handle_at(&h, "rear").distance(fork);
    app(&mut h).doc_mut().views[0].as_mut().expect("side view").zoom_at(work, fork, 2.0);
    settle(&mut h);
    let zoomed = handle_at(&h, "component/fork/fork_length");
    let spread = handle_at(&h, "rear").distance(zoomed);
    assert!(spread > 1.7 * span, "not zoomed: {span} -> {spread}");
    assert!(work.contains(zoomed), "fork handle left the canvas: {zoomed:?}");
    touch_tap(&mut h, zoomed);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("fork"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "fork_length"))));

    // 3. Handles with no number (custom-joints): finger fallback opens tube panel;
    //    custom lasting joints open nothing.
    load_doc(&mut h, doc("custom-joints"), "custom-joints-phone", false);
    for (id, tube) in [("top_head_joint", "top_tube"), ("top_seat_joint", "top_tube"), ("down_head_joint", "down_tube"), ("bend:seat_tube:0", "seat_tube")] {
        app(&mut h).close_panel();
        app(&mut h).doc_mut().views = [None; 2];
        settle(&mut h);
        let pos = handle_at(&h, id);
        touch_tap(&mut h, pos);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("dimension"), "finger fallback {id}");
        assert_eq!(app(&mut h).doc().selected.as_deref(), Some(tube), "finger fallback tube {id}");
        assert!(!h.ctx.text_edit_focused(), "finger fallback {id} must not focus a text edit");
    }
    for id in ["joint:extra-hosted", "joint:extra-free"] {
        app(&mut h).close_panel();
        app(&mut h).doc_mut().views = [None; 2];
        settle(&mut h);
        let pos = handle_at(&h, id);
        touch_tap(&mut h, pos);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), None, "lasting exception {id} must open nothing");
    }
}

#[test]
fn step_2_routing_selects_item_prompts_and_writes_nothing() {
    let engine = Engine::new().expect("engine");
    let fixture_doc = |name: &str| fixtures(&engine).into_iter().find(|f| f.name == name).expect(name).doc;

    // Two guides and two routes: tapping the second switches view and item.
    let cables = engine
        .operation(
            "assembly.cables",
            json!({
                "document": example("gravel-seating"),
                "changes": {
                    "guides": [
                        {"id": "g0", "tube": "down_tube", "reference": "start", "distance_mm": 90.0},
                        {"id": "g1", "tube": "down_tube", "reference": "start", "distance_mm": 190.0}
                    ],
                    "routes": [
                        {"id": "r0", "waypoints": [[0.0, -50.0, 100.0], [220.0, -20.0, 220.0]], "diameter_mm": 4.0, "bend_radius_mm": 40.0},
                        {"id": "r1", "waypoints": [[20.0, 50.0, 120.0], [260.0, 20.0, 260.0]], "diameter_mm": 5.0, "bend_radius_mm": 40.0}
                    ]
                }
            }),
        )
        .expect("two cables");

    for (size, touch) in [(vec2(1440.0, 900.0), false), (vec2(390.0, 844.0), true)] {
        let mut h = harness(size);
        h.step();
        for (id, start_view, start_item, want_item, want_field) in [
            ("component/guide:g1/distance_mm", "boss", "g:g0", "g:g1", "g.distance_mm"),
            ("component/route:r1/diameter_mm", "steering", "r:r0", "r:r1", "r.diameter_mm"),
        ] {
            load_doc(&mut h, cables.clone(), "two-cables", false);
            let before = app(&mut h).doc().document.clone();
            let step = app(&mut h).doc().history.current();
            app(&mut h).open_command("routing");
            app(&mut h).form_select("view", start_view.into());
            app(&mut h).form_select("item", start_item.into());
            settle(&mut h);
            let mut pos = handle_at(&h, id);
            // At 390x844 pan the canvas so the handle sits clear of the open Routing window (never close it).
            if touch {
                if let Some(w) = app(&mut h).probe.window.filter(|w| w.contains(pos)) {
                    if let Some(view) = app(&mut h).doc_mut().views[0].as_mut() {
                        view.pan(vec2(0.0, w.bottom() - pos.y + 40.0));
                        settle(&mut h);
                        pos = handle_at(&h, id);
                    }
                }
                assert!(app(&mut h).probe.window.is_some(), "{size:?} {id}: routing window must stay open");
            }
            if touch {
                touch_tap(&mut h, pos);
            } else {
                click(&mut h, pos);
            }
            let p = app(&mut h).panel().expect("routing panel");
            assert_eq!(p.cmd, "routing", "{size:?} {id}");
            assert_eq!(p.sel.get("view").map(String::as_str), Some("lines"), "{size:?} {id}");
            assert_eq!(p.sel.get("item").map(String::as_str), Some(want_item), "{size:?} {id}");
            let field_id = Id::NULL.with(("form-field", want_field));
            assert_eq!(h.ctx.memory(|m| m.focused()), Some(field_id), "{size:?} {id}");
            let r = h.ctx.read_response(field_id).expect("field drawn");
            assert!(r.interact_rect.height() >= 8.0, "{size:?} {id}: not visible: {r:?}");
            assert_eq!(app(&mut h).doc().document, before, "{size:?} {id}: wrote document");
            assert_eq!(app(&mut h).doc().history.current(), step, "{size:?} {id}: added undo step");
        }
    }

    // Pending-changes prompt and zero writes across every routed family.
    let mut h = harness(vec2(1440.0, 900.0));
    h.step();
    for (fixture, id, want_cmd, want_sel, want_field) in [
        ("mounted", "component/saddle/exposed_length_mm", "seatpost", vec![], "exposed_length_mm"),
        ("mounted", "component/stem/spacer_stack_mm", "headset", vec![], "spacer_stack_mm"),
        ("step-through", "top_head_joint", "topology", vec![], "st.head"),
        ("step-through", "top_seat_joint", "topology", vec![], "st.seat"),
        ("cables", "component/guide:g1/distance_mm", "routing", vec![("view", "lines"), ("item", "g:g1")], "g.distance_mm"),
        ("cables", "component/route:r1/diameter_mm", "routing", vec![("view", "lines"), ("item", "r:r1")], "r.diameter_mm"),
        ("long-john", "component/fork/fork_length_mm", "long_john", vec![], "fork_length_mm"),
        ("long-john", "component/fork/fork_offset_mm", "long_john", vec![], "fork_offset_mm"),
        ("long-john", "component/wheel.front/front_tire_radius_mm", "long_john", vec![], "front_tire_radius_mm"),
    ] {
        let doc = fixture_doc(fixture);
        load_doc(&mut h, doc, fixture, false);
        let before = app(&mut h).doc().document.clone();
        let step = app(&mut h).doc().history.current();

        // Direct tap: no edits, no undo step.
        let pos = handle_at(&h, id);
        click(&mut h, pos);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some(want_cmd), "{fixture}::{id}");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", want_field))), "{fixture}::{id}");
        assert_eq!(app(&mut h).doc().document, before, "{fixture}::{id}: wrote doc");
        assert_eq!(app(&mut h).doc().history.current(), step, "{fixture}::{id}: undo step");

        // Unsaved changes in an open panel trigger the usual prompt.
        app(&mut h).close_panel();
        app(&mut h).open_command("primary");
        settle(&mut h);
        app(&mut h).panel_mut().unwrap().draft[0] = "999".into();
        let mut pos = handle_at(&h, id);
        if let Some(params) = app(&mut h).probe.layout.and_then(|l| l.params).filter(|r| r.contains(pos)) {
            if let Some(view) = app(&mut h).doc_mut().views[0].as_mut() {
                view.pan(vec2(params.left() - pos.x - 40.0, 0.0));
                settle(&mut h);
                pos = handle_at(&h, id);
            }
        }
        click(&mut h, pos);
        assert_eq!(app(&mut h).pending_cmd, Some(want_cmd), "{fixture}::{id}: missing prompt");
        app(&mut h).answer_pending(None);
        settle(&mut h);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("primary"), "{fixture}::{id}: cancel lost panel");
        assert_eq!(app(&mut h).panel().unwrap().draft[0], "999", "{fixture}::{id}: cancel lost draft");

        let pos = handle_at(&h, id);
        click(&mut h, pos);
        assert_eq!(app(&mut h).pending_cmd, Some(want_cmd), "{fixture}::{id}: missing second prompt");
        app(&mut h).answer_pending(Some(false));
        settle(&mut h);
        let p = app(&mut h).panel().expect("target panel");
        assert_eq!(p.cmd, want_cmd, "{fixture}::{id}: discard wrong panel");
        for (k, v) in want_sel {
            assert_eq!(p.sel.get(k).map(String::as_str), Some(v), "{fixture}::{id}: selector {k}");
        }
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", want_field))), "{fixture}::{id}: discard focus");
        assert_eq!(app(&mut h).doc().document, before, "{fixture}::{id}: prompt wrote doc");
        assert_eq!(app(&mut h).doc().history.current(), step, "{fixture}::{id}: prompt undo step");
    }

    // Bridge-mounted rim brake drops mount_radius_mm only when attached; missing hole and free keep it.
    let has_radius_node = |a: &BikeCraftApp| {
        a.doc().drawing.component_nodes.iter().any(|n| n.id == "component/brake:rear/mount_radius_mm")
    };
    load_doc(&mut h, fixture_doc("bridge-caliper"), "bridge-caliper", false);
    assert_eq!(app(&mut h).doc().drawing.scene["brakes"]["sides"]["rear"]["bridge_mount"]["status"], "attached");
    assert!(!has_radius_node(app(&mut h)), "attached bridge rim brake must not emit mount_radius_mm node");
    assert!(!canvas_handles(&h).iter().any(|(id, _)| id == "component/brake:rear/mount_radius_mm"));

    load_doc(&mut h, fixture_doc("bridge-caliper-missing-hole"), "bridge-caliper-missing-hole", false);
    assert_eq!(app(&mut h).doc().drawing.scene["brakes"]["sides"]["rear"]["bridge_mount"]["status"], "missing_hole");
    assert!(has_radius_node(app(&mut h)), "missing_hole bridge rim brake must keep mount_radius_mm node");
    assert!(canvas_handles(&h).iter().any(|(id, _)| id == "component/brake:rear/mount_radius_mm"));

    let free_rim = engine
        .operation("assembly.brakes", json!({"document": example("gravel-seating"), "changes": {"rear": {"kind": "rim"}}}))
        .expect("free rim");
    load_doc(&mut h, free_rim, "free-rim", false);
    assert!(has_radius_node(app(&mut h)), "free rim brake must keep mount_radius_mm node");
    assert!(canvas_handles(&h).iter().any(|(id, _)| id == "component/brake:rear/mount_radius_mm"));
}

#[test]
fn round_2_caliper_and_cable_routing_edges() {
    let engine = Engine::new().expect("engine");
    let fixture_doc = |name: &str| fixtures(&engine).into_iter().find(|f| f.name == name).expect(name).doc;

    let two_cables = engine
        .operation(
            "assembly.cables",
            json!({
                "document": example("gravel-seating"),
                "changes": {
                    "guides": [
                        {"id": "g0", "tube": "down_tube", "reference": "start", "distance_mm": 90.0},
                        {"id": "g1", "tube": "down_tube", "reference": "start", "distance_mm": 190.0}
                    ],
                    "routes": [
                        {"id": "r0", "waypoints": [[0.0, -50.0, 100.0], [220.0, -20.0, 220.0]], "diameter_mm": 4.0, "bend_radius_mm": 40.0},
                        {"id": "r1", "waypoints": [[20.0, 50.0, 120.0], [260.0, 20.0, 260.0]], "diameter_mm": 5.0, "bend_radius_mm": 40.0}
                    ]
                }
            }),
        )
        .expect("two cables");
    let sole_route = engine
        .operation(
            "assembly.cables",
            json!({
                "document": example("gravel-seating"),
                "changes": {
                    "guides": [],
                    "routes": [
                        {"id": "r1", "waypoints": [[20.0, 50.0, 120.0], [260.0, 20.0, 260.0]], "diameter_mm": 5.0, "bend_radius_mm": 40.0}
                    ]
                }
            }),
        )
        .expect("sole route");

    let mut h = harness(vec2(1440.0, 900.0));
    h.step();

    // 1. Same cable item with implicit selectors (empty p.sel) and dirty draft: no prompt, draft kept, focus moved.
    for (doc, label, id, key, dirty) in [
        (two_cables.clone(), "implicit-first-guide", "component/guide:g0/distance_mm", "g.distance_mm", "111"),
        (sole_route.clone(), "implicit-sole-route", "component/route:r1/diameter_mm", "r.diameter_mm", "6"),
    ] {
        load_doc(&mut h, doc, label, false);
        let before = app(&mut h).doc().document.clone();
        let step = app(&mut h).doc().history.current();
        app(&mut h).open_command("routing");
        settle(&mut h);
        let idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == key).expect(key);
        app(&mut h).panel_mut().unwrap().draft[idx] = dirty.into();
        let pos = handle_at(&h, id);
        click(&mut h, pos);
        assert_eq!(app(&mut h).pending_cmd, None, "{label}: must not prompt on same implicit item");
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("routing"), "{label}: panel changed");
        assert_eq!(app(&mut h).panel().unwrap().draft[idx], dirty, "{label}: lost dirty draft");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", key))), "{label}: wrong focus");
        assert_eq!(app(&mut h).doc().document, before, "{label}: wrote doc");
        assert_eq!(app(&mut h).doc().history.current(), step, "{label}: undo step");
    }

    // 2. Switching cable items with Cancel, Discard, and Apply.
    load_doc(&mut h, two_cables.clone(), "switch-cables", false);
    let step0 = app(&mut h).doc().history.current();
    app(&mut h).open_command("routing");
    settle(&mut h);
    let d_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "g.distance_mm").expect("g.distance_mm");
    app(&mut h).panel_mut().unwrap().draft[d_idx] = "115".into();
    let g1 = handle_at(&h, "component/guide:g1/distance_mm");
    click(&mut h, g1);
    assert_eq!(app(&mut h).pending_cmd, Some("routing"), "switch g0->g1 must prompt");
    app(&mut h).answer_pending(None);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().draft[d_idx], "115", "cancel must keep g0 draft");
    let g1_retry = handle_at(&h, "component/guide:g1/distance_mm");
    click(&mut h, g1_retry);
    app(&mut h).answer_pending(Some(false));
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:g1"), "discard -> g:g1");
    assert_eq!(app(&mut h).doc().document["cables"]["guides"][0]["distance_mm"], 90.0, "discard must not edit g0");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))), "discard focus");
    let d_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "g.distance_mm").expect("g.distance_mm");
    app(&mut h).panel_mut().unwrap().draft[d_idx] = "195".into();
    let g0 = handle_at(&h, "component/guide:g0/distance_mm");
    click(&mut h, g0);
    assert_eq!(app(&mut h).pending_cmd, Some("routing"), "switch g1->g0 must prompt");
    app(&mut h).answer_pending(Some(true));
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["cables"]["guides"][1]["distance_mm"], 195.0, "apply must commit g1");
    assert!(app(&mut h).doc().history.current() > step0, "apply must record one undo step");
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:g0"), "apply -> g:g0");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))), "apply focus");

    // 3. Folded panel expands and focuses target field.
    load_doc(&mut h, fixture_doc("mounted"), "folded-mounted", false);
    app(&mut h).open_command("seatpost");
    let mut prefs = app(&mut h).prefs();
    prefs.params_collapsed = true;
    app(&mut h).set_prefs(prefs);
    settle(&mut h);
    assert!(app(&mut h).prefs().params_collapsed, "precondition: folded");
    let pos = handle_at(&h, "component/saddle/exposed_length_mm");
    click(&mut h, pos);
    assert!(!app(&mut h).prefs().params_collapsed, "tap must unfold panel");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "exposed_length_mm"))));

    // 4. Phone (390x844) with Routing window staying open (panned clear of window, never closed).
    let mut ph = harness(vec2(390.0, 844.0));
    ph.step();
    load_doc(&mut ph, two_cables, "phone-routing-open", false);
    app(&mut ph).open_command("routing");
    app(&mut ph).form_select("view", "boss".into());
    app(&mut ph).form_select("item", "g:g0".into());
    settle(&mut ph);
    let win = app(&mut ph).probe.window.expect("routing window open");
    let mut g1_pos = handle_at(&ph, "component/guide:g1/distance_mm");
    if win.contains(g1_pos) {
        if let Some(view) = app(&mut ph).doc_mut().views[0].as_mut() {
            view.pan(vec2(0.0, win.bottom() - g1_pos.y + 40.0));
            settle(&mut ph);
            g1_pos = handle_at(&ph, "component/guide:g1/distance_mm");
        }
    }
    assert!(app(&mut ph).probe.window.is_some(), "routing window must stay open before tap");
    assert!(!app(&mut ph).probe.window.unwrap().contains(g1_pos), "g1 handle must be uncovered below open window: {g1_pos:?}");
    touch_tap(&mut ph, g1_pos);
    let rp = app(&mut ph).panel().expect("routing panel");
    assert_eq!(rp.sel.get("view").map(String::as_str), Some("lines"));
    assert_eq!(rp.sel.get("item").map(String::as_str), Some("g:g1"));
    assert_eq!(ph.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))));

    // 5. Locked frame: step-through opens topology (disabled field visible); long-john study stays editable.
    let mut st_locked = fixture_doc("step-through");
    st_locked["constraints"] = json!({"frame_locked": true});
    load_doc(&mut h, st_locked, "st-locked", false);
    let st_pos = handle_at(&h, "top_head_joint");
    click(&mut h, st_pos);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("topology"));
    let st_field = app(&mut h).form().unwrap().field("st.head").expect("st.head").clone();
    assert!(!st_field.enabled, "locked frame disables st.head");

    let mut lj_locked = fixture_doc("long-john");
    lj_locked["constraints"] = json!({"frame_locked": true});
    load_doc(&mut h, lj_locked, "lj-locked", false);
    let lj_pos = handle_at(&h, "component/fork/fork_length_mm");
    click(&mut h, lj_pos);
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("long_john"));
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "fork_length_mm"))));
    assert!(app(&mut h).form().unwrap().field("fork_length_mm").expect("fork_length_mm").enabled);

    // 6. Cold Long John study (no saved study): seeded from special_frame configuration.
    let lj_cold = engine
        .operation("project.special_frame.apply", json!({"family": "long_john", "variant": "diamond", "configuration": {"front_offset_x_mm": 720.0}}))
        .expect("lj-cold");
    assert!(lj_cold.get("studies").is_none_or(|s| s["long_john"].is_null()));
    load_doc(&mut h, lj_cold, "lj-cold", false);
    for (id, key) in [
        ("component/fork/fork_length_mm", "fork_length_mm"),
        ("component/fork/fork_offset_mm", "fork_offset_mm"),
        ("component/wheel.front/front_tire_radius_mm", "front_tire_radius_mm"),
    ] {
        app(&mut h).close_panel();
        app(&mut h).doc_mut().views = [None; 2];
        settle(&mut h);
        let pos = handle_at(&h, id);
        click(&mut h, pos);
        assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("long_john"), "cold {id}");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", key))), "cold {id}");
    }
}

#[test]
fn round_3_stale_cable_selector_after_remove_and_undo() {
    let engine = Engine::new().expect("engine");
    let two_guides = engine
        .operation(
            "assembly.cables",
            json!({
                "document": example("gravel-seating"),
                "changes": {
                    "guides": [
                        {"id": "g0", "tube": "down_tube", "reference": "start", "distance_mm": 90.0},
                        {"id": "g1", "tube": "down_tube", "reference": "start", "distance_mm": 190.0}
                    ],
                    "routes": []
                }
            }),
        )
        .expect("two guides");

    let mut h = harness(vec2(1440.0, 900.0));
    h.step();

    // 1. Explicit g0 removed with g1 left: clean tap on g1, dirty draft on g1, and Apply + new dirty draft on g1.
    load_doc(&mut h, two_guides.clone(), "stale-after-remove", false);
    app(&mut h).open_command("routing");
    app(&mut h).form_select("item", "g:g0".into());
    settle(&mut h);
    app(&mut h).form_action("remove_item");
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:g0"), "precondition: stale sel g:g0");
    let d_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "g.distance_mm").expect("g.distance_mm");
    // 1a. Dirty draft right after remove_item (stale sel g:g0, displayed g:g1).
    app(&mut h).panel_mut().unwrap().draft[d_idx] = "205".into();
    let g1_pos = handle_at(&h, "component/guide:g1/distance_mm");
    click(&mut h, g1_pos);
    assert_eq!(app(&mut h).pending_cmd, None, "remove-dirty: must not prompt on displayed g1");
    assert_eq!(app(&mut h).panel().unwrap().draft[d_idx], "205", "remove-dirty: must keep g1 draft");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))), "remove-dirty: focus");

    // 1b. After Apply on g1 + new dirty draft on g1 (stale sel still g:g0).
    assert!(app(&mut h).apply_panel(), "apply g1: {:?}", app(&mut h).panel().unwrap().error);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["cables"]["guides"][0]["distance_mm"], 205.0);
    let d_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "g.distance_mm").expect("g.distance_mm");
    app(&mut h).panel_mut().unwrap().draft[d_idx] = "215".into();
    let g1_pos = handle_at(&h, "component/guide:g1/distance_mm");
    click(&mut h, g1_pos);
    assert_eq!(app(&mut h).pending_cmd, None, "apply-dirty: must not prompt on displayed g1");
    assert_eq!(app(&mut h).panel().unwrap().draft[d_idx], "215", "apply-dirty: must keep g1 draft");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))), "apply-dirty: focus");

    // 2. After undo of an added guide (stale sel points to undone guida-1, displayed g:g0).
    load_doc(&mut h, two_guides, "stale-after-undo-add", false);
    app(&mut h).open_command("routing");
    settle(&mut h);
    app(&mut h).form_action("add_guide");
    settle(&mut h);
    assert!(app(&mut h).apply_panel(), "commit add_guide: {:?}", app(&mut h).panel().unwrap().error);
    settle(&mut h);
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:guida-1"), "precondition: sel g:guida-1");
    let ctx = h.ctx.clone();
    app(&mut h).run_command("undo", &ctx);
    settle(&mut h);
    assert_eq!(app(&mut h).doc().history.current(), 0, "precondition: undo reverted add_guide");
    assert_eq!(app(&mut h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:guida-1"), "precondition: stale sel after undo");
    let d_idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "g.distance_mm").expect("g.distance_mm");
    app(&mut h).panel_mut().unwrap().draft[d_idx] = "99".into();
    let g0_pos = handle_at(&h, "component/guide:g0/distance_mm");
    click(&mut h, g0_pos);
    assert_eq!(app(&mut h).pending_cmd, None, "undo-add: must not prompt on displayed g0");
    assert_eq!(app(&mut h).panel().unwrap().draft[d_idx], "99", "undo-add: must keep g0 draft");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", "g.distance_mm"))), "undo-add: focus");

    // 3. Other panels unchanged: brakes side, wheels side, headset spacer, and tube panel switch prompt.
    let fixture_doc = |name: &str| fixtures(&engine).into_iter().find(|f| f.name == name).expect(name).doc;
    for (fixture, cmd, handle, key, dirty) in [
        ("bridge-caliper", "brakes", "component/brake:front/rotor_diameter_mm", "rotor_diameter_mm", "180"),
        ("mounted", "wheels", "component/wheel.front/rim_bsd_mm", "rim_bsd_mm", "584"),
        ("mounted", "headset", "component/stem/spacer_stack_mm", "spacer_stack_mm", "30"),
    ] {
        load_doc(&mut h, fixture_doc(fixture), fixture, false);
        app(&mut h).open_command(cmd);
        app(&mut h).doc_mut().views = [None; 2];
        settle(&mut h);
        let idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == key).expect(key);
        app(&mut h).panel_mut().unwrap().draft[idx] = dirty.into();
        let pos = handle_at(&h, handle);
        click(&mut h, pos);
        assert_eq!(app(&mut h).pending_cmd, None, "{cmd}: same panel must not prompt");
        assert_eq!(app(&mut h).panel().unwrap().draft[idx], dirty, "{cmd}: must keep dirty draft");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(Id::NULL.with(("form-field", key))), "{cmd}: focus");
    }
    load_doc(&mut h, fixture_doc("mounted"), "tube-switch-prompt", false);
    app(&mut h).open_command("profile");
    app(&mut h).form_select("member", "top_tube".into());
    app(&mut h).doc_mut().views = [None; 2];
    settle(&mut h);
    let idx = app(&mut h).form().unwrap().fields.iter().position(|f| f.key == "roll_deg").expect("roll_deg");
    app(&mut h).panel_mut().unwrap().draft[idx] = "15".into();
    assert!(app(&mut h).panel_holds(), "precondition: dirty profile holds");
    let pos = handle_at(&h, "component/stem/spacer_stack_mm");
    click(&mut h, pos);
    assert_eq!(app(&mut h).pending_cmd, Some("headset"), "dirty profile -> stem spacer must prompt");
}

#[test]
fn round_4_discard_staged_guide_skips_focus_and_stale_selector() {
    let engine = Engine::new().expect("engine");
    let two_guides = engine
        .operation(
            "assembly.cables",
            json!({
                "document": example("gravel-seating"),
                "changes": {
                    "guides": [
                        {"id": "g0", "tube": "down_tube", "reference": "start", "distance_mm": 90.0},
                        {"id": "g1", "tube": "down_tube", "reference": "start", "distance_mm": 190.0}
                    ],
                    "routes": []
                }
            }),
        )
        .expect("two guides");

    let mut h = harness(vec2(1440.0, 900.0));
    h.step();

    let stage_and_tap_new = |h: &mut Harness<'static, State>, name: &str| {
        load_doc(h, two_guides.clone(), name, false);
        app(h).open_command("routing");
        settle(h);
        app(h).form_action("add_guide");
        settle(h);
        app(h).form_select("item", "g:g0".into());
        app(h).doc_mut().views = [None; 2];
        settle(h);
        assert!(app(h).panel_holds(), "{name}: staged guide must hold panel");
        assert_eq!(app(h).doc().document["cables"]["guides"].as_array().map(Vec::len), Some(3), "{name}: guida-1 staged");
        assert_eq!(app(h).panel().unwrap().sel.get("item").map(String::as_str), Some("g:g0"), "{name}: g0 selected");
        let pos = handle_at(h, "component/guide:guida-1/distance_mm");
        click(h, pos);
        assert_eq!(app(h).pending_cmd, Some("routing"), "{name}: tapping staged guida-1 while g0 selected must prompt");
    };

    // 1. Discard: staged guida-1 is gone; panel stays open on g0 without focus or stale selector.
    stage_and_tap_new(&mut h, "r4-discard");
    app(&mut h).answer_pending(Some(false));
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().map(Vec::len), Some(2), "discard: guida-1 removed");
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("routing"), "discard: panel stays open");
    assert_eq!(
        app(&mut h).panel().unwrap().sel.get("item").map(String::as_str),
        None,
        "discard: must not leave stale g:guida-1 selector"
    );
    assert_eq!(app(&mut h).panel().unwrap().focus, None, "discard: must not queue focus on surviving g0");
    assert_ne!(
        h.ctx.memory(|m| m.focused()),
        Some(Id::NULL.with(("form-field", "g.distance_mm"))),
        "discard: must not focus surviving g0 distance_mm"
    );

    // 2. Apply: staged guida-1 is saved, selected, and its distance_mm gets focus.
    stage_and_tap_new(&mut h, "r4-apply");
    app(&mut h).answer_pending(Some(true));
    settle(&mut h);
    assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().map(Vec::len), Some(3), "apply: guida-1 saved");
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("routing"), "apply: panel stays open");
    assert_eq!(
        app(&mut h).panel().unwrap().sel.get("item").map(String::as_str),
        Some("g:guida-1"),
        "apply: guida-1 selected"
    );
    assert_eq!(app(&mut h).form().unwrap().field("g.distance_mm").unwrap().value, "130", "apply: shows guida-1 value");
    assert_eq!(
        h.ctx.memory(|m| m.focused()),
        Some(Id::NULL.with(("form-field", "g.distance_mm"))),
        "apply: focuses guida-1 distance_mm"
    );

    // 3. Cancel (stay in the panel): staged guida-1 stays staged, panel stays on g0.
    stage_and_tap_new(&mut h, "r4-cancel");
    app(&mut h).answer_pending(None);
    settle(&mut h);
    assert!(app(&mut h).panel_holds(), "cancel: staged guida-1 remains pending");
    assert_eq!(app(&mut h).doc().document["cables"]["guides"].as_array().map(Vec::len), Some(3), "cancel: guida-1 still staged");
    assert_eq!(app(&mut h).panel().map(|p| p.cmd), Some("routing"), "cancel: panel stays open");
    assert_eq!(
        app(&mut h).panel().unwrap().sel.get("item").map(String::as_str),
        Some("g:g0"),
        "cancel: keeps g0 selected"
    );
    assert_eq!(app(&mut h).form().unwrap().field("g.distance_mm").unwrap().value, "90", "cancel: keeps g0 value");
}
