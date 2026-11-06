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
            saddle_thickness_mm: 40.,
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
    let corner = vector(&g["seat_path"][1])?;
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
    let center = sub(reference, scale(normal, s.saddle_thickness_mm / 2.));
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
    primitives.push(json!({"id":"saddle","kind":"ellipsoid","center_mm":center,"x_axis":forward,"y_axis":[0,1,0],"z_axis":normal,"length_mm":s.saddle_length_mm,"width_mm":s.saddle_width_mm,"thickness_mm":s.saddle_thickness_mm}));
    let status = match s.free_insertion_depth_mm {
        None => "unknown",
        Some(depth) if s.insertion_mm <= depth => "fits",
        _ => "exceeds",
    };
    Ok(
        json!({"parameters":s,"datums":{"seat_axis_origin":top,"seat_axis":axis,"post_top":post_top,"clamp":clamp,"saddle_reference":reference,"saddle_top":reference},"metrics":{"saddle_height_mm":norm(reference),"saddle_vertical_mm":reference[2],"saddle_setback_mm":-reference[0],"total_length_mm":s.insertion_mm+s.exposed_length_mm,"available_insertion":status,"nominal_seat_bore_mm":frame.seat_od-2.*frame.seat_wall},"primitives":primitives,"warnings":["Generic saddle and seatpost envelopes are for study, not rider fit or manufacturing.","Nominal seat-tube bore does not certify seatpost fit; insertion depth is unknown unless supplied."]}),
    )
}
