//! Read-only setup coordinates and stock/cut lengths for the workshop.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    geometry::{self, add, dot, norm, scale, sub, unit},
    interfaces::{frame_resolved, vector},
    miters,
    models::FrameSpec,
    CoreError, CoreResult, Resources,
};

type Point = [f64; 3];
const EPS: f64 = 1e-7;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    #[default]
    Bb,
    RearAxle,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Setup {
    origin: Origin,
    tilt_deg: f64,
    head_lower_extension_mm: f64,
    head_upper_extension_mm: f64,
}

impl Setup {
    fn validate(self, head_length: f64) -> CoreResult<()> {
        if !(-45. ..=45.).contains(&self.tilt_deg)
            || !(-100. ..=100.).contains(&self.head_lower_extension_mm)
            || !(-100. ..=100.).contains(&self.head_upper_extension_mm)
            || head_length + self.head_lower_extension_mm + self.head_upper_extension_mm <= EPS
        {
            return Err(CoreError::new(
                "validation_error",
                "/payload/setup",
                "Invalid fixture tilt, extension or support spacing",
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct Datum {
    id: String,
    point_mm: Point,
    basis: &'static str,
}

#[derive(Serialize)]
struct Setting {
    id: &'static str,
    value: f64,
    unit: &'static str,
}

fn fixture(
    spec: &FrameSpec,
    frame: &Value,
    setup: Setup,
) -> CoreResult<(Vec<Datum>, Vec<Setting>)> {
    let interfaces = frame_resolved(spec, frame)?;
    let datums = &interfaces["datums"];
    let point = |key: &str| vector(&datums[key]["origin_mm"]);
    let bb = point("bb_axis")?;
    let rear = point("rear_axle")?;
    let lower = point("head_bottom")?;
    let upper = point("head_top")?;
    let seat = point("seatpost_axis")?;
    let steering = vector(&datums["head_top"]["z_axis"])?;
    let tangent = vector(&datums["seatpost_axis"]["z_axis"])?;
    let origin = match setup.origin {
        Origin::Bb => bb,
        Origin::RearAxle => rear,
    };
    let (sin, cos) = setup.tilt_deg.to_radians().sin_cos();
    let rotate = |[x, y, z]: Point| [cos * x - sin * z, y, sin * x + cos * z];
    let project = |p| rotate(sub(p, origin));
    let datum = |id: &str, p, basis| Datum {
        id: id.into(),
        point_mm: project(p),
        basis,
    };
    let center_face = |center, width| add(center, [0., width / 2., 0.]);
    let dropouts = &frame["rear_triangle"]["dropouts"];
    let faces = [
        datum("bb_center", bb, "frame_axis"),
        datum(
            "bb_left",
            center_face(bb, spec.bb_width),
            "nominal_shell_face",
        ),
        datum(
            "bb_drive",
            center_face(bb, -spec.bb_width),
            "nominal_shell_face",
        ),
        datum("rear_axle", rear, "frame_axis"),
        datum(
            "rear_left",
            center_face(rear, spec.rear_old),
            "nominal_old_plane",
        ),
        datum(
            "rear_drive",
            center_face(rear, -spec.rear_old),
            "nominal_old_plane",
        ),
        datum("head_lower", lower, "tube_face_center"),
        datum("head_upper", upper, "tube_face_center"),
        datum(
            "head_lower_support",
            add(lower, scale(steering, -setup.head_lower_extension_mm)),
            "setup_offset",
        ),
        datum(
            "head_upper_support",
            add(upper, scale(steering, setup.head_upper_extension_mm)),
            "setup_offset",
        ),
        datum("seat_top", seat, "tube_end_center"),
    ];
    let mut positions = faces.into_iter().collect::<Vec<_>>();
    if spec.has_top_tube() {
        for (id, end) in [("top_seat_joint", "start"), ("top_head_joint", "end")] {
            positions.push(datum(
                id,
                vector(&frame["tubes"]["top_tube"][end])?,
                "tube_centerline_joint",
            ));
        }
    }
    for (id, key) in [
        ("dropout_left_reference", "left_reference_y_mm"),
        ("dropout_drive_reference", "drive_reference_y_mm"),
    ] {
        if let Some(y) = dropouts[key].as_f64() {
            let carrier = vector(&dropouts["carrier_origin_mm"])?;
            positions.push(datum(
                id,
                add(carrier, [0., y, 0.]),
                "declared_dropout_plane",
            ));
        }
    }
    // Tail fixture datums use the same resolved centreline endpoints as CAD and
    // the drawing, including the support attachments on the declared stays.
    if spec.longtail.is_some() || spec.front_cargo.is_some() || spec.tandem_variant.is_some() {
        for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
            let id = tube["id"].as_str().expect("resolved member id");
            if spec.front_cargo.is_none()
                && spec.tandem_variant.is_none()
                && !id.starts_with("longtail-")
            {
                continue;
            }
            for end in ["start", "end"] {
                positions.push(datum(
                    &format!("extra_tube_{id}_{end}"),
                    vector(&tube[end])?,
                    "tube_centerline_joint",
                ));
            }
        }
    }
    let angle = |v| {
        let [x, _, z] = rotate(v);
        z.atan2(-x).to_degrees()
    };
    let setting = |id, value, unit| Setting { id, value, unit };
    let values = vec![
        setting("bb_drop_frame", spec.bb_drop, "mm"),
        setting("rear_horizontal_frame", bb[0] - rear[0], "mm"),
        setting("rear_old", spec.rear_old, "mm"),
        setting("bb_width", spec.bb_width, "mm"),
        setting("head_angle_frame", spec.head_angle, "deg"),
        setting("seat_chord_frame", spec.seat_angle, "deg"),
        setting(
            "seat_upper_tangent_frame",
            tangent[2].atan2(-tangent[0]).to_degrees(),
            "deg",
        ),
        setting("head_axis_fixture", angle(steering), "deg"),
        setting("seat_chord_fixture", angle(sub(seat, bb)), "deg"),
        setting("seat_upper_tangent_fixture", angle(tangent), "deg"),
    ];
    Ok((positions, values))
}

#[derive(Serialize, Deserialize)]
struct Cut {
    joint: String,
    status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    flange_status: Option<String>,
    outer_depth_mm: Option<[f64; 2]>,
    inner_depth_mm: Option<[f64; 2]>,
    max_entry_mm: Option<f64>,
}

impl Cut {
    fn modeled(joint: &str, report: &Value) -> CoreResult<Self> {
        let max_entry_mm = report["samples"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing miter samples"))?
            .iter()
            .flat_map(|v| {
                [
                    v["outer"]["entry_mm"].as_f64(),
                    v["inner"]["entry_mm"].as_f64(),
                ]
            })
            .flatten()
            .reduce(f64::max);
        let decode = |key| {
            serde_json::from_value(report[key].clone())
                .map_err(|_| CoreError::geometry("Invalid miter depth range"))
        };
        Ok(Self {
            joint: joint.into(),
            status: report["status"].as_str().unwrap_or("incomplete").into(),
            flange_status: report["target"]["flange_sector"]["status"]
                .as_str()
                .map(str::to_owned),
            outer_depth_mm: decode("outer_depth_range_mm")?,
            inner_depth_mm: decode("inner_depth_range_mm")?,
            max_entry_mm,
        })
    }

    fn unsupported(joint: &'static str) -> Self {
        Self {
            joint: joint.into(),
            status: "unsupported_profile".into(),
            flange_status: None,
            outer_depth_mm: None,
            inner_depth_mm: None,
            max_entry_mm: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Finished {
    pointwise_span_mm: [f64; 2],
    axial_envelope_mm: f64,
    outer_top_span_mm: f64,
    outer_bottom_span_mm: f64,
    sample_step_deg: Option<f64>,
}

fn finished(length: f64, cuts: &[Cut], start: &Value, end: &Value) -> Option<Finished> {
    let [a, b] = cuts else { return None };
    if [a, b]
        .iter()
        .any(|cut| cut.status == "incomplete" || cut.max_entry_mm.unwrap_or(f64::INFINITY) > EPS)
    {
        return None;
    }
    if norm(sub(
        vector(&start["source"]["seam_direction"]).ok()?,
        vector(&end["source"]["seam_direction"]).ok()?,
    )) > EPS
        || norm(sub(
            vector(&start["source"]["quarter_turn_direction"]).ok()?,
            vector(&end["source"]["quarter_turn_direction"]).ok()?,
        )) > EPS
    {
        return None;
    }
    let left = start["samples"].as_array()?;
    let right = end["samples"].as_array()?;
    if left.len() != right.len() || left.is_empty() {
        return None;
    }
    let span = |a: &Value, b: &Value, key| {
        Some(length - a[key]["axial_mm"].as_f64()? - b[key]["axial_mm"].as_f64()?)
    };
    let taper = start["source"]["outside_section"]["kind"] == "round_taper";
    let angular_scale = |report: &Value| {
        if taper {
            report["wrap_mm"].as_f64()
        } else {
            Some(1.)
        }
    };
    let (start_scale, end_scale) = (angular_scale(start)?, angular_scale(end)?);
    let mut min = f64::INFINITY;
    let mut max: f64 = 0.;
    for (a, b) in left.iter().zip(right) {
        if (a["wrap_mm"].as_f64()? / start_scale - b["wrap_mm"].as_f64()? / end_scale).abs() > EPS {
            return None;
        }
        for key in ["outer", "inner"] {
            let span = span(a, b, key)?;
            if span <= EPS {
                return None;
            }
            min = min.min(span);
            max = max.max(span);
        }
    }
    let shallowest = |cut: &Cut| Some(cut.outer_depth_mm?[0].min(cut.inner_depth_mm?[0]));
    Some(Finished {
        pointwise_span_mm: [min, max],
        axial_envelope_mm: length - shallowest(a)? - shallowest(b)?,
        outer_top_span_mm: span(&left[0], &right[0], "outer")?,
        outer_bottom_span_mm: span(&left[left.len() / 2], &right[right.len() / 2], "outer")?,
        sample_step_deg: start["sample_step_deg"].as_f64(),
    })
}

#[derive(Default, Serialize)]
struct Stock {
    code: Option<String>,
    source: Option<String>,
    length_mm: Option<f64>,
    trim_start_mm: Option<f64>,
    trim_end_mm: Option<f64>,
    reversed: Option<bool>,
}

#[derive(Serialize)]
struct Member {
    id: String,
    basis: &'static str,
    center_to_center_mm: f64,
    developed_length_mm: f64,
    stock: Stock,
    cuts: Vec<Cut>,
    finished: Option<Finished>,
}

impl Member {
    fn new(id: impl Into<String>, basis: &'static str, chord: f64, developed: f64) -> Self {
        Self {
            id: id.into(),
            basis,
            center_to_center_mm: chord,
            developed_length_mm: developed,
            stock: Stock::default(),
            cuts: Vec::new(),
            finished: None,
        }
    }
}

// Legacy proxy paths store the vertex and fillet radius, not the arc length.
fn rounded_length(path: &Value, skip: usize) -> CoreResult<(f64, f64)> {
    let points = path["points"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Missing tube path"))?;
    let points = points
        .iter()
        .skip(skip)
        .map(vector)
        .collect::<CoreResult<Vec<_>>>()?;
    let start = points
        .first()
        .ok_or_else(|| CoreError::geometry("Empty tube path"))?;
    let end = points.last().unwrap();
    let chord = norm(sub(*end, *start));
    let mut developed = points
        .windows(2)
        .map(|p| norm(sub(p[1], p[0])))
        .sum::<f64>();
    if let ([a, b, c], Some(radius)) = (points.as_slice(), path["radius"].as_f64()) {
        let turn = dot(unit(sub(*b, *a))?, unit(sub(*c, *b))?)
            .clamp(-1., 1.)
            .acos();
        developed += radius * (turn - 2. * (turn / 2.).tan());
    }
    Ok((chord, developed))
}

fn custom_stock(spec: &FrameSpec, role: &str, tube: &Value) -> Stock {
    let override_ = &spec.tube_overrides[role];
    Stock {
        code: Some("CUSTOM".into()),
        source: Some(override_.source.clone()),
        // Centreline stations (#181) describe the tube itself: no longer stock.
        length_mm: if override_.on_centreline() {
            tube["path"]["length_mm"].as_f64()
        } else {
            Some(override_.stock_length_mm)
        },
        trim_start_mm: tube["trim_start_mm"].as_f64(),
        trim_end_mm: tube["trim_end_mm"].as_f64(),
        reversed: Some(override_.reverse),
    }
}

fn front_members(spec: &FrameSpec, frame: &Value) -> CoreResult<Vec<Member>> {
    let mut members = Vec::new();
    for (role, joints, reversed) in [
        (
            "top_tube",
            &["top_seat", "top_head"][..],
            spec.top_tube.reverse,
        ),
        (
            "down_tube",
            &["down_bb_seat", "down_head"][..],
            spec.down_tube.reverse,
        ),
    ] {
        let tube = &frame["tubes"][role];
        if tube.is_null() {
            continue;
        }
        let chord = tube["length"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing resolved tube length"))?;
        let custom = &frame["tubing"][role];
        let is_custom = spec.tube_overrides.contains_key(role);
        let length = custom["path"]["length_mm"].as_f64().unwrap_or(chord);
        let mut row = Member::new(
            role,
            if is_custom {
                "custom_stock"
            } else {
                "catalog_stock"
            },
            chord,
            length,
        );
        row.stock = if is_custom {
            custom_stock(spec, role, custom)
        } else {
            let text = |field| tube["stock"][field].as_str().map(str::to_owned);
            Stock {
                code: text("code"),
                source: text("source_id"),
                length_mm: tube["stock"]["length"].as_f64(),
                trim_start_mm: tube["trim_start"].as_f64(),
                trim_end_mm: tube["trim_end"].as_f64(),
                reversed: Some(reversed),
            }
        };
        let mut reports = Vec::new();
        for &joint in joints {
            match miters::study_resolved(spec, frame, joint, None, false, Default::default(), false)
            {
                Ok(report) => {
                    row.cuts.push(Cut::modeled(joint, &report)?);
                    reports.push(report);
                }
                Err(e) if e.message.starts_with("Miter development requires") => {
                    row.cuts.push(Cut::unsupported(joint))
                }
                Err(e) => return Err(e),
            }
        }
        if let [start, end] = reports.as_slice() {
            row.finished = finished(length, &row.cuts, start, end);
        }
        members.push(row);
    }
    Ok(members)
}

fn fitted_ends(
    spec: &FrameSpec,
    frame: &Value,
    id: &str,
    length: f64,
) -> CoreResult<(Vec<Cut>, Finished, f64)> {
    let mut cuts = Vec::new();
    let mut reports = Vec::new();
    for end in ["start", "end"] {
        let joint = format!("extra:{id}:{end}");
        let report =
            miters::study_resolved(spec, frame, &joint, None, false, Default::default(), false)?;
        cuts.push(Cut::modeled(&joint, &report)?);
        reports.push(report);
    }
    let span = finished(length, &cuts, &reports[0], &reports[1]).ok_or_else(|| {
        CoreError::geometry(format!(
            "{id}: incomplete or intersecting miters; move the attachment farther inside the host"
        ))
    })?;
    // Independent end cuts must leave an intact cross-section between them.
    if cuts
        .iter()
        .map(|c| c.outer_depth_mm.unwrap()[1].max(c.inner_depth_mm.unwrap()[1]))
        .sum::<f64>()
        >= length
    {
        return Err(CoreError::geometry(format!("{id}: overlapping end cuts")));
    }
    let removed = reports
        .iter()
        .map(|r| r["estimated_removed_mm3"].as_f64().unwrap())
        .sum();
    Ok((cuts, span, removed))
}

/// Lower clearance bound from the straight stock to other modeled straight members.
fn member_clearances(spec: &FrameSpec, frame: &Value, tube: &Value) -> Vec<Value> {
    let a = vector(&tube["start"]).expect("resolved start");
    let v = sub(vector(&tube["end"]).expect("resolved end"), a);
    let radius = tube["diameter_mm"].as_f64().unwrap() / 2.;
    let mut rows = vec![];
    for host in [
        "top_tube",
        "down_tube",
        "seat_tube",
        "bb_shell",
        "head_tube",
        "rear_chain_left",
        "rear_chain_drive",
        "rear_seat_left",
        "rear_seat_drive",
    ]
    .into_iter()
    .chain(
        frame["extra_tubes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["id"].as_str()),
    ) {
        if ["id", "start_host", "end_host"]
            .iter()
            .any(|key| tube[key] == host)
        {
            continue;
        }
        let Some((b, end, diameters)) = miters::extra_host_envelope(spec, frame, host) else {
            continue;
        };
        let w = sub(end, b);
        // Closest points on two finite segments are either at an endpoint or at the
        // common perpendicular of their infinite lines when both stations lie inside.
        let to_segment = |point, start, direction| {
            let delta = sub(point, start);
            norm(sub(
                delta,
                scale(
                    direction,
                    (dot(delta, direction) / dot(direction, direction)).clamp(0., 1.),
                ),
            ))
        };
        let mut distance = to_segment(a, b, w)
            .min(to_segment(add(a, v), b, w))
            .min(to_segment(b, a, v))
            .min(to_segment(end, a, v));
        let normal = geometry::cross(v, w);
        let denom = dot(normal, normal);
        if denom > 1e-12 {
            let delta = sub(b, a);
            let s = dot(geometry::cross(delta, w), normal) / denom;
            let t = dot(geometry::cross(delta, v), normal) / denom;
            if (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t) {
                distance = distance.min(norm(sub(add(a, scale(v, s)), add(b, scale(w, t)))));
            }
        }
        let clearance = distance - radius - diameters[0].max(diameters[1]) / 2.;
        rows.push(json!({"target_id":host,"lower_mm":clearance,"status":if clearance>EPS {"clear"}else{"possible_contact"}}));
    }
    rows
}

pub(crate) fn finish_members(spec: &FrameSpec, frame: &mut Value) -> CoreResult<()> {
    for i in 0..frame["extra_tubes"].as_array().map_or(0, Vec::len) {
        let t = &frame["extra_tubes"][i];
        let density = match t["material"].as_str() {
            Some("steel") => 7.85,
            Some("aluminium") => 2.70,
            Some("titanium") => 4.51,
            _ => continue,
        };
        let (cuts, span, removed) = fitted_ends(
            spec,
            frame,
            t["id"].as_str().unwrap(),
            t["length_mm"].as_f64().unwrap(),
        )?;
        let volume = t["volume_mm3"].as_f64().unwrap() - removed;
        let clearances = member_clearances(spec, frame, t);
        frame["extra_tubes"][i]["member_clearances"] = json!(clearances);
        frame["extra_tubes"][i]["fabrication"] = json!({"cuts":cuts,"finished":span,
            "estimated_mass_g":volume*density/1000., "assumed_density_g_cm3":density});
    }
    // A previously fitted host has no complete cylindrical surface inside its end cuts.
    // Bound the new joint footprint on that host before accepting either tube.
    let tubes = frame["extra_tubes"].as_array().expect("resolved members");
    for tube in tubes.iter().filter(|t| t["fabrication"].is_object()) {
        let axis = unit(sub(vector(&tube["end"])?, vector(&tube["start"])?))?;
        for end in ["start", "end"] {
            let host_id = &tube[format!("{end}_host")];
            let Some(host) = tubes
                .iter()
                .find(|h| h["id"] == *host_id && h["fabrication"].is_object())
            else {
                continue;
            };
            let origin = vector(&host["start"])?;
            let host_axis = unit(sub(vector(&host["end"])?, origin))?;
            let sine = norm(geometry::cross(axis, host_axis));
            let radius_sum = (tube["diameter_mm"].as_f64().unwrap()
                + host["diameter_mm"].as_f64().unwrap())
                / 2.;
            let margin = radius_sum / sine;
            let station = dot(sub(vector(&tube[end])?, origin), host_axis);
            let depth = |i: usize| {
                let c = &host["fabrication"]["cuts"][i];
                c["outer_depth_mm"][1]
                    .as_f64()
                    .unwrap()
                    .max(c["inner_depth_mm"][1].as_f64().unwrap())
            };
            if station - margin <= depth(0)
                || station + margin >= host["length_mm"].as_f64().unwrap() - depth(1)
            {
                return Err(CoreError::geometry(format!(
                    "Attachment overlaps the fitted end of {host_id}"
                )));
            }
        }
    }
    Ok(())
}

fn members(spec: &FrameSpec, frame: &Value) -> CoreResult<Vec<Member>> {
    let mut rows = front_members(spec, frame)?;
    for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
        let length = tube["length_mm"].as_f64().unwrap();
        let id = tube["id"].as_str().unwrap();
        let mut row = Member::new(format!("extra_tube_{id}"), "study_geometry", length, length);
        if !tube["material"].is_null() {
            row.stock.code = tube["material"].as_str().map(str::to_owned);
            row.cuts =
                serde_json::from_value(tube["fabrication"]["cuts"].clone()).expect("resolved cuts");
            row.finished = Some(
                serde_json::from_value(tube["fabrication"]["finished"].clone())
                    .expect("resolved finished length"),
            );
        }
        rows.push(row);
    }
    let seat = &frame["tubing"]["seat_tube"];
    let seat_row = if spec.tube_overrides.contains_key("seat_tube") {
        let length = seat["path"]["length_mm"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing custom seat tube length"))?;
        let mut row = Member::new("seat_tube", "custom_stock", spec.seat_length, length);
        row.stock = custom_stock(spec, "seat_tube", seat);
        row
    } else {
        let (chord, length) = rounded_length(&frame["seat_curve"], 0)?;
        Member::new("seat_tube", "study_geometry", chord, length)
    };
    rows.push(seat_row);
    rows.push(Member::new(
        "head_tube",
        "declared_dimension",
        spec.head_length,
        spec.head_length,
    ));
    rows.push(Member::new(
        "bb_shell",
        "declared_dimension",
        spec.bb_width,
        spec.bb_width,
    ));
    let explicit = frame["rear_triangle"]["stays"].as_object();
    for (id, key, side, chain, joint, rear_joint) in [
        (
            "chainstay_left",
            "chain_left",
            "Left",
            true,
            "chain_left_bb",
            "chain_left_dropout",
        ),
        (
            "chainstay_drive",
            "chain_drive",
            "Drive",
            true,
            "chain_drive_bb",
            "chain_drive_dropout",
        ),
        (
            "seatstay_left",
            "seat_left",
            "Left",
            false,
            "seat_left_seat",
            "seat_left_dropout",
        ),
        (
            "seatstay_drive",
            "seat_drive",
            "Drive",
            false,
            "seat_drive_seat",
            "seat_drive_dropout",
        ),
    ] {
        let row = if let Some(stays) = explicit {
            let stay = &stays[key];
            let chord = norm(sub(vector(&stay["end_mm"])?, vector(&stay["start_mm"])?));
            let length = stay["length_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Missing resolved stay length"))?;
            let mut row = Member::new(id, "declared_path", chord, length);
            // A catalogue stay is cut from its printed stock: the tip (stock
            // origin) sits at the dropout end, which is this member's end.
            let catalog = &stay["catalog_tube"];
            if catalog.is_object() {
                row.stock = Stock {
                    code: catalog["code"].as_str().map(str::to_owned),
                    source: catalog["source"].as_str().map(str::to_owned),
                    length_mm: catalog["stock_length_mm"].as_f64(),
                    trim_start_mm: catalog["tip_cut_mm"].as_f64(),
                    trim_end_mm: catalog["far_cut_mm"].as_f64(),
                    reversed: Some(true),
                };
            }
            let hoods = &frame["rear_triangle"]["dropouts"]["hood_envelopes"];
            let has_hood = !stay["dropout_flange"].is_null()
                || !hoods[if side == "Left" { "left" } else { "drive" }].is_null();
            let mut reports = Vec::new();
            for joint in [Some(joint), has_hood.then_some(rear_joint)]
                .into_iter()
                .flatten()
            {
                match miters::study_resolved(
                    spec,
                    frame,
                    joint,
                    None,
                    false,
                    Default::default(),
                    false,
                ) {
                    Ok(report) => {
                        row.cuts.push(Cut::modeled(joint, &report)?);
                        reports.push(report);
                    }
                    Err(e) if e.code == "geometry_error" => row.cuts.push(Cut::unsupported(joint)),
                    Err(e) => return Err(e),
                }
            }
            if let [start, end] = reports.as_slice() {
                if stay["segments"].as_array().unwrap().len() == 1 {
                    row.finished = finished(length, &row.cuts, start, end);
                }
            }
            row
        } else if chain {
            let skip = usize::from(side == "Drive" && spec.chainstay_layout == "legacy_yoke");
            let (chord, length) = rounded_length(&frame["chainstay_paths"][side], skip)?;
            Member::new(
                id,
                if skip == 1 {
                    "study_geometry_from_yoke"
                } else {
                    "study_geometry"
                },
                chord,
                length,
            )
        } else {
            let stay = &frame["study_proxies"]["seatstays"][side];
            let length = norm(sub(vector(&stay["end"])?, vector(&stay["start"])?));
            Member::new(id, "study_geometry", length, length)
        };
        rows.push(row);
    }
    for (role, start_joint, end_joint) in [
        ("chain_bridge", "chain_bridge_drive", "chain_bridge_left"),
        ("seat_bridge", "seat_bridge_drive", "seat_bridge_left"),
    ] {
        let bridge = &frame["rear_triangle"]["bridges"][role];
        if bridge.is_null() {
            continue;
        }
        let chord = norm(sub(
            vector(&bridge["end_mm"])?,
            vector(&bridge["start_mm"])?,
        ));
        let length = bridge["length_mm"].as_f64().unwrap();
        let mut row = Member::new(role, "declared_path", chord, length);
        let mut reports = Vec::new();
        for joint in [start_joint, end_joint] {
            match miters::study_resolved(spec, frame, joint, None, false, Default::default(), false)
            {
                Ok(report) => {
                    row.cuts.push(Cut::modeled(joint, &report)?);
                    reports.push(report);
                }
                Err(e) if e.code == "geometry_error" => row.cuts.push(Cut::unsupported(joint)),
                Err(e) => return Err(e),
            }
        }
        if let [start, end] = reports.as_slice() {
            row.finished = finished(length, &row.cuts, start, end);
        }
        rows.push(row);
    }
    Ok(rows)
}

fn number(value: f64) -> String {
    format!("{:.6}", if value.abs() < 0.0000005 { 0. } else { value })
}

fn maybe(value: Option<f64>) -> String {
    value.map(number).unwrap_or_default()
}

fn csv_cell(value: &str) -> String {
    let leading = value.trim_start();
    let prefix = if leading.starts_with(['=', '+', '-', '@']) && value.parse::<f64>().is_err()
        || value.starts_with(['\r', '\n', '\t'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{}{}\"", prefix, value.replace('"', "\"\""))
}

pub fn write_csv_row(out: &mut String, row: impl IntoIterator<Item = String>) {
    out.push_str(
        &row.into_iter()
            .map(|v| csv_cell(&v))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
}

fn fixture_csv(project: &str, setup: Setup, points: &[Datum], settings: &[Setting]) -> String {
    let mut out = "project,origin,tilt_deg,head_lower_extension_mm,head_upper_extension_mm,id,basis,x_mm,y_mm,z_mm,value,unit\r\n".to_owned();
    let base = || {
        vec![
            project.into(),
            match setup.origin {
                Origin::Bb => "bb",
                Origin::RearAxle => "rear_axle",
            }
            .into(),
            number(setup.tilt_deg),
            number(setup.head_lower_extension_mm),
            number(setup.head_upper_extension_mm),
        ]
    };
    for p in points {
        let [x, y, z] = p.point_mm;
        let mut row = base();
        row.extend([
            p.id.clone(),
            p.basis.into(),
            number(x),
            number(y),
            number(z),
            String::new(),
            String::new(),
        ]);
        write_csv_row(&mut out, row);
    }
    for s in settings {
        let mut row = base();
        row.extend([
            s.id.into(),
            "dimension".into(),
            String::new(),
            String::new(),
            String::new(),
            number(s.value),
            s.unit.into(),
        ]);
        write_csv_row(&mut out, row);
    }
    out
}

fn cutlist_csv(project: &str, members: &[Member]) -> String {
    let mut out = concat!(
        "project,member,basis,center_to_center_mm,developed_mm,stock_code,stock_source,stock_mm,",
        "trim_start_mm,trim_end_mm,reversed,",
        "cut_start_status,cut_start_outer_min_mm,cut_start_outer_max_mm,cut_start_inner_min_mm,cut_start_inner_max_mm,",
        "cut_end_status,cut_end_outer_min_mm,cut_end_outer_max_mm,cut_end_inner_min_mm,cut_end_inner_max_mm,",
        "span_min_mm,span_max_mm,axial_envelope_mm,outer_top_span_mm,outer_bottom_span_mm\r\n"
    ).to_owned();
    for m in members {
        let cut = |id: &str| {
            let model = m.cuts.iter().find(|c| c.joint == id);
            let range =
                |r: Option<[f64; 2]>| r.map(|[a, b]| [number(a), number(b)]).unwrap_or_default();
            let [outer_min, outer_max] = range(model.and_then(|c| c.outer_depth_mm));
            let [inner_min, inner_max] = range(model.and_then(|c| c.inner_depth_mm));
            [
                model
                    .map(|c| c.status.clone())
                    .unwrap_or_else(|| "not_modeled".into()),
                outer_min,
                outer_max,
                inner_min,
                inner_max,
            ]
        };
        let end = match m.id.as_str() {
            "top_tube" => "top_head",
            "down_tube" => "down_head",
            "chainstay_left" => "chain_left_dropout",
            "chainstay_drive" => "chain_drive_dropout",
            "seatstay_left" => "seat_left_dropout",
            "seatstay_drive" => "seat_drive_dropout",
            "chain_bridge" => "chain_bridge_left",
            "seat_bridge" => "seat_bridge_left",
            _ => "",
        };
        let start = match m.id.as_str() {
            "top_tube" => "top_seat",
            "down_tube" => "down_bb_seat",
            "chainstay_left" => "chain_left_bb",
            "chainstay_drive" => "chain_drive_bb",
            "seatstay_left" => "seat_left_seat",
            "seatstay_drive" => "seat_drive_seat",
            "chain_bridge" => "chain_bridge_drive",
            "seat_bridge" => "seat_bridge_drive",
            _ => "",
        };
        let fields = [
            project.into(),
            m.id.clone(),
            m.basis.into(),
            number(m.center_to_center_mm),
            number(m.developed_length_mm),
            m.stock.code.clone().unwrap_or_default(),
            m.stock.source.clone().unwrap_or_default(),
            maybe(m.stock.length_mm),
            maybe(m.stock.trim_start_mm),
            maybe(m.stock.trim_end_mm),
            m.stock.reversed.map(|v| v.to_string()).unwrap_or_default(),
        ];
        let finished = [
            maybe(m.finished.as_ref().map(|f| f.pointwise_span_mm[0])),
            maybe(m.finished.as_ref().map(|f| f.pointwise_span_mm[1])),
            maybe(m.finished.as_ref().map(|f| f.axial_envelope_mm)),
            maybe(m.finished.as_ref().map(|f| f.outer_top_span_mm)),
            maybe(m.finished.as_ref().map(|f| f.outer_bottom_span_mm)),
        ];
        write_csv_row(
            &mut out,
            fields
                .into_iter()
                .chain(cut(start))
                .chain(cut(end))
                .chain(finished),
        );
    }
    out
}

/// `inspection`: the document's finished-frame readings (#242), carried in at the
/// dispatch boundary so the report and its CSV list them with the cut list.
pub(crate) fn analyze(
    spec: &FrameSpec,
    resources: &Resources,
    setup: Setup,
    inspection: Option<&Value>,
) -> CoreResult<Value> {
    setup.validate(spec.head_length)?;
    let frame = geometry::solve(spec, resources)?;
    let design = crate::inspection::design(spec, &frame)?;
    let (inspection, inspection_csv) = crate::inspection::report(&spec.name, &design, inspection);
    let (points, settings) = fixture(spec, &frame, setup)?;
    let members = members(spec, &frame)?;
    let fixture_csv = fixture_csv(&spec.name, setup, &points, &settings);
    let cutlist_csv = cutlist_csv(&spec.name, &members);
    Ok(json!({
        "schema_version":1, "project":spec.name, "source_id":spec.source_id,
        "units":{"length":"mm","angle":"deg"}, "setup":setup,
        "coordinate_system":"X forward, Y rider-left, Z up before fixture tilt; positive tilt raises the forward direction",
        "fixture":{"points":points,"settings":settings},
        "cutlist":{"members":members},
        "fixture_csv":fixture_csv, "cutlist_csv":cutlist_csv,
        "inspection":inspection, "inspection_csv":inspection_csv,
        "limitations":["Generic fixture datums and nominal bearing faces; validate real tools and support surfaces.",
            "Developed centreline and stock trim are distinct from the sampled post-cut axial envelope.",
            "Finished values require two usable sampled cuts. The secondary seat tube relief and welding allowance are not included."]
    }))
}
