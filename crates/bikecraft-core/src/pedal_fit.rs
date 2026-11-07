//! Parametric cleat contact and convex shoe study envelopes.
use crate::{
    interfaces::{add, cross, scale, Vector},
    models::coerce_number,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const OUTLINE: [(f64, f64); 10] = [
    (0., 0.),
    (0.04, 0.41),
    (0.12, 0.59),
    (0.23, 0.70),
    (0.54, 0.90),
    (0.71, 1.),
    (0.81, 0.96),
    (0.89, 0.81),
    (0.96, 0.49),
    (1., 0.),
];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mounting {
    Platform,
    Clipless,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Reference {
    Toe,
    Heel,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Shoe {
    mounting: Mounting,
    length_mm: f64,
    width_mm: f64,
    height_mm: f64,
    fore_aft_reference: Reference,
    fore_aft_mm: f64,
    lateral_offset_mm: f64,
    pitch_deg: f64,
    yaw_deg: f64,
    cleat_length_mm: f64,
    cleat_width_mm: f64,
    cleat_stack_mm: f64,
}
impl Default for Shoe {
    fn default() -> Self {
        Self {
            mounting: Mounting::Clipless,
            length_mm: 270.,
            width_mm: 100.,
            height_mm: 48.,
            fore_aft_reference: Reference::Toe,
            fore_aft_mm: 95.,
            lateral_offset_mm: 0.,
            pitch_deg: 0.,
            yaw_deg: 0.,
            cleat_length_mm: 35.,
            cleat_width_mm: 35.,
            cleat_stack_mm: 6.,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct PedalFit {
    left: Option<Shoe>,
    right: Option<Shoe>,
}

impl PedalFit {
    pub(super) fn coerce(value: &mut Value) -> CoreResult<()> {
        if let Some(sides) = value.as_object_mut() {
            for side in sides.values_mut().filter_map(Value::as_object_mut) {
                for (key, value) in side {
                    if !["mounting", "fore_aft_reference"].contains(&key.as_str()) {
                        if value.is_boolean() {
                            return Err(CoreError::validation(
                                "Shoe and cleat dimensions must not be boolean",
                            ));
                        }
                        coerce_number(value);
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn validate(&self) -> CoreResult<()> {
        for shoe in [&self.left, &self.right].into_iter().flatten() {
            let dimensions = [
                (shoe.length_mm, 120., 400.),
                (shoe.width_mm, 40., 170.),
                (shoe.height_mm, 15., 130.),
                (shoe.lateral_offset_mm, -30., 30.),
                (shoe.pitch_deg, -45., 45.),
                (shoe.yaw_deg, -30., 30.),
                (shoe.cleat_length_mm, 15., 95.),
                (shoe.cleat_width_mm, 15., 90.),
                (shoe.cleat_stack_mm, 1., 30.),
            ];
            if dimensions
                .iter()
                .any(|&(v, min, max)| !(min..=max).contains(&v))
            {
                return Err(CoreError::validation(
                    "Shoe or cleat dimensions are out of bounds",
                ));
            }
            if !(0. < shoe.fore_aft_mm && shoe.fore_aft_mm < shoe.length_mm) {
                return Err(CoreError::validation(
                    "Axle reference must be between heel and toe",
                ));
            }
        }
        Ok(())
    }
    pub(super) fn resolve(
        &self,
        mounts: &[Vector],
        width: f64,
        thickness: f64,
        primitives: &mut Vec<Value>,
    ) -> Value {
        let mut feet = Map::new();
        for (index, (side, sign, shoe)) in [("left", 1., &self.left), ("right", -1., &self.right)]
            .into_iter()
            .enumerate()
        {
            let Some(shoe) = shoe else { continue };
            let (sp, cp) = shoe.pitch_deg.to_radians().sin_cos();
            let (sy, cy) = (sign * shoe.yaw_deg).to_radians().sin_cos();
            let x = [cp * cy, cp * sy, sp];
            let y = [-sy, cy, 0.];
            let z = cross(x, y);
            let axle = add(
                mounts[index],
                [0., sign * (width / 2. + shoe.lateral_offset_mm), 0.],
            );
            let contact = add(axle, [0., 0., thickness / 2.]);
            let stack = if matches!(shoe.mounting, Mounting::Clipless) {
                shoe.cleat_stack_mm
            } else {
                0.
            };
            let sole = add(contact, scale(z, stack));
            let heel = match shoe.fore_aft_reference {
                Reference::Heel => shoe.fore_aft_mm,
                Reference::Toe => shoe.length_mm - shoe.fore_aft_mm,
            };
            let toe = shoe.length_mm - heel;
            if stack > 0. {
                primitives.push(json!({"id":format!("cleat_{side}"),"kind":"oriented_box",
                    "center_mm":add(contact, scale(z, stack / 2.)), "x_axis":x,"y_axis":y,"z_axis":z,
                    "dimensions_mm":[shoe.cleat_length_mm,shoe.cleat_width_mm,stack]}));
            }
            let outline: Vec<_> = OUTLINE
                .iter()
                .map(|&(t, w)| [t * shoe.length_mm - heel, -w * shoe.width_mm / 2.])
                .chain(
                    OUTLINE[1..OUTLINE.len() - 1]
                        .iter()
                        .rev()
                        .map(|&(t, w)| [t * shoe.length_mm - heel, w * shoe.width_mm / 2.]),
                )
                .collect();
            primitives.push(
                json!({"id":format!("shoe_{side}"),"kind":"extruded_outline","origin_mm":sole,
                "x_axis":x,"y_axis":y,"z_axis":z,"outline_mm":outline,"height_mm":shoe.height_mm}),
            );
            feet.insert(side.into(), json!({"pedal_axis_point_mm":axle,"pedal_contact_mm":contact,
                "sole_reference_mm":sole,"toe_mm":add(sole,scale(x,toe)),"heel_mm":add(sole,scale(x,-heel)),
                "axle_to_toe_mm":toe,"axle_to_heel_mm":heel}));
        }
        json!({"feet":feet})
    }
}
