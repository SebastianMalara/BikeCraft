//! Generic seating envelopes, not rider-fit or manufacturing geometry.
use crate::{
    interfaces::{add, scale, vector, Vector},
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum PositionControl {
    Height { height_mm: f64 },
    SaddleXy { x_mm: f64, z_mm: f64 },
    ClampXy { x_mm: f64, z_mm: f64 },
}
fn is_zero(v: &f64) -> bool {
    *v == 0.
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct IndependentFitDatum {
    origin_mm: Vector,
    axis: Vector,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Seating {
    post_kind: String,
    post_diameter_mm: f64,
    insertion_mm: f64,
    minimum_insertion_mm: f64,
    free_insertion_depth_mm: Option<f64>,
    exposed_length_mm: f64,
    dropper_travel_mm: f64,
    dropper_compression_mm: f64,
    pub(crate) post_setback_mm: f64,
    saddle_length_mm: f64,
    saddle_width_mm: f64,
    saddle_thickness_mm: f64,
    pub(crate) rail_to_top_mm: f64,
    saddle_tilt_deg: f64,
    saddle_fore_aft_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position_control: Option<PositionControl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    independent_fit_datum: Option<IndependentFitDatum>,
    #[serde(skip_serializing_if = "is_zero")]
    saddle_reference_offset_x_mm: f64,
    #[serde(skip_serializing_if = "is_zero")]
    saddle_reference_offset_z_mm: f64,
}
impl Default for Seating {
    fn default() -> Self {
        Self {
            post_kind: "rigid".into(),
            post_diameter_mm: 27.2,
            insertion_mm: 120.,
            minimum_insertion_mm: 80.,
            free_insertion_depth_mm: None,
            exposed_length_mm: 220.,
            dropper_travel_mm: 0.,
            dropper_compression_mm: 0.,
            post_setback_mm: 20.,
            saddle_length_mm: 270.,
            saddle_width_mm: 145.,
            saddle_thickness_mm: 24.,
            rail_to_top_mm: 45.,
            saddle_tilt_deg: 0.,
            saddle_fore_aft_mm: 0.,
            position_control: None,
            independent_fit_datum: None,
            saddle_reference_offset_x_mm: 0.,
            saddle_reference_offset_z_mm: 0.,
        }
    }
}
pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let fields = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Seating must be an object or null"))?;
    for (key, v) in fields {
        if key != "post_kind" && key != "position_control" && !v.is_null() {
            if v.is_boolean() {
                return Err(CoreError::validation(
                    "Seating dimensions must be numeric, not boolean",
                ));
            }
            coerce_number(v);
        }
    }
    Ok(())
}
impl Seating {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if let Some(datum) = &self.independent_fit_datum {
            let length = norm(datum.axis);
            if datum
                .origin_mm
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 10000.)
                || datum.axis.iter().any(|v| !v.is_finite())
                || datum.axis[1] != 0.
                || datum.axis[2] <= 0.
                || !(1e-9..=10000.).contains(&length)
            {
                return Err(CoreError::validation(
                    "Independent seat fit datum requires bounded coordinates and an upward XZ axis",
                ));
            }
            if self.position_control.is_some() {
                return Err(CoreError::validation(
                    "Saddle position control is unavailable with an independent fit datum",
                ));
            }
        }
        if !self.saddle_reference_offset_x_mm.is_finite()
            || !self.saddle_reference_offset_z_mm.is_finite()
            || self.saddle_reference_offset_x_mm.abs() > 500.
            || self.saddle_reference_offset_z_mm.abs() > 500.
        {
            let field = if self.saddle_reference_offset_x_mm.abs() <= 500. {
                "saddle_reference_offset_z_mm"
            } else {
                "saddle_reference_offset_x_mm"
            };
            return Err(
                CoreError::validation("Saddle reference offset is out of bounds")
                    .range(field, -500., 500., true),
            );
        }
        if let Some(ref control) = self.position_control {
            let valid = match control {
                PositionControl::Height { height_mm } => height_mm.is_finite() && *height_mm > 0.,
                PositionControl::SaddleXy { x_mm, z_mm }
                | PositionControl::ClampXy { x_mm, z_mm } => x_mm.is_finite() && z_mm.is_finite(),
            };
            if !valid {
                return Err(CoreError::validation("Invalid saddle position control"));
            }
        }
        let exclusive = [
            ("post_diameter_mm", self.post_diameter_mm, 10., 60.),
            ("insertion_mm", self.insertion_mm, 0., 1000.),
            ("minimum_insertion_mm", self.minimum_insertion_mm, 0., 1000.),
            ("exposed_length_mm", self.exposed_length_mm, 10., 1000.),
            ("saddle_length_mm", self.saddle_length_mm, 50., 500.),
            ("saddle_width_mm", self.saddle_width_mm, 30., 400.),
            ("saddle_thickness_mm", self.saddle_thickness_mm, 1., 150.),
            ("rail_to_top_mm", self.rail_to_top_mm, 1., 200.),
            ("saddle_tilt_deg", self.saddle_tilt_deg, -45., 45.),
            ("saddle_fore_aft_mm", self.saddle_fore_aft_mm, -150., 150.),
        ];
        let nonnegative = [
            ("dropper_travel_mm", self.dropper_travel_mm, 500.),
            ("dropper_compression_mm", self.dropper_compression_mm, 500.),
            ("post_setback_mm", self.post_setback_mm, 100.),
        ];
        let out = || CoreError::validation("Seating dimensions or post kind are out of bounds");
        for (field, v, min, max) in exclusive {
            if !(min < v && v < max) {
                let unit = if field == "saddle_tilt_deg" {
                    "deg"
                } else {
                    "mm"
                };
                return Err(out().range(field, min, max, false).unit(unit));
            }
        }
        for (field, v, max) in nonnegative {
            if !(0. <= v && v < max) {
                return Err(out().range(field, 0., max, false).half_open(true));
            }
        }
        if self
            .free_insertion_depth_mm
            .is_some_and(|v| !(0. < v && v < 1000.))
        {
            return Err(out().range("free_insertion_depth_mm", 0., 1000., false));
        }
        if !["rigid", "dropper"].contains(&self.post_kind.as_str()) {
            return Err(out());
        }
        if self.insertion_mm < self.minimum_insertion_mm {
            return Err(CoreError::validation(
                "Insertion is less than the minimum insertion",
            ));
        }
        if self.dropper_compression_mm > self.dropper_travel_mm {
            return Err(CoreError::validation("Dropper compression exceeds travel"));
        }
        if self.post_kind == "rigid"
            && (self.dropper_travel_mm != 0. || self.dropper_compression_mm != 0.)
        {
            return Err(CoreError::validation(
                "Rigid seatpost cannot have dropper travel or compression",
            ));
        }
        if self.exposed_length_mm - self.dropper_travel_mm < 10. {
            return Err(CoreError::validation(
                "Dropper travel leaves less than 10 mm above the collar",
            ));
        }
        Ok(())
    }
}
fn seat_installation(frame: &FrameSpec) -> CoreResult<(Vector, Vector)> {
    crate::geometry::seat_fit_datum(frame)
}

fn saddle_reference_offset(s: &Seating) -> Vector {
    let angle = s.saddle_tilt_deg.to_radians();
    let forward = [angle.cos(), 0., angle.sin()];
    let normal = [-angle.sin(), 0., angle.cos()];
    add(
        [-s.post_setback_mm, 0., 0.],
        add(
            scale(
                forward,
                s.saddle_fore_aft_mm + s.saddle_reference_offset_x_mm,
            ),
            scale(normal, s.rail_to_top_mm + s.saddle_reference_offset_z_mm),
        ),
    )
}

pub(crate) fn extended_saddle_reference(s: &Seating, frame: &FrameSpec) -> CoreResult<Vector> {
    if s.independent_fit_datum.is_some() {
        s.validate()?;
    }
    let (top, axis) = if let Some(datum) = &s.independent_fit_datum {
        (datum.origin_mm, scale(datum.axis, 1. / norm(datum.axis)))
    } else {
        seat_installation(frame)?
    };
    Ok(add(
        add(top, scale(axis, s.exposed_length_mm)),
        saddle_reference_offset(s),
    ))
}

/// The XY target fixes a point on the upper tube axis. The axle distance
/// fixes its normal, and the seat length locates the cap on that line.
pub(crate) fn drive_axle_seat_xy(
    s: &mut Seating,
    frame: &FrameSpec,
    distance: f64,
) -> CoreResult<Option<(f64, f64)>> {
    if s.independent_fit_datum.is_some() {
        s.validate()?;
    }
    let point = match s.position_control.as_ref() {
        Some(PositionControl::SaddleXy { x_mm, z_mm }) => {
            let [x, _, z] = saddle_reference_offset(s);
            [x_mm - x, z_mm - z]
        }
        Some(PositionControl::ClampXy { x_mm, z_mm }) => [x_mm + s.post_setback_mm, *z_mm],
        _ => return Ok(None),
    };
    if frame.tube_overrides.contains_key("seat_tube") {
        return Err(CoreError::geometry(
            "Axle-to-seat control requires the standard seat tube",
        ));
    }
    let invalid =
        || CoreError::geometry("Axle-to-seat and saddle XY have no unique valid solution");
    let axle_x = -(frame.chainstay.powi(2) - frame.bb_drop.powi(2)).sqrt();
    let delta = [axle_x - point[0], frame.bb_drop - point[1]];
    let ratio = (distance + frame.seat_od / 2.) / delta[0].hypot(delta[1]);
    if distance <= 0. || !(0. ..=1.).contains(&ratio) {
        return Err(invalid());
    }
    let center = delta[1].atan2(delta[0]);
    let swing = ratio.acos();
    let mut solution: Option<(f64, f64, f64)> = None;
    for direction in [center - swing, center + swing] {
        let (tz, tx) = (-direction.cos(), direction.sin());
        if tz <= 1e-8 {
            continue;
        }
        let along = point[0] * tx + point[1] * tz;
        let normal = -point[0] * tz + point[1] * tx;
        let discriminant = frame.seat_length.powi(2) - normal.powi(2);
        if discriminant < -1e-8 {
            continue;
        }
        let root = discriminant.max(0.).sqrt();
        for exposure in [along - root, along + root] {
            if exposure <= 10. || exposure >= 1000. || exposure - s.dropper_travel_mm < 10. {
                continue;
            }
            let top = [point[0] - exposure * tx, point[1] - exposure * tz];
            let angle = top[1].atan2(-top[0]);
            let height = frame.seat_bend_height;
            if !(45. < angle.to_degrees() && angle.to_degrees() < 90. && top[1] > height) {
                continue;
            }
            let offset = top[0] + (height - top[1]) * tx / tz + height / angle.tan();
            if offset.abs() >= 70. {
                continue;
            }
            let candidate = (angle.to_degrees(), offset, exposure);
            if solution.is_some_and(|(a, b, e)| {
                (a - candidate.0)
                    .abs()
                    .max((b - offset).abs())
                    .max((e - exposure).abs())
                    > 1e-8
            }) {
                return Err(invalid());
            }
            solution = Some(candidate);
        }
    }
    let (angle, offset, exposure) = solution.ok_or_else(invalid)?;
    if (s.exposed_length_mm - exposure).abs() > 1e-9 {
        s.exposed_length_mm = exposure;
    }
    s.validate()?;
    Ok(Some((angle, offset)))
}

/// Solve the stored installation target. Compression affects the rendered pose,
/// but these targets always refer to the fully extended post.
pub(crate) fn drive(s: &mut Seating, frame: &FrameSpec) -> CoreResult<Option<f64>> {
    if s.independent_fit_datum.is_some() {
        s.validate()?;
    }
    let Some(control) = s.position_control.clone() else {
        return Ok(None);
    };
    let (top, axis) = seat_installation(frame)?;
    let offset = saddle_reference_offset(s);
    let invalid = || CoreError::geometry("Saddle position has no unique valid solution");
    let (seat_angle, exposure) = match control {
        PositionControl::Height { height_mm } => {
            let c = add(top, offset);
            let q = c[0] * axis[0] + c[2] * axis[2];
            let disc = q * q + height_mm * height_mm - c[0] * c[0] - c[2] * c[2];
            if disc < 0. {
                return Err(invalid());
            }
            let mut roots = vec![];
            for e in [-q - disc.sqrt(), -q + disc.sqrt()] {
                if e > 10.
                    && e < 1000.
                    && e - s.dropper_travel_mm >= 10.
                    && !roots.iter().any(|r: &f64| (r - e).abs() < 1e-8)
                {
                    roots.push(e);
                }
            }
            if roots.len() != 1 {
                return Err(invalid());
            }
            (None, roots[0])
        }
        PositionControl::SaddleXy { x_mm, z_mm } | PositionControl::ClampXy { x_mm, z_mm } => {
            let is_saddle = matches!(control, PositionControl::SaddleXy { .. });
            let off = if is_saddle {
                offset
            } else {
                [-s.post_setback_mm, 0., 0.]
            };
            let w = [x_mm - off[0], z_mm - off[2]];
            let l = frame.seat_length;
            if frame.tube_overrides.contains_key("seat_tube") {
                let a = frame.seat_angle.to_radians();
                let chord = [-a.cos(), a.sin()];
                let delta = (chord[0] * axis[2] - chord[1] * axis[0])
                    .atan2(chord[0] * axis[0] + chord[1] * axis[2]);
                let disc = w[0] * w[0] + w[1] * w[1] - l * l * delta.sin().powi(2);
                if disc < 0. {
                    return Err(invalid());
                }
                let mut candidates = vec![];
                for e in [
                    -l * delta.cos() - disc.sqrt(),
                    -l * delta.cos() + disc.sqrt(),
                ] {
                    let base = add(top, scale(axis, e));
                    let turn = (w[1].atan2(w[0]) - base[2].atan2(base[0]) + std::f64::consts::PI)
                        .rem_euclid(std::f64::consts::TAU)
                        - std::f64::consts::PI;
                    let a = frame.seat_angle - turn.to_degrees();
                    if a > 45.
                        && a < 90.
                        && e > 10.
                        && e < 1000.
                        && e - s.dropper_travel_mm >= 10.
                        && !candidates
                            .iter()
                            .any(|(x, _): &(f64, f64)| (x - a).abs() < 1e-8)
                    {
                        candidates.push((a, e));
                    }
                }
                if candidates.len() != 1 {
                    return Err(invalid());
                }
                (Some(candidates[0].0), candidates[0].1)
            } else {
                let h = frame.seat_bend_height;
                if w[1] <= h {
                    return Err(invalid());
                }
                let x_at = |a: f64| {
                    let z = l * a.sin();
                    -w[1] / a.tan() - frame.seat_bend_offset * (w[1] - z) / (z - h)
                };
                let mut lo = 45_f64.to_radians().max((h / l).asin()) + 1e-10;
                let mut hi = 90_f64.to_radians() - 1e-10;
                if x_at(lo) > w[0] || x_at(hi) < w[0] {
                    return Err(invalid());
                }
                for _ in 0..80 {
                    let m = (lo + hi) / 2.;
                    if x_at(m) < w[0] {
                        lo = m
                    } else {
                        hi = m
                    }
                }
                let a = (lo + hi) / 2.;
                let top = [-l * a.cos(), l * a.sin()];
                let corner = [-h / a.tan() + frame.seat_bend_offset, h];
                let leg = [top[0] - corner[0], top[1] - corner[1]];
                let n = leg[0].hypot(leg[1]);
                let e = (w[1] - top[1]) * n / leg[1];
                if !(e > 10. && e < 1000. && e - s.dropper_travel_mm >= 10.) {
                    return Err(invalid());
                }
                (Some(a.to_degrees()), e)
            }
        }
    };
    s.exposed_length_mm = exposure;
    s.validate()?;
    Ok(seat_angle)
}

pub(crate) fn verify_control(s: &Seating, resolved: &Value) -> CoreResult<()> {
    if let Some(control) = &s.position_control {
        let datum = |name: &str| vector(&resolved["datums"][name]);
        let error = match control {
            PositionControl::Height { height_mm } => {
                (norm(datum("extended_saddle_reference")?) - height_mm).abs()
            }
            PositionControl::SaddleXy { x_mm, z_mm } => {
                let p = datum("extended_saddle_reference")?;
                (p[0] - x_mm).abs().max((p[2] - z_mm).abs())
            }
            PositionControl::ClampXy { x_mm, z_mm } => {
                let p = datum("extended_clamp")?;
                (p[0] - x_mm).abs().max((p[2] - z_mm).abs())
            }
        };
        if error > 1e-6 {
            return Err(CoreError::geometry(
                "Saddle position control does not match resolved geometry",
            ));
        }
    }
    Ok(())
}

fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn norm(v: Vector) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
pub(crate) fn resolve(s: &Seating, g: &Value, frame: &FrameSpec) -> CoreResult<Value> {
    s.validate()?;
    let detached = s.independent_fit_datum.is_some();
    let (top, axis) = if let Some(datum) = &s.independent_fit_datum {
        (datum.origin_mm, scale(datum.axis, 1. / norm(datum.axis)))
    } else {
        (
            vector(&g["seat_fit_datum"]["origin_mm"])?,
            vector(&g["seat_fit_datum"]["axis"])?,
        )
    };
    let along = |v| add(top, scale(axis, v));
    let post_top = along(s.exposed_length_mm - s.dropper_compression_mm);
    let clamp = add(post_top, [-s.post_setback_mm, 0., 0.]);
    let angle = s.saddle_tilt_deg.to_radians();
    let forward = [angle.cos(), 0., angle.sin()];
    let normal = [-angle.sin(), 0., angle.cos()];
    let top_reference = add(
        add(clamp, scale(forward, s.saddle_fore_aft_mm)),
        scale(normal, s.rail_to_top_mm),
    );
    let reference = add(
        add(
            top_reference,
            scale(forward, s.saddle_reference_offset_x_mm),
        ),
        scale(normal, s.saddle_reference_offset_z_mm),
    );
    let extended_clamp = add(clamp, scale(axis, s.dropper_compression_mm));
    let extended_reference = add(reference, scale(axis, s.dropper_compression_mm));
    let mut primitives = Vec::new();
    let mut cylinder = |id: &str, start: Vector, end: Vector, diameter: f64| {
        if norm(sub(end, start)) > 1e-9 {
            primitives.push(json!({"id":id,"kind":"cylinder","start_mm":start,"end_mm":end,"diameter_mm":diameter}));
        }
    };
    if !detached && s.post_kind == "dropper" && s.dropper_travel_mm > 0. {
        let shoulder = along(s.exposed_length_mm - s.dropper_travel_mm);
        cylinder(
            "seatpost_body",
            along(-s.insertion_mm),
            shoulder,
            s.post_diameter_mm,
        );
        cylinder(
            "seatpost_sliding",
            shoulder,
            post_top,
            s.post_diameter_mm * 0.85,
        );
    } else if !detached {
        cylinder(
            "seatpost_body",
            along(-s.insertion_mm),
            post_top,
            s.post_diameter_mm,
        );
    }
    if !detached {
        cylinder(
            "seatpost_clamp_offset",
            post_top,
            clamp,
            s.post_diameter_mm.min(14.),
        );
    }
    // Elliptical cross-sections use shape-preserving cubic interpolation,
    // retaining control extrema without introducing flat plateaus.
    let controls: [[f64; 4]; 9] = [
        [-0.50, 0.12, 0.20, 0.35],
        [-0.42, 0.80, 0.38, 0.72],
        [-0.32, 1., 0.24, 1.],
        [-0.18, 0.92, 0.08, 0.84],
        [0., 0.58, 0., 0.64],
        [0.22, 0.35, -0.02, 0.48],
        [0.40, 0.27, 0.035, 0.32],
        [0.48, 0.20, 0.04, 0.19],
        [0.50, 0.12, -0.04, 0.12],
    ];
    let section = |v: [f64; 4]| {
        [
            v[0] * s.saddle_length_mm,
            v[1] * s.saddle_width_mm / 2.,
            v[2] * s.saddle_thickness_mm,
            (v[2] - v[3]) * s.saddle_thickness_mm,
        ]
    };
    let mut h = [0.; 8];
    for i in 0..8 {
        h[i] = controls[i + 1][0] - controls[i][0];
    }
    let endpoint = |h0: f64, h1: f64, d0: f64, d1: f64| {
        let m = ((2. * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
        if m * d0 <= 0. {
            0.
        } else if d0 * d1 < 0. && m.abs() > 3. * d0.abs() {
            3. * d0
        } else {
            m
        }
    };
    let mut derivatives = [[0.; 9]; 4];
    for col in 1..4 {
        let mut d = [0.; 8];
        for i in 0..8 {
            d[i] = (controls[i + 1][col] - controls[i][col]) / h[i];
        }
        derivatives[col][0] = endpoint(h[0], h[1], d[0], d[1]);
        for i in 1..8 {
            if d[i - 1] * d[i] > 0. {
                let w1 = 2. * h[i] + h[i - 1];
                let w2 = h[i] + 2. * h[i - 1];
                derivatives[col][i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]);
            }
        }
        derivatives[col][8] = endpoint(h[7], h[6], d[7], d[6]);
    }
    let mut sections = Vec::new();
    for index in 0..8 {
        let first = controls[index];
        let last = controls[index + 1];
        let width = h[index];
        for i in 0..6 {
            let t = f64::from(i) / 6.;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2. * t3 - 3. * t2 + 1.;
            let h10 = t3 - 2. * t2 + t;
            let h01 = -2. * t3 + 3. * t2;
            let h11 = t3 - t2;
            let mut v = [0.; 4];
            v[0] = first[0] + width * t;
            for col in 1..4 {
                v[col] = h00 * first[col]
                    + h10 * width * derivatives[col][index]
                    + h01 * last[col]
                    + h11 * width * derivatives[col][index + 1];
            }
            sections.push(section(v));
        }
    }
    sections.push(section(controls[8]));
    let at_station = |station: f64| {
        *sections
            .iter()
            .min_by(|a, b| {
                (a[0] / s.saddle_length_mm - station)
                    .abs()
                    .total_cmp(&(b[0] / s.saddle_length_mm - station).abs())
            })
            .expect("nonempty saddle sections")
    };
    let rear = at_station(-0.32);
    let front = at_station(0.40);
    let rail_y = 18_f64.min(rear[1] * 0.7).min(front[1] * 0.7);
    let underside = |sec: [f64; 4]| {
        (sec[2] + sec[3]) / 2.
            - (sec[2] - sec[3]) / 2. * (1. - (rail_y / sec[1]).powi(2)).max(0.).sqrt()
    };
    let point = |x, y, z| {
        add(
            add(add(top_reference, scale(forward, x)), [0., y, 0.]),
            scale(normal, z),
        )
    };
    for (side, sign) in [("left", 1.), ("right", -1.)] {
        let y = sign * rail_y;
        let back = point(rear[0], y, underside(rear));
        let nose = point(front[0], y, underside(front));
        let rail_center = add(clamp, [0., y, 0.]);
        let half = 15_f64.min(s.saddle_length_mm * 0.08);
        let level_rear = add(rail_center, scale(forward, -half));
        let level_front = add(rail_center, scale(forward, half));
        let rear_control = add(
            level_rear,
            scale(
                forward,
                -(-s.saddle_fore_aft_mm - half - rear[0]).abs() * 0.3,
            ),
        );
        let front_control = add(
            level_front,
            scale(
                forward,
                (front[0] + s.saddle_fore_aft_mm - half).abs() * 0.3,
            ),
        );
        let curve = |a: Vector, b: Vector, c: Vector, t: f64| {
            add(
                add(scale(a, (1. - t) * (1. - t)), scale(b, 2. * (1. - t) * t)),
                scale(c, t * t),
            )
        };
        let mut previous = back;
        for i in 1..=4 {
            let current = curve(back, rear_control, level_rear, f64::from(i) / 4.);
            cylinder(
                &format!("saddle_rail_{side}_rear_{}", i - 1),
                previous,
                current,
                5.,
            );
            previous = current;
        }
        cylinder(
            &format!("saddle_rail_{side}_level"),
            level_rear,
            level_front,
            5.,
        );
        previous = level_front;
        for i in 1..=4 {
            let current = curve(level_front, front_control, nose, f64::from(i) / 4.);
            cylinder(
                &format!("saddle_rail_{side}_front_{}", i - 1),
                previous,
                current,
                5.,
            );
            previous = current;
        }
        cylinder(&format!("saddle_rail_{side}_clamp"), clamp, rail_center, 5.);
    }
    let sections: Vec<Value> = sections
        .into_iter()
        .map(|sec| json!({"x_mm":sec[0],"half_width_mm":sec[1],"top_mm":sec[2],"bottom_mm":sec[3]}))
        .collect();
    primitives.push(json!({"id":"saddle","kind":"saddle_shell","origin_mm":top_reference,"x_axis":forward,"y_axis":[0,1,0],"z_axis":normal,"length_mm":s.saddle_length_mm,"width_mm":s.saddle_width_mm,"thickness_mm":s.saddle_thickness_mm,"sections":sections}));
    let status = if detached {
        "unavailable"
    } else {
        match s.free_insertion_depth_mm {
            None => "unknown",
            Some(depth) if s.insertion_mm <= depth => "fits",
            _ => "exceeds",
        }
    };
    let mut warnings = vec!["Generic saddle and seatpost envelopes are for study, not rider fit or manufacturing.", "Nominal seat-tube bore does not certify seatpost fit; insertion depth is unknown unless supplied."];
    if detached {
        warnings.push("Independent seat fit datum: no seatpost mounting or insertion is modeled.");
    }
    Ok(
        json!({"parameters":s,"datums":{"seat_axis_origin":top,"seat_axis":axis,"post_top":post_top,"clamp":clamp,"saddle_reference":reference,"saddle_top":top_reference,"extended_clamp":extended_clamp,"extended_saddle_reference":extended_reference},"metrics":{"saddle_height_mm":norm(reference),"saddle_vertical_mm":reference[2],"saddle_setback_mm":-reference[0],"total_length_mm":if detached { None } else { Some(s.insertion_mm+s.exposed_length_mm) },"available_insertion":status,"nominal_seat_bore_mm":if detached || frame.tube_overrides.contains_key("seat_tube") {None} else {Some(frame.seat_od-2.*frame.seat_wall)}},"primitives":primitives,"warnings":warnings}),
    )
}
