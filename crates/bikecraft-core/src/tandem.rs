//! Two-station tandem study with independent timing and final-drive circuits.
use crate::{
    assembly, connectivity, documents,
    drivetrain::{open_loop_length, pitch_radius},
    geometry::{self, add, scale, sub, unit},
    ground::GroundPose,
    interfaces::{vector, Vector},
    models, CoreError, CoreResult, Resources,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, f64::consts::TAU};

type Axes = BTreeMap<String, [Vector; 2]>;
const CONNECTION_TOLERANCE_MM: f64 = 1e-6;

fn along(axis: [Vector; 2], fraction: f64) -> Vector {
    add(axis[0], scale(sub(axis[1], axis[0]), fraction))
}

fn fraction_on(axis: [Vector; 2], point: Vector) -> f64 {
    let delta = sub(axis[1], axis[0]);
    let offset = sub(point, axis[0]);
    offset.iter().zip(delta).map(|(a, b)| a * b).sum::<f64>()
        / delta.iter().map(|v| v * v).sum::<f64>()
}

/// A material endpoint must coincide with its declared host station, either
/// on the centreline or on the explicitly declared cylindrical side surface.
/// This is a spatial check, not a weld, interference or strength assessment.
fn check_end(
    axes: &Axes,
    checks: &mut Vec<Value>,
    (member, endpoint): (&str, usize),
    host: &str,
    fraction: f64,
    offset: Vector,
    radius: f64,
) -> bool {
    let (Some(member_axis), Some(host_axis)) = (axes.get(member), axes.get(host)) else {
        return false;
    };
    let target = along(*host_axis, fraction);
    let expected = add(target, offset);
    let error = geometry::norm(sub(member_axis[endpoint], expected));
    let radial = geometry::norm(offset);
    let direction = sub(host_axis[1], host_axis[0]);
    let axial_offset = offset
        .iter()
        .zip(direction)
        .map(|(a, b)| a * b)
        .sum::<f64>();
    let valid = (0. ..=1.).contains(&fraction)
        && error <= CONNECTION_TOLERANCE_MM
        && axial_offset.abs() <= CONNECTION_TOLERANCE_MM
        && (radial <= CONNECTION_TOLERANCE_MM
            || (radius > 0. && (radial - radius).abs() <= CONNECTION_TOLERANCE_MM));
    checks.push(
        json!({"member":member,"endpoint":if endpoint==0 {"start"} else {"end"},
        "host":host,"fraction":fraction,"offset_mm":offset,"host_radius_mm":radius,
        "position_mm":member_axis[endpoint],"host_position_mm":target,"error_mm":error,
        "valid":valid}),
    );
    valid
}

fn distinct_members(axes: &Axes) -> bool {
    let rows: Vec<_> = axes.iter().collect();
    rows.iter().enumerate().all(|(index, (_, a))| {
        geometry::norm(sub(a[1], a[0])) >= 1.
            && a.iter().flatten().all(|coordinate| coordinate.is_finite())
            && rows[index + 1..].iter().all(|(_, b)| {
                !((geometry::norm(sub(a[0], b[0])) <= CONNECTION_TOLERANCE_MM
                    && geometry::norm(sub(a[1], b[1])) <= CONNECTION_TOLERANCE_MM)
                    || (geometry::norm(sub(a[0], b[1])) <= CONNECTION_TOLERANCE_MM
                        && geometry::norm(sub(a[1], b[0])) <= CONNECTION_TOLERANCE_MM))
            })
    })
}

fn host_id(name: &str, axes: &Axes) -> String {
    let extra = format!("extra_tube_{name}");
    // A source-frame extra may have a name such as "boom". Resolve its
    // declared identity before considering the tandem's generated members.
    if axes.contains_key(&extra) {
        extra
    } else {
        name.to_string()
    }
}

/// The paired wizard rails are a tandem member family. Their front declarations
/// attach at the captain station; the station/rear spans are generated below.
/// Recognize the old single-bike wizard declaration too, so reopening an old
/// draft resolves the same connected two-station structure without mutating it.
fn mixte_pair(topology: &Value) -> bool {
    let Some(tubes) = topology["extra_tubes"].as_array() else {
        return false;
    };
    if tubes.len() != 2
        || topology["omit_top_tube"] != true
        || topology["omit_down_tube"] == true
        || topology["omit_seat_tube"] == true
    {
        return false;
    }
    ["longherone-destro", "longherone-sinistro"]
        .iter()
        .enumerate()
        .all(|(side, id)| {
            tubes
                .iter()
                .find(|tube| tube["id"] == *id)
                .is_some_and(|tube| {
                    tube["start"]["tube"] == "head_tube"
                        && tube["start"]["fraction"] == 0.45
                        && ((tube["end"]["tube"] == "seat_tube" && tube["end"]["fraction"] == 0.6)
                            || (tube["end"]["tube"] == "rear_axle"
                                && tube["end"]["fraction"] == side as f64))
                })
        })
}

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
                let error = CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{key}"),
                    format!("{key} must be between {lo} and {hi}"),
                )
                .range(key, lo, hi, true);
                return Err(if key.ends_with("_teeth") {
                    error.count()
                } else if key.ends_with("_deg") {
                    error.unit("deg")
                } else {
                    error
                });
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
    let captain_joint = geometry::top_seat_joint(&spec)?;
    let stoker_joint = sub(stoker_top, scale(seat_axis, spec.seat_joint_inset));
    if spec.seat_stay_drop > 0.
        && spec.seat_joint_inset + spec.seat_stay_drop >= geometry::norm(sub(stoker_top, stoker_bb))
    {
        return Err(CoreError::geometry(
            "Seat stay drop must keep the joint on the upper straight section of the seat tube",
        )
        .limit(
            "below",
            "seat_stay_drop",
            geometry::norm(sub(stoker_top, stoker_bb)) - spec.seat_joint_inset,
        )
        .against("stoker_seat_length_mm")
        .against("seat_joint_inset"));
    }
    let stoker_stay_joint = sub(stoker_joint, scale(seat_axis, spec.seat_stay_drop));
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
    let ground = GroundPose::solve_forward(
        front,
        rear,
        front_radius,
        rear_radius,
        "Tandem wheels cannot share a forward ground plane",
    )?;
    let ground_z = ground.place(rear)[2] - rear_radius;
    let height = |point: Vector| ground.place(point)[2] - ground_z;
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
    let topology = spec
        .topology
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .expect("serializable topology")
        .unwrap_or(Value::Null);
    let mixte = mixte_pair(&topology);
    let mut front_spec = spec.clone();
    if mixte {
        // Old wizard mixte drafts used the single-bike axle. Normalize the
        // declared front graph to the captain seat without changing the file.
        let mut normalized = topology.clone();
        for tube in normalized["extra_tubes"].as_array_mut().unwrap() {
            tube["end"] = json!({"tube":"seat_tube","fraction":0.6});
        }
        front_spec.topology = Some(serde_json::from_value(normalized).expect("valid mixte hosts"));
    }
    let front_graph = connectivity::front_report(&front_spec)?;
    let mut axes = Axes::from([
        (
            "bb_shell".into(),
            [
                add(captain_bb, [0., -spec.bb_width / 2., 0.]),
                add(captain_bb, [0., spec.bb_width / 2., 0.]),
            ],
        ),
        ("seat_tube".into(), [captain_bb, captain_top]),
        (
            "head_tube".into(),
            [
                vector(&points["head_bottom"])?,
                vector(&points["head_top"])?,
            ],
        ),
        (
            "stoker-bb-shell".into(),
            [
                add(stoker_bb, [0., -spec.bb_width / 2., 0.]),
                add(stoker_bb, [0., spec.bb_width / 2., 0.]),
            ],
        ),
        ("boom".into(), [captain_bb, stoker_bb]),
        ("stoker-seat".into(), [stoker_bb, stoker_top]),
        ("stoker-top".into(), [captain_joint, stoker_joint]),
        ("seat-stay".into(), [stoker_stay_joint, rear]),
        ("chain-stay".into(), [stoker_bb, rear]),
    ]);
    for (role, tube) in frame["tubes"].as_object().unwrap() {
        axes.insert(
            role.clone(),
            [vector(&tube["start"])?, vector(&tube["end"])?],
        );
    }
    let mut resolved_extras = frame["extra_tubes"].as_array().cloned().unwrap_or_default();
    let mut generated = Vec::new();
    let mut rail_checks = Vec::new();
    let mut rail_anchors = Vec::new();
    if mixte {
        let head_radius = along(
            [
                [spec.head_od / 2., 0., 0.],
                [spec.head_diameters()[1] / 2., 0., 0.],
            ],
            0.45,
        )[0];
        for (slug, side, sign) in [
            ("longherone-destro", "drive", -1.),
            ("longherone-sinistro", "left", 1.),
        ] {
            let front_id = format!("extra_tube_{slug}");
            let head_offset = [0., sign * head_radius, 0.];
            let captain_offset = [0., sign * spec.seat_od / 2., 0.];
            let stoker_offset = [0., sign * 28.6 / 2., 0.];
            let head_point = add(along(axes["head_tube"], 0.45), head_offset);
            let captain_point = add(along(axes["seat_tube"], 0.6), captain_offset);
            let stoker_point = add(along(axes["stoker-seat"], 0.6), stoker_offset);
            let tube = resolved_extras
                .iter_mut()
                .find(|tube| tube["id"] == slug)
                .unwrap();
            tube["start"] = json!(head_point);
            tube["end"] = json!(captain_point);
            let length = geometry::norm(sub(captain_point, head_point));
            tube["length_mm"] = json!(length);
            let diameter = tube["diameter_mm"].as_f64().unwrap();
            let wall = tube["wall_mm"].as_f64().unwrap();
            tube["volume_mm3"] = json!(std::f64::consts::PI * wall * (diameter - wall) * length);
            axes.insert(front_id.clone(), [head_point, captain_point]);
            for (span, start, end) in [
                ("station", captain_point, stoker_point),
                ("rear", stoker_point, rear),
            ] {
                let id = format!("mixte-{side}-{span}");
                let body = format!("tandem_mixte_{side}_{span}");
                axes.insert(id.clone(), [start, end]);
                generated.push(json!({"id":id,"body_name":body,"start":start,"end":end,
                    "diameter_mm":diameter,"wall_mm":wall}));
            }
            rail_checks.extend([
                (
                    front_id,
                    0,
                    "head_tube".to_string(),
                    0.45,
                    head_offset,
                    head_radius,
                ),
                (
                    format!("extra_tube_{slug}"),
                    1,
                    "seat_tube".to_string(),
                    0.6,
                    captain_offset,
                    spec.seat_od / 2.,
                ),
                (
                    format!("mixte-{side}-station"),
                    0,
                    "seat_tube".to_string(),
                    0.6,
                    captain_offset,
                    spec.seat_od / 2.,
                ),
                (
                    format!("mixte-{side}-station"),
                    1,
                    "stoker-seat".to_string(),
                    0.6,
                    stoker_offset,
                    28.6 / 2.,
                ),
                (
                    format!("mixte-{side}-rear"),
                    0,
                    "stoker-seat".to_string(),
                    0.6,
                    stoker_offset,
                    28.6 / 2.,
                ),
                (
                    format!("mixte-{side}-rear"),
                    1,
                    "seat-stay".to_string(),
                    1.,
                    [0.; 3],
                    0.,
                ),
            ]);
            rail_anchors.push((side, captain_point, stoker_point));
        }
    }
    for tube in &resolved_extras {
        axes.insert(
            format!("extra_tube_{}", tube["id"].as_str().unwrap()),
            [vector(&tube["start"])?, vector(&tube["end"])?],
        );
    }
    let mut checks = Vec::new();
    let mut spatially_connected = distinct_members(&axes);
    for (member, endpoint, host, fraction) in [
        ("seat_tube", 0, "bb_shell", 0.5),
        ("boom", 0, "bb_shell", 0.5),
        ("boom", 1, "stoker-bb-shell", 0.5),
        ("stoker-seat", 0, "stoker-bb-shell", 0.5),
        (
            "stoker-top",
            0,
            "seat_tube",
            fraction_on(axes["seat_tube"], captain_joint),
        ),
        (
            "stoker-top",
            1,
            "stoker-seat",
            fraction_on(axes["stoker-seat"], stoker_joint),
        ),
        (
            "seat-stay",
            0,
            "stoker-seat",
            fraction_on(axes["stoker-seat"], stoker_stay_joint),
        ),
        ("seat-stay", 1, "chain-stay", 1.),
        ("chain-stay", 0, "stoker-bb-shell", 0.5),
        ("chain-stay", 1, "seat-stay", 1.),
    ] {
        spatially_connected &= check_end(
            &axes,
            &mut checks,
            (member, endpoint),
            host,
            fraction,
            [0.; 3],
            0.,
        );
    }
    for role in ["top_tube", "down_tube"] {
        if let Some(axis) = axes.get(role) {
            for (endpoint, host) in [
                (
                    0,
                    if role == "top_tube" {
                        "seat_tube"
                    } else {
                        "bb_shell"
                    },
                ),
                (1, "head_tube"),
            ] {
                let fraction = fraction_on(axes[host], axis[endpoint]);
                spatially_connected &= check_end(
                    &axes,
                    &mut checks,
                    (role, endpoint),
                    host,
                    fraction,
                    [0.; 3],
                    0.,
                );
            }
        }
    }
    for (member, endpoint, host, fraction, offset, radius) in rail_checks {
        spatially_connected &= check_end(
            &axes,
            &mut checks,
            (&member, endpoint),
            &host,
            fraction,
            offset,
            radius,
        );
    }
    if !mixte {
        for anchor in front_graph["anchors"].as_array().into_iter().flatten() {
            let member = anchor["member"].as_str().unwrap();
            let endpoint = usize::from(anchor["endpoint"] == "end");
            let host_anchor = anchor.get("joint_host").unwrap_or(anchor);
            let host_name = host_anchor
                .get("tube")
                .or_else(|| host_anchor.get("host"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let host = host_id(host_name, &axes);
            if axes.contains_key(&host) {
                let fraction = host_anchor["fraction"].as_f64().unwrap_or(0.);
                spatially_connected &= check_end(
                    &axes,
                    &mut checks,
                    (member, endpoint),
                    &host,
                    fraction,
                    [0.; 3],
                    0.,
                );
            } else if anchor["host_kind"] == "nominal_joint" && anchor.get("joint_host").is_none() {
                // A free nominal joint is material only if another resolved
                // member actually meets it. Shared names alone are insufficient.
                let point = axes[member][endpoint];
                let found = axes
                    .iter()
                    .filter(|(id, _)| id.as_str() != member)
                    .find_map(|(id, axis)| {
                        let fraction = fraction_on(*axis, point);
                        ((0. ..=1.).contains(&fraction)
                            && geometry::norm(sub(point, along(*axis, fraction)))
                                <= CONNECTION_TOLERANCE_MM)
                            .then_some((id.clone(), fraction))
                    });
                if let Some((host, fraction)) = found {
                    spatially_connected &= check_end(
                        &axes,
                        &mut checks,
                        (member, endpoint),
                        &host,
                        fraction,
                        [0.; 3],
                        0.,
                    );
                } else {
                    spatially_connected = false;
                }
            } else {
                spatially_connected = false;
            }
        }
    }
    let mut paths = vec![
        json!({"id":"boom","points":[captain_bb,stoker_bb]}),
        json!({"id":"stoker-seat","points":[stoker_bb,stoker_top]}),
        json!({"id":"stoker-top","points":[captain_joint,stoker_joint]}),
        json!({"id":"seat-stay","points":[stoker_stay_joint,rear]}),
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
    for tube in &resolved_extras {
        let id = format!("extra_tube_{}", tube["id"].as_str().unwrap());
        paths.push(json!({"id":id,"points":[tube["start"],tube["end"]]}));
    }
    for tube in &generated {
        paths.push(json!({"id":tube["id"],"points":[tube["start"],tube["end"]]}));
    }
    // A connected front graph with a closed load path, whose declared hosts
    // coincide spatially with the retained material. Chained and hosted-joint
    // attachments are evaluated from geometry, not a list of approved names.
    let front_supported = front_graph["status"] == "nominal_connected"
        && front_graph["connections"].as_array().unwrap().len()
            >= front_graph["members"].as_array().unwrap().len()
        && !spec.topology.as_ref().is_some_and(|t| t.omit_seat_tube)
        && spatially_connected;
    // `members`/`anchors_mm` stay the nominal rear/station subgraph. The
    // additive `front_frame` is the resolved front-frame member graph.
    let mut frame_connectivity = if document.get("assembly_version").is_none()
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
                "captain_seat_joint": captain_joint, "stoker_seat_joint": stoker_joint,
                "stoker_bb": stoker_bb, "stoker_seat_top": stoker_top, "rear_axle": rear,
            },
            "abstract_anchors": ["rear_axle"],
            "members": {
                "BB_shell_PROXY": ["captain_bb"],
                "Bent_seat_tube_PROXY": ["captain_bb", "captain_seat_top"],
                "tandem_stoker_bb": ["stoker_bb"],
                "tandem_boom": ["captain_bb", "stoker_bb"],
                "tandem_stoker_seat": ["stoker_bb", "stoker_seat_top"],
                "tandem_stoker_top": ["captain_seat_joint", "stoker_seat_joint"],
                "tandem_seat_stay": ["stoker_seat_joint", "rear_axle"],
                "tandem_chain_stay": ["stoker_bb", "rear_axle"],
            },
            "interior_anchors": {
                "Bent_seat_tube_PROXY": ["captain_seat_joint"],
                "tandem_stoker_seat": ["stoker_seat_joint"],
            },
            "front_frame": front_graph,
            "front_frame_shared_cad_bodies": ["BB_shell_PROXY", "Bent_seat_tube_PROXY"],
            "spatial_connections":checks,
            "spatial_members":axes.iter().map(|(id,axis)|json!({"id":id,"points":axis})).collect::<Vec<_>>(),
            "terminal_interfaces":[{"member":"head_tube","endpoints":["start","end"],"interface":"headset"},
                {"member":"seat_tube","endpoints":["end"],"interface":"captain_seatpost"},
                {"member":"stoker-seat","endpoints":["end"],"interface":"stoker_seatpost"},
                {"member":"bb_shell","endpoints":["start","end"],"interface":"captain_cranks"},
                {"member":"stoker-bb-shell","endpoints":["start","end"],"interface":"stoker_cranks"}],
        })
    } else {
        Value::Null
    };
    if !frame_connectivity.is_null() && spec.seat_stay_drop > 0. {
        frame_connectivity["anchors_mm"]["stoker_seat_stay_joint"] = json!(stoker_stay_joint);
        frame_connectivity["members"]["tandem_seat_stay"][0] = json!("stoker_seat_stay_joint");
    }
    if !frame_connectivity.is_null() && mixte {
        for (side, captain_point, stoker_point) in rail_anchors {
            let captain_name = format!("captain_mixte_{side}");
            let stoker_name = format!("stoker_mixte_{side}");
            frame_connectivity["anchors_mm"][&captain_name] = json!(captain_point);
            frame_connectivity["anchors_mm"][&stoker_name] = json!(stoker_point);
            frame_connectivity["members"][format!("tandem_mixte_{side}_station")] =
                json!([captain_name, stoker_name]);
            frame_connectivity["members"][format!("tandem_mixte_{side}_rear")] =
                json!([stoker_name, "mixte_rear"]);
            frame_connectivity["members"]["Bent_seat_tube_PROXY"]
                .as_array_mut()
                .unwrap()
                .push(json!(captain_name));
            frame_connectivity["members"]["tandem_stoker_seat"]
                .as_array_mut()
                .unwrap()
                .push(json!(stoker_name));
        }
        frame_connectivity["anchors_mm"]["mixte_rear"] = json!(rear);
        for member in ["tandem_seat_stay", "tandem_chain_stay"] {
            frame_connectivity["members"][member]
                .as_array_mut()
                .unwrap()
                .push(json!("mixte_rear"));
        }
    }
    Ok(json!({
        "frame_connectivity":frame_connectivity,
        "resolved_extra_tubes":resolved_extras,"generated_tubes":generated,
        "configuration":config,"members":paths,"timing":timing,"final_drive":drive,
        "ground":{"pitch_deg":ground.pitch.to_degrees(),"z_mm":ground_z,"wheelbase_mm":ground.place(sub(front, rear))[0]},
        "captain":{"bb_mm":captain_bb,"seat_top_mm":captain_top,"saddle_mm":captain_saddle,
            "bb_height_mm":height(captain_bb),"handlebar_mm":captain_bar},
        "stoker":{"bb_mm":stoker_bb,"seat_top_mm":stoker_top,"saddle_mm":stoker_saddle,
            "handlebar_mm":stoker_bar,"bb_height_mm":height(stoker_bb)},
        "wheels":{"front":{"center_mm":front,"radius_mm":front_radius},
            "rear":{"center_mm":rear,"radius_mm":rear_radius}},
    }))
}

#[cfg(test)]
mod mechanical_checks {
    use super::*;

    #[test]
    fn endpoint_must_lie_on_the_declared_host_station_or_surface() {
        let mut axes = Axes::from([
            ("host".into(), [[0., 0., 0.], [0., 0., 100.]]),
            ("rail".into(), [[0., 14.3, 50.], [100., 0., 50.]]),
        ]);
        let mut checks = Vec::new();
        assert!(check_end(
            &axes,
            &mut checks,
            ("rail", 0),
            "host",
            0.5,
            [0., 14.3, 0.],
            14.3
        ));
        axes.get_mut("rail").unwrap()[0][2] += 0.01;
        assert!(!check_end(
            &axes,
            &mut checks,
            ("rail", 0),
            "host",
            0.5,
            [0., 14.3, 0.],
            14.3
        ));
        // An offset along the host axis cannot masquerade as a side surface.
        axes.get_mut("rail").unwrap()[0] = [0., 0., 64.3];
        assert!(!check_end(
            &axes,
            &mut checks,
            ("rail", 0),
            "host",
            0.5,
            [0., 0., 14.3],
            14.3
        ));
        assert!(!check_end(
            &axes,
            &mut checks,
            ("rail", 0),
            "missing",
            0.5,
            [0.; 3],
            0.
        ));
    }

    #[test]
    fn reversed_duplicate_and_zero_length_members_are_invalid() {
        let mut axes = Axes::from([
            ("first".into(), [[0., 0., 0.], [100., 0., 50.]]),
            ("second".into(), [[100., 0., 50.], [0., 0., 0.]]),
        ]);
        assert!(!distinct_members(&axes));
        axes.remove("second");
        assert!(distinct_members(&axes));
        axes.insert("zero".into(), [[10., 0., 0.], [10., 0., 0.]]);
        assert!(!distinct_members(&axes));
    }

    fn catalog() -> Resources {
        Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn a_stay_drop_refusal_names_both_inputs_of_its_limit() {
        let mut document = documents::load_document(&json!({})).unwrap();
        document["geometry"]["seat_length"] = json!(600);
        document["geometry"]["seat_stay_drop"] = json!(300);
        let refused = study(
            &json!({"document": document, "configuration": {"stoker_seat_length_mm": 280}}),
            &catalog(),
        )
        .unwrap_err();
        let names = refused.refusal.unwrap().names;
        for input in ["stoker_seat_length_mm", "seat_joint_inset"] {
            assert!(names.contains(&input), "{input} not in {names:?}");
        }
    }

    #[test]
    fn study_matches_shared_ground_pose() {
        let resources = Resources::from_catalog(
            &serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json"))
                .unwrap(),
        )
        .unwrap();
        let document = documents::load_document(&json!({})).unwrap();
        let solved = study(&json!({"document": document}), &resources).unwrap();
        let front = vector(&solved["wheels"]["front"]["center_mm"]).unwrap();
        let rear = vector(&solved["wheels"]["rear"]["center_mm"]).unwrap();
        let front_radius = solved["wheels"]["front"]["radius_mm"].as_f64().unwrap();
        let rear_radius = solved["wheels"]["rear"]["radius_mm"].as_f64().unwrap();
        let pose = GroundPose::solve(front, rear, front_radius, rear_radius).unwrap();
        let ground_z = pose.place(rear)[2] - rear_radius;
        assert_eq!(
            solved["ground"]["pitch_deg"].as_f64().unwrap(),
            pose.pitch.to_degrees()
        );
        assert_eq!(solved["ground"]["z_mm"].as_f64().unwrap(), ground_z);
        assert_eq!(
            solved["ground"]["wheelbase_mm"].as_f64().unwrap(),
            pose.place(sub(front, rear))[0]
        );
        let captain_bb = vector(&solved["captain"]["bb_mm"]).unwrap();
        let stoker_bb = vector(&solved["stoker"]["bb_mm"]).unwrap();
        assert_eq!(
            solved["captain"]["bb_height_mm"].as_f64().unwrap(),
            pose.place(captain_bb)[2] - ground_z
        );
        assert_eq!(
            solved["stoker"]["bb_height_mm"].as_f64().unwrap(),
            pose.place(stoker_bb)[2] - ground_z
        );
    }
}
