use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    geometry::{add, dot, sub},
    interfaces::{distance, scale, vector, Vector},
    CoreError, CoreResult,
};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Side {
    Positive,
    Negative,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bridge {
    SeatBridge,
    ChainBridge,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BridgeMount {
    bridge: Bridge,
    body_side: Side,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hardware: Option<Hardware>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Bore {
    Through,
    Blind,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NutShape {
    head_height_mm: f64,
    bore_diameter_mm: f64,
    bore_kind: Bore,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hardware {
    stud_diameter_mm: f64,
    stud_length_mm: f64,
    stud_threaded_length_mm: f64,
    nut_head_diameter_mm: f64,
    nut_barrel_diameter_mm: f64,
    nut_barrel_length_mm: f64,
    nut_thread_depth_mm: f64,
    min_engagement_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nut_bore_depth_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nut_shape: Option<NutShape>,
}

impl Hardware {
    fn validate(&self) -> CoreResult<()> {
        let dimensions = [
            (self.stud_diameter_mm, 30.),
            (self.stud_length_mm, 100.),
            (self.stud_threaded_length_mm, self.stud_length_mm),
            (self.nut_head_diameter_mm, 60.),
            (self.nut_barrel_diameter_mm, self.nut_head_diameter_mm),
            (self.nut_barrel_length_mm, 100.),
            (self.nut_thread_depth_mm, 100.),
            (self.min_engagement_mm, 100.),
        ];
        if dimensions.iter().any(|&(x, max)| !(x > 0. && x <= max))
            || self
                .nut_bore_depth_mm
                .is_some_and(|d| !(self.nut_thread_depth_mm..=100.).contains(&d))
        {
            return Err(CoreError::validation(
                "Invalid rear caliper hardware dimensions",
            ));
        }
        if let Some(shape) = &self.nut_shape {
            let length = self.nut_barrel_length_mm + shape.head_height_mm;
            let bore_ok = match shape.bore_kind {
                Bore::Through => {
                    self.nut_bore_depth_mm.is_none() && self.nut_thread_depth_mm <= length
                }
                Bore::Blind => self
                    .nut_bore_depth_mm
                    .is_some_and(|depth| depth < length - 0.01),
            };
            if self.nut_barrel_length_mm < 0.01
                || !(0.01..=60.).contains(&shape.head_height_mm)
                || shape.bore_diameter_mm < 0.01
                || shape.bore_diameter_mm >= self.nut_barrel_diameter_mm - 0.02
                || self.nut_head_diameter_mm <= self.nut_barrel_diameter_mm + 0.02
                || !bore_ok
            {
                return Err(CoreError::validation(
                    "Invalid recessed nut shape dimensions",
                ));
            }
        }
        Ok(())
    }

    fn study(&self, hole: &Value, recess: &Value, span: f64) -> Value {
        let through = hole["diameter_mm"].as_f64().unwrap();
        let seat = recess["diameter_mm"].as_f64().unwrap();
        let stud_clearance = (through - self.stud_diameter_mm) / 2.;
        let barrel_clearance = (through - self.nut_barrel_diameter_mm) / 2.;
        let head_clearance = (seat - self.nut_head_diameter_mm) / 2.;
        let bearing_overlap = (self.nut_head_diameter_mm - through) / 2.;
        let nut_tip = span - self.nut_barrel_length_mm;
        let nut_end = nut_tip + self.nut_thread_depth_mm;
        let stud_start = self.stud_length_mm - self.stud_threaded_length_mm;
        let engagement = (self.stud_length_mm.min(nut_end) - stud_start.max(nut_tip)).max(0.);
        let bottom = self
            .nut_bore_depth_mm
            .map(|depth| nut_tip + depth - self.stud_length_mm);
        let radial_overlap = self
            .nut_shape
            .as_ref()
            .map(|shape| (self.stud_diameter_mm - shape.bore_diameter_mm) / 2.);
        let status = if [stud_clearance, barrel_clearance, head_clearance, nut_tip]
            .iter()
            .any(|&x| x < -1e-8)
            || bottom.is_some_and(|x| x < -1e-8)
        {
            "interference"
        } else if bearing_overlap <= 1e-8 {
            "no_bearing_overlap"
        } else if radial_overlap.is_some_and(|overlap| overlap <= 1e-8) {
            "no_radial_thread_overlap"
        } else if engagement + 1e-8 < self.min_engagement_mm {
            "insufficient_engagement"
        } else {
            "within_declared_dimensions"
        };
        let mut result = json!({
            "status":status, "stud_radial_clearance_mm":stud_clearance,
            "nut_barrel_radial_clearance_mm":barrel_clearance,
            "nut_head_radial_clearance_mm":head_clearance,
            "bearing_overlap_mm":bearing_overlap, "nut_tip_from_brake_mm":nut_tip,
            "stud_thread_interval_mm":[stud_start,self.stud_length_mm],
            "nut_thread_interval_mm":[nut_tip,nut_end],
            "engagement_mm":engagement, "min_engagement_mm":self.min_engagement_mm,
            "blind_bottom_clearance_mm":bottom
        });
        if let Some(overlap) = radial_overlap {
            result["nominal_thread_radial_overlap_mm"] = json!(overlap);
        }
        result
    }

    fn add_stud(&self, face: Vector, outward: Vector, primitives: &mut Vec<Value>) -> bool {
        if self.stud_length_mm < 0.01 || self.stud_diameter_mm < 0.01 {
            return false;
        }
        primitives.push(json!({
            "id":"rear_rim_stud", "kind":"cylinder", "start_mm":face,
            "end_mm":add(face,scale(outward,-self.stud_length_mm)), "diameter_mm":self.stud_diameter_mm
        }));
        true
    }

    fn add_nut(&self, floor: Vector, axis: Vector, primitives: &mut Vec<Value>) -> bool {
        let Some(shape) = &self.nut_shape else {
            return false;
        };
        let length = self.nut_barrel_length_mm + shape.head_height_mm;
        let bore_length = match shape.bore_kind {
            Bore::Through => length,
            Bore::Blind => self.nut_bore_depth_mm.expect("validated blind bore"),
        };
        primitives.push(json!({
            "id":"rear_rim_recessed_nut", "kind":"stepped_bore",
            "origin_mm":add(floor,scale(axis,-self.nut_barrel_length_mm)), "axis":axis,
            "steps_mm":[[self.nut_barrel_length_mm,self.nut_barrel_diameter_mm/2.],
                        [shape.head_height_mm,self.nut_head_diameter_mm/2.]],
            "bore_length_mm":bore_length, "bore_radius_mm":shape.bore_diameter_mm/2.
        }));
        true
    }
}

pub(super) struct Attachment {
    pub face: Vector,
    pub outward: Vector,
    pub radial: Vector,
}

impl BridgeMount {
    pub(super) fn validate(&self) -> CoreResult<()> {
        if let Some(hardware) = &self.hardware {
            hardware.validate()?;
        }
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        geometry: &Value,
        axle: Vector,
        primitives: &mut Vec<Value>,
    ) -> (Option<Attachment>, Value) {
        let role = match self.bridge {
            Bridge::SeatBridge => "seat_bridge",
            Bridge::ChainBridge => "chain_bridge",
        };
        let bridge = &geometry["rear_triangle"]["bridges"][role];
        let mut report =
            json!({"bridge":role, "body_side":self.body_side, "status":"missing_bridge"});
        if bridge.is_null() {
            return (None, report);
        }
        let hole = &bridge["brake_hole"];
        report["status"] = json!("missing_hole");
        if hole.is_null() {
            return (None, report);
        }
        let positive = self.body_side == Side::Positive;
        let face = vector(
            &hole[if positive {
                "end_face_mm"
            } else {
                "start_face_mm"
            }],
        )
        .unwrap();
        let outward = scale(
            vector(&hole["axis"]).unwrap(),
            if positive { 1. } else { -1. },
        );
        let delta = sub(face, axle);
        let radial = sub(delta, scale(outward, dot(delta, outward)));
        let length = distance(radial, [0.; 3]);
        if length <= 1e-8 {
            report["status"] = json!("undefined_orientation");
            return (None, report);
        }
        report["status"] = json!("attached");
        report["axle_to_body_face_xz_mm"] = json!(delta[0].hypot(delta[2]));
        report["lateral_offset_mm"] = json!(delta[1]);
        report["axis_out_of_wheel_plane_deg"] =
            json!(outward[1].clamp(-1., 1.).asin().abs().to_degrees());
        if let Some(hardware) = &self.hardware {
            report["hardware_geometry"] = json!({
                "stud":hardware.add_stud(face, outward, primitives), "nut":false
            });
        }
        let recess = &hole["nut_recess"];
        let recess_side = if positive { "positive" } else { "negative" };
        let fit = if recess.is_null() {
            json!({"status":"missing_nut_seat"})
        } else if recess["side"] == recess_side {
            json!({"status":"nut_seat_on_brake_face"})
        } else {
            let floor = vector(&recess["floor_center_mm"]).unwrap();
            let span = distance(face, floor);
            report["body_face_to_nut_floor_mm"] = json!(span);
            self.hardware.as_ref().map_or_else(
                || json!({"status":"hardware_unknown"}),
                |hardware| {
                    if hardware.add_nut(floor, scale(outward, -1.), primitives) {
                        report["hardware_geometry"]["nut"] = json!(true);
                    }
                    hardware.study(hole, recess, span)
                },
            )
        };
        report["hardware_fit"] = fit;
        (
            Some(Attachment {
                face,
                outward,
                radial: scale(radial, 1. / length),
            }),
            report,
        )
    }
}
