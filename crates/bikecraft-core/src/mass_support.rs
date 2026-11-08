//! Conservative ground-tangent bounds from axle coordinates and tire radii.
use super::{number, product, valid_text};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

type Interval = [f64; 2];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Uncertainty {
    front_axle_xz_mm: [f64; 2],
    rear_axle_xz_mm: [f64; 2],
    front_radius_mm: f64,
    rear_radius_mm: f64,
    source: String,
}

pub(super) fn coerce(value: &mut Value) -> CoreResult<()> {
    if let Some(map) = value.as_object_mut() {
        for key in ["front_axle_xz_mm", "rear_axle_xz_mm"] {
            if let Some(Value::Array(values)) = map.get_mut(key) {
                for value in values {
                    number(value)?;
                }
            }
        }
        for key in ["front_radius_mm", "rear_radius_mm"] {
            if let Some(value) = map.get_mut(key) {
                number(value)?;
            }
        }
    }
    Ok(())
}

impl Uncertainty {
    pub(super) fn validate(&self) -> CoreResult<()> {
        if !valid_text(&self.source, 500)
            || self
                .front_axle_xz_mm
                .into_iter()
                .chain(self.rear_axle_xz_mm)
                .chain([self.front_radius_mm, self.rear_radius_mm])
                .any(|value| !(0. ..=500.).contains(&value))
        {
            return Err(CoreError::validation(
                "Invalid ground support uncertainty or source",
            ));
        }
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        geometry: &Value,
        radii: [f64; 2],
    ) -> Result<Bounds, &'static str> {
        let around = |value: f64, tolerance| [value - tolerance, value + tolerance];
        let axle = |key: &str, [ux, uz]: [f64; 2]| {
            let point = &geometry["points"][key];
            Some([
                around(point[0].as_f64()?, ux),
                around(point[2].as_f64()?, uz),
            ])
        };
        let front = axle("front_axle", self.front_axle_xz_mm).ok_or("missing_axles")?;
        let rear = axle("rear_axle", self.rear_axle_xz_mm).ok_or("missing_axles")?;
        let rf = around(radii[0], self.front_radius_mm);
        let rr = around(radii[1], self.rear_radius_mm);
        if rf[0] <= 0. || rr[0] <= 0. {
            return Err("possible_nonpositive_radius");
        }
        let dx = subtract(front[0], rear[0]);
        let dz = subtract(front[1], rear[1]);
        if dx[0] <= 0. {
            return Err("possible_reversed_axles");
        }
        let delta = subtract(rf, rr);
        let distance_squared = add(square(dx), square(dz));
        let tangent_squared = subtract(distance_squared, square(delta));
        if tangent_squared[0] <= 1e-12 {
            return Err("possible_invalid_tangent");
        }
        let wheelbase = tangent_squared.map(f64::sqrt);
        let inverse_distance = reciprocal(distance_squared);
        // cos(theta) = (w*dx + delta*dz)/L²
        // sin(theta) = (delta*dx - w*dz)/L²
        // where L is the axle distance and w is the common tangent length.
        let cos = product(
            add(product(wheelbase, dx), product(delta, dz)),
            inverse_distance,
        );
        let sin = product(
            subtract(product(delta, dx), product(wheelbase, dz)),
            inverse_distance,
        );
        Ok(Bounds {
            rear,
            wheelbase,
            cos: [cos[0].max(-1.), cos[1].min(1.)],
            sin: [sin[0].max(-1.), sin[1].min(1.)],
        })
    }
}

pub(super) struct Bounds {
    rear: [Interval; 2],
    pub(super) wheelbase: Interval,
    cos: Interval,
    sin: Interval,
}

impl Bounds {
    pub(super) fn fraction(&self, center: [Interval; 3]) -> Interval {
        let x = subtract(center[0], self.rear[0]);
        let z = subtract(center[2], self.rear[1]);
        let moment_arm = subtract(product(x, self.cos), product(z, self.sin));
        product(moment_arm, reciprocal(self.wheelbase))
    }
}

fn add(a: Interval, b: Interval) -> Interval {
    [a[0] + b[0], a[1] + b[1]]
}

fn subtract(a: Interval, b: Interval) -> Interval {
    [a[0] - b[1], a[1] - b[0]]
}

fn square([lo, hi]: Interval) -> Interval {
    let low = if lo <= 0. && hi >= 0. {
        0.
    } else {
        (lo * lo).min(hi * hi)
    };
    [low, (lo * lo).max(hi * hi)]
}

fn reciprocal([lo, hi]: Interval) -> Interval {
    [1. / hi, 1. / lo]
}
