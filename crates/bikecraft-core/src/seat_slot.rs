//! The seat-tube slot, its stress-relief hole and the seat clamp (#243).
//!
//! The slot runs from the open top end of the seat tube down `length_mm`,
//! `width_mm` wide, at `angle_deg` around the tube in the feature placement
//! convention (0 is the top generator, about the front of a seat tube; 180,
//! the default, is the rear). The relief hole is centred at the slot's
//! bottom. The clamp is a separate collar or two brazed binder ears either
//! side of the slot. The resolved rows feed the workshop's drilling list,
//! the seat-tube drill wrap, the drawing's hole table, the 3D view and the
//! CAD plan, all under the same feature ids.
use crate::{
    geometry::{add, scale, sub},
    interfaces::{cross, Vector as P},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clamp {
    #[default]
    Collar,
    BinderBosses,
}

fn rear() -> f64 {
    180.
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatSlot {
    pub length_mm: f64,
    pub width_mm: f64,
    #[serde(default = "rear")]
    pub angle_deg: f64,
    /// 0 for none.
    #[serde(default)]
    pub relief_diameter_mm: f64,
    #[serde(default)]
    pub clamp: Clamp,
}

/// Collar envelope height and radial thickness; binder ear diameter and
/// length (nominal study envelopes, not a part).
const COLLAR: [f64; 2] = [14., 5.];
const EAR: [f64; 2] = [9., 8.];

impl SeatSlot {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        let relief = self.relief_diameter_mm;
        let refused = || {
            CoreError::validation(
                "Seat slot: length 10–150 mm, width 0.5–8 mm, angle −180…180°, relief 0 or width–12 mm",
            )
        };
        for (field, value, lo, hi) in [
            ("seat_slot.length_mm", self.length_mm, 10., 150.),
            ("seat_slot.width_mm", self.width_mm, 0.5, 8.),
        ] {
            if !(lo..=hi).contains(&value) {
                return Err(refused().range_of(field, lo, hi));
            }
        }
        if !(-180. ..=180.).contains(&self.angle_deg) {
            return Err(refused()
                .range_of("seat_slot.angle_deg", -180., 180.)
                .unit("deg"));
        }
        // Two answers are right here (none, or width to 12): no single range says it.
        if !(relief == 0. || (self.width_mm..=12.).contains(&relief)) {
            return Err(refused().refused(
                "zero_or",
                "seat_slot.relief_diameter_mm",
                "seat_slot.width_mm",
                Some(self.width_mm),
                Some(12.),
            ));
        }
        Ok(())
    }

    /// How far the cut reaches down from the top end.
    pub(crate) fn reach(&self) -> f64 {
        self.length_mm + self.relief_diameter_mm / 2.
    }

    /// The resolved slot on the seat tube's straight top segment from
    /// `from` to the top `st` (the whole tube `length` long along its path),
    /// of diameter `od`, with the exposed lengths above each member that
    /// meets the seat axis (`members`: name, clearance from the top) and the
    /// upper sleeve's span from the top, if any.
    pub(crate) fn resolve(
        &self,
        [from, st]: [P; 2],
        length: f64,
        od: f64,
        members: &[(String, f64)],
        sleeve: Option<[f64; 2]>,
    ) -> CoreResult<Value> {
        let straight = crate::geometry::norm(sub(st, from));
        if self.reach() >= straight.min(length / 2.) {
            return Err(CoreError::geometry(
                "The seat slot reaches past the straight top of the seat tube",
            ));
        }
        let t = crate::geometry::unit(sub(st, from))?;
        let top = crate::placement::top(t)?;
        let radius = od / 2.;
        let (s, c) = self.angle_deg.to_radians().sin_cos();
        let side0 = cross(t, top);
        let radial = add(scale(top, c), scale(side0, s));
        let side = cross(t, radial);
        let wrap = PI * od;
        let perimeter = (radius * self.angle_deg.to_radians()).rem_euclid(wrap);
        // A point `down` below the top end, `around` along the wall from the
        // slot's generator, on the outer surface.
        let wall = |down: f64, around: f64| {
            let phi = around / radius;
            let (s, c) = phi.sin_cos();
            add(
                sub(st, scale(t, down)),
                add(scale(radial, radius * c), scale(side, radius * s)),
            )
        };
        let row = |id: &str, kind: &str, down: f64, outline: &[[f64; 2]]| {
            let points: Vec<P> = outline.iter().map(|[a, b]| wall(down - a, *b)).collect();
            json!({"id": id, "feature": "seat_slot", "kind": kind, "host": "seat_tube",
                "station_mm": length - down, "angle_deg": self.angle_deg, "perimeter_mm": perimeter,
                "perimeter_length_mm": wrap, "section_kind": "round",
                "surface_mm": wall(down, 0.), "tangent": t, "radial": radial, "normal": radial,
                "axis": radial, "tool_angle_deg": 0., "points_mm": points})
        };
        let (l, w) = (self.length_mm, self.width_mm);
        // Developed [along (up), around] offsets from the slot's centre.
        let mut slot_outline = Vec::new();
        for i in 0..=12 {
            slot_outline.push([-l / 2. + l * f64::from(i) / 12., -w / 2.]);
        }
        for i in 0..=12 {
            slot_outline.push([l / 2. - l * f64::from(i) / 12., w / 2.]);
        }
        let mut slot = row("seat_slot", "slot", l / 2., &slot_outline);
        slot["length_mm"] = json!(l);
        slot["width_mm"] = json!(w);
        slot["end_radius_mm"] = json!(0.);
        slot["developed_mm"] = json!(slot_outline);
        let mut holes = Vec::new();
        let d = self.relief_diameter_mm;
        if d > 0. {
            let circle: Vec<[f64; 2]> = (0..36)
                .map(|i| {
                    let (s, c) = (TAU * f64::from(i) / 36.).sin_cos();
                    [d / 2. * c, d / 2. * s]
                })
                .collect();
            let mut relief = row("seat_slot_relief", "relief", l, &circle);
            relief["diameter_mm"] = json!(d);
            holes.push(relief);
        }
        holes.push(slot);
        let primitives = match self.clamp {
            Clamp::Collar => vec![json!({"id": "seat_collar", "kind": "annulus",
                "center_mm": sub(st, scale(t, COLLAR[0] / 2.)), "axis": t,
                "thickness_mm": COLLAR[0], "inner_radius_mm": radius,
                "outer_radius_mm": radius + COLLAR[1]})],
            Clamp::BinderBosses => [1., -1.]
                .iter()
                .enumerate()
                .map(|(i, sign)| {
                    let base = add(
                        sub(st, scale(t, COLLAR[0] / 2.)),
                        scale(radial, radius + EAR[0] / 2. - 1.),
                    );
                    let near = add(base, scale(side, sign * (w / 2. + 0.5)));
                    json!({"id": format!("seat_binder_{}", i + 1), "kind": "cylinder",
                        "start_mm": near, "end_mm": add(near, scale(side, sign * EAR[1])),
                        "diameter_mm": EAR[0]})
                })
                .collect(),
        };
        let reach = self.reach();
        let mut warnings: Vec<Value> = members
            .iter()
            .filter(|(_, clearance)| reach > *clearance)
            .map(|(member, clearance)| {
                json!({"code": "slot_reaches_joint", "member": member,
                    "reach_mm": reach, "clearance_mm": clearance})
            })
            .collect();
        if let Some([from, to]) = sleeve.filter(|[from, _]| *from < reach) {
            warnings.push(
                json!({"code": "slot_through_sleeve", "member": "seat_sleeve",
                "reach_mm": reach, "sleeve_mm": [from, to]}),
            );
        }
        Ok(
            json!({"length_mm": l, "width_mm": w, "angle_deg": self.angle_deg,
            "relief_diameter_mm": d, "clamp": self.clamp, "reach_mm": reach,
            "holes": holes, "primitives": primitives, "warnings": warnings}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(length: f64, relief: f64) -> SeatSlot {
        SeatSlot {
            length_mm: length,
            width_mm: 2.,
            angle_deg: 180.,
            relief_diameter_mm: relief,
            clamp: Clamp::Collar,
        }
    }

    /// The slot and relief sit at the rear generator, measured from the top;
    /// a slot reaching a member's joint warns with that member.
    #[test]
    fn slot_rows_sit_at_the_rear_and_warn_at_a_joint() {
        let (bb, st) = ([0., 0., 0.], [-200., 0., 500.]);
        let resolved = slot(40., 5.)
            .resolve(
                [bb, st],
                crate::geometry::norm(st),
                30.,
                &[("top_tube".into(), 60.)],
                None,
            )
            .unwrap();
        assert_eq!(resolved["warnings"], json!([]));
        let length = crate::geometry::norm(st);
        let relief = &resolved["holes"][0];
        assert_eq!(relief["id"], "seat_slot_relief");
        assert!((relief["station_mm"].as_f64().unwrap() - (length - 40.)).abs() < 1e-9);
        // The rear generator: away from the front (+x) of a seat tube.
        let p: P = serde_json::from_value(resolved["holes"][1]["surface_mm"].clone()).unwrap();
        let t = crate::geometry::unit(st).unwrap();
        let axis = sub(p, scale(t, crate::geometry::dot(p, t)));
        assert!((crate::geometry::norm(axis) - 15.).abs() < 1e-9);
        let top = crate::placement::top(t).unwrap();
        assert!((crate::geometry::dot(axis, top) + 15.).abs() < 1e-9);
        assert!(axis[0] < 0.);
        let hit = slot(58., 5.)
            .resolve(
                [bb, st],
                crate::geometry::norm(st),
                30.,
                &[("top_tube".into(), 60.), ("seat_drive".into(), 75.)],
                Some([0., 80.]),
            )
            .unwrap();
        let codes: Vec<_> = hit["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| (w["code"].as_str().unwrap(), w["member"].as_str().unwrap()))
            .collect();
        assert_eq!(
            codes,
            [
                ("slot_reaches_joint", "top_tube"),
                ("slot_through_sleeve", "seat_sleeve")
            ]
        );
        assert!(slot(40., 1.).validate().is_err());
        assert!(slot(40., 0.).validate().is_ok());
    }
}
