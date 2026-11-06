//! Generic seating envelopes, not rider-fit or manufacturing geometry.
use crate::{
    interfaces::{add, scale, vector, Vector},
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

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
    post_setback_mm: f64,
    saddle_length_mm: f64,
    saddle_width_mm: f64,
    saddle_thickness_mm: f64,
    rail_to_top_mm: f64,
    saddle_tilt_deg: f64,
    saddle_fore_aft_mm: f64,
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
        }
    }
}
pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let fields = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Seating must be an object or null"))?;
    for (key, v) in fields {
        if key != "post_kind" && !v.is_null() {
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
        let exclusive = [
            (self.post_diameter_mm, 10., 60.),
            (self.insertion_mm, 0., 1000.),
            (self.minimum_insertion_mm, 0., 1000.),
            (self.exposed_length_mm, 10., 1000.),
            (self.saddle_length_mm, 50., 500.),
            (self.saddle_width_mm, 30., 400.),
            (self.saddle_thickness_mm, 1., 150.),
            (self.rail_to_top_mm, 1., 200.),
            (self.saddle_tilt_deg, -45., 45.),
            (self.saddle_fore_aft_mm, -150., 150.),
        ];
        let nonnegative = [
            (self.dropper_travel_mm, 500.),
            (self.dropper_compression_mm, 500.),
            (self.post_setback_mm, 100.),
        ];
        if exclusive.iter().any(|&(v, min, max)| !(min < v && v < max))
            || nonnegative.iter().any(|&(v, max)| !(0. <= v && v < max))
            || self
                .free_insertion_depth_mm
                .is_some_and(|v| !(0. < v && v < 1000.))
            || !["rigid", "dropper"].contains(&self.post_kind.as_str())
        {
            return Err(CoreError::validation(
                "Seating dimensions or post kind are out of bounds",
            ));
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
fn sub(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn norm(v: Vector) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
pub(crate) fn resolve(s: &Seating, g: &Value, frame: &FrameSpec) -> CoreResult<Value> {
    s.validate()?;
    let top = vector(&g["points"]["seat_top"])?;
    let path = g["seat_path"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Invalid seat path"))?;
    let corner = vector(
        &path[path
            .len()
            .checked_sub(2)
            .ok_or_else(|| CoreError::geometry("Invalid seat path"))?],
    )?;
    let leg = sub(top, corner);
    let length = norm(leg);
    if !length.is_finite() || length <= 1e-9 {
        return Err(CoreError::geometry("Invalid upper seat-tube tangent"));
    }
    let axis = scale(leg, 1. / length);
    let along = |v| add(top, scale(axis, v));
    let post_top = along(s.exposed_length_mm - s.dropper_compression_mm);
    let clamp = add(post_top, [-s.post_setback_mm, 0., 0.]);
    let angle = s.saddle_tilt_deg.to_radians();
    let forward = [angle.cos(), 0., angle.sin()];
    let normal = [-angle.sin(), 0., angle.cos()];
    let reference = add(
        add(clamp, scale(forward, s.saddle_fore_aft_mm)),
        scale(normal, s.rail_to_top_mm),
    );
    let mut primitives = Vec::new();
    let mut cylinder = |id: &str, start: Vector, end: Vector, diameter: f64| {
        if norm(sub(end, start)) > 1e-9 {
            primitives.push(json!({"id":id,"kind":"cylinder","start_mm":start,"end_mm":end,"diameter_mm":diameter}));
        }
    };
    if s.post_kind == "dropper" && s.dropper_travel_mm > 0. {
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
    } else {
        cylinder(
            "seatpost_body",
            along(-s.insertion_mm),
            post_top,
            s.post_diameter_mm,
        );
    }
    cylinder(
        "seatpost_clamp_offset",
        post_top,
        clamp,
        s.post_diameter_mm.min(14.),
    );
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
            add(add(reference, scale(forward, x)), [0., y, 0.]),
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
    primitives.push(json!({"id":"saddle","kind":"saddle_shell","origin_mm":reference,"x_axis":forward,"y_axis":[0,1,0],"z_axis":normal,"length_mm":s.saddle_length_mm,"width_mm":s.saddle_width_mm,"thickness_mm":s.saddle_thickness_mm,"sections":sections}));
    let status = match s.free_insertion_depth_mm {
        None => "unknown",
        Some(depth) if s.insertion_mm <= depth => "fits",
        _ => "exceeds",
    };
    Ok(
        json!({"parameters":s,"datums":{"seat_axis_origin":top,"seat_axis":axis,"post_top":post_top,"clamp":clamp,"saddle_reference":reference,"saddle_top":reference},"metrics":{"saddle_height_mm":norm(reference),"saddle_vertical_mm":reference[2],"saddle_setback_mm":-reference[0],"total_length_mm":s.insertion_mm+s.exposed_length_mm,"available_insertion":status,"nominal_seat_bore_mm":if frame.tube_overrides.contains_key("seat_tube") {None} else {Some(frame.seat_od-2.*frame.seat_wall)}},"primitives":primitives,"warnings":["Generic saddle and seatpost envelopes are for study, not rider fit or manufacturing.","Nominal seat-tube bore does not certify seatpost fit; insertion depth is unknown unless supplied."]}),
    )
}
