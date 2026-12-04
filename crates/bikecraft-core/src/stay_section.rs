//! Non-round and tapered stay sections (#166).
//!
//! A stay without `section` keeps its round `diameter_mm` along the whole
//! developed centreline. With `section`, the outer shape is an ellipse (or a
//! circle) whose two axes are dimensioned as a catalogue drawing prints them:
//! `side_mm` lies in the side view, normal to the centreline, and `plan_mm`
//! across it, in plan. Stations are measured along the developed centreline
//! from the uncut tip of the tube, which sits at the dropout end. Between
//! stations the axes vary linearly; beyond the first and last station they
//! stay constant. The wall is the stay's `wall_mm` everywhere.
use crate::stay_deformation::{
    face_direction, outlines_cross, press_section, Deformation, Pressed, HOLD_INTERVAL_MM,
    MIN_BORE_MM, Q, TRANSITION_PLANES,
};
use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;

type P = [f64; 3];

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: P) -> CoreResult<P> {
    let n = dot(a, a).sqrt();
    if n < 1e-8 {
        Err(CoreError::geometry("Degenerate stay path"))
    } else {
        Ok(mul(a, 1. / n))
    }
}
fn vector(value: &Value) -> P {
    [0, 1, 2].map(|i| value[i].as_f64().unwrap_or(f64::NAN))
}
fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}
fn is_zero(value: &f64) -> bool {
    *value == 0.
}

/// Assumptions a section may declare when its source leaves them unpublished.
pub const ASSUMPTIONS: [&str; 3] = ["orientation", "transition", "extent"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SectionStation {
    pub from_tip_mm: f64,
    pub side_mm: f64,
    pub plan_mm: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StaySection {
    pub stations: Vec<SectionStation>,
    /// Rotation of the side axis about the centreline, towards the plan axis
    /// of the left stay. Mirrored stays carry the opposite sign.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub clock_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Section properties the source does not publish and the model assumes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
}

impl StaySection {
    /// A constant round section: the shape a deformed round stay starts from.
    pub fn round(diameter: f64) -> Self {
        StaySection {
            stations: vec![SectionStation {
                from_tip_mm: 0.,
                side_mm: diameter,
                plan_mm: diameter,
            }],
            clock_deg: 0.,
            source: None,
            assumed: vec![],
        }
    }

    pub fn validate(&self, wall: f64) -> CoreResult<()> {
        let bad = |message: &str| Err(CoreError::validation(message));
        if self.stations.is_empty() || self.stations.len() > 8 {
            return bad("A stay section needs one to eight stations");
        }
        for station in &self.stations {
            if !station.from_tip_mm.is_finite()
                || !(0. ..=2000.).contains(&station.from_tip_mm)
                || [station.side_mm, station.plan_mm]
                    .iter()
                    .any(|x| !x.is_finite() || *x <= 2. || *x >= 80.)
            {
                return bad("Invalid stay section station");
            }
            if 2. * wall >= station.side_mm.min(station.plan_mm) {
                return bad("Stay wall must be below the smaller section semi-axis");
            }
        }
        if self
            .stations
            .windows(2)
            .any(|pair| pair[0].from_tip_mm >= pair[1].from_tip_mm)
        {
            return bad("Stay section stations must increase from the tip");
        }
        if !self.clock_deg.is_finite() || self.clock_deg.abs() > 90. {
            return bad("Stay section clocking must lie within ±90°");
        }
        if self.source.as_ref().is_some_and(|s| s.len() > 160) {
            return bad("Invalid stay section source");
        }
        if self.assumed.len() > ASSUMPTIONS.len()
            || self
                .assumed
                .iter()
                .any(|a| !ASSUMPTIONS.contains(&a.as_str()))
            || self
                .assumed
                .iter()
                .enumerate()
                .any(|(i, a)| self.assumed[..i].contains(a))
        {
            return bad("Invalid stay section assumption");
        }
        Ok(())
    }

    pub fn envelope(&self) -> f64 {
        self.stations
            .iter()
            .map(|s| s.side_mm.max(s.plan_mm))
            .fold(0., f64::max)
    }

    pub fn kind(&self) -> &'static str {
        if self.stations.iter().all(|s| s.side_mm == s.plan_mm) {
            "round"
        } else {
            "oval"
        }
    }

    /// Side and plan dimensions at a distance from the uncut tip.
    pub fn dims(&self, from_tip: f64) -> (f64, f64) {
        let first = &self.stations[0];
        let last = self.stations.last().unwrap();
        if from_tip <= first.from_tip_mm {
            return (first.side_mm, first.plan_mm);
        }
        if from_tip >= last.from_tip_mm {
            return (last.side_mm, last.plan_mm);
        }
        let i = self
            .stations
            .windows(2)
            .position(|pair| from_tip <= pair[1].from_tip_mm)
            .unwrap();
        let (a, b) = (&self.stations[i], &self.stations[i + 1]);
        let t = (from_tip - a.from_tip_mm) / (b.from_tip_mm - a.from_tip_mm);
        (
            a.side_mm + (b.side_mm - a.side_mm) * t,
            a.plan_mm + (b.plan_mm - a.plan_mm) * t,
        )
    }
}

fn annulus_area(side: f64, plan: f64, wall: f64) -> f64 {
    let (a, b) = (side / 2., plan / 2.);
    PI * (a * b - (a - wall) * (b - wall))
}

/// Point and unit tangent of a resolved line/arc path at a station.
pub(crate) fn path_frame(segments: &[Value], s: f64) -> CoreResult<(P, P)> {
    let segment = segments
        .iter()
        .find(|segment| s <= number(&segment["s1_mm"]) + 1e-9)
        .unwrap_or_else(|| segments.last().unwrap());
    let (s0, s1) = (number(&segment["s0_mm"]), number(&segment["s1_mm"]));
    let fraction = if s1 > s0 {
        ((s - s0) / (s1 - s0)).clamp(0., 1.)
    } else {
        0.
    };
    let start = vector(&segment["start_mm"]);
    if segment["kind"] == "arc" {
        let center = vector(&segment["center_mm"]);
        let normal = vector(&segment["normal"]);
        let angle = number(&segment["angle_rad"]) * fraction;
        let radial = sub(start, center);
        let turned = add(
            mul(radial, angle.cos()),
            mul(cross(normal, radial), angle.sin()),
        );
        Ok((add(center, turned), unit(cross(normal, turned))?))
    } else {
        let end = vector(&segment["end_mm"]);
        Ok((
            add(start, mul(sub(end, start), fraction)),
            unit(sub(end, start))?,
        ))
    }
}

/// The stay section frame: `axis_u` is the side axis, `axis_v` the plan axis.
pub(crate) fn frame(tangent: P, clock_deg: f64) -> CoreResult<(P, P)> {
    let reference = if tangent[1].abs() < 0.9 {
        [0., 1., 0.]
    } else {
        [0., 0., 1.]
    };
    let u = unit(cross(reference, tangent))?;
    let v = cross(tangent, u);
    Ok(rotate(u, v, clock_deg))
}

fn rotate(u: P, v: P, clock_deg: f64) -> (P, P) {
    if clock_deg == 0. {
        return (u, v);
    }
    let (sin, cos) = clock_deg.to_radians().sin_cos();
    (
        add(mul(u, cos), mul(v, sin)),
        add(mul(v, cos), mul(u, -sin)),
    )
}

fn section_value(kind: &str, side: f64, plan: f64, wall: f64) -> Value {
    json!({"kind":kind,"width_mm":side,"height_mm":plan,"wall_mm":wall})
}

fn segment_at(segments: &[Value], s: f64) -> &Value {
    segments
        .iter()
        .find(|segment| s <= number(&segment["s1_mm"]) + 1e-9)
        .unwrap_or_else(|| segments.last().unwrap())
}

fn dedup(values: &mut Vec<f64>) {
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
}

/// The stay's deformations (#167) along its resolved centreline.
struct Pressing<'a> {
    length: f64,
    tip_cut: f64,
    inboard: f64,
    zones: Vec<(usize, &'a Deformation, Vec<f64>)>,
}

impl<'a> Pressing<'a> {
    fn new(
        segments: &[Value],
        length: f64,
        tip_cut: f64,
        section: &StaySection,
        deformations: &'a [Deformation],
    ) -> CoreResult<Self> {
        let mut pressing = Pressing {
            length,
            tip_cut,
            inboard: 0.,
            zones: vec![],
        };
        if deformations.is_empty() {
            return Ok(pressing);
        }
        let (middle, _) = path_frame(segments, length / 2.)?;
        if middle[1].abs() < 1. {
            return Err(CoreError::geometry(
                "A deformation needs a stay that leaves the centre plane",
            ));
        }
        pressing.inboard = if middle[1] > 0. { -1. } else { 1. };
        let margin = section.envelope();
        for (index, deformation) in deformations.iter().enumerate() {
            let (start, end) = deformation.zone();
            if start < tip_cut + margin - 1e-9 || end > tip_cut + length - margin + 1e-9 {
                return Err(CoreError::validation(
                    "A stay deformation must lie inside the tube, one section envelope from each end",
                ));
            }
            let t = deformation.transition();
            let mut edges: Vec<f64> = [start, start + t, end - t, end]
                .iter()
                .map(|f| length - (f - tip_cut))
                .collect();
            dedup(&mut edges);
            pressing.zones.push((index, deformation, edges));
        }
        Ok(pressing)
    }

    fn knots(&self) -> Vec<f64> {
        self.zones
            .iter()
            .flat_map(|(_, _, edges)| edges.iter().copied())
            .collect()
    }

    fn samples(&self) -> Vec<f64> {
        let mut result = vec![];
        for (_, _, edges) in &self.zones {
            let pairs = edges.len() - 1;
            for (k, pair) in edges.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                let n = if k == 0 || k == pairs - 1 {
                    TRANSITION_PLANES
                } else {
                    (((b - a) / HOLD_INTERVAL_MM).ceil() as usize).max(1)
                };
                result.extend((1..n).map(|i| a + (b - a) * i as f64 / n as f64));
            }
        }
        result
    }

    fn active(&self, s: f64) -> Option<(usize, &'a Deformation, f64)> {
        let from_tip = self.length - s + self.tip_cut;
        for (index, deformation, edges) in &self.zones {
            if edges[0] - 1e-9 <= s && s <= edges[edges.len() - 1] + 1e-9 {
                let depth = deformation.depth_at(from_tip);
                if depth > 0. {
                    return Some((*index, *deformation, depth));
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn press(
        &self,
        s: f64,
        tangent: P,
        u: P,
        v: P,
        side: f64,
        plan: f64,
        wall: f64,
    ) -> CoreResult<Option<(usize, f64, Q, Pressed)>> {
        let Some((index, deformation, depth)) = self.active(s) else {
            return Ok(None);
        };
        let direction = face_direction(tangent, u, v, self.inboard, deformation.face_deg)?;
        let pressed = press_section(
            side / 2.,
            plan / 2.,
            wall,
            direction,
            depth,
            deformation.radius(),
        );
        Ok(Some((index, depth, direction, pressed)))
    }
}

/// Add the declared section and deformations to a resolved stay: per-plane
/// sections on the drawing samples, a loft for CAD and the material volume.
pub(crate) fn apply(
    resolved: &mut Value,
    section: &StaySection,
    wall: f64,
    tip_cut: f64,
    deformations: &[Deformation],
) -> CoreResult<()> {
    let segments = resolved["segments"].as_array().unwrap().clone();
    let length = number(&resolved["length_mm"]);
    let kind = section.kind();
    let pressing = Pressing::new(&segments, length, tip_cut, section, deformations)?;
    let from_tip = |s: f64| length - s + tip_cut;
    let dims = |s: f64| section.dims(from_tip(s));
    let value = |s: f64, tangent: P, u: P, v: P| -> CoreResult<Value> {
        let (side, plan) = dims(s);
        Ok(match pressing.press(s, tangent, u, v, side, plan, wall)? {
            None => section_value(kind, side, plan, wall),
            Some((index, depth, direction, pressed)) => json!({
                "kind":"outline","width_mm":side,"height_mm":plan,"wall_mm":wall,
                "deformation":index,"depth_mm":depth,"direction":direction,
                "outer":pressed.outer,"inner":pressed.inner,"area_mm2":pressed.area}),
        })
    };
    // Material knots: path joints, section stations and deformation edges.
    let mut knots = vec![0., length];
    for segment in &segments {
        knots.extend([number(&segment["s0_mm"]), number(&segment["s1_mm"])]);
    }
    let mut stations = Vec::new();
    for station in &section.stations {
        let s = length - (station.from_tip_mm - tip_cut);
        if s > 0. && s < length {
            knots.push(s);
        }
        stations.push(json!({"from_tip_mm":station.from_tip_mm,"s_mm":s,
            "side_mm":station.side_mm,"plan_mm":station.plan_mm}));
    }
    knots.extend(pressing.knots());
    dedup(&mut knots);
    let mut samples = knots.clone();
    samples.extend(pressing.samples());
    for segment in &segments {
        if segment["kind"] == "arc" {
            let angle = number(&segment["angle_rad"]);
            let (s0, s1) = (number(&segment["s0_mm"]), number(&segment["s1_mm"]));
            let n = ((angle / 5_f64.to_radians()).ceil() as usize).max(2);
            samples.extend((1..n).map(|i| s0 + (s1 - s0) * i as f64 / n as f64));
        }
    }
    dedup(&mut samples);
    if samples.len() > 300 {
        return Err(CoreError::geometry(
            "Stay section requires more than 300 loft planes",
        ));
    }
    // A pressed section's centroid leaves the centreline: on a bend the
    // material nearer the bend centre sweeps a shorter path (Pappus).
    let pressed_area = |s: f64, segment: &Value| -> CoreResult<f64> {
        let (origin, tangent) = path_frame(&segments, s)?;
        let (u, v) = frame(tangent, section.clock_deg)?;
        let (side, plan) = dims(s);
        let Some((_, _, _, pressed)) = pressing.press(s, tangent, u, v, side, plan, wall)? else {
            return Ok(annulus_area(side, plan, wall));
        };
        let mut area = pressed.area;
        if segment["kind"] == "arc" {
            let toward = unit(sub(vector(&segment["center_mm"]), origin))?;
            area -= (pressed.moment[0] * dot(toward, u) + pressed.moment[1] * dot(toward, v))
                / number(&segment["radius_mm"]);
        }
        Ok(area)
    };
    // Linear axes give a quadratic area: Simpson is exact on each interval,
    // and a centred section adds no curved-path correction (Pappus).
    let mut volume = 0.;
    for pair in knots.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if pressing.active((a + b) / 2.).is_none() {
            let area = |s: f64| {
                let (side, plan) = dims(s);
                annulus_area(side, plan, wall)
            };
            volume += (b - a) / 6. * (area(a) + 4. * area((a + b) / 2.) + area(b));
            continue;
        }
        let segment = segment_at(&segments, (a + b) / 2.);
        let panels: Vec<f64> = samples
            .iter()
            .copied()
            .filter(|s| a - 1e-9 <= *s && *s <= b + 1e-9)
            .collect();
        for panel in panels.windows(2) {
            let (p, q) = (panel[0], panel[1]);
            volume += (q - p) / 6.
                * (pressed_area(p, segment)?
                    + 4. * pressed_area((p + q) / 2., segment)?
                    + pressed_area(q, segment)?);
        }
    }
    let loft = samples
        .iter()
        .map(|&s| {
            let (origin, tangent) = path_frame(&segments, s)?;
            let (u, v) = frame(tangent, section.clock_deg)?;
            Ok(
                json!({"s_mm":s,"origin_mm":origin,"tangent":tangent,"axis_u":u,"axis_v":v,
                "section":value(s, tangent, u, v)?}),
            )
        })
        .collect::<CoreResult<Vec<_>>>()?;
    for station in resolved["sections"].as_array_mut().unwrap() {
        let s = number(&station["s_mm"]);
        let (u, v) = rotate(
            vector(&station["axis_u"]),
            vector(&station["axis_v"]),
            section.clock_deg,
        );
        let tangent = vector(&station["tangent"]);
        station["axis_u"] = json!(u);
        station["axis_v"] = json!(v);
        station["section"] = value(s, tangent, u, v)?;
    }
    let mut resolved_deformations = vec![];
    for (index, deformation, edges) in &pressing.zones {
        let t = deformation.transition();
        let (start, end) = deformation.zone();
        let mut bores = vec![];
        for f in [start + t, deformation.from_tip_mm, end - t] {
            let s = length - (f - tip_cut);
            let (_, tangent) = path_frame(&segments, s)?;
            let (u, v) = frame(tangent, section.clock_deg)?;
            let (side, plan) = dims(s);
            let (_, _, _, pressed) = pressing
                .press(s, tangent, u, v, side, plan, wall)?
                .expect("a deformation presses inside its hold");
            if pressed.bore < MIN_BORE_MM {
                return Err(CoreError::validation(
                    "The deformation collapses the stay bore",
                ));
            }
            if outlines_cross(&pressed.outer, &pressed.inner) {
                return Err(CoreError::validation(
                    "The deformation folds the stay section",
                ));
            }
            bores.push(pressed.bore);
        }
        let s = length - (deformation.from_tip_mm - tip_cut);
        let (centre, tangent) = path_frame(&segments, s)?;
        let (u, v) = frame(tangent, section.clock_deg)?;
        let local = face_direction(tangent, u, v, pressing.inboard, deformation.face_deg)?;
        let direction = [0, 1, 2].map(|k| local[0] * u[k] + local[1] * v[k]);
        resolved_deformations.push(json!({
            "index":index,"shape":deformation.shape.name(),"from_tip_mm":deformation.from_tip_mm,
            "length_mm":deformation.length_mm,"transition_mm":t,"depth_mm":deformation.depth_mm,
            "radius_mm":deformation.radius_mm,"face_deg":deformation.face_deg,
            "s_start_mm":edges[0],"s_end_mm":edges[edges.len() - 1],"centre_s_mm":s,"centre_mm":centre,
            "direction":direction,
            "minimum_bore_mm":bores.iter().copied().fold(f64::INFINITY, f64::min)}));
    }
    let minimum = section
        .stations
        .iter()
        .map(|s| s.side_mm.min(s.plan_mm))
        .fold(f64::INFINITY, f64::min);
    let ends = [dims(0.), dims(length)];
    let mut method =
        "Simpson integration of the linear elliptic annulus; exact for centred sections"
            .to_string();
    if !pressing.zones.is_empty() {
        method.push_str(". Pressed planes: composite Simpson over the exact annulus less the polygon area the die removes, with the centroid shift on bends");
    }
    resolved["diameter_mm"] = json!(section.envelope());
    resolved["section_profile"] = json!({
        "kind":kind,"clock_deg":section.clock_deg,"source":section.source,
        "assumed":section.assumed,"stations":stations,"wall_mm":wall,
        "envelope_mm":section.envelope(),"minimum_dimension_mm":minimum,
        "start_section_mm":[ends[0].0,ends[0].1],"end_section_mm":[ends[1].0,ends[1].1],
        "tip_cut_mm":tip_cut,"volume_mm3":volume,
        "loft":{"path":{"segments":segments,"length_mm":length},
            "stations":knots.iter().map(|s| json!({"s_mm":s})).collect::<Vec<_>>(),
            "sections":loft,"volume_mm3":volume,
            "volume_method":method}
    });
    if !pressing.zones.is_empty() {
        resolved["section_profile"]["deformations"] = json!(resolved_deformations);
        resolved["section_profile"]["inboard"] = json!(pressing.inboard);
    }
    Ok(())
}

/// The section a catalogue record publishes, as the stay's nominal round
/// diameter and an optional profile. Values come only from the record:
/// `oval_axes: "side_plan"` states that the first oval dimension is drawn in
/// the side view; otherwise the larger axis is placed in the side view and
/// the orientation is declared assumed. A published taper (`taper_length_mm`
/// to `tip_diameter_mm`) runs linearly from the tip. Without a taper an oval
/// applies over the whole tube; with one, Columbus-style tables that print
/// the round OD and the oval separately leave the oval's extent and its
/// transition unpublished, and the model declares both assumed.
pub fn published(record: &Value) -> CoreResult<(f64, Option<StaySection>)> {
    let positive = |key: &str| record[key].as_f64().filter(|x| x.is_finite() && *x > 0.);
    let od = positive("od_mm");
    let oval = record["oval_mm"].as_array().and_then(|pair| {
        let a = pair.first()?.as_f64()?;
        let b = pair.get(1)?.as_f64()?;
        (pair.len() == 2 && a > 0. && b > 0.).then_some((a, b))
    });
    let mut assumed = Vec::new();
    let (side, plan) = match (oval, od) {
        (Some((a, b)), _) => {
            if record["oval_axes"] == "side_plan" {
                (a, b)
            } else {
                assumed.push("orientation".to_string());
                (a.max(b), a.min(b))
            }
        }
        (None, Some(d)) => (d, d),
        (None, None) => {
            return Err(CoreError::validation(
                "The catalogue record publishes no stay section",
            ))
        }
    };
    let diameter = od.unwrap_or(side.max(plan));
    let source = match (
        record["source_id"].as_str(),
        record["section_page"].as_u64(),
    ) {
        (Some(id), Some(page)) => Some(format!("{id} p. {page}")),
        _ => None,
    };
    let mut stations = vec![];
    if let (Some(tip), Some(taper)) = (positive("tip_diameter_mm"), positive("taper_length_mm")) {
        stations.push(SectionStation {
            from_tip_mm: 0.,
            side_mm: tip,
            plan_mm: tip,
        });
        if oval.is_some() && od.is_some() {
            assumed.extend(["transition".to_string(), "extent".to_string()]);
        }
        stations.push(SectionStation {
            from_tip_mm: taper,
            side_mm: side,
            plan_mm: plan,
        });
    } else if oval.is_some() {
        if od.is_some() {
            assumed.push("extent".to_string());
        }
        stations.push(SectionStation {
            from_tip_mm: 0.,
            side_mm: side,
            plan_mm: plan,
        });
    } else {
        // A constant round tube needs no section; an unpublished taper
        // length leaves the printed tip diameter unapplied.
        return Ok((diameter, None));
    }
    Ok((
        diameter,
        Some(StaySection {
            stations,
            clock_deg: 0.,
            source,
            assumed,
        }),
    ))
}

/// Outer and inner semi-axes of a resolved stay plane: its own section, else
/// the stay's round or bridge section.
pub fn semi_axes(stay: &Value, plane: &Value) -> (f64, f64) {
    let section = &plane["section"];
    if section.is_object() {
        return (
            number(&section["width_mm"]) / 2.,
            number(&section["height_mm"]) / 2.,
        );
    }
    let radial = number(&stay["diameter_mm"]) / 2.;
    let normal = stay["normal_diameter_mm"]
        .as_f64()
        .map_or(radial, |value| value / 2.);
    (radial, normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dedacciai() -> StaySection {
        StaySection {
            stations: vec![
                SectionStation {
                    from_tip_mm: 0.,
                    side_mm: 12.5,
                    plan_mm: 12.5,
                },
                SectionStation {
                    from_tip_mm: 270.,
                    side_mm: 30.,
                    plan_mm: 16.,
                },
            ],
            clock_deg: 0.,
            source: Some("dedacciai-steel-2025 p. 11".into()),
            assumed: vec![],
        }
    }

    #[test]
    fn dimensions_interpolate_and_hold() {
        let s = dedacciai();
        s.validate(0.7).unwrap();
        assert_eq!(s.dims(-5.), (12.5, 12.5));
        assert_eq!(s.dims(135.), (21.25, 14.25));
        assert_eq!(s.dims(400.), (30., 16.));
        assert_eq!(s.kind(), "oval");
        assert_eq!(s.envelope(), 30.);
        assert!(s.validate(6.3).is_err());
        let mut bad = s.clone();
        bad.assumed = vec!["orientation".into(), "orientation".into()];
        assert!(bad.validate(0.7).is_err());
    }

    #[test]
    fn straight_volume_is_exact() {
        let s = dedacciai();
        let mut resolved = json!({"length_mm":400.,"segments":[{"kind":"line","start_mm":[0.,0.,0.],
            "end_mm":[-400.,0.,0.],"s0_mm":0.,"s1_mm":400.}],"sections":[]});
        apply(&mut resolved, &s, 0.7, 0., &[]).unwrap();
        let profile = &resolved["section_profile"];
        // Constant oval over 130 mm, then a linear taper over 270 mm.
        let constant = annulus_area(30., 16., 0.7) * 130.;
        let taper = {
            let f = |t: f64| annulus_area(12.5 + 17.5 * t, 12.5 + 3.5 * t, 0.7);
            270. / 6. * (f(0.) + 4. * f(0.5) + f(1.))
        };
        let v = profile["volume_mm3"].as_f64().unwrap();
        assert!((v - constant - taper).abs() < 1e-9);
        let first = &profile["loft"]["sections"][0];
        // A chain stay runs rearwards: its side axis is vertical.
        assert_eq!(first["axis_u"], json!([0., 0., 1.]));
        assert_eq!(first["section"]["width_mm"], json!(30.));
    }
}
