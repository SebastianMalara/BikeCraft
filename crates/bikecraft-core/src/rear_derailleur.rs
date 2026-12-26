//! Generic rear derailleur pose and projected tangent chain route.
use crate::{interfaces::Vector, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct RearDerailleur {
    pitch_gap_mm: f64,
    guide_angle_deg: f64,
    cage_length_mm: f64,
    cage_angle_deg: f64,
    guide_teeth: u32,
    tension_teeth: u32,
}

impl Default for RearDerailleur {
    fn default() -> Self {
        Self {
            pitch_gap_mm: 8.,
            guide_angle_deg: 20.,
            cage_length_mm: 75.,
            cage_angle_deg: 35.,
            guide_teeth: 11,
            tension_teeth: 11,
        }
    }
}

impl RearDerailleur {
    pub(super) fn validate(&self) -> CoreResult<()> {
        for (field, value, min, max) in [
            ("pitch_gap_mm", self.pitch_gap_mm, 0., 80.),
            ("guide_angle_deg", self.guide_angle_deg, -60., 80.),
            ("cage_length_mm", self.cage_length_mm, 25., 200.),
            ("cage_angle_deg", self.cage_angle_deg, -75., 85.),
            ("guide_teeth", f64::from(self.guide_teeth), 8., 30.),
            ("tension_teeth", f64::from(self.tension_teeth), 8., 30.),
        ] {
            if !(min..=max).contains(&value) {
                let error = CoreError::validation("Rear derailleur dimensions are out of bounds")
                    .range(field, min, max, true);
                return Err(match field {
                    "guide_teeth" | "tension_teeth" => error.count(),
                    "guide_angle_deg" | "cage_angle_deg" => error.unit("deg"),
                    _ => error,
                });
            }
        }
        Ok(())
    }
}

/// The signed pitch radii pick the external or internal tangent and its direction.
fn span(a: Vector, ra: f64, b: Vector, rb: f64) -> [Vector; 2] {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let distance = dx.hypot(dz);
    let fraction = (ra - rb) / distance;
    let normal = (1. - fraction * fraction).sqrt();
    let nx = (fraction * dx + normal * dz) / distance;
    let nz = (fraction * dz - normal * dx) / distance;
    [
        [a[0] + ra * nx, a[1], a[2] + ra * nz],
        [b[0] + rb * nx, b[1], b[2] + rb * nz],
    ]
}

fn span_hits_circle([a, b]: [Vector; 2], center: Vector, radius: f64) -> bool {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let (x, z) = (center[0] - a[0], center[2] - a[2]);
    let fraction = ((x * dx + z * dz) / (dx * dx + dz * dz)).clamp(0., 1.);
    (x - fraction * dx).hypot(z - fraction * dz) <= radius + 1e-8
}

fn chain_route(centers: [Vector; 4], radii: [f64; 4]) -> Value {
    loop_route(&centers, &radii, &[1., 1., -1., 1.])
}

/// The closed loop of a chain or belt on two sprockets (no derailleur): the two
/// outer tangents and the wraps, as the drawing shows it.
pub(super) fn pair_route(ring: Vector, ring_radius: f64, cog: Vector, cog_radius: f64) -> Value {
    loop_route(&[ring, cog], &[ring_radius, cog_radius], &[1., 1.])
}

/// A closed route around `centers` (pitch `radii`), wrapping each sprocket on
/// the side `winding` gives (1 outside, -1 inside), in the side projection.
fn loop_route(centers: &[Vector], radii: &[f64], winding: &[f64]) -> Value {
    let n = centers.len();
    for (i, a) in centers.iter().enumerate() {
        for (j, b) in centers.iter().enumerate().skip(i + 1) {
            if (a[0] - b[0]).hypot(a[2] - b[2]) <= radii[i] + radii[j] + 1e-8 {
                return json!({"status":"overlapping_pitch_circles","length_mm":null,"points_mm":[]});
            }
        }
    }
    let spans: Vec<[Vector; 2]> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            span(
                centers[i],
                radii[i] * winding[i],
                centers[j],
                radii[j] * winding[j],
            )
        })
        .collect();
    for (i, &segment) in spans.iter().enumerate() {
        if centers.iter().enumerate().any(|(j, &center)| {
            j != i && j != (i + 1) % n && span_hits_circle(segment, center, radii[j])
        }) {
            return json!({"status":"obstructed_projection","length_mm":null,"points_mm":[]});
        }
    }
    let mut length: f64 = spans
        .iter()
        .map(|[a, b]| (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]))
        .sum();
    let mut points = vec![spans[n - 1][1]];
    for (i, &center) in centers.iter().enumerate() {
        let incoming = spans[(i + n - 1) % n][1];
        let outgoing = spans[i][0];
        let start = (incoming[2] - center[2]).atan2(incoming[0] - center[0]);
        let end = (outgoing[2] - center[2]).atan2(outgoing[0] - center[0]);
        let mut sweep = winding[i] * (winding[i] * (end - start)).rem_euclid(TAU);
        if sweep.abs().min(TAU - sweep.abs()) < 1e-10 {
            sweep = 0.;
        }
        length += radii[i] * sweep.abs();
        let steps = ((sweep.abs() / (PI / 12.) - 1e-10).ceil() as u32).max(1);
        for step in 1..steps {
            let angle = start + sweep * f64::from(step) / f64::from(steps);
            points.push([
                center[0] + radii[i] * angle.cos(),
                center[1],
                center[2] + radii[i] * angle.sin(),
            ]);
        }
        points.extend(spans[i]);
    }
    json!({"status":"resolved","length_mm":length,"points_mm":points})
}

pub(super) fn resolve(
    spec: &RearDerailleur,
    ring: Vector,
    cog: Vector,
    ring_radius: f64,
    cog_radius: f64,
    pitch_radius: impl Fn(u32) -> f64,
    primitives: &mut Vec<Value>,
) -> Value {
    let guide_r = pitch_radius(spec.guide_teeth);
    let tension_r = pitch_radius(spec.tension_teeth);
    let (guide_sin, guide_cos) = spec.guide_angle_deg.to_radians().sin_cos();
    let (cage_sin, cage_cos) = spec.cage_angle_deg.to_radians().sin_cos();
    let distance = cog_radius + guide_r + spec.pitch_gap_mm;
    let guide = [
        cog[0] - distance * guide_sin,
        cog[1],
        cog[2] - distance * guide_cos,
    ];
    let axis = [cage_sin, 0., -cage_cos];
    let tension = [0, 1, 2].map(|i| guide[i] + axis[i] * spec.cage_length_mm);
    primitives.push(json!({
        "id":"derailleur_cage","kind":"oriented_box",
        "center_mm":[(guide[0]+tension[0])/2.,guide[1]-4.5,(guide[2]+tension[2])/2.],
        "x_axis":axis,"y_axis":[0,1,0],"z_axis":[-axis[2],0,axis[0]],
        "dimensions_mm":[spec.cage_length_mm+12.,3,14]
    }));
    for (id, center, radius) in [
        ("derailleur_guide", guide, guide_r),
        ("derailleur_tension", tension, tension_r),
    ] {
        primitives.push(json!({
            "id":id,"kind":"annulus","center_mm":center,"axis":[0,1,0],
            "outer_radius_mm":radius,"inner_radius_mm":0.4*radius,"thickness_mm":6
        }));
    }
    json!({
        "guide_center_mm":guide,"tension_center_mm":tension,
        "pitch_gap_mm":spec.pitch_gap_mm,"cage_length_mm":spec.cage_length_mm,
        "route":chain_route([ring,cog,guide,tension],[ring_radius,cog_radius,guide_r,tension_r])
    })
}
