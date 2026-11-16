//! Exact upright ground support over a complete crank revolution.
//! Crank boxes rotate about BB; pedal boxes also rotate freely about their spindles.
use crate::{assembly, interfaces::vector, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

fn number(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| CoreError::geometry("Missing resolved crank sweep dimension"))
}
fn phase(degrees: f64) -> f64 {
    (degrees + 180.).rem_euclid(360.) - 180.
}

pub(crate) fn check(document: &Value, minimum: f64, resources: &Resources) -> CoreResult<Value> {
    let mounted = document.get("drivetrain").is_some_and(|v| !v.is_null());
    let temporary = assembly::add_drivetrain(document, &json!({}), resources)?;
    analyze(&assembly::solve(&temporary, resources)?, minimum, mounted)
}

fn analyze(solved: &Value, minimum: f64, mounted: bool) -> CoreResult<Value> {
    let height = number(&solved["ground"]["bb_height_mm"])?;
    let pitch = number(&solved["ground"]["pitch_deg"])?;
    let (sin, cos) = pitch.to_radians().sin_cos();
    let drivetrain = &solved["drivetrain"];
    let current_phase = number(&drivetrain["parameters"]["crank_phase_deg"])?;
    let down = -std::f64::consts::FRAC_PI_2 - pitch.to_radians();
    let mut parts = Vec::new();
    let mut spindle = f64::INFINITY;
    let mut levelled_pedal = f64::INFINITY;
    for part in drivetrain["primitives"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Missing crank primitives"))?
    {
        let id = part["id"].as_str().unwrap_or("");
        if !["crank_left", "crank_right", "pedal_left", "pedal_right"].contains(&id) {
            continue;
        }
        let center = vector(&part["center_mm"])?;
        let axes = [
            vector(&part["x_axis"])?,
            vector(&part["y_axis"])?,
            vector(&part["z_axis"])?,
        ];
        let dimensions = vector(&part["dimensions_mm"])?;
        let mut clearance = f64::INFINITY;
        let mut witness = 0.;
        let mut pedal_rotation = None;
        if id.starts_with("crank_") {
            // Linear ground support is minimized at a box vertex; each vertex
            // follows a circle. Its continuous minimum is BB height - radius.
            for corner in 0..8 {
                let v: [f64; 3] = std::array::from_fn(|i| {
                    center[i]
                        + (0..3)
                            .map(|j| {
                                let sign = if corner & (1 << j) == 0 { -1. } else { 1. };
                                sign * axes[j][i] * dimensions[j] / 2.
                            })
                            .sum::<f64>()
                });
                let gap = height - v[0].hypot(v[2]);
                if gap < clearance {
                    clearance = gap;
                    witness = phase(current_phase + (down - v[2].atan2(v[0])).to_degrees());
                }
            }
        } else {
            // Centre motion and pedal-bearing rotation are independent. The
            // complete two-angle minimum is the sum of their circular supports.
            let radius = center[0].hypot(center[2]);
            let level_depth: f64 = (0..3)
                .map(|j| (sin * axes[j][0] + cos * axes[j][2]).abs() * dimensions[j] / 2.)
                .sum();
            levelled_pedal = levelled_pedal.min(height - radius - level_depth);
            let mut body_radius = 0.;
            for corner in 0..8 {
                let offset: [f64; 3] = std::array::from_fn(|i| {
                    (0..3)
                        .map(|j| {
                            let sign = if corner & (1 << j) == 0 { -1. } else { 1. };
                            sign * axes[j][i] * dimensions[j] / 2.
                        })
                        .sum()
                });
                let r = offset[0].hypot(offset[2]);
                if r > body_radius {
                    body_radius = r;
                    pedal_rotation = Some(phase((down - offset[2].atan2(offset[0])).to_degrees()));
                }
            }
            clearance = height - radius - body_radius;
            spindle = spindle.min(height - radius);
            witness = phase(current_phase + (down - center[2].atan2(center[0])).to_degrees());
        }
        parts.push(json!({"id":id,"min_clearance_mm":clearance,"witness_crank_phase_deg":witness,"witness_pedal_rotation_deg":pedal_rotation}));
    }
    if parts.len() != 4 {
        return Err(CoreError::geometry("Missing crank or pedal body"));
    }
    let lower = |prefix: &str| {
        parts
            .iter()
            .filter(|p| p["id"].as_str().unwrap().starts_with(prefix))
            .map(|p| p["min_clearance_mm"].as_f64().unwrap())
            .fold(f64::INFINITY, f64::min)
    };
    let crank = lower("crank_");
    let pedal = lower("pedal_");
    let gap = crank.min(pedal);
    Ok(
        json!({"method":"analytic_full_revolution", "phase_range_deg":[0,360], "pedal_rotation_range_deg":[0,360], "lean_deg":0,
        "drivetrain_basis":if mounted {"mounted"} else {"assumed_default"},
        "bb_height_mm":height,"pitch_deg":pitch,"crank_length_mm":drivetrain["parameters"]["crank_length_mm"],
        "pedal_dimensions_mm":[drivetrain["parameters"]["pedal_length_mm"],drivetrain["parameters"]["pedal_width_mm"],drivetrain["parameters"]["pedal_thickness_mm"]],
        "spindle_min_clearance_mm":spindle,"crank_min_clearance_mm":crank,"pedal_min_clearance_mm":pedal,"levelled_pedal_min_clearance_mm":levelled_pedal,
        "min_clearance_mm":gap,"required_clearance_mm":minimum,"passes_minimum":gap > 0. && gap >= minimum,
        "state":if gap <= 0. {"overlap"} else if gap < minimum {"tight"} else {"clear"},"parts":parts,
        "limits":["Upright level ground; no lean, suspension motion or loaded tyre deformation.",
                  "Generic crank and pedal boxes, with independent full pedal rotation about the spindle; no shoe or rider geometry."]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bad_small_wheel_geometry_cannot_be_offered_as_a_default() {
        let data: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&data).unwrap();
        let mut old = crate::projects::new("blank", None, &resources).unwrap();
        for bsd in [406, 451] {
            old["geometry"]["front_bsd"] = json!(bsd);
            old["geometry"]["rear_bsd"] = json!(bsd);
            assert!(crate::projects::check_minivelo_default(&old, &resources).is_err());
        }
    }
}
