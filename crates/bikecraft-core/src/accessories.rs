//! Tube-relative attachment layouts and generic study solids.
use crate::{
    interfaces::{add, cross, distance, scale, unit, vector, Vector},
    models::FrameSpec,
    tubing::{sample_section, TubeOverride},
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Mount {
    id: String,
    tube: String,
    reference: String,
    distance_mm: f64,
    clock_deg: f64,
    count: u8,
    spacing_mm: f64,
    boss_diameter_mm: f64,
    boss_height_mm: f64,
    equipment: String,
    bottle_diameter_mm: f64,
    bottle_height_mm: f64,
    bottle_offset_mm: f64,
}

impl Default for Mount {
    fn default() -> Self {
        Self {
            id: String::new(),
            tube: "down_tube".into(),
            reference: "start".into(),
            distance_mm: 130.,
            clock_deg: 90.,
            count: 2,
            spacing_mm: 64.,
            boss_diameter_mm: 10.,
            boss_height_mm: 6.,
            equipment: "bottle".into(),
            bottle_diameter_mm: 74.,
            bottle_height_mm: 190.,
            bottle_offset_mm: -20.,
        }
    }
}

pub(crate) fn validate(mounts: &[Mount]) -> CoreResult<()> {
    let mut ids = HashSet::new();
    if mounts.len() > 24 || mounts.iter().any(|m| !ids.insert(&m.id)) {
        return Err(CoreError::validation(
            "Accessory mounts require unique IDs and at most 24 patterns.",
        ));
    }
    for m in mounts {
        let mut bytes = m.id.bytes();
        if m.id.len() > 32
            || !bytes.next().is_some_and(|b| b.is_ascii_lowercase())
            || bytes.any(|b| !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
            || !matches!(
                m.tube.as_str(),
                "down_tube" | "top_tube" | "seat_tube" | "head_tube" | "fork_left" | "fork_right"
            )
            || !matches!(m.reference.as_str(), "start" | "end")
            || !matches!(m.equipment.as_str(), "bosses" | "cage" | "bottle")
            || !(1..=3).contains(&m.count)
            || [
                (m.distance_mm, 0., 2000.),
                (m.clock_deg, -180., 180.),
                (m.spacing_mm, 20., 160.),
                (m.boss_diameter_mm, 7., 20.),
                (m.boss_height_mm, 1., 30.),
                (m.bottle_diameter_mm, 35., 150.),
                (m.bottle_height_mm, 60., 400.),
                (m.bottle_offset_mm, -120., 120.),
            ]
            .into_iter()
            .any(|(value, min, max)| !(min..=max).contains(&value))
        {
            return Err(CoreError::validation("Invalid accessory mount parameters"));
        }
    }
    Ok(())
}

const LEFT: Vector = [0., 1., 0.];
fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}
fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn number(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved accessory dimension"))
}
fn angle(a: Vector, b: Vector) -> f64 {
    distance(cross(a, b), [0.; 3]).atan2(dot(a, b))
}

pub(crate) enum Piece {
    Line(Vector, Vector),
    Arc {
        entry: Vector,
        center: Vector,
        normal: Vector,
        radius: f64,
        angle: f64,
    },
}
impl Piece {
    fn length(&self) -> f64 {
        match *self {
            Self::Line(a, b) => distance(a, b),
            Self::Arc { radius, angle, .. } => radius * angle,
        }
    }

    fn at(&self, s: f64) -> CoreResult<(Vector, Vector)> {
        match *self {
            Self::Line(a, b) => {
                let tangent = unit(sub(b, a))?;
                Ok((add(a, scale(tangent, s)), tangent))
            }
            Self::Arc {
                entry,
                center,
                normal,
                radius,
                ..
            } => {
                let radial = sub(entry, center);
                let (sn, cs) = (s / radius).sin_cos();
                let rotated = add(scale(radial, cs), scale(cross(normal, radial), sn));
                Ok((add(center, rotated), unit(cross(normal, rotated))?))
            }
        }
    }
}

pub(crate) enum Host<'a> {
    Standard(Vec<Piece>, f64),
    TaperedHead(Piece, [f64; 2]),
    Custom(&'a TubeOverride, Vector, Vector, f64),
}

pub(crate) struct TubeSample {
    pub(crate) origin: Vector,
    pub(crate) tangent: Vector,
    section: Option<Value>,
    radius: f64,
}
impl TubeSample {
    pub(crate) fn surface_radius(&self, outward: Vector) -> CoreResult<f64> {
        match &self.section {
            Some(section) => section_radius(section, outward),
            None => Ok(self.radius),
        }
    }
}

impl<'a> Host<'a> {
    pub(crate) fn for_tube(
        tube: &str,
        geometry: &Value,
        spec: &'a FrameSpec,
        frontend: &Value,
    ) -> CoreResult<Self> {
        if tube == "top_tube" && !spec.has_top_tube() {
            return Err(CoreError::geometry(
                "The standard top tube is absent from this topology",
            ));
        }
        if tube == "down_tube" && !spec.has_down_tube() {
            return Err(CoreError::geometry(
                "The standard down tube is absent from this topology",
            ));
        }
        let points = &geometry["points"];
        let host = &geometry["tubes"][tube];
        if let Some(stock) = spec.tube_overrides.get(tube) {
            let (a, b) = if tube == "seat_tube" {
                (&points["bb"], &points["seat_top"])
            } else {
                (&host["start"], &host["end"])
            };
            return Ok(Self::Custom(
                stock,
                vector(a)?,
                vector(b)?,
                number(&geometry["tubing"][tube]["path"]["length_mm"])?,
            ));
        }
        if tube == "seat_tube" {
            let curve = &geometry["seat_curve"];
            let [start, corner, end] = [
                vector(&curve["points"][0])?,
                vector(&curve["points"][1])?,
                vector(&curve["points"][2])?,
            ];
            let pieces = if let Some(radius) = curve["radius"].as_f64() {
                let samples = curve["samples"].as_array().unwrap();
                let entry = vector(&samples[1])?;
                let exit = vector(&samples[samples.len() - 2])?;
                let incoming = unit(sub(corner, start))?;
                let outgoing = unit(sub(end, corner))?;
                let normal = unit(cross(incoming, outgoing))?;
                let center = add(entry, scale(cross(normal, incoming), radius));
                vec![
                    Piece::Line(start, entry),
                    Piece::Arc {
                        entry,
                        center,
                        normal,
                        radius,
                        angle: angle(incoming, outgoing),
                    },
                    Piece::Line(exit, end),
                ]
            } else {
                vec![Piece::Line(start, corner), Piece::Line(corner, end)]
            };
            return Ok(Self::Standard(pieces, spec.seat_od / 2.));
        }
        if tube == "head_tube" {
            return Ok(Self::TaperedHead(
                Piece::Line(
                    vector(&points["head_bottom"])?,
                    vector(&points["head_top"])?,
                ),
                spec.head_diameters().map(|d| d / 2.),
            ));
        }
        let (a, b, diameter) = match tube {
            "fork_left" | "fork_right" => {
                let id = format!("fork_blade_{}", &tube[5..]);
                let blade = frontend["primitives"]
                    .as_array()
                    .and_then(|p| p.iter().find(|p| p["id"] == id))
                    .ok_or_else(|| CoreError::geometry("Fork mounts require a mounted fork."))?;
                (
                    &blade["start_mm"],
                    &blade["end_mm"],
                    number(&blade["diameter_mm"])?,
                )
            }
            _ => (&host["start"], &host["end"], number(&host["stock"]["od"])?),
        };
        Ok(Self::Standard(
            vec![Piece::Line(vector(a)?, vector(b)?)],
            diameter / 2.,
        ))
    }

    pub(crate) fn length(&self) -> f64 {
        match self {
            Self::Standard(pieces, _) => pieces.iter().map(Piece::length).sum(),
            Self::Custom(_, _, _, length) => *length,
            Self::TaperedHead(piece, _) => piece.length(),
        }
    }

    pub(crate) fn sample(&self, mut s: f64) -> CoreResult<TubeSample> {
        let (origin, tangent, section, fallback) = match self {
            Self::Custom(stock, start, end, _) => {
                let section = sample_section(stock, *start, *end, s)?;
                (
                    vector(&section["origin_mm"])?,
                    vector(&section["tangent"])?,
                    Some(section),
                    0.,
                )
            }
            Self::TaperedHead(piece, [lower, upper]) => {
                let length = piece.length();
                if s > length + 1e-9 {
                    return Err(CoreError::geometry("Accessory station exceeds tube"));
                }
                let station = s.clamp(0., length);
                let (origin, tangent) = piece.at(station)?;
                (
                    origin,
                    tangent,
                    None,
                    lower + (upper - lower) * station / length,
                )
            }
            Self::Standard(pieces, radius) => {
                let piece = pieces
                    .iter()
                    .find(|piece| {
                        if s <= piece.length() + 1e-9 {
                            true
                        } else {
                            s -= piece.length();
                            false
                        }
                    })
                    .ok_or_else(|| CoreError::geometry("Accessory station exceeds tube"))?;
                let (origin, tangent) = piece.at(s.clamp(0., piece.length()))?;
                (origin, tangent, None, *radius)
            }
        };
        Ok(TubeSample {
            origin,
            tangent,
            section,
            radius: fallback,
        })
    }

    pub(crate) fn anchor(&self, s: f64, radians: f64) -> CoreResult<(Vector, Vector, Vector)> {
        let sample = self.sample(s)?;
        let (sn, cs) = radians.sin_cos();
        let outward = add(scale(LEFT, cs), scale(cross(sample.tangent, LEFT), sn));
        let radius = sample.surface_radius(outward)?;
        Ok((
            add(sample.origin, scale(outward, radius)),
            sample.tangent,
            outward,
        ))
    }
}

fn section_radius(section: &Value, direction: Vector) -> CoreResult<f64> {
    let u = dot(direction, vector(&section["axis_u"])?);
    let v = dot(direction, vector(&section["axis_v"])?);
    let profile = &section["section"];
    if matches!(profile["kind"].as_str(), Some("round" | "oval")) {
        return Ok(1.
            / (2. * u / number(&profile["width_mm"])?)
                .hypot(2. * v / number(&profile["height_mm"])?));
    }
    let outline = profile["outer"].as_array().unwrap();
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let (x, y) = (number(&a[0])?, number(&a[1])?);
        let (dx, dy) = (number(&b[0])? - x, number(&b[1])? - y);
        let denominator = u * dy - v * dx;
        if denominator.abs() < 1e-12 {
            continue;
        }
        let edge = (x * v - y * u) / denominator;
        let distance = (x * dy - y * dx) / denominator;
        if (-1e-10..=1. + 1e-10).contains(&edge) && distance > 0. {
            return Ok(distance);
        }
    }
    Err(CoreError::geometry("Cannot locate boss on tube section."))
}

fn resolve_mount(
    m: &Mount,
    geometry: &Value,
    spec: &FrameSpec,
    frontend: &Value,
) -> CoreResult<Value> {
    let host = Host::for_tube(&m.tube, geometry, spec, frontend)?;
    let length = host.length();
    let direction = if m.reference == "start" { 1. } else { -1. };
    let first = if direction > 0. {
        m.distance_mm
    } else {
        length - m.distance_mm
    };
    let margin = m.boss_diameter_mm / 2.;
    let (face_base, tangent, normal) =
        host.anchor(first.clamp(0., length), m.clock_deg.to_radians())?;
    let rail = scale(tangent, direction);
    let face = add(face_base, scale(normal, m.boss_height_mm));
    let mut bosses = Vec::new();
    let mut primitives = Vec::new();
    let mut center_error: f64 = 0.;
    let mut axis_error: f64 = 0.;
    for i in 0..m.count {
        let along = f64::from(i) * m.spacing_mm;
        let s = first + direction * along;
        if s < margin || s > length - margin {
            return Err(CoreError::geometry(format!(
                "Accessory {} exceeds the usable tube length.",
                m.id
            )));
        }
        let (base, _, outward) = host.anchor(s, m.clock_deg.to_radians())?;
        let top = add(base, scale(outward, m.boss_height_mm));
        center_error = center_error.max(distance(top, add(face, scale(rail, along))));
        axis_error = axis_error.max(angle(normal, outward).to_degrees());
        bosses.push(json!({"station_mm":s,"base_mm":base,"face_mm":top,"axis":outward}));
        primitives.push(
            json!({"id":format!("{}_boss_{}",m.id,i+1),"mount_id":m.id,"kind":"annulus",
            "center_mm":add(base,scale(outward,m.boss_height_mm/2.)),"axis":outward,
            "outer_radius_mm":margin,"inner_radius_mm":2.5,"thickness_mm":m.boss_height_mm}),
        );
    }
    let status = if m.equipment == "bosses" {
        "bosses_only"
    } else if m.count < 2 || center_error > 0.5 || axis_error > 2. {
        "incompatible"
    } else {
        let span = f64::from(m.count - 1) * m.spacing_mm;
        let lo = (-12_f64).min(m.bottle_offset_mm + m.bottle_height_mm * 0.22 - 3.);
        let hi = (span + 12.).max(m.bottle_offset_mm + m.bottle_height_mm * 0.58 + 3.);
        primitives.push(json!({"id":format!("{}_rail",m.id),"mount_id":m.id,"kind":"oriented_box",
            "center_mm":add(add(face,scale(rail,(lo+hi)/2.)),scale(normal,2.)),
            "x_axis":rail,"y_axis":cross(normal,rail),"z_axis":normal,"dimensions_mm":[hi-lo,20.,4.]}));
        let r = m.bottle_diameter_mm / 2.;
        let bottom = add(
            add(face, scale(rail, m.bottle_offset_mm)),
            scale(normal, 7. + r),
        );
        for (i, fraction) in [0.22, 0.58].into_iter().enumerate() {
            primitives.push(
                json!({"id":format!("{}_cage_{}",m.id,i+1),"mount_id":m.id,"kind":"annulus",
                "center_mm":add(bottom,scale(rail,m.bottle_height_mm*fraction)),"axis":rail,
                "outer_radius_mm":r+3.,"inner_radius_mm":r+1.,"thickness_mm":6.}),
            );
        }
        if m.equipment == "bottle" {
            primitives.push(json!({"id":format!("{}_bottle",m.id),"mount_id":m.id,"kind":"cylinder",
                "start_mm":bottom,"end_mm":add(bottom,scale(rail,m.bottle_height_mm)),"diameter_mm":m.bottle_diameter_mm}));
        }
        "aligned"
    };
    Ok(
        json!({"id":m.id,"tube_length_mm":length,"bosses":bosses,"thread":"M5",
        "equipment_status":status,"max_center_error_mm":center_error,"max_axis_error_deg":axis_error,
        "primitives":primitives}),
    )
}

pub(crate) fn resolve(
    mounts: &[Mount],
    geometry: &Value,
    spec: &FrameSpec,
    frontend: &Value,
) -> CoreResult<Value> {
    let resolved: Vec<Value> = mounts
        .iter()
        .map(|m| resolve_mount(m, geometry, spec, frontend))
        .collect::<CoreResult<_>>()?;
    let primitives: Vec<_> = resolved
        .iter()
        .flat_map(|m| m["primitives"].as_array().unwrap())
        .collect();
    Ok(json!({"mounts":resolved,"primitives":primitives}))
}

pub(crate) fn cnc_mounts(
    mounts: &[Mount],
    geometry: &Value,
    spec: &FrameSpec,
    tube: &str,
) -> CoreResult<Vec<Value>> {
    mounts
        .iter()
        .filter(|mount| mount.tube == tube)
        .map(|mount| resolve_mount(mount, geometry, spec, &Value::Null))
        .collect()
}
