use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::{
    interfaces::{add, distance, scale, vector, Vector},
    models::{coerce_number, FrameSpec},
    CoreError, CoreResult,
};

const MATCH_TOLERANCE_MM: f64 = 1e-6;

pub(crate) fn matching_dimensions(a: f64, b: f64) -> bool {
    (a - b).abs() <= MATCH_TOLERANCE_MM
}

pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let parameters = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Front end must be an object or null"))?;
    for (field, parameter) in parameters {
        if field == "suspension" {
            if let Some(fields) = parameter.as_object_mut() {
                fields.values_mut().for_each(coerce_number);
            }
        } else if !["handlebar_kind", "drop_hand_position"].contains(&field.as_str()) {
            coerce_number(parameter);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum BarKind {
    Flat,
    Drop,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DropHandPosition {
    Tops,
    Hoods,
    Drops,
}

impl DropHandPosition {
    fn is_hoods(&self) -> bool {
        matches!(self, Self::Hoods)
    }
}

fn is_zero(value: &f64) -> bool {
    *value == 0.
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SuspensionFork {
    travel_mm: f64,
    #[serde(default)]
    compression_mm: f64,
}

impl SuspensionFork {
    fn validate(&self) -> CoreResult<()> {
        if !self.travel_mm.is_finite()
            || self.travel_mm <= 0.
            || !(0. ..=self.travel_mm).contains(&self.compression_mm)
        {
            return Err(CoreError::validation(
                "Fork travel must be positive and compression must be within the declared travel",
            ));
        }
        Ok(())
    }

    pub(crate) fn mounted_length(&self, spec: &FrameSpec) -> CoreResult<f64> {
        self.validate()?;
        let axial = (spec.fork_length.powi(2) - spec.fork_offset.powi(2)).sqrt();
        let bottom_out = axial - self.travel_mm;
        if !bottom_out.is_finite() || bottom_out <= 0. || bottom_out.hypot(spec.fork_offset) <= 200.
        {
            return Err(CoreError::validation(
                "Fork travel exceeds the supported crown-to-axle length at full compression",
            ));
        }
        if self.compression_mm == 0. {
            return Ok(spec.fork_length);
        }
        Ok((axial - self.compression_mm).hypot(spec.fork_offset))
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FrontEnd {
    pub(crate) steerer_diameter_mm: f64,
    stem_steerer_clamp_diameter_mm: f64,
    upper_headset_stack_mm: f64,
    spacer_stack_mm: f64,
    stem_clamp_height_mm: f64,
    stem_length_mm: f64,
    stem_angle_deg: f64,
    stem_bar_clamp_diameter_mm: f64,
    handlebar_clamp_diameter_mm: f64,
    handlebar_kind: BarKind,
    #[serde(skip_serializing_if = "DropHandPosition::is_hoods")]
    drop_hand_position: DropHandPosition,
    #[serde(skip_serializing_if = "is_zero")]
    hand_offset_x_mm: f64,
    #[serde(skip_serializing_if = "is_zero")]
    hand_offset_z_mm: f64,
    drop_width_mm: f64,
    pub(crate) drop_reach_mm: f64,
    drop_depth_mm: f64,
    drop_flare_deg: f64,
    drop_tail_mm: f64,
    handlebar_width_mm: f64,
    handlebar_sweep_deg: f64,
    handlebar_rise_mm: f64,
    fork_blade_diameter_mm: f64,
    pub(crate) fork_hub_old_mm: f64,
    pub(crate) fork_axle_diameter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) suspension: Option<SuspensionFork>,
}

impl Default for FrontEnd {
    fn default() -> Self {
        Self {
            steerer_diameter_mm: 28.6,
            stem_steerer_clamp_diameter_mm: 28.6,
            upper_headset_stack_mm: 10.,
            spacer_stack_mm: 20.,
            stem_clamp_height_mm: 40.,
            stem_length_mm: 80.,
            stem_angle_deg: 6.,
            stem_bar_clamp_diameter_mm: 31.8,
            handlebar_clamp_diameter_mm: 31.8,
            handlebar_kind: BarKind::Flat,
            drop_hand_position: DropHandPosition::Hoods,
            hand_offset_x_mm: 0.,
            hand_offset_z_mm: 0.,
            drop_width_mm: 420.,
            drop_reach_mm: 75.,
            drop_depth_mm: 120.,
            drop_flare_deg: 12.,
            drop_tail_mm: 70.,
            handlebar_width_mm: 720.,
            handlebar_sweep_deg: 9.,
            handlebar_rise_mm: 20.,
            fork_blade_diameter_mm: 22.,
            fork_hub_old_mm: 100.,
            fork_axle_diameter_mm: None,
            suspension: None,
        }
    }
}

impl FrontEnd {
    pub(crate) fn new(fork_hub_old_mm: f64) -> Self {
        Self {
            fork_hub_old_mm,
            ..Self::default()
        }
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        if let Some(suspension) = &self.suspension {
            suspension.validate()?;
        }
        let exclusive = [
            ("steerer_diameter_mm", self.steerer_diameter_mm, 15., 60.),
            (
                "stem_steerer_clamp_diameter_mm",
                self.stem_steerer_clamp_diameter_mm,
                15.,
                60.,
            ),
            ("stem_clamp_height_mm", self.stem_clamp_height_mm, 5., 100.),
            ("stem_length_mm", self.stem_length_mm, 10., 250.),
            ("stem_angle_deg", self.stem_angle_deg, -60., 60.),
            (
                "stem_bar_clamp_diameter_mm",
                self.stem_bar_clamp_diameter_mm,
                15.,
                50.,
            ),
            (
                "handlebar_clamp_diameter_mm",
                self.handlebar_clamp_diameter_mm,
                15.,
                50.,
            ),
            ("drop_width_mm", self.drop_width_mm, 200., 800.),
            ("drop_reach_mm", self.drop_reach_mm, 10., 250.),
            ("drop_depth_mm", self.drop_depth_mm, 20., 300.),
            ("drop_tail_mm", self.drop_tail_mm, 10., 250.),
            ("handlebar_width_mm", self.handlebar_width_mm, 200., 1200.),
            (
                "fork_blade_diameter_mm",
                self.fork_blade_diameter_mm,
                5.,
                60.,
            ),
            ("fork_hub_old_mm", self.fork_hub_old_mm, 50., 200.),
        ];
        let nonnegative = [
            ("upper_headset_stack_mm", self.upper_headset_stack_mm, 80.),
            ("spacer_stack_mm", self.spacer_stack_mm, 150.),
            ("drop_flare_deg", self.drop_flare_deg, 45.),
            ("handlebar_sweep_deg", self.handlebar_sweep_deg, 60.),
            ("handlebar_rise_mm", self.handlebar_rise_mm, 150.),
        ];
        let out = || CoreError::validation("Front-end dimensions are out of bounds");
        for (field, value, min, max) in exclusive {
            if !(min < value && value < max) {
                let unit = if field == "stem_angle_deg" {
                    "deg"
                } else {
                    "mm"
                };
                return Err(out().range(field, min, max, false).unit(unit));
            }
        }
        for (field, value, max) in nonnegative {
            if !(0. ..max).contains(&value) {
                let unit = if matches!(field, "drop_flare_deg" | "handlebar_sweep_deg") {
                    "deg"
                } else {
                    "mm"
                };
                return Err(out()
                    .range(field, 0., max, false)
                    .half_open(true)
                    .unit(unit));
            }
        }
        for (field, offset) in [
            ("hand_offset_x_mm", self.hand_offset_x_mm),
            ("hand_offset_z_mm", self.hand_offset_z_mm),
        ] {
            if !(-150. ..=150.).contains(&offset) {
                return Err(CoreError::validation("Hand offsets are out of bounds")
                    .range(field, -150., 150., true));
            }
        }
        if self
            .fork_axle_diameter_mm
            .is_some_and(|value| !(1. < value && value < 50.))
        {
            return Err(
                CoreError::validation("Fork axle diameter is out of bounds").range(
                    "fork_axle_diameter_mm",
                    1.,
                    50.,
                    false,
                ),
            );
        }
        if !matching_dimensions(
            self.steerer_diameter_mm,
            self.stem_steerer_clamp_diameter_mm,
        ) {
            return Err(CoreError::validation(
                "Stem steerer clamp diameter must match steerer diameter",
            )
            .mismatch(
                "stem_steerer_clamp",
                self.stem_steerer_clamp_diameter_mm,
                "steerer",
                self.steerer_diameter_mm,
            ));
        }
        if !matching_dimensions(
            self.stem_bar_clamp_diameter_mm,
            self.handlebar_clamp_diameter_mm,
        ) {
            return Err(CoreError::validation(
                "Stem bar clamp diameter must match handlebar clamp diameter",
            )
            .mismatch(
                "stem_bar_clamp",
                self.stem_bar_clamp_diameter_mm,
                "handlebar_clamp",
                self.handlebar_clamp_diameter_mm,
            ));
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct Cylinder {
    id: String,
    kind: &'static str,
    start_mm: Vector,
    end_mm: Vector,
    diameter_mm: f64,
}

pub(crate) fn handlebar_offset(front: &FrontEnd, steering: Vector) -> Vector {
    let height =
        front.upper_headset_stack_mm + front.spacer_stack_mm + front.stem_clamp_height_mm / 2.;
    let forward = [steering[2], 0., -steering[0]];
    let (sin, cos) = front.stem_angle_deg.to_radians().sin_cos();
    let direction = add(scale(forward, cos), scale(steering, sin));
    add(
        scale(steering, height),
        scale(direction, front.stem_length_mm),
    )
}

fn flat_grip_offset(front: &FrontEnd) -> Vector {
    let half = front.handlebar_width_mm / 2.;
    [
        -half * front.handlebar_sweep_deg.to_radians().tan(),
        half,
        front.handlebar_rise_mm,
    ]
}

fn drop_contact_offsets(front: &FrontEnd) -> (Vector, Vector, Vector) {
    let half = front.drop_width_mm / 2.;
    let x = 0.8 * front.drop_reach_mm;
    let z = -front.drop_depth_mm;
    let outward = -z * front.drop_flare_deg.to_radians().tan();
    ([0., half, 0.], [x, half, 0.], [x, half + outward, z])
}

pub(crate) fn hand_offset(front: &FrontEnd) -> Vector {
    let contact = match front.handlebar_kind {
        BarKind::Flat => flat_grip_offset(front),
        BarKind::Drop => {
            let (tops, hoods, drops) = drop_contact_offsets(front);
            match front.drop_hand_position {
                DropHandPosition::Tops => tops,
                DropHandPosition::Hoods => hoods,
                DropHandPosition::Drops => drops,
            }
        }
    };
    add(
        contact,
        [front.hand_offset_x_mm, 0., front.hand_offset_z_mm],
    )
}

pub fn hand_polar(hand: Vector) -> (f64, f64) {
    (hand[0].hypot(hand[2]), hand[2].atan2(hand[0]).to_degrees())
}

pub fn handlebar_distances(bar: Vector, saddle: Vector) -> (f64, f64) {
    (
        bar[0].hypot(bar[2]),
        (bar[0] - saddle[0]).hypot(bar[2] - saddle[2]),
    )
}

pub(crate) fn handlebar_from_distances(
    previous: Vector,
    old_saddle: Vector,
    saddle: Vector,
    from_bb: f64,
    from_saddle: f64,
) -> CoreResult<(f64, f64)> {
    // Keep the previous side of the line through the BB and saddle.
    let span = saddle[0].hypot(saddle[2]);
    let old_span = old_saddle[0].hypot(old_saddle[2]);
    let invalid = || {
        CoreError::geometry(
            "Handlebar distances have no stable solution on the current side of the saddle line",
        )
    };
    if span.min(old_span).min(from_bb).min(from_saddle) <= 1e-8 {
        return Err(invalid());
    }
    let side = (old_saddle[0] * previous[2] - old_saddle[2] * previous[0]) / old_span;
    if side.abs() <= 1e-8 || (from_bb - from_saddle).abs() >= span || from_bb + from_saddle <= span
    {
        return Err(invalid());
    }
    let along = ((from_bb - from_saddle) * (from_bb + from_saddle) / span + span) / 2.;
    let squared = (from_bb - along) * (from_bb + along);
    if !squared.is_finite() || squared <= 1e-16 {
        return Err(invalid());
    }
    let normal = squared.sqrt().copysign(side);
    let (ux, uz) = (saddle[0] / span, saddle[2] / span);
    Ok((ux * along - uz * normal, uz * along + ux * normal))
}

pub(crate) fn resolve(front: &FrontEnd, geometry: &Value) -> CoreResult<Value> {
    let points = &geometry["points"];
    let steering = vector(&geometry["steering_axis"])?;
    let head_top = vector(&points["head_top"])?;
    let head_bottom = vector(&points["head_bottom"])?;
    let crown = vector(&points["fork_crown"])?;
    let axle = vector(&points["front_axle"])?;
    let along = |origin, length| add(origin, scale(steering, length));
    let lateral = |origin, length| add(origin, [0., length, 0.]);

    let upper = along(head_top, front.upper_headset_stack_mm);
    let stem_base = along(upper, front.spacer_stack_mm);
    let steerer_top = along(stem_base, front.stem_clamp_height_mm);
    let stem_center = along(stem_base, front.stem_clamp_height_mm / 2.);
    let bar_center = add(head_top, handlebar_offset(front, steering));
    let half_old = front.fork_hub_old_mm / 2.;
    let steerer_diameter = front.steerer_diameter_mm;
    let bar_diameter = front.handlebar_clamp_diameter_mm;
    let blade_diameter = front.fork_blade_diameter_mm;
    let sides = [("left", 1.), ("right", -1.)];

    let mut primitives = Vec::new();
    let mut cylinder = |id: &str, start, end, diameter| {
        if distance(start, end) > 1e-9 {
            primitives.push(Cylinder {
                id: id.into(),
                kind: "cylinder",
                start_mm: start,
                end_mm: end,
                diameter_mm: diameter,
            });
        }
    };
    cylinder("fork_steerer", crown, steerer_top, steerer_diameter);
    cylinder(
        "fork_crown",
        lateral(crown, -half_old),
        lateral(crown, half_old),
        blade_diameter * 1.4,
    );
    let mut suspension_report = Value::Null;
    if let Some(suspension) = &front.suspension {
        let delta = add(crown, scale(axle, -1.));
        let axial: f64 = delta.iter().zip(steering).map(|(d, u)| d * u).sum();
        let offset = distance(delta, scale(steering, axial));
        let extended_axial = axial + suspension.compression_mm;
        let bottomed_axial = extended_axial - suspension.travel_mm;
        let exposed = suspension.travel_mm - suspension.compression_mm + bottomed_axial / 4.;
        let slider_top = along(crown, -exposed);
        let slider_end = along(crown, -axial);
        for (side, sign) in sides {
            let y = sign * half_old;
            cylinder(
                &format!("fork_stanchion_{side}"),
                lateral(crown, y),
                lateral(slider_top, y),
                blade_diameter,
            );
            cylinder(
                &format!("fork_blade_{side}"),
                lateral(slider_top, y),
                lateral(slider_end, y),
                blade_diameter * 1.25,
            );
            cylinder(
                &format!("fork_axle_lug_{side}"),
                lateral(slider_end, y),
                lateral(axle, y),
                blade_diameter,
            );
        }
        suspension_report = json!({
            "travel_mm": suspension.travel_mm,
            "compression_mm": suspension.compression_mm,
            "compression_percent": 100. * (suspension.compression_mm / suspension.travel_mm),
            "extended_axial_mm": extended_axial,
            "axial_mm": axial,
            "extended_crown_to_axle_mm": extended_axial.hypot(offset),
            "crown_to_axle_mm": distance(crown, axle),
            "bottomed_crown_to_axle_mm": bottomed_axial.hypot(offset),
        });
    } else {
        for (side, sign) in sides {
            cylinder(
                &format!("fork_blade_{side}"),
                lateral(crown, sign * half_old),
                lateral(axle, sign * half_old),
                blade_diameter,
            );
        }
    }
    cylinder("headset_lower", crown, head_bottom, steerer_diameter + 8.);
    cylinder("headset_upper", head_top, upper, steerer_diameter + 8.);
    cylinder("spacers", upper, stem_base, steerer_diameter + 6.);
    cylinder(
        "stem_steerer_clamp",
        stem_base,
        steerer_top,
        steerer_diameter + 10.,
    );
    cylinder("stem_extension", stem_center, bar_center, 24.);
    cylinder(
        "stem_bar_clamp",
        lateral(bar_center, -15.),
        lateral(bar_center, 15.),
        bar_diameter + 8.,
    );

    let mut datums = BTreeMap::from([
        ("fork_crown".to_owned(), crown),
        ("front_axle".to_owned(), axle),
        ("stem_center".to_owned(), stem_center),
        ("handlebar_center".to_owned(), bar_center),
        ("steerer_top".to_owned(), steerer_top),
    ]);
    let mut warnings = vec![
        "Generic solid envelopes; steerers, clamps, fork blades and handlebar are not manufacturing geometry.",
        "Fork/tire clearance, steering and component compatibility have not been verified.",
    ];
    match front.handlebar_kind {
        BarKind::Flat => {
            let [x, y, z] = flat_grip_offset(front);
            for (side, sign) in sides {
                let id = format!("handlebar_{side}");
                let end = add(bar_center, [x, sign * y, z]);
                cylinder(&id, bar_center, end, bar_diameter);
                datums.insert(id, end);
            }
        }
        BarKind::Drop => {
            let half = front.drop_width_mm / 2.;
            let reach = front.drop_reach_mm;
            let depth = front.drop_depth_mm;
            let outward = depth * front.drop_flare_deg.to_radians().tan();
            let (tops, hoods, _) = drop_contact_offsets(front);
            for (side, sign) in sides {
                let point = |x, y, z| add(bar_center, [x, sign * y, z]);
                let shoulder = point(tops[0], tops[1], tops[2]);
                let hood = point(hoods[0], hoods[1], hoods[2]);
                // A half ellipse joins the horizontal hood and tail tangentially.
                let curve: [Vector; 9] = std::array::from_fn(|i| {
                    let (sin, cos) = (std::f64::consts::PI * i as f64 / 8.).sin_cos();
                    point(
                        reach * (0.8 + 0.2 * sin),
                        half + outward * (1. - cos) / 2.,
                        -depth * (1. - cos) / 2.,
                    )
                });
                let tail = point(0.8 * reach - front.drop_tail_mm, half + outward, -depth);
                let mut path = vec![bar_center, shoulder, hood];
                path.extend_from_slice(&curve[1..]);
                path.push(tail);
                for (i, segment) in path.windows(2).enumerate() {
                    cylinder(
                        &format!("handlebar_{side}_{i:02}"),
                        segment[0],
                        segment[1],
                        bar_diameter,
                    );
                }
                datums.extend([
                    (format!("handlebar_{side}"), tail),
                    (format!("handlebar_{side}_shoulder"), shoulder),
                    (format!("handlebar_{side}_hood"), hood),
                    (format!("handlebar_{side}_nose"), curve[4]),
                    (format!("handlebar_{side}_drop"), curve[8]),
                ]);
            }
            warnings.push("Drop handlebar is a generic segmented centerline envelope, not a smooth manufactured tube.");
        }
    }
    let [x, y, z] = hand_offset(front);
    for (side, sign) in sides {
        datums.insert(format!("hand_{side}"), add(bar_center, [x, sign * y, z]));
    }
    if datums
        .values()
        .flatten()
        .any(|coordinate| !coordinate.is_finite())
        || primitives.iter().any(|primitive| {
            primitive
                .start_mm
                .iter()
                .chain(&primitive.end_mm)
                .any(|coordinate| !coordinate.is_finite())
                || !primitive.diameter_mm.is_finite()
        })
    {
        return Err(CoreError::geometry(
            "Resolved front-end coordinates must be finite",
        ));
    }
    let mut result = json!({"datums": datums, "primitives": primitives, "warnings": warnings});
    if !suspension_report.is_null() {
        result["suspension"] = suspension_report;
        result["warnings"].as_array_mut().unwrap().push(json!(
            "Suspension fork uses a static telescopic envelope with assumed slider and axle-lug geometry."
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_bar_obeys_reach_depth_width_flare_and_segment_continuity() {
        let front = FrontEnd {
            handlebar_kind: BarKind::Drop,
            drop_width_mm: 440.,
            drop_reach_mm: 80.,
            drop_depth_mm: 130.,
            drop_flare_deg: 15.,
            drop_tail_mm: 65.,
            upper_headset_stack_mm: 0.,
            spacer_stack_mm: 0.,
            ..FrontEnd::default()
        };
        let result = resolve(&front, &json!({
            "points": {"head_top":[0,0,100], "head_bottom":[0,0,60], "fork_crown":[0,0,50], "front_axle":[0,0,0]},
            "steering_axis": [0,0,1],
        })).unwrap();
        let datums = &result["datums"];
        let datum = |name| vector(&datums[name]).unwrap();
        let center = datum("handlebar_center");
        let left = datum("handlebar_left_shoulder");
        let right = datum("handlebar_right_shoulder");
        let drop = datum("handlebar_left_drop");
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-10);
        close(left[1] - right[1], 440.);
        close(datum("handlebar_left_nose")[0] - center[0], 80.);
        close(center[2] - drop[2], 130.);
        close(drop[1] - left[1], 130. * 15_f64.to_radians().tan());
        close(drop[0] - datum("handlebar_left")[0], 65.);
        let primitives = result["primitives"].as_array().unwrap();
        assert!(!primitives
            .iter()
            .any(|item| item["id"] == "spacers" || item["id"] == "headset_upper"));
        let left_segments: Vec<_> = primitives
            .iter()
            .filter(|item| item["id"].as_str().unwrap().starts_with("handlebar_left_"))
            .collect();
        assert_eq!(left_segments.len(), 11);
        assert_eq!(left_segments[0]["start_mm"], datums["handlebar_center"]);
        assert_eq!(left_segments[10]["end_mm"], datums["handlebar_left"]);
        assert!(left_segments
            .windows(2)
            .all(|pair| pair[0]["end_mm"] == pair[1]["start_mm"]));
    }
}
