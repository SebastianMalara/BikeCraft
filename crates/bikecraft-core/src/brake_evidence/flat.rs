//! Checks that measure distances between declared axes and planes.

use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::input::{
    literal_int, Axis, BossThickness, BracketDatums, HeightDatums, IsForkAxleDatums, LateralDatums,
    RearFlatReport, ThicknessDatums,
};
use super::num::{cross, dist, dot, hypot, neg, round9, sub, unit, Dec, V3};
use super::single::thread_depths;
use super::{
    classification, dec_range, floats, front_bracket_source, is_fork_source, number,
    overall_status, rear_flat_height_source, rear_flat_lateral_source, rear_flat_thickness_source,
    slot_spacing_source, statuses_of, Arguments, Check, INVALID_ARGUMENTS,
};

/// Numerical guard for datum alignment, not a drawing tolerance.
const EPS: f64 = 1e-8;
const HEIGHT_MM: [(i64, i64); 5] = [(140, 16), (160, 21), (180, 26), (200, 31), (220, 36)];
const THICKNESSES_MM: [i64; 6] = [10, 15, 20, 25, 30, 35];
const LATERAL_MM: [(i64, &str); 4] = [(135, "3.55"), (142, "7.05"), (148, "7.05"), (157, "7.05")];
const BRACKET_MM: [(&str, &str, &str); 4] = [
    ("140/160", "11", "23.5"),
    ("160/180", "16.7", "32"),
    ("180/200", "22.4", "40.5"),
    ("200/220", "28.1", "49"),
];
const IS_FORK_CONFIGURATION: &str = "sram_is_fork_mount";

fn invalid() -> String {
    INVALID_ARGUMENTS.to_owned()
}

fn echo<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or_default()
}

fn parallel(first: &V3, second: &V3) -> bool {
    hypot(&cross(&unit(first), &unit(second))) <= EPS
}

fn lateral_nominal(hub: i64) -> Result<Dec, String> {
    LATERAL_MM
        .iter()
        .find(|(h, _)| *h == hub)
        .map(|(_, n)| Dec::lit(n))
        .ok_or_else(invalid)
}

/// Dimension A: signed distance from the axle to each caliper mating face.
fn height_value(rotor: i64, datums: &HeightDatums) -> Check {
    let nominal = HEIGHT_MM
        .iter()
        .find(|(r, _)| *r == rotor)
        .map(|(_, h)| *h)
        .ok_or_else(invalid)?;
    let axle_direction = unit(&datums.axle.direction.0);
    let normals = [
        unit(&datums.forward_face.outward_normal.0),
        unit(&datums.rear_face.outward_normal.0),
    ];
    let same_orientation = dist(&normals[0], &normals[1]) <= EPS;
    let mut faces = Map::new();
    for (role, face, normal) in [
        ("forward_face", &datums.forward_face, &normals[0]),
        ("rear_face", &datums.rear_face, &normals[1]),
    ] {
        // A line-to-plane distance only exists if the line is parallel to the plane.
        let is_parallel = dot(&axle_direction, normal).abs() <= EPS;
        let mut row = json!({ "parallel_for_projection": is_parallel, "height_mm": null, "deviation_mm": null, "interval_mm": null });
        if is_parallel && same_orientation {
            let height = round9(dot(&sub(&face.point_mm.0, &datums.axle.point_mm.0), normal));
            let (measured, uncertainty) = (
                Dec::from_f64(height),
                Dec::from_f64(datums.uncertainty_mm.0),
            );
            row["height_mm"] = json!(height);
            row["deviation_mm"] = json!((&measured - &Dec::int(nominal)).to_f64());
            row["interval_mm"] =
                floats(&[&(&measured - &uncertainty), &(&measured + &uncertainty)]);
        }
        faces.insert(role.into(), row);
    }
    let measured_all = faces.values().all(|row| !row["height_mm"].is_null());
    Ok(json!({
        "check": "sram_rear_flat_mount_height",
        "source": rear_flat_height_source(),
        "rotor_diameter_mm": rotor,
        "nominal_height_mm": nominal,
        "published_tolerance_mm": null,
        "datums": echo(datums),
        "common_face_orientation": same_orientation,
        "faces": faces,
        "status": if measured_all { "measured" } else { "unknown" },
        "scope": "Dimension A only: signed distance from the rear axle to each caliper mating face, positive toward the caliper. The drawing supplies no explicit tolerance for A. This report does not evaluate slot position, face profile tolerance, bolt engagement, rotor clearance, compatibility or installation safety.",
    }))
}

/// The two frame boss thicknesses against SRAM section Z-Z.
fn thickness_value(nominal: i64, datums: &ThicknessDatums) -> Check {
    if !THICKNESSES_MM.contains(&nominal) {
        return Err(invalid());
    }
    let tolerance = Dec::lit("0.5");
    let (minimum, maximum) = (
        &Dec::int(nominal) - &tolerance,
        &Dec::int(nominal) + &tolerance,
    );
    let mut bosses = Map::new();
    for (role, boss) in [
        ("forward_boss", &datums.forward_boss),
        ("rear_boss", &datums.rear_boss),
    ] {
        let mut row = json!({ "opposed_for_projection": null, "thickness_mm": null, "interval_mm": null, "status": "unknown" });
        if let Some(boss) = boss {
            let axis = unit(&boss.caliper_face.outward_normal.0);
            let other = unit(&boss.washer_seat.outward_normal.0);
            let opposed = dist(&axis, &neg(&other)) <= EPS;
            row["opposed_for_projection"] = json!(opposed);
            if opposed {
                let delta = sub(&boss.caliper_face.point_mm.0, &boss.washer_seat.point_mm.0);
                let measured = Dec::from_f64(round9(dot(&delta, &axis)));
                if measured.is_positive() {
                    let uncertainty = Dec::from_f64(boss.uncertainty_mm.0);
                    let interval = Some((
                        (&measured - &uncertainty).at_least_zero(),
                        &measured + &uncertainty,
                    ));
                    row["thickness_mm"] = json!(measured.to_f64());
                    row["interval_mm"] = interval
                        .as_ref()
                        .map_or(Value::Null, |(low, high)| floats(&[low, high]));
                    row["status"] =
                        classification(&interval, true, &minimum, Some(&maximum)).into();
                }
            }
        }
        bosses.insert(role.into(), row);
    }
    let status = overall_status(statuses_of(&bosses));
    Ok(json!({
        "check": "sram_rear_flat_mount_thickness",
        "source": rear_flat_thickness_source(),
        "nominal_thickness_mm": nominal,
        "published_range_mm": floats(&[&minimum, &maximum]),
        "datums": echo(datums),
        "bosses": bosses,
        "status": status,
        "scope": "Frame material between the caliper mating plane and the washer seating plane. Flatness, parallelism tolerances, washer support, slot geometry, bolt length, engagement, compatibility and installation safety are outside this check.",
    }))
}

/// Dimension C: signed distance from the dropout face to each slot centreline.
fn lateral_value(hub: i64, datums: &LateralDatums) -> Check {
    let nominal = lateral_nominal(hub)?;
    let normal = unit(&datums.dropout_face.outward_normal.0);
    let uncertainty = Dec::from_f64(datums.uncertainty_mm.0);
    let mut slots = Map::new();
    for (role, slot) in [
        ("forward_slot", &datums.forward_slot),
        ("rear_slot", &datums.rear_slot),
    ] {
        let mut row = json!({ "parallel_for_projection": null, "offset_mm": null, "deviation_mm": null, "interval_mm": null });
        if let Some(slot) = slot {
            let is_parallel = dot(&unit(&slot.direction.0), &normal).abs() <= EPS;
            row["parallel_for_projection"] = json!(is_parallel);
            if is_parallel {
                let delta = sub(&slot.point_mm.0, &datums.dropout_face.point_mm.0);
                let offset = Dec::from_f64(round9(dot(&delta, &normal)));
                row["offset_mm"] = json!(offset.to_f64());
                row["deviation_mm"] = json!((&offset - &nominal).to_f64());
                row["interval_mm"] =
                    floats(&[&(&offset - &uncertainty), &(&offset + &uncertainty)]);
            }
        }
        slots.insert(role.into(), row);
    }
    let measured_all = slots.values().all(|row| !row["offset_mm"].is_null());
    Ok(json!({
        "check": "sram_rear_flat_mount_lateral",
        "source": rear_flat_lateral_source(),
        "hub_spacing_mm": hub,
        "nominal_offset_mm": nominal.to_f64(),
        "published_tolerance_mm": null,
        "datums": echo(datums),
        "slots": slots,
        "status": if measured_all { "measured" } else { "unknown" },
        "scope": "Dimension C only: signed distance from the brake-side dropout hub seating face to each slot centreline, positive toward the hub. The drawing supplies no explicit dimensional tolerance on C. The rotor seating plane depends on the hub specification. Slot form, GD&T, compatibility and installation safety are outside this check.",
    }))
}

#[derive(Deserialize)]
pub struct HeightArgs {
    #[serde(deserialize_with = "literal_int")]
    rotor_diameter_mm: i64,
    datums: HeightDatums,
}

impl Arguments for HeightArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

pub fn height(args: HeightArgs) -> Check {
    height_value(args.rotor_diameter_mm, &args.datums)
}

#[derive(Deserialize)]
pub struct ThicknessArgs {
    #[serde(deserialize_with = "literal_int")]
    nominal_thickness_mm: i64,
    datums: ThicknessDatums,
}

impl Arguments for ThicknessArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

pub fn thickness(args: ThicknessArgs) -> Check {
    thickness_value(args.nominal_thickness_mm, &args.datums)
}

#[derive(Deserialize)]
pub struct LateralArgs {
    #[serde(deserialize_with = "literal_int")]
    hub_spacing_mm: i64,
    datums: LateralDatums,
}

impl Arguments for LateralArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

pub fn lateral(args: LateralArgs) -> Check {
    lateral_value(args.hub_spacing_mm, &args.datums)
}

// ---- front flat mount bracket ---------------------------------------------------------------------

/// One A or B measurement: nominal, measured value, deviation and interval, or the reason there is none.
fn bracket_row(
    nominal: &str,
    value: Option<f64>,
    reason: Option<&str>,
    nonnegative: bool,
    uncertainty: &Dec,
) -> Value {
    let mut row = json!({
        "nominal_mm": number(nominal), "published_tolerance_mm": null, "measured_mm": null,
        "deviation_mm": null, "interval_mm": null, "reason": reason,
    });
    if let Some(value) = value {
        let measured = Dec::from_f64(round9(value));
        let mut lower = &measured - uncertainty;
        if nonnegative {
            lower = lower.at_least_zero();
        }
        row["measured_mm"] = json!(measured.to_f64());
        row["deviation_mm"] = json!((&measured - &Dec::lit(nominal)).to_f64());
        row["interval_mm"] = floats(&[&lower, &(&measured + uncertainty)]);
    }
    row
}

#[derive(Deserialize)]
pub struct BracketArgs {
    rotor_pair: String,
    datums: BracketDatums,
}

impl Arguments for BracketArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

pub fn front_bracket(args: BracketArgs) -> Check {
    let (_, nominal_a, nominal_b) = *BRACKET_MM
        .iter()
        .find(|(pair, ..)| *pair == args.rotor_pair)
        .ok_or_else(invalid)?;
    let d = &args.datums;
    let uncertainty = Dec::from_f64(d.uncertainty_mm.0);
    let axle_direction = unit(&d.axle.direction.0);
    let upper_normal = unit(&d.upper_face.outward_normal.0);
    let lower_normal = unit(&d.lower_face.outward_normal.0);
    let common_orientation = dist(&upper_normal, &lower_normal) <= EPS;
    let mut a_faces = Map::new();
    for (role, face, normal) in [
        ("upper_face", &d.upper_face, &upper_normal),
        ("lower_face", &d.lower_face, &lower_normal),
    ] {
        let row = if !common_orientation {
            bracket_row(
                nominal_a,
                None,
                Some("inconsistent_mount_face_normals"),
                false,
                &uncertainty,
            )
        } else if dot(&axle_direction, normal).abs() > EPS {
            bracket_row(
                nominal_a,
                None,
                Some("axle_not_parallel_to_mount_face"),
                false,
                &uncertainty,
            )
        } else {
            let distance = dot(&sub(&face.point_mm.0, &d.axle.point_mm.0), normal);
            bracket_row(nominal_a, Some(distance), None, false, &uncertainty)
        };
        a_faces.insert(role.into(), row);
    }
    let lower_reason = a_faces["lower_face"]["reason"].as_str().map(str::to_owned);
    let b = match (&d.lower_bore, lower_reason) {
        (None, _) => bracket_row(
            nominal_b,
            None,
            Some("lower_bore_missing_or_ambiguous"),
            false,
            &uncertainty,
        ),
        (Some(_), Some(reason)) => bracket_row(nominal_b, None, Some(&reason), false, &uncertainty),
        (Some(bore), None) if hypot(&cross(&unit(&bore.direction.0), &lower_normal)) > EPS => {
            bracket_row(
                nominal_b,
                None,
                Some("lower_bore_not_normal_to_mount_face"),
                false,
                &uncertainty,
            )
        }
        (Some(bore), None) => {
            let delta = sub(&bore.point_mm.0, &d.axle.point_mm.0);
            let side = unit(&cross(&axle_direction, &lower_normal));
            bracket_row(
                nominal_b,
                Some(dot(&delta, &side).abs()),
                None,
                true,
                &uncertainty,
            )
        }
    };
    let all_measured =
        b["reason"].is_null() && a_faces.values().all(|face| face["reason"].is_null());
    let mut scope = "Front bracket fork only. A is signed toward the bracket. B is the magnitude projected along the mounting faces in side view, to the declared lower bore. A and B are nominal comparisons. GD&T, bore identity on physical parts, threads, rotor position, compatibility and installation safety are outside this check.".to_owned();
    let mut report = json!({
        "check": "sram_front_flat_mount_bracket",
        "source": front_bracket_source(),
        "rotor_pair": args.rotor_pair,
        "datums": echo(d),
        "dimension_a": a_faces,
        "dimension_b": b,
        "status": if all_measured { "measured" } else { "unknown" },
    });
    if let Some(lateral) = &d.lateral {
        let normal = unit(&lateral.dropout_face.outward_normal.0);
        let axle_normal = hypot(&cross(&axle_direction, &normal)) <= EPS;
        let lateral_uncertainty = Dec::from_f64(lateral.uncertainty_mm.0);
        let (lower, upper) = (d.lower_bore.as_ref(), lateral.upper_bore.as_ref());
        let same_axis = match (lower, upper) {
            (Some(lower), Some(upper)) => {
                let direction = unit(&lower.direction.0);
                hypot(&cross(&direction, &unit(&upper.direction.0))) <= EPS
                    && hypot(&cross(
                        &direction,
                        &sub(&upper.point_mm.0, &lower.point_mm.0),
                    )) <= EPS
            }
            _ => false,
        };
        let mut bores = Map::new();
        for (role, bore) in [("lower_bore", lower), ("upper_bore", upper)] {
            let (reason, offset) = match bore {
                None => (Some("bore_missing_or_ambiguous"), None),
                Some(_) if same_axis => (Some("upper_and_lower_bore_share_axis"), None),
                Some(_) if !axle_normal => (Some("axle_not_normal_to_dropout_face"), None),
                Some(bore) if dot(&unit(&bore.direction.0), &normal).abs() > EPS => {
                    (Some("bore_not_parallel_to_dropout_face"), None)
                }
                Some(bore) => (
                    None,
                    Some(dot(
                        &sub(&lateral.dropout_face.point_mm.0, &bore.point_mm.0),
                        &normal,
                    )),
                ),
            };
            bores.insert(
                role.into(),
                bracket_row("1.7", offset, reason, false, &lateral_uncertainty),
            );
        }
        let status = if bores.values().all(|bore| bore["reason"].is_null()) {
            "measured"
        } else {
            "unknown"
        };
        report["lateral"] = json!({
            "bores": bores,
            "status": status,
            "scope": "Basic distance from brake-side hub seating plane D to each hole axis, positive away from the hub. The bore axes are compared independently. The drawing defers the rotor mounting face to the hub specification. The position GD&T is not a scalar offset tolerance.",
        });
    }
    if let Some(depths) = &d.complete_thread_depth {
        scope
            .push_str(" The separate complete_thread_depth section compares declared depths only.");
        let minimum = Dec::lit("10.0");
        let bores = thread_depths(&depths.upper_bore, &depths.lower_bore, &minimum)?;
        let status = overall_status(statuses_of(&bores));
        report["complete_thread_depth"] = json!({
            "published_thread_designation": "M5×0.8–6H",
            "published_minimum_mm": minimum.to_f64(),
            "bores": bores,
            "status": status,
            "datum": "Axial span of continuous complete internal thread in each fork mounting bore, excluding chamfer and incomplete thread runout.",
            "scope": "Comparison of declared depth intervals only. Drilled or smooth CAD bore depth, thread designation and quality, bolt engagement, torque, compatibility and installation safety are outside this measurement.",
        });
    }
    report["scope"] = scope.into();
    Ok(report)
}

// ---- rear flat mount report -------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct ReportArgs {
    request: RearFlatReport,
}

impl Arguments for ReportArgs {
    const MODELS: &'static [&'static str] = &["request"];
}

fn missing(fields: &[(&str, bool)]) -> Value {
    json!(fields
        .iter()
        .filter(|(_, absent)| *absent)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>())
}

fn without_datums(mut value: Value) -> Value {
    if let Some(map) = value.as_object_mut() {
        map.remove("datums");
    }
    value
}

/// The slot pitch on the declared axle, or the reason it cannot be measured.
fn slot_spacing(r: &RearFlatReport) -> Value {
    let mut result = json!({
        "source": slot_spacing_source(), "nominal_spacing_mm": 34.0, "published_tolerance_mm": null,
        "spacing_mm": null, "deviation_mm": null, "interval_mm": null, "status": "unknown",
    });
    let (
        Some(axle),
        Some(forward_face),
        Some(rear_face),
        Some(forward_slot),
        Some(rear_slot),
        Some(uncertainty),
    ) = (
        &r.axle,
        &r.forward_face,
        &r.rear_face,
        &r.forward_slot,
        &r.rear_slot,
        r.spacing_uncertainty_mm,
    )
    else {
        return result;
    };
    let axle_direction = unit(&axle.direction.0);
    let forward = unit(&forward_face.outward_normal.0);
    let rear = unit(&rear_face.outward_normal.0);
    if dist(&forward, &rear) > EPS
        || dot(&axle_direction, &forward).abs() > EPS
        || !parallel(&forward_slot.direction.0, &forward)
        || !parallel(&rear_slot.direction.0, &rear)
    {
        result["reason"] = "inconsistent_axle_face_or_slot_directions".into();
        return result;
    }
    // The drawing gives longitudinal separation in plan, so independent
    // transverse slot offsets do not change the pitch.
    let longitudinal = unit(&cross(&axle_direction, &forward));
    let delta = sub(&forward_slot.point_mm.0, &rear_slot.point_mm.0);
    let spacing = Dec::from_f64(round9(dot(&delta, &longitudinal).abs()));
    let uncertainty = Dec::from_f64(uncertainty.0);
    result["spacing_mm"] = json!(spacing.to_f64());
    result["deviation_mm"] = json!((&spacing - &Dec::int(34)).to_f64());
    result["interval_mm"] = floats(&[
        &(&spacing - &uncertainty).at_least_zero(),
        &(&spacing + &uncertainty),
    ]);
    result["status"] = "measured".into();
    result
}

pub fn rear_report(args: ReportArgs) -> Check {
    let r = &args.request;
    let (rotor, hub) = (r.rotor_diameter_mm, r.hub_spacing_mm);
    let height_nominal = HEIGHT_MM
        .iter()
        .find(|(d, _)| *d == rotor)
        .map(|(_, h)| *h)
        .ok_or_else(invalid)?;
    let lateral_nominal = lateral_nominal(hub)?;

    let height_missing = [
        ("axle", r.axle.is_none()),
        ("forward_face", r.forward_face.is_none()),
        ("rear_face", r.rear_face.is_none()),
        ("height_uncertainty_mm", r.height_uncertainty_mm.is_none()),
    ];
    let mut height = json!({
        "source": rear_flat_height_source(), "nominal_height_mm": height_nominal,
        "published_tolerance_mm": null, "status": "unknown",
    });
    if let (Some(axle), Some(forward_face), Some(rear_face), Some(uncertainty)) = (
        &r.axle,
        &r.forward_face,
        &r.rear_face,
        r.height_uncertainty_mm,
    ) {
        let datums = HeightDatums {
            axle: axle.clone(),
            forward_face: forward_face.clone(),
            rear_face: rear_face.clone(),
            uncertainty_mm: uncertainty,
            evidence: r.evidence.clone(),
        };
        height = without_datums(height_value(rotor, &datums)?);
    }
    height["missing_inputs"] = missing(&height_missing);

    let lateral_missing = [
        ("dropout_face", r.dropout_face.is_none()),
        ("forward_slot", r.forward_slot.is_none()),
        ("rear_slot", r.rear_slot.is_none()),
        ("lateral_uncertainty_mm", r.lateral_uncertainty_mm.is_none()),
    ];
    let mut lateral = json!({
        "source": rear_flat_lateral_source(), "nominal_offset_mm": lateral_nominal.to_f64(),
        "published_tolerance_mm": null, "status": "unknown",
    });
    match (&r.dropout_face, &r.axle, r.lateral_uncertainty_mm) {
        (Some(dropout), Some(axle), _)
            if !parallel(&dropout.outward_normal.0, &axle.direction.0) =>
        {
            lateral["reason"] = "dropout_normal_not_parallel_to_axle".into();
        }
        (Some(dropout), _, Some(uncertainty)) => {
            let datums = LateralDatums {
                dropout_face: dropout.clone(),
                forward_slot: r.forward_slot.clone(),
                rear_slot: r.rear_slot.clone(),
                uncertainty_mm: uncertainty,
                evidence: r.evidence.clone(),
            };
            lateral = without_datums(lateral_value(hub, &datums)?);
        }
        _ => {}
    }
    lateral["missing_inputs"] = missing(&lateral_missing);

    let spacing_missing = [
        ("axle", r.axle.is_none()),
        ("forward_face", r.forward_face.is_none()),
        ("rear_face", r.rear_face.is_none()),
        ("forward_slot", r.forward_slot.is_none()),
        ("rear_slot", r.rear_slot.is_none()),
        ("spacing_uncertainty_mm", r.spacing_uncertainty_mm.is_none()),
    ];
    let mut spacing = slot_spacing(r);
    spacing["missing_inputs"] = missing(&spacing_missing);

    let boss = |face: &Option<super::input::Plane>,
                seat: &Option<super::input::Plane>,
                uncertainty: Option<super::input::Uncertainty>| {
        match (face, seat, uncertainty) {
            (Some(face), Some(seat), Some(uncertainty)) => Some(BossThickness {
                caliper_face: face.clone(),
                washer_seat: seat.clone(),
                uncertainty_mm: uncertainty,
                evidence: r.evidence.clone(),
            }),
            _ => None,
        }
    };
    let datums = ThicknessDatums {
        forward_boss: boss(
            &r.forward_face,
            &r.forward_washer_seat,
            r.forward_thickness_uncertainty_mm,
        ),
        rear_boss: boss(
            &r.rear_face,
            &r.rear_washer_seat,
            r.rear_thickness_uncertainty_mm,
        ),
    };
    let mut thickness = without_datums(thickness_value(r.nominal_thickness_mm, &datums)?);
    thickness["missing_inputs"] = json!({
        "forward_boss": missing(&[
            ("forward_face", r.forward_face.is_none()), ("forward_washer_seat", r.forward_washer_seat.is_none()),
            ("forward_thickness_uncertainty_mm", r.forward_thickness_uncertainty_mm.is_none()),
        ]),
        "rear_boss": missing(&[
            ("rear_face", r.rear_face.is_none()), ("rear_washer_seat", r.rear_washer_seat.is_none()),
            ("rear_thickness_uncertainty_mm", r.rear_thickness_uncertainty_mm.is_none()),
        ]),
    });

    Ok(json!({
        "check": "sram_rear_flat_mount_interface_report",
        "input": echo(r),
        "nominal_only": { "height_a": height, "lateral_c": lateral, "slot_spacing": spacing },
        "toleranced": { "boss_thickness": thickness },
        "not_evaluated": {
            "rotor_plane": "Requires hub-specific rotor seat and installed rotor data.",
            "slot_position_and_form": "Requires dimension B, the full slot and drawing GD&T datums.",
            "washer_support": "Requires the washer and actual bearing surface geometry.",
            "bolt_engagement": "Requires the installed hardware stack and usable thread data.",
            "real_compatibility": "Requires identified rotor, caliper and hardware plus clearance and installation checks.",
        },
    }))
}

// ---- IS fork axle datum -------------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AxleArgs {
    configuration: Option<String>,
    datums: Option<IsForkAxleDatums>,
}

impl Arguments for AxleArgs {
    const MODELS: &'static [&'static str] = &["datums"];
}

/// The fork check's own normaliser, which divides by `math.hypot`.
fn divided_unit(direction: &V3) -> V3 {
    let length = hypot(direction);
    [
        direction[0] / length,
        direction[1] / length,
        direction[2] / length,
    ]
}

fn axle_dimension(axle: &Axis, hole: &Axis, uncertainty: f64, bounds: &(Dec, Dec)) -> Value {
    let mut dimension =
        json!({ "published_range_mm": floats(&[&bounds.0, &bounds.1]), "status": "unknown" });
    let axis = divided_unit(&axle.direction.0);
    let direction = divided_unit(&hole.direction.0);
    let sign = if dot(&axis, &direction) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    // Numerical guard for extracting a radial datum, not an angular fit allowance.
    let is_parallel = dist(
        &axis,
        &[
            sign * direction[0],
            sign * direction[1],
            sign * direction[2],
        ],
    ) <= EPS;
    dimension["parallel_for_projection"] = json!(is_parallel);
    if is_parallel {
        let delta: V3 = std::array::from_fn(|i| hole.point_mm.0[i] - axle.point_mm.0[i]);
        let axial = dot(&axis, &delta);
        let offset = hypot(&std::array::from_fn::<f64, 3, _>(|i| {
            delta[i] - axial * axis[i]
        }));
        let uncertainty = Dec::from_f64(uncertainty);
        // Eliminates floating arithmetic noise before applying decimal drawing bounds.
        let measured = Dec::from_f64(round9(offset));
        let interval = Some((
            (&measured - &uncertainty).at_least_zero(),
            &measured + &uncertainty,
        ));
        dimension["offset_mm"] = json!(offset);
        dimension["interval_mm"] = interval
            .as_ref()
            .map_or(Value::Null, |(low, high)| floats(&[low, high]));
        dimension["status"] = classification(&interval, true, &bounds.0, Some(&bounds.1)).into();
    }
    dimension
}

pub fn is_fork_axle(args: AxleArgs) -> Check {
    let applicable = args.configuration.as_deref() == Some(IS_FORK_CONFIGURATION);
    let mut dimensions = Map::new();
    for (name, bounds) in [
        ("upper", dec_range("87.20", "87.40")),
        ("lower", dec_range("49.60", "49.80")),
    ] {
        let dimension = match (&args.datums, applicable) {
            (Some(d), true) => {
                let (hole, uncertainty) = if name == "upper" {
                    (&d.upper_hole, d.upper_uncertainty_mm.0)
                } else {
                    (&d.lower_hole, d.lower_uncertainty_mm.0)
                };
                axle_dimension(&d.axle, hole, uncertainty, &bounds)
            }
            _ => {
                json!({ "published_range_mm": floats(&[&bounds.0, &bounds.1]), "status": "unknown" })
            }
        };
        dimensions.insert(name.into(), dimension);
    }
    let status = overall_status(statuses_of(&dimensions));
    Ok(json!({
        "check": "sram_is_fork_axle_datum",
        "source": is_fork_source(),
        "configuration": args.configuration,
        "supported_configuration": IS_FORK_CONFIGURATION,
        "applicable": applicable,
        "datums": args.datums.as_ref().map(echo),
        "dimensions": dimensions,
        "status": status,
        "scope": "Side-view distance from the wheel axis to each declared bore axis. Generic brake markers do not supply bore datums. Clocking around the wheel axis, face location, caliper and rotor clearance, fit and safety are outside this check.",
    }))
}
