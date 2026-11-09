//! Two-station tandem study with independent timing and final-drive circuits.
use crate::{
    assembly, connectivity, documents,
    drivetrain::{open_loop_length, pitch_radius},
    geometry::{self, add, scale, sub, unit},
    interfaces::{vector, Vector},
    models, CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::TAU;

#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Configuration {
    boom_x_mm: f64,
    stoker_bb_z_mm: f64,
    stoker_seat_length_mm: f64,
    stoker_seat_angle_deg: f64,
    captain_saddle_rise_mm: f64,
    stoker_saddle_rise_mm: f64,
    stoker_bar_back_mm: f64,
    stoker_bar_rise_mm: f64,
    timing_captain_teeth: u32,
    timing_stoker_teeth: u32,
    drive_ring_teeth: u32,
    rear_cog_teeth: u32,
    timing_captain_line_mm: f64,
    timing_stoker_line_mm: f64,
    drive_ring_line_mm: f64,
    rear_cog_line_mm: f64,
    chain_pitch_mm: f64,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            boom_x_mm: 730.,
            stoker_bb_z_mm: 0.,
            stoker_seat_length_mm: 480.,
            stoker_seat_angle_deg: 73.,
            captain_saddle_rise_mm: 170.,
            stoker_saddle_rise_mm: 170.,
            stoker_bar_back_mm: 130.,
            stoker_bar_rise_mm: 20.,
            timing_captain_teeth: 42,
            timing_stoker_teeth: 42,
            drive_ring_teeth: 46,
            rear_cog_teeth: 18,
            timing_captain_line_mm: 45.,
            timing_stoker_line_mm: 45.,
            drive_ring_line_mm: 48.,
            rear_cog_line_mm: 48.,
            chain_pitch_mm: 12.7,
        }
    }
}

impl Configuration {
    fn validate(&self) -> CoreResult<()> {
        for (key, value, lo, hi) in [
            ("boom_x_mm", self.boom_x_mm, 420., 1050.),
            ("stoker_bb_z_mm", self.stoker_bb_z_mm, -120., 120.),
            (
                "stoker_seat_length_mm",
                self.stoker_seat_length_mm,
                280.,
                700.,
            ),
            (
                "stoker_seat_angle_deg",
                self.stoker_seat_angle_deg,
                60.,
                88.,
            ),
            (
                "captain_saddle_rise_mm",
                self.captain_saddle_rise_mm,
                40.,
                350.,
            ),
            (
                "stoker_saddle_rise_mm",
                self.stoker_saddle_rise_mm,
                40.,
                350.,
            ),
            ("stoker_bar_back_mm", self.stoker_bar_back_mm, 30., 400.),
            ("stoker_bar_rise_mm", self.stoker_bar_rise_mm, -180., 240.),
            (
                "timing_captain_line_mm",
                self.timing_captain_line_mm,
                20.,
                95.,
            ),
            (
                "timing_stoker_line_mm",
                self.timing_stoker_line_mm,
                20.,
                95.,
            ),
            ("drive_ring_line_mm", self.drive_ring_line_mm, 20., 95.),
            ("rear_cog_line_mm", self.rear_cog_line_mm, 20., 95.),
            ("chain_pitch_mm", self.chain_pitch_mm, 6., 25.4),
            (
                "timing_captain_teeth",
                self.timing_captain_teeth.into(),
                12.,
                100.,
            ),
            (
                "timing_stoker_teeth",
                self.timing_stoker_teeth.into(),
                12.,
                100.,
            ),
            ("drive_ring_teeth", self.drive_ring_teeth.into(), 12., 100.),
            ("rear_cog_teeth", self.rear_cog_teeth.into(), 9., 60.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{key}"),
                    format!("{key} must be between {lo} and {hi}"),
                ));
            }
        }
        Ok(())
    }
}

fn circuit(start: Vector, end: Vector, teeth: [u32; 2], pitch: f64) -> Value {
    let [r1, r2] = teeth.map(|n| pitch_radius(pitch, n));
    let [dx, dy, dz] = sub(end, start);
    let distance = dx.hypot(dz);
    let state = if dy.abs() > 1e-6 {
        "misaligned"
    } else if distance <= r1 + r2 {
        "overlap"
    } else {
        "solved"
    };
    let mut trace = Vec::new();
    let mut length = None;
    if state == "solved" {
        length = Some(open_loop_length(distance, r1, r2));
        let axis = dz.atan2(dx);
        let half = ((r1 - r2) / distance).acos();
        for (center, radius, begin, sweep) in [
            (start, r1, axis + half, TAU - 2. * half),
            (end, r2, axis - half, 2. * half),
        ] {
            trace.extend((0..=32).map(|i| {
                let (sin, cos) = (begin + sweep * f64::from(i) / 32.).sin_cos();
                add(center, [radius * cos, 0., radius * sin])
            }));
        }
    }
    json!({
        "state":state, "centers_mm":[start,end], "center_distance_mm":distance,
        "chainline_offset_mm":dy, "teeth":teeth, "pitch_radii_mm":[r1,r2],
        "ideal_loop_length_mm":length, "outline_mm":trace,
        "speed_ratio":f64::from(teeth[0])/f64::from(teeth[1]),
    })
}

pub(crate) fn study(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let document = crate::object_member(payload, "document")?;
    let spec = if document.get("assembly_version").is_some() {
        assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&spec)?;
    let config: Configuration = match payload.get("configuration") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|e| {
            CoreError::new("validation_error", "/payload/configuration", e.to_string())
        })?,
        None => Configuration::default(),
    };
    config.validate()?;
    let captain_bar = if document.get("front_end").is_some_and(Value::is_object) {
        assembly::solve(document, resources)?["front_end"]["datums"]["handlebar_center"].clone()
    } else {
        Value::Null
    };
    let frame = geometry::solve(&spec, resources)?;
    let points = &frame["points"];
    let captain_bb = vector(&points["bb"])?;
    let captain_top = vector(&points["seat_top"])?;
    let stoker_bb = [-config.boom_x_mm, 0., config.stoker_bb_z_mm];
    let rear = add(vector(&points["rear_axle"])?, stoker_bb);
    let front = vector(&points["front_axle"])?;
    let (sin, cos) = config.stoker_seat_angle_deg.to_radians().sin_cos();
    let seat_axis = [-cos, 0., sin];
    let stoker_top = add(stoker_bb, scale(seat_axis, config.stoker_seat_length_mm));
    let seat_samples = frame["seat_curve"]["samples"].as_array().unwrap();
    let previous = vector(&seat_samples[seat_samples.len() - 2])?;
    let captain_axis = unit(sub(captain_top, previous))?;
    let captain_saddle = add(
        captain_top,
        scale(captain_axis, config.captain_saddle_rise_mm),
    );
    let stoker_saddle = add(stoker_top, scale(seat_axis, config.stoker_saddle_rise_mm));
    let stoker_bar = add(
        captain_top,
        [-config.stoker_bar_back_mm, 0., config.stoker_bar_rise_mm],
    );

    let rear_radius = spec.rear_bsd / 2. + spec.rear_tire_height;
    let front_radius = spec.front_bsd / 2. + spec.front_tire_height;
    let [dx, _, dz] = sub(front, rear);
    let ratio = (front_radius - rear_radius) / dx.hypot(dz);
    if dx <= 0. || ratio.abs() >= 1. {
        return Err(CoreError::geometry(
            "Tandem wheels cannot share a forward ground plane",
        ));
    }
    let pitch = ratio.asin() - dz.atan2(dx);
    let (sin, cos) = pitch.sin_cos();
    let ground_z = rear[0] * sin + rear[2] * cos - rear_radius;
    let height = |point: Vector| point[0] * sin + point[2] * cos - ground_z;
    let timing = circuit(
        add(captain_bb, [0., config.timing_captain_line_mm, 0.]),
        add(stoker_bb, [0., config.timing_stoker_line_mm, 0.]),
        [config.timing_captain_teeth, config.timing_stoker_teeth],
        config.chain_pitch_mm,
    );
    let drive = circuit(
        add(stoker_bb, [0., -config.drive_ring_line_mm, 0.]),
        add(rear, [0., -config.rear_cog_line_mm, 0.]),
        [config.drive_ring_teeth, config.rear_cog_teeth],
        config.chain_pitch_mm,
    );
    let mut paths = vec![
        json!({"id":"boom","points":[captain_bb,stoker_bb]}),
        json!({"id":"stoker-seat","points":[stoker_bb,stoker_top]}),
        json!({"id":"stoker-top","points":[captain_top,stoker_top]}),
        json!({"id":"seat-stay","points":[stoker_top,rear]}),
        json!({"id":"chain-stay","points":[stoker_bb,rear]}),
        json!({"id":"captain-seat","points":seat_samples}),
        json!({"id":"head","points":[points["head_bottom"],points["head_top"]]}),
        json!({"id":"fork","points":[points["fork_crown"],front]}),
    ];
    for (role, tube) in frame["tubes"].as_object().unwrap() {
        let samples = frame["tubing"][role]["sections"].as_array().map(|rows| {
            rows.iter()
                .map(|row| row["origin_mm"].clone())
                .collect::<Vec<_>>()
        });
        paths.push(json!({"id":role,"points":samples.unwrap_or_else(|| vec![tube["start"].clone(),tube["end"].clone()])}));
    }
    for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
        let id = format!("extra_tube_{}", tube["id"].as_str().unwrap());
        paths.push(json!({"id":id,"points":[tube["start"],tube["end"]]}));
    }
    // The ordinary front frame stays unchanged in the tandem. Extra members
    // are supported only when every endpoint references a host retained in
    // that front frame; rear-axle hosts would otherwise point to the original
    // bicycle axle, not the relocated tandem rear axle. An omitted top tube
    // (step-through) needs at least one extra member, and is never recreated.
    let front_supported = match spec.topology.as_ref() {
        None => frame.get("extra_tubes").is_none() && frame["tubes"].get("top_tube").is_some(),
        Some(topology) => {
            let value = serde_json::to_value(topology).expect("serializable topology");
            let tubes = value["extra_tubes"].as_array().cloned().unwrap_or_default();
            let top_retained = !topology.omit_top_tube;
            !topology.omit_down_tube
                && topology.joints.is_empty()
                && (top_retained || !tubes.is_empty())
                && frame["tubes"].get("top_tube").is_some() == top_retained
                && tubes.iter().all(|tube| {
                    ["start", "end"]
                        .iter()
                        .all(|end| match tube[end]["tube"].as_str() {
                            Some("seat_tube" | "down_tube" | "head_tube" | "bb_shell") => true,
                            Some("top_tube") => top_retained,
                            _ => false,
                        })
                })
        }
    };
    // `members`/`anchors_mm` stay the nominal rear/station subgraph. The
    // additive `front_frame` is the resolved front-frame member graph.
    let frame_connectivity = if document.get("assembly_version").is_none()
        && frame["seat_curve"]["radius"].is_null()
        && [
            "tubing",
            "rear_triangle",
            "seat_sleeve",
            "seat_sleeve_lower",
        ]
        .iter()
        .all(|key| frame.get(*key).is_none())
        && spec.chainstay_layout == "tubular"
        && front_supported
    {
        json!({
            "basis": "shared_nominal_centerline_datum",
            "anchors_mm": {
                "captain_bb": captain_bb, "captain_seat_top": captain_top,
                "stoker_bb": stoker_bb, "stoker_seat_top": stoker_top, "rear_axle": rear,
            },
            "abstract_anchors": ["rear_axle"],
            "members": {
                "BB_shell_PROXY": ["captain_bb"],
                "Bent_seat_tube_PROXY": ["captain_bb", "captain_seat_top"],
                "tandem_stoker_bb": ["stoker_bb"],
                "tandem_boom": ["captain_bb", "stoker_bb"],
                "tandem_stoker_seat": ["stoker_bb", "stoker_seat_top"],
                "tandem_stoker_top": ["captain_seat_top", "stoker_seat_top"],
                "tandem_seat_stay": ["stoker_seat_top", "rear_axle"],
                "tandem_chain_stay": ["stoker_bb", "rear_axle"],
            },
            "front_frame": connectivity::front_report(&spec)?,
            "front_frame_shared_cad_bodies": ["BB_shell_PROXY", "Bent_seat_tube_PROXY"],
        })
    } else {
        Value::Null
    };
    Ok(json!({
        "frame_connectivity":frame_connectivity,
        "configuration":config,"members":paths,"timing":timing,"final_drive":drive,
        "ground":{"pitch_deg":pitch.to_degrees(),"z_mm":ground_z,"wheelbase_mm":dx*cos-dz*sin},
        "captain":{"bb_mm":captain_bb,"seat_top_mm":captain_top,"saddle_mm":captain_saddle,
            "bb_height_mm":height(captain_bb),"handlebar_mm":captain_bar},
        "stoker":{"bb_mm":stoker_bb,"seat_top_mm":stoker_top,"saddle_mm":stoker_saddle,
            "handlebar_mm":stoker_bar,"bb_height_mm":height(stoker_bb)},
        "wheels":{"front":{"center_mm":front,"radius_mm":front_radius},
            "rear":{"center_mm":rear,"radius_mm":rear_radius}},
    }))
}
