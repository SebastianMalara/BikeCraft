use super::{box_prism, compact, dot, n, sub, wheel_clearance, within, RackDeck};
use crate::{
    interfaces::{add, scale, vector, Vector},
    steering::{prism_clearance, status, Prism},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::TAU;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Pannier {
    length_mm: f64,
    width_mm: f64,
    height_mm: f64,
    offset_mm: f64,
    drop_mm: f64,
    rail_gap_mm: f64,
}

impl Default for Pannier {
    fn default() -> Self {
        Self {
            length_mm: 260.,
            width_mm: 110.,
            height_mm: 300.,
            offset_mm: -15.,
            drop_mm: 25.,
            rail_gap_mm: 12.,
        }
    }
}

impl Pannier {
    pub(super) fn validate(&self) -> CoreResult<()> {
        if !within(&[
            (self.length_mm, 80., 450.),
            (self.width_mm, 35., 250.),
            (self.height_mm, 80., 450.),
            (self.offset_mm, -280., 240.),
            (self.drop_mm, -100., 200.),
            (self.rail_gap_mm, -30., 120.),
        ]) {
            return Err(CoreError::validation("Invalid pannier dimensions."));
        }
        Ok(())
    }

    pub(super) fn resolve(&self, side: &str, resolved: &Value, load: &Value) -> CoreResult<Value> {
        let deck = RackDeck::parse(&resolved["rack"])?;
        let [x, y, z] = deck.axes;
        let [_, width, thickness] = deck.dimensions;
        let sign = if side == "left" { 1. } else { -1. };
        let inner = width / 2. + self.rail_gap_mm;
        let top = add(
            add(
                add(deck.center, scale(x, self.offset_mm)),
                scale(y, sign * (inner + self.width_mm / 2.)),
            ),
            scale(z, thickness / 2. - self.drop_mm),
        );
        let (body, prism) = box_prism(
            &format!("pannier_{side}"),
            sub(top, scale(z, self.height_mm)),
            deck.axes,
            [self.length_mm, self.width_mm, self.height_mm],
        );
        let mut clearance =
            wheel_clearance(&prism, &resolved["wheels"]["rear"], &resolved["fenders"])?;
        if !load.is_null() {
            let target = &load["primitives"][0];
            let center = vector(&target["center_mm"])?;
            let axes = [
                vector(&target["x_axis"])?,
                vector(&target["y_axis"])?,
                vector(&target["z_axis"])?,
            ];
            let dimensions = vector(&target["dimensions_mm"])?;
            clearance["rack_load"] = compact(
                prism_clearance(&prism, |p| box_distance(p, center, axes, dimensions), 0.5),
                "oriented_box",
            );
        }
        let shoe_sweep = shoe_sweep(&resolved["drivetrain"], side, &body)?;
        Ok(
            json!({"side":side,"mount_basis":"platform_edge","inner_y_mm":deck.center[1]+sign*inner,
            "clearance":clearance,"shoe_sweep":shoe_sweep,"primitives":[body]}),
        )
    }
}

fn box_distance(point: Vector, center: Vector, axes: [Vector; 3], dimensions: Vector) -> f64 {
    let delta = sub(point, center);
    let d = [0, 1, 2].map(|i| dot(delta, axes[i]).abs() - dimensions[i] / 2.);
    let outside = d.map(|v| v.max(0.));
    outside[0].hypot(outside[1]).hypot(outside[2]) + d[0].max(d[1]).max(d[2]).min(0.)
}

fn shoe_sweep(drivetrain: &Value, side: &str, body: &Value) -> CoreResult<Value> {
    let id = format!("shoe_{side}");
    let Some(shoe) = drivetrain["primitives"]
        .as_array()
        .and_then(|primitives| primitives.iter().find(|part| part["id"] == id))
    else {
        return Ok(json!({"status":"not_evaluated","basis":"missing_shoe"}));
    };
    let mut shoe = Prism::parse(shoe)?;
    let [mount_x, _, mount_z] = vector(&drivetrain["datums"][format!("pedal_mount_{side}")])?;
    let origin = sub(shoe.origin, [mount_x, 0., mount_z]);
    let radius = n(&drivetrain["parameters"]["crank_length_mm"])?;
    let sign = if side == "left" { -1. } else { 1. };
    let axes = [
        vector(&body["x_axis"])?,
        vector(&body["y_axis"])?,
        vector(&body["z_axis"])?,
    ];
    let center = vector(&body["center_mm"])?;
    let dimensions = vector(&body["dimensions_mm"])?;
    let mut at = |index: u32, count: u32| {
        let angle = TAU * f64::from(index) / f64::from(count);
        let (sin, cos) = angle.sin_cos();
        shoe.origin = add(origin, [sign * radius * cos, 0., sign * radius * sin]);
        let report = prism_clearance(
            &shoe,
            |point| box_distance(point, center, axes, dimensions),
            1.5,
        );
        Ok([n(&report["lower_mm"])?, n(&report["upper_mm"])?])
    };

    let mut count = 24;
    let mut samples = (0..count)
        .map(|index| at(index, count))
        .collect::<CoreResult<Vec<_>>>()?;
    loop {
        // The shoe translates with the crank. Arc travel bounds any change
        // of its clearance between adjacent poses, including the wraparound.
        let travel = radius * TAU / f64::from(count);
        let lower = samples
            .iter()
            .zip(samples.iter().cycle().skip(1))
            .map(|(a, b)| {
                (a[0] - travel)
                    .max(b[0] - travel)
                    .max((a[0] + b[0] - travel) / 2.)
            })
            .fold(f64::INFINITY, f64::min);
        let (index, best) = samples
            .iter()
            .enumerate()
            .min_by_key(|(_, sample)| (sample[1] * 1e8).round() as i64)
            .unwrap();
        let upper = best[1];
        let state = status(lower, upper);
        if state != "indeterminate" || count >= 96 {
            return Ok(
                json!({"status":state,"basis":"fixed_shoe_full_crank","lower_mm":lower,
                "upper_mm":upper,"sample_count":count,"witness_angle_deg":360.*index as f64/f64::from(count)}),
            );
        }
        let mut refined = Vec::with_capacity(samples.len() * 2);
        count *= 2;
        for (index, sample) in samples.into_iter().enumerate() {
            refined.push(sample);
            refined.push(at(2 * index as u32 + 1, count)?);
        }
        samples = refined;
    }
}
