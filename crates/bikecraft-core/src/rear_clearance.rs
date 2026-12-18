//! Bounds for stay centerlines against modeled study solids, not real-part certification.
use serde_json::{json, Value};

fn vec3(v: &Value) -> [f64; 3] {
    [
        v[0].as_f64().unwrap(),
        v[1].as_f64().unwrap(),
        v[2].as_f64().unwrap(),
    ]
}
fn polygon_distance((x, y): (f64, f64), p: &[(f64, f64)]) -> f64 {
    let mut inside = false;
    let mut best = f64::INFINITY;
    for (a, b) in p.iter().zip(p.iter().cycle().skip(1)).take(p.len()) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let denominator = dx * dx + dy * dy;
        if denominator == 0. {
            continue;
        }
        let t = (((x - a.0) * dx + (y - a.1) * dy) / denominator).clamp(0., 1.);
        best = best.min((x - a.0 - t * dx).hypot(y - a.1 - t * dy));
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * dx / dy {
            inside = !inside;
        }
    }
    if inside {
        -best
    } else {
        best
    }
}
fn distance(point: [f64; 3], target: &Value) -> f64 {
    if target["kind"] == "cylinder" {
        let start = vec3(&target["start_mm"]);
        let end = vec3(&target["end_mm"]);
        let axis = [0, 1, 2].map(|i| end[i] - start[i]);
        let length = axis[0].hypot(axis[1]).hypot(axis[2]);
        let unit = axis.map(|v| v / length);
        let offset = [0, 1, 2].map(|i| point[i] - (end[i] + start[i]) / 2.);
        let along = (0..3).map(|i| offset[i] * unit[i]).sum::<f64>();
        let perpendicular = [0, 1, 2].map(|i| offset[i] - along * unit[i]);
        let radial = perpendicular[0]
            .hypot(perpendicular[1])
            .hypot(perpendicular[2])
            - target["diameter_mm"].as_f64().unwrap() / 2.;
        let axial = along.abs() - length / 2.;
        return radial.max(0.).hypot(axial.max(0.)) + radial.max(axial).min(0.);
    }
    let center = vec3(&target["center_mm"]);
    let d = [
        point[0] - center[0],
        point[1] - center[1],
        point[2] - center[2],
    ];
    match target["kind"].as_str().unwrap() {
        "tire" => {
            let polygon: Vec<_> = target["profile"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
                .collect();
            polygon_distance((d[1], d[0].hypot(d[2])), &polygon)
        }
        "annulus" => {
            let h = target["thickness_mm"].as_f64().unwrap() / 2.;
            let inner = target["inner_radius_mm"].as_f64().unwrap();
            let outer = target["outer_radius_mm"].as_f64().unwrap();
            polygon_distance(
                (d[1], d[0].hypot(d[2])),
                &[(-h, inner), (-h, outer), (h, outer), (h, inner)],
            )
        }
        "axial_cylinder" => {
            let radial = d[0].hypot(d[2]) - target["radius_mm"].as_f64().unwrap();
            let lateral = d[1].abs() - target["thickness_mm"].as_f64().unwrap() / 2.;
            radial.max(0.).hypot(lateral.max(0.)) + radial.max(lateral).min(0.)
        }
        _ => {
            let axes = [
                vec3(&target["x_axis"]),
                vec3(&target["y_axis"]),
                vec3(&target["z_axis"]),
            ];
            let sizes = vec3(&target["dimensions_mm"]);
            let q = axes.map(|axis| d.iter().zip(axis).map(|(x, y)| x * y).sum::<f64>().abs());
            let q = [
                q[0] - sizes[0] / 2.,
                q[1] - sizes[1] / 2.,
                q[2] - sizes[2] / 2.,
            ];
            q.iter().map(|v| v.max(0.).powi(2)).sum::<f64>().sqrt()
                + q[0].max(q[1]).max(q[2]).min(0.)
        }
    }
}
/// Outer outline points of a non-round plane in world coordinates.
pub(crate) fn outline_world(plane: &Value, a: f64, b: f64) -> Vec<[f64; 3]> {
    let section = &plane["section"];
    let points: Vec<[f64; 2]> = if section["kind"] == "outline" {
        section["outer"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
            .collect()
    } else {
        crate::stay_deformation::ellipse(a, b)
    };
    let origin = vec3(&plane["origin_mm"]);
    let u = vec3(&plane["axis_u"]);
    let v = vec3(&plane["axis_v"]);
    points
        .iter()
        .map(|p| [0, 1, 2].map(|k| origin[k] + p[0] * u[k] + p[1] * v[k]))
        .collect()
}

/// A plane measured on its outline: the nearest outline point is an upper
/// bound, and less half the largest point spacing a lower one (1-Lipschitz).
fn outline_reach(plane: &Value, a: f64, b: f64, target: &Value) -> (f64, f64) {
    let points = outline_world(plane, a, b);
    let nearest = points
        .iter()
        .map(|p| distance(*p, target))
        .fold(f64::INFINITY, f64::min);
    let spacing = (0..points.len())
        .map(|i| {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
        })
        .fold(0., f64::max);
    (nearest - spacing / 2., nearest)
}

fn sampled_plane(plane: &Value, a: f64, b: f64) -> bool {
    plane["section"].is_object() && (plane["section"]["kind"] == "outline" || a != b)
}

fn row(
    stay: &Value,
    name: &str,
    id: &str,
    kind: &str,
    target: Option<&Value>,
    basis: &str,
    pose: &str,
) -> Value {
    let Some(target) = target else {
        return json!({"stay_id":name,"target_id":id,"target_kind":kind,"basis":basis,"pose":pose,"status":"unknown","lower_mm":null,"upper_mm":null,"witness_center_mm":null,"sample_max_interval_mm":null});
    };
    let sections = stay["sections"].as_array().unwrap();
    // Each plane bounds its own section (#166): a round one by its radius, a
    // non-round or pressed one (#167) on the points of its outer outline.
    let axes: Vec<_> = sections
        .iter()
        .map(|section| crate::stay_section::semi_axes(stay, section))
        .collect();
    let distances: Vec<_> = sections
        .iter()
        .zip(&axes)
        .map(|(section, (a, b))| distance(vec3(&section["origin_mm"]), target) - a.max(*b))
        .collect();
    let mut lowers = distances.clone();
    let mut uppers: Vec<f64> = distances
        .iter()
        .zip(&axes)
        .map(|(d, (a, b))| d + (a.max(*b) - a.min(*b)))
        .collect();
    let sampled: Vec<bool> = sections
        .iter()
        .zip(&axes)
        .map(|(section, (a, b))| sampled_plane(section, *a, *b))
        .collect();
    let mut best = (0..sections.len())
        .filter(|&i| !sampled[i])
        .map(|i| distances[i])
        .fold(f64::INFINITY, f64::min);
    // An outline point lies within the enclosing sphere and half a point
    // spacing (at most the diameter) of the outline: skip planes that cannot
    // come nearer than the best bound so far.
    let reach = |i: usize| distances[i] - axes[i].0.max(axes[i].1);
    let mut order: Vec<usize> = (0..sections.len()).filter(|&i| sampled[i]).collect();
    order.sort_by(|&i, &j| reach(i).total_cmp(&reach(j)));
    for i in order {
        if reach(i) > best + 1e-8 {
            break;
        }
        let (lower, upper) = outline_reach(&sections[i], axes[i].0, axes[i].1, target);
        lowers[i] = lower;
        uppers[i] = upper;
        best = best.min(lower);
    }
    // Keep the first tied witness on symmetric parts without changing the lower bound.
    let index = lowers.iter().position(|&d| d <= best + 1e-8).unwrap();
    let upper = uppers[index];
    let gap = sections
        .windows(2)
        .map(|w| w[1]["s_mm"].as_f64().unwrap() - w[0]["s_mm"].as_f64().unwrap())
        .fold(0., f64::max);
    let lower = best - gap / 2.;
    let status = if lower > 1e-9 {
        "clear"
    } else if upper < -1e-9 {
        "overlap"
    } else {
        "inconclusive"
    };
    json!({"stay_id":name,"target_id":id,"target_kind":kind,"basis":basis,"pose":pose,"status":status,"lower_mm":lower,"upper_mm":upper,"witness_center_mm":sections[index]["origin_mm"],"sample_max_interval_mm":gap})
}
pub(crate) fn fitted_clearances(geometry: &mut Value, wheels: &Value, drive: &Value) {
    for t in geometry
        .get_mut("extra_tubes")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter(|t| t["fabrication"].is_object())
    {
        let a = vec3(&t["start"]);
        let b = vec3(&t["end"]);
        let length = t["length_mm"].as_f64().unwrap();
        let steps = (length / 5.).ceil() as usize;
        let sections: Vec<_> = (0..=steps)
            .map(|i| {
                let f = i as f64 / steps as f64;
                let point: [f64; 3] = std::array::from_fn(|j| a[j] + f * (b[j] - a[j]));
                json!({"s_mm":f*length,"origin_mm":point})
            })
            .collect();
        let stock = json!({"sections":sections,"diameter_mm":t["diameter_mm"]});
        let id = t["id"].as_str().unwrap();
        let mut checks = vec![];
        for side in ["front", "rear"] {
            let w = &wheels[side];
            let target =
                json!({"kind":"tire","center_mm":w["center_mm"],"profile":w["profiles"]["tire"]});
            checks.push(row(
                &stock,
                id,
                &format!("{side}_tire"),
                "tire",
                Some(&target),
                "Nominal round stock envelope",
                "mounted",
            ));
        }
        for part in drive["primitives"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| {
                p["kind"] == "annulus"
                    || (p["kind"] == "oriented_box"
                        && ["crank_left", "crank_right"].contains(&p["id"].as_str().unwrap_or("")))
            })
        {
            checks.push(row(
                &stock,
                id,
                part["id"].as_str().unwrap(),
                "drivetrain",
                Some(part),
                "Nominal round stock envelope",
                "mounted",
            ));
        }
        t["clearances"] = json!(checks);
    }
}

/// Conservative lower bound from the enclosing tube and an upper witness on the actual outer wall.
pub fn seat_brake(rear: &Value, brakes: Option<&Value>) -> Value {
    stay_brake(rear, brakes, &["seat_drive", "seat_left"])
}

/// Bounds between each listed stay and the modelled rear brake (disc rotor and
/// caliper, or rim caliper): the non-drive chain stay meets the disc too.
pub fn stay_brake(rear: &Value, brakes: Option<&Value>, roles: &[&str]) -> Value {
    let mut result = json!({});
    for &role in roles {
        let stay = &rear["stays"][role];
        let Some(sections) = stay["sections"].as_array() else {
            continue;
        };
        let mut lower = f64::INFINITY;
        let mut upper = f64::INFINITY;
        for target in brakes
            .into_iter()
            .flat_map(|b| b["primitives"].as_array())
            .flatten()
            .filter(|t| t["id"].as_str().is_some_and(|id| id.starts_with("rear_")))
            // Only solids with a distance model; a rim track or a stepped bore
            // primitive is a reference, not a brake body.
            .filter(|t| {
                matches!(
                    t["kind"].as_str(),
                    Some("annulus" | "cylinder" | "oriented_box" | "axial_cylinder")
                )
            })
        {
            let bound = row(
                stay,
                role,
                "rear_brake",
                "brake",
                Some(target),
                "modeled",
                "installed",
            );
            lower = lower.min(bound["lower_mm"].as_f64().unwrap());
            for station in sections {
                let (radial, normal) = crate::stay_section::semi_axes(stay, station);
                let origin = vec3(&station["origin_mm"]);
                if distance(origin, target) - radial.max(normal) >= upper {
                    continue;
                }
                if station["section"]["kind"] == "outline" {
                    // A pressed plane (#167): its actual outer outline.
                    for point in outline_world(station, radial, normal) {
                        upper = upper.min(distance(point, target));
                    }
                    continue;
                }
                let u = vec3(&station["axis_u"]);
                let v = vec3(&station["axis_v"]);
                for i in 0..16 {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 16.).sin_cos();
                    upper = upper.min(distance(
                        [0, 1, 2].map(|k| origin[k] + u[k] * radial * cos + v[k] * normal * sin),
                        target,
                    ));
                }
            }
        }
        if lower.is_finite() {
            result[role] = json!({"lower_mm":lower,"upper_mm":upper});
        }
    }
    result
}

pub(crate) fn seat_tire(stays: &Value, wheel: &Value) -> Value {
    let tire =
        json!({"kind":"tire","center_mm":wheel["center_mm"],"profile":wheel["profiles"]["tire"]});
    let rows = ["seat_left", "seat_drive"].map(|role| {
        row(
            &stays[role],
            role,
            "rear_tire",
            "tire",
            Some(&tire),
            "Nominal seat stay and tire envelopes.",
            "current rear wheel pose",
        )
    });
    json!({"rows":rows})
}

fn crank_sweep(target: &Value) -> Value {
    let center = vec3(&target["center_mm"]);
    let [length, thickness, width] = vec3(&target["dimensions_mm"]);
    // The generic arm starts at the BB axis and extends one arm length.
    // Its farthest corner is half an arm width beyond the centerline.
    json!({"kind":"axial_cylinder","center_mm":[0.,center[1],0.],
        "thickness_mm":thickness,"radius_mm":length.hypot(width/2.)})
}
/// Evaluate the declared nominal tyre of a bare frame as a study envelope.
pub fn nominal_tyre(
    rear: &Value,
    axle: [f64; 3],
    spec: &crate::models::FrameSpec,
) -> Option<Value> {
    let width = spec.rear_tire_width?;
    let wheel =
        crate::assembly::Wheel::assumed(spec.rear_bsd, spec.rear_tire_height, width, spec.rear_old)
            .resolve("rear", axle);
    Some(analyze(rear, Some(&wheel), None))
}

/// Evaluate the nominal rear tyre against the frame's implicit seat stays.
pub fn nominal_proxy_seat_tyre(frame: &Value, spec: &crate::models::FrameSpec) -> Option<Value> {
    let width = spec.rear_tire_width?;
    let axle = crate::interfaces::vector(&frame["points"]["rear_axle"]).ok()?;
    let wheel =
        crate::assembly::Wheel::assumed(spec.rear_bsd, spec.rear_tire_height, width, spec.rear_old)
            .resolve("rear", axle);
    let stays = crate::rear_triangle::proxy_seat_stays(frame).ok()?;
    Some(seat_tire(&stays, &wheel))
}

pub fn analyze(rear: &Value, wheel: Option<&Value>, drive: Option<&Value>) -> Value {
    let stays = &rear["stays"];
    let tire = wheel
        .map(|w| json!({"kind":"tire","center_mm":w["center_mm"],"profile":w["profiles"]["tire"]}));
    let mut rows = Vec::new();
    for name in ["chain_left", "chain_drive", "seat_left", "seat_drive"] {
        rows.push(row(
            &stays[name],
            name,
            "rear_tire",
            "tire",
            tire.as_ref(),
            "Tire revolved study profile; not a measured or dynamic envelope.",
            "current rear wheel pose",
        ));
    }
    if let Some(bridges) = rear["bridges"].as_object() {
        for (name, bridge) in bridges {
            rows.push(row(
                bridge,
                name,
                "rear_tire",
                "tire",
                tire.as_ref(),
                "Tire revolved study profile; not a measured or dynamic envelope.",
                "current rear wheel pose",
            ));
        }
    }
    let primitives = drive.and_then(|d| d["primitives"].as_array());
    let rings: Vec<&Value> = primitives
        .into_iter()
        .flatten()
        .filter(|p| {
            p["kind"] == "annulus"
                && p["id"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("chainring_"))
        })
        .collect();
    let cranks: Vec<&Value> = primitives
        .into_iter()
        .flatten()
        .filter(|p| {
            p["kind"] == "oriented_box"
                && ["crank_left", "crank_right"].contains(&p["id"].as_str().unwrap_or(""))
        })
        .collect();
    let sweeps: Vec<_> = cranks
        .iter()
        .map(|target| {
            (
                format!("{}_sweep", target["id"].as_str().unwrap()),
                crank_sweep(target),
            )
        })
        .collect();
    let sweep_basis = "Complete rotation of the generic crank box about the bottom bracket.";
    for name in ["chain_left", "chain_drive"] {
        if rings.is_empty() {
            rows.push(row(
                &stays[name],
                name,
                "chainrings",
                "chainring_pitch_proxy",
                None,
                "Pitch-circle proxy; actual tooth envelope unknown.",
                "current drivetrain pose",
            ));
        }
        for target in &rings {
            rows.push(row(
                &stays[name],
                name,
                target["id"].as_str().unwrap(),
                "chainring_pitch_proxy",
                Some(target),
                "Pitch-circle proxy; actual tooth envelope unknown.",
                "current drivetrain pose",
            ));
        }
        if cranks.is_empty() {
            rows.push(row(
                &stays[name],
                name,
                "cranks",
                "crank_proxy",
                None,
                "Generic box, not a certified crank profile.",
                "current crank phase only",
            ));
        }
        for target in &cranks {
            rows.push(row(
                &stays[name],
                name,
                target["id"].as_str().unwrap(),
                "crank_proxy",
                Some(target),
                "Generic box, not a certified crank profile.",
                "current crank phase only",
            ));
        }
        if sweeps.is_empty() {
            rows.push(row(
                &stays[name],
                name,
                "cranks_sweep",
                "crank_sweep",
                None,
                sweep_basis,
                "full crank revolution",
            ));
        }
        for (id, target) in &sweeps {
            rows.push(row(
                &stays[name],
                name,
                id,
                "crank_sweep",
                Some(target),
                sweep_basis,
                "full crank revolution",
            ));
        }
    }
    if let Some(envelopes) = drive.and_then(|d| d["sprocket_outer_envelopes"].as_array()) {
        for target in envelopes {
            let id = target["id"].as_str().unwrap();
            let names: &[&str] = if id.starts_with("chainring_") {
                &["chain_left", "chain_drive"]
            } else {
                &["chain_left", "chain_drive", "seat_left", "seat_drive"]
            };
            for &name in names {
                rows.push(row(
                    &stays[name],
                    name,
                    id,
                    "sprocket_outer_envelope",
                    Some(target),
                    "Declared outside diameter and axial thickness; full rotational envelope.",
                    "current sprocket axis and chainline",
                ));
            }
        }
    }
    if let Some(sweeps) = drive.and_then(|d| d["chainring_bolt_sweeps"].as_array()) {
        for target in sweeps {
            for name in ["chain_left", "chain_drive"] {
                rows.push(row(
                    &stays[name],
                    name,
                    target["id"].as_str().unwrap(),
                    "chainring_bolt_sweep",
                    Some(target),
                    "Annular sweep of the declared cylindrical heads on the inboard chainring face.",
                    "full crank revolution",
                ));
            }
        }
    }
    json!({"metric":"stay_centerline_to_modeled_solid_minus_stay_radius","method":"Sampled centerline; interval bounds use 1-Lipschitz distance and half the maximum arc-length gap.","limitations":"A clear result applies only to these study solids; overlap is between conservative envelopes, not proof of wall collision. Rotation checks cover the modeled crank arms and declared bolt heads. Tooth shape and other motion are not evaluated.","rows":rows})
}

/// Points on the kickstand plate's six faces at most 2 mm apart, and half the
/// largest grid diagonal: every face point lies that close to a sample.
fn plate_samples(plate: &Value) -> Option<(Vec<[f64; 3]>, f64)> {
    let corners = crate::kickstand_plate::corners(plate)?;
    let origin = corners[0];
    // Edges from corner 0 along the plate's x, y and normal.
    let edges = [1, 2, 4].map(|i| [0, 1, 2].map(|k| corners[i][k] - origin[k]));
    let length = |e: [f64; 3]| e[0].hypot(e[1]).hypot(e[2]);
    let steps = edges.map(|e| (length(e) / 2.).ceil().max(1.) as usize);
    let mut points = Vec::new();
    let mut reach: f64 = 0.;
    for fixed in 0..3 {
        let (a, b) = ((fixed + 1) % 3, (fixed + 2) % 3);
        reach = reach.max(
            (length(edges[a]) / steps[a] as f64).hypot(length(edges[b]) / steps[b] as f64) / 2.,
        );
        for side in [0., 1.] {
            for i in 0..=steps[a] {
                for j in 0..=steps[b] {
                    let (u, v) = (i as f64 / steps[a] as f64, j as f64 / steps[b] as f64);
                    points.push([0, 1, 2].map(|k| {
                        origin[k] + side * edges[fixed][k] + u * edges[a][k] + v * edges[b][k]
                    }));
                }
            }
        }
    }
    Some((points, reach))
}

/// One kickstand plate row: the sampled plate surface against one solid.
/// A sample inside the solid proves overlap; the lower bound subtracts the
/// sample reach (1-Lipschitz distance).
fn plate_row(plate: &Value, id: &str, kind: &str, target: Option<&Value>, basis: &str) -> Value {
    let unevaluated = || json!({"part_id":"kickstand_plate","target_id":id,"target_kind":kind,"basis":basis,"status":"unevaluated","lower_mm":null,"upper_mm":null,"witness_mm":null});
    let (Some(target), Some((points, reach))) = (target, plate_samples(plate)) else {
        return unevaluated();
    };
    let (witness, upper) = points
        .iter()
        .map(|p| (p, distance(*p, target)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let lower = upper - reach;
    let status = if lower > 1e-9 {
        "clear"
    } else if upper < -1e-9 {
        "overlap"
    } else {
        "inconclusive"
    };
    json!({"part_id":"kickstand_plate","target_id":id,"target_kind":kind,"basis":basis,"status":status,"lower_mm":lower,"upper_mm":upper,"witness_mm":witness})
}

/// Clearance of the kickstand plate (#246) to the rear tyre, the chainrings
/// and the rear disc rotor, from fitted component data. A missing wheel,
/// chainring or rotor leaves its row unevaluated.
pub fn kickstand(
    plate: &Value,
    wheel: Option<&Value>,
    drive: Option<&Value>,
    brakes: Option<&Value>,
) -> Value {
    let tire = wheel
        .map(|w| json!({"kind":"tire","center_mm":w["center_mm"],"profile":w["profiles"]["tire"]}));
    let mut rows = vec![plate_row(
        plate,
        "rear_tire",
        "tire",
        tire.as_ref(),
        "Tire revolved study profile at the mounted wheel.",
    )];
    let rings: Vec<&Value> = drive
        .into_iter()
        .flat_map(|d| {
            let primitives = d["primitives"].as_array().into_iter().flatten();
            primitives.chain(
                d["sprocket_outer_envelopes"]
                    .as_array()
                    .into_iter()
                    .flatten(),
            )
        })
        .filter(|p| {
            (p["kind"] == "annulus" || p["kind"] == "axial_cylinder")
                && p["id"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("chainring_"))
        })
        .collect();
    let ring_basis = "Fitted chainring annulus: pitch-circle proxy or declared outer envelope.";
    if rings.is_empty() {
        rows.push(plate_row(
            plate,
            "chainrings",
            "chainring",
            None,
            ring_basis,
        ));
    }
    for ring in rings {
        rows.push(plate_row(
            plate,
            ring["id"].as_str().unwrap(),
            "chainring",
            Some(ring),
            ring_basis,
        ));
    }
    let rotor = brakes
        .and_then(|b| b["primitives"].as_array())
        .into_iter()
        .flatten()
        .find(|p| p["id"] == "rear_rotor" && p["kind"] == "annulus");
    rows.push(plate_row(
        plate,
        "rear_rotor",
        "disc_rotor",
        rotor,
        "Fitted rear disc rotor annulus.",
    ));
    json!({"method":"Plate surface sampled at most 2 mm apart; lower bound less half the largest sample spacing.",
        "limitations":"Study solids only: the plate box without its holes against the fitted tyre, chainring and rotor envelopes. Unevaluated rows lack that component's geometry.",
        "rows":rows})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_distance_witnesses() {
        let tire =
            json!({"kind":"tire","center_mm":[0,0,0],"profile":[[-2,10],[-2,12],[2,12],[2,10]]});
        assert!((distance([15., 0., 0.], &tire) - 3.).abs() < 1e-12);
        assert!((distance([11., 0., 0.], &tire) + 1.).abs() < 1e-12);
        let ring = json!({"kind":"annulus","center_mm":[0,0,0],"inner_radius_mm":5,"outer_radius_mm":10,"thickness_mm":2});
        assert!((distance([0., 0., 0.], &ring) - 5.).abs() < 1e-12);
        assert!((distance([7., 0., 0.], &ring) + 1.).abs() < 1e-12);
        let crank = json!({"kind":"oriented_box","center_mm":[0,0,0],"x_axis":[1,0,0],"y_axis":[0,1,0],"z_axis":[0,0,1],"dimensions_mm":[4,4,4]});
        assert!((distance([4., 5., 0.], &crank) - 13_f64.sqrt()).abs() < 1e-12);
    }
}
