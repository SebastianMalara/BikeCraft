//! Finite cylindrical cope of a bridge swept along a circular arc.
use super::{bridge_target, decode_point, Point, Target, EPS, STEPS};
use crate::{
    geometry::{add, cross, dot, scale, sub, unit},
    CoreError, CoreResult,
};
use serde_json::{json, Value};
use std::f64::consts::TAU;

struct ArcStock {
    origin: Point,
    radial: Point,
    tangent: Point,
    normal: Point,
    radius: f64,
    length: f64,
    semiaxes: [f64; 2],
    wall: f64,
}

impl ArcStock {
    fn offset(&self, station: f64, u: f64, v: f64) -> Point {
        let angle = station / self.radius;
        let radius = self.radius + u;
        // cos(angle) - 1 loses the radial change on a very shallow bend.
        let radial_change = u - 2. * radius * (angle / 2.).sin().powi(2);
        add(
            add(
                scale(self.radial, radial_change),
                scale(self.tangent, radius * angle.sin()),
            ),
            scale(self.normal, v),
        )
    }

    fn section_point(&self, angle: f64, inset: f64) -> (f64, f64) {
        let (sin, cos) = angle.sin_cos();
        (
            (self.semiaxes[0] - inset) * cos,
            (self.semiaxes[1] - inset) * sin,
        )
    }

    fn contact_limit(&self, target: &Target) -> CoreResult<f64> {
        let max_radius = self.semiaxes[0].max(self.semiaxes[1]);
        let project = |p| sub(p, scale(target.axis, dot(target.axis, p)));
        let projected_tangent = project(self.tangent);
        let direction = unit(projected_tangent).map_err(|_| unproven())?;
        let travel = |s| dot(self.offset(s, 0., 0.), direction);
        let margin = target.radius + max_radius + 1e-5;
        if max_radius >= target.radius - EPS || travel(self.length) <= margin {
            return Err(unproven());
        }

        // A sinusoid over a bridge arc of less than π starts with positive
        // slope and has at most one stationary point, which is a maximum.
        // Once the projection passes the margin it remains above it.
        let limit = bisect_exit(self.length, |s| travel(s) > margin);
        let cap_station = dot(sub(self.origin, target.origin), target.axis);
        if cap_station.min(target.length - cap_station) <= limit + max_radius {
            return Err(CoreError::geometry(
                "Curved bridge miter may reach a mating stay segment end",
            ));
        }

        // Prove strict convexity of the squared radial distance for every
        // generator. The largest projection of its unit tangent onto the
        // target axis can occur at the endpoints or at the sinusoid extremum.
        let at_start = dot(self.tangent, target.axis);
        let slope = -dot(self.radial, target.axis);
        let end_angle = limit / self.radius;
        let (sin, cos) = end_angle.sin_cos();
        let mut max_axial = at_start.abs().max((at_start * cos + slope * sin).abs());
        let extreme = slope.atan2(at_start).rem_euclid(std::f64::consts::PI);
        if extreme <= end_angle {
            max_axial = at_start.hypot(slope);
        }
        let min_speed = 1. - max_radius / self.radius;
        let acceleration = (self.radius + max_radius) / self.radius.powi(2);
        if min_speed.powi(2) * (1. - max_axial.powi(2))
            <= (limit + max_radius + 1e-6) * acceleration
        {
            return Err(unproven());
        }
        Ok(limit)
    }

    fn cut_station(&self, target: &Target, limit: f64, u: f64, v: f64) -> f64 {
        bisect_exit(limit, |s| {
            let q = add(sub(self.origin, target.origin), self.offset(s, u, v));
            let radial = sub(q, scale(target.axis, dot(q, target.axis)));
            dot(radial, radial) > target.radius.powi(2)
        })
    }

    fn volume(&self, target: &Target, limit: f64, angles: u32, layers: u32) -> f64 {
        let step = TAU / f64::from(angles);
        let mut volume = 0.;
        for i in 0..angles {
            let angle = (f64::from(i) + 0.5) * step;
            let (sin, cos) = angle.sin_cos();
            for j in 0..=layers {
                let inset = self.wall * f64::from(j) / f64::from(layers);
                let (u, v) = self.section_point(angle, inset);
                let jacobian = (self.semiaxes[0] - inset) * sin.powi(2)
                    + (self.semiaxes[1] - inset) * cos.powi(2);
                let weight = match j {
                    0 => 1.,
                    j if j == layers => 1.,
                    j if j % 2 == 1 => 4.,
                    _ => 2.,
                };
                volume += weight
                    * jacobian
                    * (1. + u / self.radius)
                    * self.cut_station(target, limit, u, v);
            }
        }
        volume * step * self.wall / (3. * f64::from(layers))
    }
}

fn unproven() -> CoreError {
    CoreError::geometry("Curved bridge miter cannot prove one continuous cut at this attachment")
}

fn bisect_exit(mut hi: f64, outside: impl Fn(f64) -> bool) -> f64 {
    let mut lo = 0.;
    for _ in 0..36 {
        let mid = (lo + hi) / 2.;
        if outside(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

pub(super) fn study(
    frame: &Value,
    bridge: &Value,
    role: &str,
    joint: &str,
    at_end: bool,
    measure_volume: bool,
) -> CoreResult<Value> {
    let segment = &bridge["segments"][0];
    let origin = decode_point(&bridge[if at_end { "end_mm" } else { "start_mm" }]);
    let center = decode_point(&segment["center_mm"]);
    let radial = unit(sub(origin, center))?;
    let normal = decode_point(&segment["normal"]);
    let tangent = scale(cross(normal, radial), if at_end { -1. } else { 1. });
    let diameter = bridge["diameter_mm"].as_f64().unwrap();
    let normal_diameter = bridge["normal_diameter_mm"].as_f64().unwrap_or(diameter);
    let stock = ArcStock {
        origin,
        radial,
        tangent,
        normal,
        radius: segment["radius_mm"].as_f64().unwrap(),
        length: bridge["length_mm"].as_f64().unwrap(),
        semiaxes: [diameter / 2., normal_diameter / 2.],
        wall: bridge["wall_mm"].as_f64().unwrap(),
    };
    let (family, _) = role.split_once('_').unwrap();
    let side = if at_end { "left" } else { "drive" };
    let host = format!("{family}_{side}");
    let (start, end, diameters, index) = bridge_target(frame, &host, origin)?;
    let target = Target::new(start, end, diameters)?;
    let limit = stock.contact_limit(&target)?;
    let mut ranges = [[f64::INFINITY, 0.0_f64]; 2];
    let mut samples = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let angle = TAU * i as f64 / STEPS as f64;
        let [outer, inner] = std::array::from_fn(|skin| {
            let (u, v) = stock.section_point(angle, skin as f64 * stock.wall);
            let station = stock.cut_station(&target, limit, u, v);
            ranges[skin][0] = ranges[skin][0].min(station);
            ranges[skin][1] = ranges[skin][1].max(station);
            json!({
                "axial_mm":station, "point_mm":add(origin, stock.offset(station, u, v)),
                "on_target_end":false, "entry_mm":0.
            })
        });
        samples
            .push(json!({"section_parameter_deg":angle.to_degrees(),"outer":outer,"inner":inner}));
    }

    let mut result = json!({
        "joint":joint, "status":"lateral_contact", "sample_step_deg":360. / STEPS as f64,
        "source":{
            "role":role, "stock_code":"DECLARED", "stock_source":"declared rear bridge",
            "origin_mm":origin, "inward_axis":tangent, "path_kind":"arc",
            "bend_radius_mm":stock.radius, "developed_length_mm":stock.length,
            "study_scope":if at_end { "bridge_end" } else { "bridge_start" }
        },
        "target":{
            "start_mm":start, "end_mm":end, "outside_diameters_mm":diameters,
            "diameter_basis":"project", "mating_stay_role":host, "mating_segment_index":index
        },
        "outer_depth_range_mm":ranges[0], "inner_depth_range_mm":ranges[1],
        "template_svg":null, "template_export":null, "samples":samples,
        "limitations":[
            "Depths are measured along the arc centerline from the selected end.",
            "3D cut study only. A curved stock surface has no flat 1:1 development.",
            "No weld allowances or structural assessment."
        ]
    });
    if measure_volume {
        let coarse = stock.volume(&target, limit, 360, 4);
        let volume = stock.volume(&target, limit, 1440, 8);
        let interval = if at_end {
            [stock.length - limit, stock.length]
        } else {
            [0., limit]
        };
        result["solid_overlap"] = json!({
            "volume_mm3":volume, "refinement_delta_mm3":(volume-coarse).abs(),
            "source_axis_interval_mm":interval
        });
    }
    Ok(result)
}
