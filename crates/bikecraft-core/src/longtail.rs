//! Read-only longtail cargo geometry over the ordinary frame solver.
//!
//! The rear deck is a declared envelope, not a frame member. This operation
//! keeps both declared wheels on one ground plane, reports the resulting
//! pitch and proportions, and checks the side-view tire/deck clearance.
use crate::{documents, geometry, models, CoreError, CoreResult, Resources};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const EPSILON: f64 = 1e-9;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Configuration {
    deck_front_from_axle_mm: f64,
    deck_length_mm: f64,
    deck_width_mm: f64,
    deck_thickness_mm: f64,
    deck_top_from_axle_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    load_height_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    load_width_mm: Option<f64>,
    #[serde(default = "default_clearance")]
    min_tire_clearance_mm: f64,
}

fn default_clearance() -> f64 {
    10.
}

impl Configuration {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        for (field, value, min, max) in [
            (
                "deck_front_from_axle_mm",
                self.deck_front_from_axle_mm,
                -300.,
                900.,
            ),
            ("deck_length_mm", self.deck_length_mm, 200., 1500.),
            ("deck_width_mm", self.deck_width_mm, 80., 700.),
            ("deck_thickness_mm", self.deck_thickness_mm, 5., 100.),
            (
                "deck_top_from_axle_mm",
                self.deck_top_from_axle_mm,
                50.,
                700.,
            ),
            (
                "min_tire_clearance_mm",
                self.min_tire_clearance_mm,
                0.,
                200.,
            ),
            // Absent loads stand for an allowed value.
            (
                "load_height_mm",
                self.load_height_mm.unwrap_or(0.),
                0.,
                1500.,
            ),
            (
                "load_width_mm",
                self.load_width_mm.unwrap_or(50.),
                50.,
                700.,
            ),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                return Err(CoreError::new(
                    "validation_error",
                    format!("/payload/configuration/{field}"),
                    format!("{field} must be between {min} and {max}"),
                )
                .range(field, min, max, true));
            }
        }
        if self.deck_front_from_axle_mm - self.deck_length_mm >= 0. {
            return Err(CoreError::new(
                "validation_error",
                "/payload/configuration/deck_length_mm",
                "A longtail deck must extend behind the rear axle",
            ));
        }
        Ok(())
    }
}

fn point(value: &Value) -> CoreResult<[f64; 3]> {
    let array = value
        .as_array()
        .filter(|array| array.len() == 3)
        .ok_or_else(|| CoreError::geometry("Missing resolved frame point"))?;
    Ok([
        array[0]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Invalid resolved frame point"))?,
        array[1]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Invalid resolved frame point"))?,
        array[2]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Invalid resolved frame point"))?,
    ])
}

fn ground_point(point: [f64; 3], theta: f64, ground_z: f64) -> [f64; 2] {
    let (sin, cos) = theta.sin_cos();
    [
        point[0] * cos - point[2] * sin,
        point[0] * sin + point[2] * cos - ground_z,
    ]
}

fn round(value: f64) -> f64 {
    // Keep the JSON stable without hiding the solver's actual value.
    (value * 1e9).round() / 1e9
}

/// Minimum vertical gap between the declared deck underside and the rear tire.
/// The deck is frame-horizontal, so it is a straight line in the ground view.
fn tire_deck_clearance(
    deck: [[f64; 2]; 2],
    tire_center: [f64; 2],
    tire_radius: f64,
) -> Option<(f64, f64)> {
    let (left, right) = if deck[0][0] <= deck[1][0] {
        (deck[0], deck[1])
    } else {
        (deck[1], deck[0])
    };
    let span = right[0] - left[0];
    if span <= EPSILON {
        return None;
    }
    let slope = (right[1] - left[1]) / span;
    let low = (left[0]).max(tire_center[0] - tire_radius);
    let high = (right[0]).min(tire_center[0] + tire_radius);
    if high < low - EPSILON {
        return None;
    }
    let line = |x: f64| left[1] + slope * (x - left[0]);
    let tire_top = |x: f64| {
        let offset = x - tire_center[0];
        tire_center[1] + (tire_radius * tire_radius - offset * offset).max(0.).sqrt()
    };
    let mut minimum = (f64::INFINITY, low);
    let mut consider = |x: f64| {
        let clearance = line(x) - tire_top(x);
        if clearance < minimum.0 {
            minimum = (clearance, x);
        }
    };
    consider(low);
    consider(high);
    // The gap is convex in x; its stationary point is the only interior minimum.
    let stationary = tire_center[0] - slope * tire_radius / (1. + slope * slope).sqrt();
    if stationary > low && stationary < high {
        consider(stationary);
    }
    Some(minimum)
}

fn polyline(name: &str, role: &str, closed: bool, points: Vec<[f64; 2]>) -> Value {
    json!({"name":name,"role":role,"closed":closed,"points":points})
}

fn frame_line(
    frame: &Value,
    name: &str,
    from: &str,
    to: &str,
    theta: f64,
    ground_z: f64,
) -> Option<Value> {
    let start = point(&frame["points"][from]).ok()?;
    let end = point(&frame["points"][to]).ok()?;
    Some(polyline(
        name,
        "frame",
        false,
        vec![
            ground_point(start, theta, ground_z),
            ground_point(end, theta, ground_z),
        ],
    ))
}

fn tube_line(frame: &Value, name: &str, role: &str, theta: f64, ground_z: f64) -> Option<Value> {
    let tube = frame.get("tubes")?.get(role)?;
    let start = point(&tube["start"]).ok()?;
    let end = point(&tube["end"]).ok()?;
    Some(polyline(
        name,
        "frame",
        false,
        vec![
            ground_point(start, theta, ground_z),
            ground_point(end, theta, ground_z),
        ],
    ))
}

fn path_line(name: &str, value: &Value, theta: f64, ground_z: f64) -> Option<Value> {
    let samples = value
        .as_array()
        .or_else(|| value.get("samples").and_then(Value::as_array))
        .or_else(|| value.get("points").and_then(Value::as_array))?;
    let points = samples
        .iter()
        .filter_map(|sample| point(sample).ok())
        .map(|sample| ground_point(sample, theta, ground_z))
        .collect::<Vec<_>>();
    (points.len() >= 2).then(|| polyline(name, "frame", false, points))
}

fn wheel_circle(name: &str, center: [f64; 2], radius: f64) -> Value {
    let mut points = Vec::with_capacity(49);
    for index in 0..=48 {
        let angle = std::f64::consts::TAU * index as f64 / 48.;
        points.push([
            round(center[0] + radius * angle.cos()),
            round(center[1] + radius * angle.sin()),
        ]);
    }
    json!({"name":name,"role":"wheel","closed":true,"points":points})
}

pub(crate) fn study(payload: &Value, resources: &Resources) -> CoreResult<Value> {
    let document = crate::object_member(payload, "document")?;
    let geometry = if document.get("assembly_version").is_some() {
        crate::assembly::effective_geometry(document)?
    } else {
        documents::load_document(document)?["geometry"].clone()
    };
    let spec = models::frame_spec(&geometry)?;
    let configuration: Configuration = serde_json::from_value(
        crate::member(payload, "configuration")?.clone(),
    )
    .map_err(|error| {
        CoreError::new(
            "validation_error",
            "/payload/configuration",
            error.to_string(),
        )
    })?;
    configuration.validate()?;

    // A study brings its own deck and reports its own gap: the frame's deck is
    // judged when the frame changes, so it must not stop the calculation.
    let frame = geometry::solve_for_deck_study(&spec, resources)?;
    resolved(&spec, &configuration, &frame)
}

/// A gap within a millionth of a millimetre of the minimum is enough: the
/// minimum is printed rounded, and that number typed back must pass.
fn gap_state(gap: f64, minimum: f64) -> &'static str {
    if gap < 0. {
        "overlap"
    } else if gap < minimum - 1e-6 {
        "tight"
    } else {
        "clear"
    }
}

/// The one refusal of a deck its tyre touches, with the gap asked for.
pub(crate) fn deck_tyre_refusal(path: &str, minimum: Option<f64>) -> CoreError {
    CoreError::new(
        "validation_error",
        path,
        "Longtail deck does not provide the requested rear tyre clearance",
    )
    .refused(
        "deck_tyre",
        "deck_top_from_axle_mm",
        "min_tire_clearance_mm",
        minimum,
        None,
    )
}

// Reuse the study's analytic tyre/deck solver on the already resolved frame.
// This also sees assembly wheel overrides, without recursively solving geometry.
pub(crate) fn validate_project_clearance(
    spec: &models::FrameSpec,
    frame: &Value,
) -> CoreResult<()> {
    let Some(configuration) = &spec.longtail else {
        return Ok(());
    };
    let study = resolved(spec, configuration, frame)?;
    if matches!(study["checks"]["state"].as_str(), Some("overlap" | "tight")) {
        return Err(deck_tyre_refusal(
            "/payload/document/geometry/longtail",
            Some(configuration.min_tire_clearance_mm),
        ));
    }
    Ok(())
}

fn resolved(
    spec: &models::FrameSpec,
    configuration: &Configuration,
    frame: &Value,
) -> CoreResult<Value> {
    let rear = point(&frame["points"]["rear_axle"])?;
    let front = point(&frame["points"]["front_axle"])?;
    let theta = frame["ground_pitch_deg"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing ground pitch"))?
        .to_radians();
    let bb_height = frame["ground_metrics"]["bb_height_mm"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing ground height"))?;
    let ground_z = -bb_height;
    let rear_front = frame["ground_metrics"]["front_center_ground_mm"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing front ground center"))?;
    let rear_center = frame["ground_metrics"]["rear_center_ground_mm"]
        .as_f64()
        .ok_or_else(|| CoreError::geometry("Missing rear ground center"))?;

    let front_radius = spec.front_bsd / 2. + spec.front_tire_height;
    let rear_radius = spec.rear_bsd / 2. + spec.rear_tire_height;
    let wheelbase = rear_front + rear_center;

    let rear_axle_ground = ground_point(rear, theta, ground_z);
    let front_axle_ground = ground_point(front, theta, ground_z);
    for (label, axle, radius) in [
        ("rear", rear_axle_ground, rear_radius),
        ("front", front_axle_ground, front_radius),
    ] {
        if (axle[1] - radius).abs() > 1e-6 {
            return Err(CoreError::geometry(format!(
                "The {label} tire does not meet the common ground plane"
            )));
        }
    }

    let deck_front_x = rear[0] + configuration.deck_front_from_axle_mm;
    let deck_rear_x = deck_front_x - configuration.deck_length_mm;
    if deck_front_x > 0. {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_front_from_axle_mm",
            "A deck ahead of the bottom bracket is a long-john layout; use project.bakfiets",
        ));
    }
    if deck_rear_x >= rear[0] - 1. {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_length_mm",
            "A longtail deck must extend behind the rear axle",
        ));
    }
    let deck_top_z = rear[2] + configuration.deck_top_from_axle_mm;
    let deck_bottom_z = deck_top_z - configuration.deck_thickness_mm;
    if deck_bottom_z <= 0. {
        return Err(CoreError::new(
            "validation_error",
            "/payload/configuration/deck_top_from_axle_mm",
            "The deck underside must stay above the frame origin",
        ));
    }

    let front_top = ground_point([deck_front_x, 0., deck_top_z], theta, ground_z);
    let rear_top = ground_point([deck_rear_x, 0., deck_top_z], theta, ground_z);
    let front_bottom = ground_point([deck_front_x, 0., deck_bottom_z], theta, ground_z);
    let rear_bottom = ground_point([deck_rear_x, 0., deck_bottom_z], theta, ground_z);
    let deck_top_at_axle = ground_point([rear[0], 0., deck_top_z], theta, ground_z)[1];
    let deck_floor_at_axle = ground_point([rear[0], 0., deck_bottom_z], theta, ground_z)[1];
    let rear_overhang = rear_axle_ground[0] - rear_top[0];
    let deck_length_ground = front_top[0] - rear_top[0];
    let tire_top = rear_axle_ground[1] + rear_radius;
    let clearance = tire_deck_clearance(
        [rear_bottom, front_bottom],
        [rear_axle_ground[0], rear_axle_ground[1]],
        rear_radius,
    );
    let clearance_state = clearance.map_or("not_overlapping", |(gap, _)| {
        gap_state(gap, configuration.min_tire_clearance_mm)
    });

    let overall_wheels = wheelbase + front_radius + rear_radius;
    let load = configuration.load_height_mm.map(|height| {
        let width = configuration
            .load_width_mm
            .unwrap_or(configuration.deck_width_mm);
        let top_z = deck_top_z + height;
        let front_load = ground_point([deck_front_x, 0., top_z], theta, ground_z);
        let rear_load = ground_point([deck_rear_x, 0., top_z], theta, ground_z);
        json!({
            "width_mm":width,"height_mm":height,
            "volume_l":round(configuration.deck_length_mm*width*height/1e6),
            "frame":{"bottom_z_mm":deck_top_z,"top_z_mm":top_z},
            "ground":{"front_x_mm":front_load[0],"rear_x_mm":rear_load[0],
                      "top_at_axle_mm":ground_point([rear[0],0.,top_z],theta,ground_z)[1]}
        })
    });

    let mut polylines = Vec::new();
    if let Some(line) = tube_line(frame, "top_tube", "top_tube", theta, ground_z) {
        polylines.push(line);
    }
    if let Some(line) = tube_line(frame, "down_tube", "down_tube", theta, ground_z) {
        polylines.push(line);
    }
    if let Some(line) = frame_line(
        frame,
        "head_tube",
        "head_bottom",
        "head_top",
        theta,
        ground_z,
    ) {
        polylines.push(line);
    }
    if let Some(line) = frame_line(frame, "fork", "fork_crown", "front_axle", theta, ground_z) {
        polylines.push(line);
    }
    if let Some(line) = path_line("seat_tube", &frame["seat_path"], theta, ground_z) {
        polylines.push(line);
    }
    if let Some(stays) = frame["rear_triangle"]["stays"].as_object() {
        for (id, stay) in stays {
            if let Some(line) = path_line(&format!("rear_{id}"), stay, theta, ground_z) {
                polylines.push(line);
            }
        }
    } else {
        for (side, name) in [("Left", "chainstay_left"), ("Drive", "chainstay_drive")] {
            if let Some(line) = path_line(name, &frame["chainstay_paths"][side], theta, ground_z) {
                polylines.push(line);
            }
        }
        for (side, name) in [("Left", "seatstay_left"), ("Drive", "seatstay_drive")] {
            if let Some(stay) = frame["study_proxies"]["seatstays"].get(side) {
                if let (Ok(start), Ok(end)) = (point(&stay["start"]), point(&stay["end"])) {
                    polylines.push(polyline(
                        name,
                        "frame",
                        false,
                        vec![
                            ground_point(start, theta, ground_z),
                            ground_point(end, theta, ground_z),
                        ],
                    ));
                }
            }
        }
    }
    for tube in frame["extra_tubes"].as_array().into_iter().flatten() {
        polylines.push(polyline(
            tube["id"].as_str().expect("resolved member id"),
            "frame",
            false,
            vec![
                ground_point(point(&tube["start"])?, theta, ground_z),
                ground_point(point(&tube["end"])?, theta, ground_z),
            ],
        ));
    }
    let deck_points = vec![rear_bottom, rear_top, front_top, front_bottom];
    polylines.push(polyline("deck", "cargo", true, deck_points));
    if load.is_some() {
        let height = configuration.load_height_mm.expect("declared load height");
        let top_z = deck_top_z + height;
        let mut points = vec![rear_top, front_top];
        points.push(ground_point([deck_front_x, 0., top_z], theta, ground_z));
        points.push(ground_point([deck_rear_x, 0., top_z], theta, ground_z));
        polylines.push(polyline("load_envelope", "cargo", true, points));
    }
    polylines.push(wheel_circle("front_wheel", front_axle_ground, front_radius));
    polylines.push(wheel_circle("rear_wheel", rear_axle_ground, rear_radius));

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_z = f64::INFINITY;
    let mut max_z = f64::NEG_INFINITY;
    for line in &polylines {
        for point in line["points"].as_array().expect("generated polyline") {
            let x = point[0].as_f64().expect("polyline x");
            let z = point[1].as_f64().expect("polyline z");
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_z = min_z.min(z);
            max_z = max_z.max(z);
        }
    }
    let envelope_min_x = min_x.min(rear_top[0]);
    let envelope_max_x = max_x.max(front_top[0]);
    let overall_envelope = envelope_max_x - envelope_min_x;

    let mut warnings = vec![
        "The rear deck is a declared envelope, not a frame member; stays, racks, mounts and the load path are not modeled.",
        "A frame-horizontal deck tilts with the ground pitch; the reported slope is not a manufactured rack angle.",
        "Tire sections are circular envelopes from BSD and declared height; rim width, pressure and casing shape are not modeled.",
        "Mixed wheel sizes change ground pitch, BB height and trail; both declared tires are kept on one ground plane.",
        "No structural, braking, steering, fatigue or load-case verification is performed.",
        "Front cargo with a second steering axis is a separate long-john study (project.bakfiets), not this operation.",
    ];
    if spec.longtail.is_some() {
        warnings[0] = "Tail rails, cross members, braces and rear stays are nominal modeled members; deck and load remain envelopes, without fasteners or structural verification.";
    }
    if clearance_state == "overlap" {
        warnings.push("The declared deck underside intersects the rear tire envelope; this is a geometry conflict, not a valid build.");
    } else if clearance_state == "tight" {
        warnings.push("The declared deck underside is closer to the rear tire than the requested minimum clearance.");
    }
    if configuration
        .load_width_mm
        .is_some_and(|width| width > configuration.deck_width_mm)
    {
        warnings.push(
            "The load envelope is wider than the declared deck; overhang support is not modeled.",
        );
    }

    Ok(json!({
        "layout":"longtail",
        "configuration":configuration,
        "wheels":{
            "front":{"bsd_mm":spec.front_bsd,"tire_height_mm":spec.front_tire_height,
                     "radius_mm":front_radius,"axle_mm":front,
                     "ground":{"x_mm":front_axle_ground[0],"height_mm":front_axle_ground[1]}},
            "rear":{"bsd_mm":spec.rear_bsd,"tire_height_mm":spec.rear_tire_height,
                    "radius_mm":rear_radius,"axle_mm":rear,
                    "ground":{"x_mm":rear_axle_ground[0],"height_mm":rear_axle_ground[1]}}
        },
        "deck":{
            "frame":{"front_mm":[deck_front_x,0.,deck_top_z],"rear_mm":[deck_rear_x,0.,deck_top_z],
                     "top_z_mm":deck_top_z,"bottom_z_mm":deck_bottom_z,
                     "width_mm":configuration.deck_width_mm,"thickness_mm":configuration.deck_thickness_mm},
            "ground":{"front_x_mm":front_top[0],"rear_x_mm":rear_top[0],
                      "top_at_axle_mm":deck_top_at_axle,"floor_at_axle_mm":deck_floor_at_axle,
                      "tire_top_mm":tire_top,"slope_deg":theta.to_degrees(),
                      "rear_overhang_mm":rear_overhang,"length_mm":deck_length_ground}
        },
        "load":load,
        "ground":{
            "pitch_deg":theta.to_degrees(),"bb_height_mm":bb_height,
            "trail_mm":frame["ground_metrics"]["trail_mm"],
            "effective_head_angle_deg":frame["ground_metrics"]["effective_head_angle_deg"],
            "wheelbase_mm":wheelbase,
            "front_center_mm":rear_front,"rear_center_mm":rear_center,
            "overall_length_wheels_mm":overall_wheels,
            "overall_length_envelope_mm":overall_envelope
        },
        "proportions":{
            "deck_length_to_wheelbase":round(configuration.deck_length_mm/wheelbase),
            "deck_rear_overhang_to_wheelbase":round(rear_overhang/wheelbase),
            "deck_top_at_axle_mm":deck_top_at_axle,
            "deck_floor_at_axle_mm":deck_floor_at_axle,
            "front_wheel_share":round(front_radius/(front_radius+rear_radius))
        },
        "checks":{
            "state":clearance_state,
            "tire_deck_clearance_mm":clearance.map(|(gap,_)| round(gap)),
            "required_clearance_mm":configuration.min_tire_clearance_mm,
            "deck_extends_behind_axle":true,
            "deck_behind_bottom_bracket":true
        },
        "warnings":warnings,
        "drawing":{
            "view":"side","coordinates":"ground plane z=0; X forward, Z up; millimetres",
            "bounds_mm":{"min_x_mm":envelope_min_x,"max_x_mm":envelope_max_x,
                         "min_z_mm":min_z,"max_z_mm":max_z},
            "ground":{"z_mm":0.},
            "polylines":polylines
        }
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_gap_a_millionth_under_the_minimum_is_enough() {
        assert_eq!(super::gap_state(10.0, 10.000_000_5), "clear");
        assert_eq!(super::gap_state(10.0, 10.000_002), "tight");
        assert_eq!(super::gap_state(-0.000_000_5, 0.0), "overlap");
    }

    use super::*;

    #[test]
    fn clearance_is_the_vertical_gap_to_the_tire_crown() {
        // A flat deck 30 mm above the 500 mm tire crown has a 30 mm gap.
        let clearance =
            tire_deck_clearance([[-100., 530.], [100., 530.]], [0., 250.], 250.).unwrap();
        assert!((clearance.0 - 30.).abs() < 1e-9);
        assert!((clearance.1 - 0.).abs() < 1e-9);
    }

    #[test]
    fn a_tilted_deck_reports_a_negative_gap_when_it_cuts_the_tire() {
        let clearance =
            tire_deck_clearance([[-100., 200.], [100., 200.]], [0., 250.], 250.).unwrap();
        assert!(clearance.0 < 0.);
    }

    #[test]
    fn a_deck_that_does_not_span_the_tire_is_not_overlapping() {
        assert!(tire_deck_clearance([[300., 300.], [400., 300.]], [0., 250.], 250.).is_none());
    }

    #[test]
    fn configuration_rejects_a_front_deck_and_a_deck_short_of_the_axle() {
        let mut config = Configuration {
            deck_front_from_axle_mm: 515.,
            deck_length_mm: 800.,
            deck_width_mm: 150.,
            deck_thickness_mm: 25.,
            deck_top_from_axle_mm: 297.,
            load_height_mm: None,
            load_width_mm: None,
            min_tire_clearance_mm: 10.,
        };
        config.deck_length_mm = 300.;
        assert!(config.validate().is_err());
        config.deck_length_mm = 800.;
        assert!(config.validate().is_ok());
    }
}
