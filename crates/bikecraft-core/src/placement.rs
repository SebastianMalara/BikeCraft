//! One placement model for every frame feature (#225): bosses, cable
//! fittings, ports and holes.
//!
//! Axial position: a station along the resolved member, measured from its
//! start or end, from a named joint centre, from the outer edge of the miter
//! cut at either end, or as a percentage of the member length.
//!
//! Angular position: 0° at the projected top of the section, positive by the
//! right-hand rule around the member's start-to-end tangent; or the developed
//! distance along the outer perimeter from that top seam, in the same sense;
//! or, on rectangular sections, a face and an offset from the face centre.
//! Where world up is within 1° of the tangent, 0° is the projected forward
//! direction (+X) instead. `docs/specs/feature-placement.md` has the diagram.
//!
//! Legacy `reference`/`distance_mm`/`clock_deg` fields keep their own angular
//! bases so saved points do not move: mounts measured from the frame's left
//! side (`LegacyMount`), cable guides from the drive side (`LegacyGuide`).
use crate::{
    accessories::Host,
    interfaces::{add, cross, distance, scale, unit, vector, Vector},
    models::FrameSpec,
    CoreError, CoreResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Placement {
    /// start | end | percent | joint | miter_start | miter_end
    pub(crate) reference: String,
    /// Along the member from the reference: into the tube from start and
    /// miter_start, back from end and miter_end, toward the end otherwise.
    pub(crate) offset_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) joint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) percent: Option<f64>,
    /// angle | perimeter | face
    pub(crate) around: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) angle_deg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) perimeter_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) face: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) face_offset_mm: Option<f64>,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            reference: "start".into(),
            offset_mm: 0.,
            joint: None,
            percent: None,
            around: "angle".into(),
            angle_deg: None,
            perimeter_mm: None,
            face: None,
            face_offset_mm: None,
        }
    }
}

/// How a saved angle maps to a direction around the member.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Basis {
    Top,
    LegacyMount,
    LegacyGuide,
}

fn within(value: Option<f64>, lo: f64, hi: f64) -> bool {
    value.is_none_or(|v| (lo..=hi).contains(&v))
}

impl Placement {
    /// A legacy position, expressed in its own basis.
    pub(crate) fn legacy(reference: &str, distance_mm: f64, clock_deg: f64) -> Self {
        Self {
            reference: reference.into(),
            offset_mm: distance_mm,
            angle_deg: Some(clock_deg),
            ..Self::default()
        }
    }

    pub(crate) fn validate(&self) -> CoreResult<()> {
        let axial = match self.reference.as_str() {
            "joint" => self.joint.as_deref().is_some_and(|j| {
                let mut bytes = j.bytes();
                j.len() <= 40
                    && bytes.next().is_some_and(|b| b.is_ascii_lowercase())
                    && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            }),
            "start" | "end" | "percent" | "miter_start" | "miter_end" => self.joint.is_none(),
            _ => false,
        } && (self.reference == "percent") == self.percent.is_some()
            && within(self.percent, 0., 100.)
            && (-2000. ..=2000.).contains(&self.offset_mm);
        let (angle, perimeter, face) = (
            self.angle_deg.is_some(),
            self.perimeter_mm.is_some(),
            self.face.is_some() || self.face_offset_mm.is_some(),
        );
        let around = match self.around.as_str() {
            "angle" => !perimeter && !face && within(self.angle_deg, -180., 180.),
            "perimeter" => !angle && !face && perimeter && within(self.perimeter_mm, -2000., 2000.),
            "face" => {
                !angle
                    && !perimeter
                    && matches!(
                        self.face.as_deref(),
                        Some("top" | "bottom" | "left" | "right")
                    )
                    && within(self.face_offset_mm, -200., 200.)
            }
            _ => false,
        };
        if axial && around {
            Ok(())
        } else {
            Err(CoreError::validation(
                "Invalid feature placement: check the reference, its joint or percent, and the angle, perimeter or face fields.",
            ))
        }
    }

    /// First station (unclamped: callers check their own end margins), its
    /// direction along the member for repeated features, and a report of
    /// the axial reference.
    pub(crate) fn station(
        &self,
        host: &Host,
        tube: &str,
        basis: Basis,
        geometry: &Value,
        spec: &FrameSpec,
    ) -> CoreResult<(f64, f64, Value)> {
        let length = host.length();
        let (base, sign, info) = match self.reference.as_str() {
            "start" => (0., 1., json!({"kind":"start"})),
            "end" => (length, -1., json!({"kind":"end"})),
            "percent" => {
                let percent = self.percent.unwrap_or(0.);
                (
                    length * percent / 100.,
                    1.,
                    json!({"kind":"percent","percent":percent}),
                )
            }
            "joint" => {
                let name = self.joint.as_deref().unwrap_or("");
                let point = vector(&geometry["points"][name]).map_err(|_| {
                    CoreError::geometry(format!("Unknown joint {name} for feature placement."))
                })?;
                let (station, gap) = project(host, point)?;
                if gap > 100. {
                    return Err(CoreError::geometry(format!(
                        "Joint {name} is {gap:.0} mm from the {tube} centreline."
                    )));
                }
                (
                    station,
                    1.,
                    json!({"kind":"joint","joint":name,"joint_station_mm":station,"joint_offset_from_axis_mm":gap}),
                )
            }
            "miter_start" | "miter_end" => {
                let at_end = self.reference == "miter_end";
                let end_station = if at_end { length } else { 0. };
                let direction = self.surface(host, end_station, basis)?.radial;
                let (joint, depth, status, basis) =
                    miter_edge(tube, at_end, direction, geometry, spec)?;
                let edge = if at_end { length - depth } else { depth };
                (
                    edge,
                    if at_end { -1. } else { 1. },
                    json!({"kind":self.reference,"joint":joint,"cut_depth_mm":depth,
                        "edge_station_mm":edge,"miter_status":status,"cut_basis":basis}),
                )
            }
            _ => return Err(CoreError::validation("Unknown placement reference")),
        };
        Ok((base + sign * self.offset_mm, sign, info))
    }

    /// The surface point and frame of this placement at a station.
    pub(crate) fn surface(&self, host: &Host, station: f64, basis: Basis) -> CoreResult<Surface> {
        let section = Section::at(host, station)?;
        let hit = match self.around.as_str() {
            "perimeter" => {
                let seam = section.hit(section.top)?;
                let total = section.outline.length();
                section
                    .outline
                    .at((seam.0 + self.perimeter_mm.unwrap_or(0.)).rem_euclid(total))
            }
            "face" => section.face(
                self.face.as_deref().unwrap_or("top"),
                self.face_offset_mm.unwrap_or(0.),
            )?,
            _ => {
                let (sin, cos) = self.angle_deg.unwrap_or(0.).to_radians().sin_cos();
                let (zero, quarter) = match basis {
                    Basis::Top => (section.top, cross(section.tangent, section.top)),
                    Basis::LegacyMount => {
                        let left = [0., 1., 0.];
                        (left, cross(section.tangent, left))
                    }
                    Basis::LegacyGuide => {
                        let t = section.tangent;
                        let drive = unit(sub([0., -1., 0.], scale(t, dot(t, [0., -1., 0.]))))?;
                        let upper = cross(t, drive);
                        (
                            drive,
                            if upper[2] < 0. {
                                scale(upper, -1.)
                            } else {
                                upper
                            },
                        )
                    }
                };
                section.hit(add(scale(zero, cos), scale(quarter, sin)))?
            }
        };
        section.surface(host, station, hit)
    }
}

/// A resolved feature position, with tangent, radial and surface normal
/// kept distinct: on non-round sections the normal leaves the radial.
pub(crate) struct Surface {
    pub(crate) station: f64,
    pub(crate) point: Vector,
    pub(crate) tangent: Vector,
    pub(crate) radial: Vector,
    pub(crate) normal: Vector,
    pub(crate) angle_deg: f64,
    pub(crate) perimeter_mm: f64,
    pub(crate) perimeter_length_mm: f64,
    kind: String,
    face: Option<&'static str>,
}

impl Surface {
    pub(crate) fn report(&self, tube: &str, id: &str, axis: Vector, reference: &Value) -> Value {
        json!({"feature_id":id,"host":tube,"station_mm":self.station,"surface_mm":self.point,
            "tangent":self.tangent,"radial":self.radial,"normal":self.normal,"axis":axis,
            "angle_deg":self.angle_deg,"perimeter_mm":self.perimeter_mm,
            "perimeter_length_mm":self.perimeter_length_mm,"section_kind":self.kind,
            "face":self.face,"reference":reference})
    }
}

/// The equivalent new-convention placement of a legacy feature, at its
/// saved station: the same surface point and facing.
pub(crate) fn migrated(reference: &str, distance_mm: f64, surface: &Surface) -> Value {
    json!(Placement {
        reference: reference.into(),
        offset_mm: distance_mm,
        angle_deg: Some((surface.angle_deg * 1e9).round() / 1e9),
        ..Placement::default()
    })
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn sub(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.))
}
fn number(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .ok_or_else(|| CoreError::geometry("Missing resolved section dimension"))
}

/// Zero of the angular convention: world up projected on the section plane,
/// or +X where the member is within 1° of vertical.
pub(crate) fn top(tangent: Vector) -> CoreResult<Vector> {
    let up = sub([0., 0., 1.], scale(tangent, tangent[2]));
    if distance(up, [0.; 3]) > (1_f64).to_radians().sin() {
        unit(up)
    } else {
        unit(sub([1., 0., 0.], scale(tangent, tangent[0])))
    }
}

/// Rounding noise of the section axes (1e-17) zeroed, so a feature facing a
/// world axis reports exactly that axis, as before the shared placement.
fn tidy(v: Vector) -> Vector {
    v.map(|c| if c.abs() < 1e-12 { 0. } else { c })
}

type P2 = [f64; 2];
fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

#[derive(Clone, Copy)]
enum Seg {
    Line(P2, P2),
    /// Counter-clockwise arc from angle a0 through sweep.
    Arc(P2, f64, f64, f64),
}

impl Seg {
    fn length(self) -> f64 {
        match self {
            Self::Line(a, b) => (b[0] - a[0]).hypot(b[1] - a[1]),
            Self::Arc(_, r, _, sweep) => r * sweep,
        }
    }
    fn at(self, l: f64) -> (P2, P2) {
        match self {
            Self::Line(a, b) => {
                let len = self.length();
                let f = l / len;
                (
                    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f],
                    [(b[1] - a[1]) / len, -(b[0] - a[0]) / len],
                )
            }
            Self::Arc(c, r, a0, _) => {
                let (s, k) = (a0 + l / r).sin_cos();
                ([c[0] + r * k, c[1] + r * s], [k, s])
            }
        }
    }
    /// Ray from the section centre: (distance along the ray, along the piece).
    fn hit(self, d: P2) -> Option<(f64, f64)> {
        match self {
            Self::Line(a, b) => {
                let e = [b[0] - a[0], b[1] - a[1]];
                let den = cross2(d, e);
                if den.abs() < 1e-14 {
                    return None;
                }
                let (rho, tau) = (cross2(a, e) / den, cross2(a, d) / den);
                ((-1e-12..=1. + 1e-12).contains(&tau) && rho > 0.)
                    .then(|| (rho, tau.clamp(0., 1.) * self.length()))
            }
            Self::Arc(c, r, a0, sweep) => {
                let dc = d[0] * c[0] + d[1] * c[1];
                let disc = dc * dc - (c[0] * c[0] + c[1] * c[1]) + r * r;
                if disc < 0. {
                    return None;
                }
                let rho = dc + disc.sqrt();
                let theta = (rho * d[1] - c[1]).atan2(rho * d[0] - c[0]);
                let along = (theta - a0).rem_euclid(TAU);
                let along = if along > sweep + 1e-12 && TAU - along < 1e-12 {
                    0.
                } else {
                    along
                };
                (along <= sweep + 1e-12 && rho > 0.).then(|| (rho, r * along.min(sweep)))
            }
        }
    }
}

/// An outer section outline in the section's (u, v) plane, counter-clockwise
/// so that increasing developed length is the positive angular sense.
enum Outline {
    Ellipse(f64, f64),
    Path(Vec<Seg>),
}

/// 5-point Gauss–Legendre nodes and weights on [-1, 1].
const GAUSS: [(f64, f64); 5] = [
    (0., 0.568_888_888_888_888_9),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

impl Outline {
    fn rounded(a: f64, b: f64, r: f64) -> Self {
        let r = r.clamp(0., a.min(b));
        let (x, y) = (a - r, b - r);
        let mut pieces = Vec::new();
        let corners = [[x, y], [-x, y], [-x, -y], [x, -y]];
        let flats = [
            ([a, 0.], [a, y]),
            ([x, b], [-x, b]),
            ([-a, y], [-a, -y]),
            ([-x, -b], [x, -b]),
        ];
        for (i, (from, to)) in flats.into_iter().enumerate() {
            pieces.push(Seg::Line(from, to));
            if r > 0. {
                pieces.push(Seg::Arc(corners[i], r, FRAC_PI_2 * i as f64, FRAC_PI_2));
            }
        }
        pieces.push(Seg::Line([a, -y], [a, 0.]));
        pieces.retain(|piece| piece.length() > 1e-12);
        Self::Path(pieces)
    }

    fn polygon(points: &Value) -> CoreResult<Self> {
        let mut points = points
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing section outline"))?
            .iter()
            .map(|p| Ok([number(&p[0])?, number(&p[1])?]))
            .collect::<CoreResult<Vec<P2>>>()?;
        let area: f64 = points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .map(|(a, b)| cross2(*a, *b))
            .sum();
        if area < 0. {
            points.reverse();
        }
        Ok(Self::Path(
            points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .map(|(a, b)| Seg::Line(*a, *b))
                .filter(|piece| piece.length() > 1e-12)
                .collect(),
        ))
    }

    /// Developed length from the +u point to the ellipse parameter theta.
    fn ellipse_length(a: f64, b: f64, theta: f64) -> f64 {
        const PANELS: usize = 64;
        let h = theta / PANELS as f64;
        (0..PANELS)
            .map(|i| {
                let mid = h * (i as f64 + 0.5);
                GAUSS
                    .iter()
                    .map(|&(x, w)| {
                        let (s, c) = (mid + x * h / 2.).sin_cos();
                        w * (a * s).hypot(b * c)
                    })
                    .sum::<f64>()
                    * h
                    / 2.
            })
            .sum()
    }

    fn length(&self) -> f64 {
        match self {
            Self::Ellipse(a, b) => Self::ellipse_length(*a, *b, TAU),
            Self::Path(pieces) => pieces.iter().map(|p| p.length()).sum(),
        }
    }

    /// Point and outward unit normal at developed length l from the +u side.
    fn at(&self, l: f64) -> (f64, P2, P2) {
        match *self {
            Self::Ellipse(a, b) => {
                let mut theta = l / self.length() * TAU;
                for _ in 0..40 {
                    let (s, c) = theta.sin_cos();
                    let step = (Self::ellipse_length(a, b, theta) - l) / (a * s).hypot(b * c);
                    theta -= step;
                    if step.abs() < 1e-13 {
                        break;
                    }
                }
                let (s, c) = theta.sin_cos();
                let n = [c / a, s / b];
                let k = n[0].hypot(n[1]);
                (l, [a * c, b * s], [n[0] / k, n[1] / k])
            }
            Self::Path(ref pieces) => {
                let mut rest = l;
                for piece in pieces {
                    if rest <= piece.length() + 1e-12 {
                        let (p, n) = piece.at(rest.min(piece.length()));
                        return (l, p, n);
                    }
                    rest -= piece.length();
                }
                let last = pieces.last().expect("closed outline");
                let (p, n) = last.at(last.length());
                (l, p, n)
            }
        }
    }

    /// The outline crossing of a ray from the centre: (developed length,
    /// point, outward normal).
    fn hit(&self, d: P2) -> CoreResult<(f64, P2, P2)> {
        match *self {
            Self::Ellipse(a, b) => {
                let k = d[0].hypot(d[1]);
                let theta = (a * d[1] / k).atan2(b * d[0] / k).rem_euclid(TAU);
                // Point and normal straight from the direction, without the
                // angle round trip, so axis directions stay exact.
                let (x, y) = (d[0] / k, d[1] / k);
                let rho = 1. / (x / a).hypot(y / b);
                let (px, py) = (rho * x, rho * y);
                let n = [px / (a * a), py / (b * b)];
                let m = n[0].hypot(n[1]);
                Ok((
                    Self::ellipse_length(a, b, theta),
                    [px, py],
                    [n[0] / m, n[1] / m],
                ))
            }
            Self::Path(ref pieces) => {
                let mut start = 0.;
                let mut best: Option<(f64, f64)> = None;
                for &piece in pieces {
                    if let Some((rho, along)) = piece.hit(d) {
                        if best.is_none_or(|(r, _)| rho > r + 1e-12) {
                            best = Some((rho, start + along));
                        }
                    }
                    start += piece.length();
                }
                let (_, l) = best.ok_or_else(|| {
                    CoreError::geometry("Cannot locate the feature on the section outline.")
                })?;
                let (_, p, n) = self.at(l);
                Ok((l, p, n))
            }
        }
    }
}

const NORMALS: [P2; 4] = [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]];

struct Section {
    origin: Vector,
    tangent: Vector,
    top: Vector,
    u: Vector,
    v: Vector,
    outline: Outline,
    kind: String,
    half: P2,
    corner: f64,
}

impl Section {
    fn at(host: &Host, station: f64) -> CoreResult<Self> {
        let sample = host.sample(station)?;
        let tangent = sample.tangent;
        let top = top(tangent)?;
        match &sample.section {
            Some(section) => {
                let profile = &section["section"];
                let kind = profile["kind"].as_str().unwrap_or("").to_owned();
                let half = [
                    number(&profile["width_mm"])? / 2.,
                    number(&profile["height_mm"])? / 2.,
                ];
                let corner = profile["corner_radius_mm"].as_f64().unwrap_or(0.);
                let outline = match kind.as_str() {
                    "round" | "oval" => Outline::Ellipse(half[0], half[1]),
                    "rectangular" => Outline::rounded(half[0], half[1], corner),
                    _ => Outline::polygon(&profile["outer"])?,
                };
                Ok(Self {
                    origin: sample.origin,
                    tangent,
                    top,
                    u: vector(&section["axis_u"])?,
                    v: vector(&section["axis_v"])?,
                    outline,
                    kind,
                    half,
                    corner,
                })
            }
            None => {
                let r = sample.surface_radius(top)?;
                Ok(Self {
                    origin: sample.origin,
                    tangent,
                    top,
                    u: top,
                    v: cross(tangent, top),
                    outline: Outline::Ellipse(r, r),
                    kind: "round".into(),
                    half: [r, r],
                    corner: 0.,
                })
            }
        }
    }

    fn local(&self, direction: Vector) -> P2 {
        [dot(direction, self.u), dot(direction, self.v)]
    }
    fn world(&self, p: P2) -> Vector {
        add(scale(self.u, p[0]), scale(self.v, p[1]))
    }

    fn hit(&self, direction: Vector) -> CoreResult<(f64, P2, P2)> {
        let d = self.local(direction);
        if d[0].hypot(d[1]) < 1e-9 {
            return Err(CoreError::geometry(
                "The feature direction is parallel to the tube axis.",
            ));
        }
        self.outline.hit(d)
    }

    /// Names of the rectangular faces with outward normals +u, +v, -u, -v:
    /// top faces the projected top, left is the side face toward world +Y.
    fn face_names(&self) -> [&'static str; 4] {
        let score = |i: usize, direction: Vector| dot(self.world(NORMALS[i]), direction);
        let up = (0..4)
            .max_by(|&i, &j| score(i, self.top).total_cmp(&score(j, self.top)))
            .unwrap_or(1);
        let (a, b) = ((up + 1) % 4, (up + 3) % 4);
        let left = if score(a, [0., 1., 0.]) >= score(b, [0., 1., 0.]) {
            a
        } else {
            b
        };
        let mut names = ["right"; 4];
        names[up] = "top";
        names[(up + 2) % 4] = "bottom";
        names[left] = "left";
        names
    }

    /// A point on a rectangular face, offset from the face centre in the
    /// positive angular sense.
    fn face(&self, name: &str, offset: f64) -> CoreResult<(f64, P2, P2)> {
        if self.kind != "rectangular" {
            return Err(CoreError::geometry(
                "Face placement needs a rectangular section.",
            ));
        }
        let index = self
            .face_names()
            .iter()
            .position(|f| *f == name)
            .unwrap_or(0);
        let n = NORMALS[index];
        let along = [-n[1], n[0]];
        let depth = (n[0] * self.half[0]).abs() + (n[1] * self.half[1]).abs();
        let flat = (along[0] * self.half[0]).abs() + (along[1] * self.half[1]).abs() - self.corner;
        if offset.abs() > flat + 1e-9 {
            return Err(CoreError::geometry(format!(
                "The face offset {offset:.1} mm leaves the {:.1} mm flat.",
                2. * flat
            )));
        }
        let p = [
            n[0] * depth + along[0] * offset,
            n[1] * depth + along[1] * offset,
        ];
        let (l, _, _) = self.outline.hit(p)?;
        Ok((l, p, n))
    }

    fn surface(&self, host: &Host, station: f64, hit: (f64, P2, P2)) -> CoreResult<Surface> {
        let (l, p, n) = hit;
        let point = add(self.origin, self.world(p));
        let radial = tidy(unit(self.world(p))?);
        let in_plane = unit(self.world(n))?;
        let slope = ray_slope(host, station, p)?;
        let normal = tidy(unit(sub(
            in_plane,
            scale(self.tangent, slope * dot(radial, in_plane)),
        ))?);
        let (seam, _, _) = self.hit(self.top)?;
        let total = self.outline.length();
        let quarter = cross(self.tangent, self.top);
        Ok(Surface {
            station,
            point,
            tangent: self.tangent,
            radial,
            normal,
            angle_deg: dot(radial, quarter)
                .atan2(dot(radial, self.top))
                .to_degrees(),
            perimeter_mm: (l - seam).rem_euclid(total),
            perimeter_length_mm: total,
            kind: self.kind.clone(),
            face: (self.kind == "rectangular")
                .then(|| {
                    NORMALS
                        .iter()
                        .position(|m| m[0] * n[0] + m[1] * n[1] > 1. - 1e-9)
                })
                .flatten()
                .map(|i| self.face_names()[i]),
        })
    }
}

impl Outline {
    /// The outermost crossing of the line p + s·d with the outline: the s of
    /// the wall a tool along +d enters from outside.
    fn far(&self, p: P2, d: P2) -> Option<f64> {
        let quadratic = |a: f64, b: f64, c: f64| {
            let disc = b * b - 4. * a * c;
            (a > 1e-14 && disc >= 0.).then(|| {
                let root = disc.sqrt();
                [(-b - root) / (2. * a), (-b + root) / (2. * a)]
            })
        };
        let mut best: Option<f64> = None;
        let mut take = |s: f64| best = Some(best.map_or(s, |b: f64| b.max(s)));
        match *self {
            Self::Ellipse(a, b) => {
                let (x, y) = (p[0] / a, p[1] / b);
                let (u, v) = (d[0] / a, d[1] / b);
                if let Some(roots) =
                    quadratic(u * u + v * v, 2. * (x * u + y * v), x * x + y * y - 1.)
                {
                    take(roots[1]);
                }
            }
            Self::Path(ref pieces) => {
                for &piece in pieces {
                    match piece {
                        Seg::Line(a, b) => {
                            let e = [b[0] - a[0], b[1] - a[1]];
                            let den = cross2(d, e);
                            let w = [a[0] - p[0], a[1] - p[1]];
                            let tau = cross2(w, d) / den;
                            if den.abs() > 1e-14 && (-1e-12..=1. + 1e-12).contains(&tau) {
                                take(cross2(w, e) / den);
                            }
                        }
                        Seg::Arc(c, r, a0, sweep) => {
                            let w = [p[0] - c[0], p[1] - c[1]];
                            let roots = quadratic(
                                d[0] * d[0] + d[1] * d[1],
                                2. * (w[0] * d[0] + w[1] * d[1]),
                                w[0] * w[0] + w[1] * w[1] - r * r,
                            );
                            for s in roots.into_iter().flatten() {
                                let theta = (w[1] + s * d[1]).atan2(w[0] + s * d[0]);
                                let along = (theta - a0).rem_euclid(TAU);
                                if along <= sweep + 1e-12 || TAU - along < 1e-12 {
                                    take(s);
                                }
                            }
                        }
                    }
                }
            }
        }
        best
    }
}

/// The opening a straight tool cuts in the outer wall (#227). The tool's
/// profile is a slot `half` (half length along `long`, half width along
/// `across`) with `end_radius` corners, in the plane through the feature
/// point normal to `axis`; each profile point, swept along the axis, meets
/// the outer surface of the host's section at that point's own station
/// (three refinements, exact on straight round and oval hosts). Returns the
/// wall points and their developed [along, around] coordinates relative to
/// the feature: along the member from its station, around the outline from
/// its perimeter position in the positive angular sense.
pub(crate) fn opening(
    host: &Host,
    at: &Surface,
    axis: Vector,
    [long, across]: [Vector; 2],
    half: P2,
    end_radius: f64,
) -> CoreResult<(Vec<Vector>, Vec<P2>)> {
    let profile = Outline::rounded(half[0], half[1], end_radius);
    let total = profile.length();
    project_outline(
        host,
        at,
        axis,
        [long, across],
        (0..48).map(|i| profile.at(total * f64::from(i) / 48.).1),
    )
}

/// Project a tool or fitting outline onto the local outer wall.
pub(crate) fn project_outline(
    host: &Host,
    at: &Surface,
    axis: Vector,
    [long, across]: [Vector; 2],
    outline: impl Iterator<Item = P2>,
) -> CoreResult<(Vec<Vector>, Vec<P2>)> {
    let mut points = Vec::new();
    let mut developed = Vec::new();
    for xy in outline {
        let q = add(at.point, add(scale(long, xy[0]), scale(across, xy[1])));
        let (mut station, mut wall) = (at.station, q);
        let mut around = 0.;
        for _ in 0..3 {
            let section = Section::at(host, station.clamp(0., host.length()))?;
            let s = section
                .outline
                .far(section.local(sub(q, section.origin)), section.local(axis))
                .ok_or_else(|| CoreError::geometry("The port tool misses the tube wall."))?;
            wall = add(q, scale(axis, s));
            let offset = sub(wall, section.origin);
            station += dot(offset, section.tangent);
            let (l, _, _) = section.outline.hit(section.local(offset))?;
            let (seam, _, _) = section.hit(section.top)?;
            let perimeter = section.outline.length();
            around = (l - seam - at.perimeter_mm + perimeter / 2.).rem_euclid(perimeter)
                - perimeter / 2.;
        }
        points.push(wall);
        developed.push([station - at.station, around]);
    }
    Ok((points, developed))
}

impl Surface {
    pub(crate) fn section_kind(&self) -> &str {
        &self.kind
    }
}

/// d(ray radius)/ds at a fixed local direction: the cone of a tapered head
/// tube or the change between stock stations tilts the surface normal.
fn ray_slope(host: &Host, station: f64, p: P2) -> CoreResult<f64> {
    match host {
        Host::Standard(..) => Ok(0.),
        Host::TaperedHead(piece, [lower, upper]) => Ok((upper - lower) / piece.length()),
        Host::Custom(..) | Host::ProfiledStay(..) => {
            let length = host.length();
            let h = (length / 4.).min(0.5);
            let (a, b) = ((station - h).max(0.), (station + h).min(length));
            let radius = |s: f64| -> CoreResult<f64> {
                let section = Section::at(host, s)?;
                let (_, q, _) = section.outline.hit(p)?;
                Ok(q[0].hypot(q[1]))
            };
            Ok((radius(b)? - radius(a)?) / (b - a))
        }
    }
}

/// The station on the member closest to a point, and the distance to it.
fn project(host: &Host, point: Vector) -> CoreResult<(f64, f64)> {
    let length = host.length();
    let gap = |s: f64| -> CoreResult<f64> { Ok(distance(host.sample(s)?.origin, point)) };
    let mut best = (0., f64::INFINITY);
    for i in 0..=32 {
        let s = length * f64::from(i) / 32.;
        let d = gap(s)?;
        if d < best.1 {
            best = (s, d);
        }
    }
    let mut s = best.0;
    for _ in 0..12 {
        let sample = host.sample(s)?;
        let step = dot(sub(point, sample.origin), sample.tangent);
        s = (s + step).clamp(0., length);
        if step.abs() < 1e-9 {
            break;
        }
    }
    Ok((s, gap(s)?))
}

/// The outer edge of the existing miter cut at a member end, at the
/// angular position of a radial direction: (joint, cut depth from the end,
/// study status). Uses the zero-gap cut until joining methods resolve.
fn miter_edge(
    tube: &str,
    at_end: bool,
    radial: Vector,
    geometry: &Value,
    spec: &FrameSpec,
) -> CoreResult<(&'static str, f64, String, &'static str)> {
    let joints: &[&'static str] = match (tube, at_end) {
        ("top_tube", false) => &["top_seat"],
        ("top_tube", true) => &["top_head"],
        ("down_tube", false) => &["down_bb_seat", "down_bb"],
        ("down_tube", true) => &["down_head"],
        ("chain_left", false) => &["chain_left_bb"],
        ("chain_left", true) => &["chain_left_dropout"],
        ("chain_drive", false) => &["chain_drive_bb"],
        ("chain_drive", true) => &["chain_drive_dropout"],
        ("seat_left", false) => &["seat_left_seat"],
        ("seat_left", true) => &["seat_left_dropout"],
        ("seat_drive", false) => &["seat_drive_seat"],
        ("seat_drive", true) => &["seat_drive_dropout"],
        _ => {
            return Err(CoreError::geometry(format!(
                "The {tube} has no mitered end to measure from."
            )))
        }
    };
    let mut failure = None;
    for &joint in joints {
        let study = match crate::miters::study_resolved(
            spec,
            geometry,
            joint,
            None,
            false,
            Default::default(),
            false,
        ) {
            Ok(study) => study,
            Err(error) => {
                failure = Some(error);
                continue;
            }
        };
        // #233: the joint method's resolved outer cut (gap or socket).
        let profile = &study["cut_profile"];
        let status = || study["status"].as_str().unwrap_or("").to_owned();
        // Inside a lug or sleeve the visible tube starts at its mouth, not at the cut end.
        if let Some(mark) = profile["socket_mark_mm"].as_f64() {
            return Ok((joint, mark, status(), "socket_mouth"));
        }
        let basis = if profile["kind"] == "miter" && profile["gap_mm"] == 0. {
            "zero_gap_outer_cut"
        } else {
            "method_outer_cut"
        };
        let origin = vector(&study["source"]["origin_mm"])?;
        let axis = vector(&study["source"]["inward_axis"])?;
        let side = cross(axis, radial);
        let cuts: Vec<Option<(f64, f64)>> = study["samples"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|sample| {
                let point = vector(&sample["outer"]["point_mm"]).ok()?;
                let offset = sub(point, origin);
                let r = sub(offset, scale(axis, dot(offset, axis)));
                Some((
                    dot(r, side).atan2(dot(r, radial)),
                    sample["outer"]["axial_mm"].as_f64()?,
                ))
            })
            .collect();
        for pair in cuts.windows(2) {
            let (Some((a0, d0)), Some((a1, d1))) = (pair[0], pair[1]) else {
                continue;
            };
            if a0 <= 0. && a1 >= 0. && a1 - a0 < PI {
                let f = if a1 - a0 > 1e-12 { -a0 / (a1 - a0) } else { 0. };
                return Ok((joint, d0 + (d1 - d0) * f, status(), basis));
            }
            if a0 >= 0. && a1 <= 0. && a0 - a1 < PI {
                let f = if a0 - a1 > 1e-12 { a0 / (a0 - a1) } else { 0. };
                return Ok((joint, d0 + (d1 - d0) * f, status(), basis));
            }
        }
        return Err(CoreError::geometry(format!(
            "The {joint} miter edge is undefined at this angle."
        )));
    }
    Err(failure.unwrap_or_else(|| CoreError::geometry("No miter study for this end.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tolerance: f64) {
        assert!((a - b).abs() <= tolerance, "{a} != {b}");
    }

    /// Independent ellipse arc length by a dense trapezoid sum of chords.
    fn chords(a: f64, b: f64, from: f64, to: f64) -> f64 {
        let n = 200_000;
        (0..n)
            .map(|i| {
                let t0 = from + (to - from) * i as f64 / n as f64;
                let t1 = from + (to - from) * (i + 1) as f64 / n as f64;
                (a * (t1.cos() - t0.cos())).hypot(b * (t1.sin() - t0.sin()))
            })
            .sum()
    }

    #[test]
    fn ellipse_ray_point_normal_and_developed_length_match_closed_forms() {
        let (a, b) = (20., 12.5);
        let outline = Outline::Ellipse(a, b);
        // Ramanujan's second approximation is exact to ~1e-10 here.
        let h = ((a - b) / (a + b)).powi(2);
        let ramanujan = PI * (a + b) * (1. + 3. * h / (10. + (4. - 3. * h).sqrt()));
        close(outline.length(), ramanujan, 1e-8);
        for degrees in [10., 37., 90., 133., 250.] {
            let psi = f64::to_radians(degrees);
            let (l, p, n) = outline.hit([psi.cos(), psi.sin()]).unwrap();
            // Point on the ray and on the ellipse.
            let rho = a * b / (b * psi.cos()).hypot(a * psi.sin());
            close(p[0], rho * psi.cos(), 1e-12);
            close(p[1], rho * psi.sin(), 1e-12);
            // Gradient normal x/a², y/b².
            let g = [p[0] / (a * a), p[1] / (b * b)];
            let k = g[0].hypot(g[1]);
            close(n[0], g[0] / k, 1e-12);
            close(n[1], g[1] / k, 1e-12);
            let theta = (p[1] / b).atan2(p[0] / a).rem_euclid(TAU);
            close(l, chords(a, b, 0., theta), 1e-6);
            let (_, q, _) = outline.at(l);
            close(q[0], p[0], 1e-9);
            close(q[1], p[1], 1e-9);
        }
    }

    #[test]
    fn rounded_rectangle_faces_corners_and_perimeter_are_exact() {
        let (a, b, r) = (15., 10., 3.);
        let outline = Outline::rounded(a, b, r);
        close(
            outline.length(),
            4. * (a - r) + 4. * (b - r) + TAU * r,
            1e-12,
        );
        // Flat face: a ray at 20° meets x = a.
        let psi = 20_f64.to_radians();
        let (l, p, n) = outline.hit([psi.cos(), psi.sin()]).unwrap();
        close(p[0], a, 1e-12);
        close(p[1], a * psi.tan(), 1e-12);
        assert_eq!(n, [1., 0.]);
        close(l, a * psi.tan(), 1e-12);
        // Corner arc: a ray through the arc point at 45° about its centre
        // (a-r, b-r) meets the arc there (a 45° ray from the origin would
        // still meet the top flat).
        let c = [a - r, b - r];
        let target = [
            c[0] + r * (FRAC_PI_2 / 2.).cos(),
            c[1] + r * (FRAC_PI_2 / 2.).sin(),
        ];
        let k = target[0].hypot(target[1]);
        let d = [target[0] / k, target[1] / k];
        let (l, p, n) = outline.hit(d).unwrap();
        close((p[0] - c[0]).hypot(p[1] - c[1]), r, 1e-12);
        close(cross2(p, d), 0., 1e-12);
        close(n[0], (p[0] - c[0]) / r, 1e-12);
        let theta = (p[1] - c[1]).atan2(p[0] - c[0]);
        close(l, b - r + r * theta, 1e-12);
    }

    #[test]
    fn placement_validation_requires_mode_fields() {
        let ok: Placement =
            serde_json::from_value(json!({"reference":"joint","joint":"bb","offset_mm":40,"around":"perimeter","perimeter_mm":12})).unwrap();
        ok.validate().unwrap();
        for bad in [
            json!({"reference":"joint"}),
            json!({"reference":"percent"}),
            json!({"reference":"percent","percent":120}),
            json!({"reference":"start","joint":"bb"}),
            json!({"around":"perimeter"}),
            json!({"around":"angle","perimeter_mm":3}),
            json!({"around":"face","face":"front"}),
            json!({"around":"face","face":"top","angle_deg":10}),
            json!({"angle_deg":200}),
            json!({"reference":"middle"}),
        ] {
            let placement: Placement = serde_json::from_value(bad.clone()).unwrap();
            assert!(placement.validate().is_err(), "{bad}");
        }
    }

    #[test]
    fn top_is_projected_world_up_with_a_forward_fallback() {
        let t = unit([1., 0., 1.]).unwrap();
        let up = top(t).unwrap();
        close(dot(up, t), 0., 1e-12);
        assert!(up[2] > 0.);
        assert_eq!(top([0., 0., 1.]).unwrap(), [1., 0., 0.]);
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use crate::{assembly, tubing::sample_section, Resources};

    fn resources() -> Resources {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        Resources::from_catalog(&catalog).unwrap()
    }
    fn v(value: &Value) -> Vector {
        vector(value).unwrap()
    }
    fn near(a: Vector, b: Vector, tolerance: f64) {
        assert!(distance(a, b) <= tolerance, "{a:?} != {b:?}");
    }
    fn mounts(doc: &Value, mounts: Value, r: &Resources) -> (Value, Value) {
        let doc = assembly::set_accessories(doc, mounts.as_array().unwrap(), r).unwrap();
        let solved = assembly::solve(&doc, r).unwrap();
        (doc, solved)
    }
    fn advanced(r: &Resources) -> Value {
        let raw: Value =
            serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
        let frame = crate::documents::load_document(raw.get("frame").unwrap_or(&raw)).unwrap();
        let doc = assembly::set_accessories(&frame, &[], r).unwrap();
        assert!(doc["frame"]["geometry"]["tube_overrides"]["down_tube"].is_object());
        doc
    }

    /// Saved reference/clock_deg features resolve to the same surface points
    /// after migration to the shared placement, mounts and guides each in
    /// their own legacy basis.
    #[test]
    fn legacy_mounts_and_guides_keep_their_points_after_migration() {
        let r = resources();
        for doc in [
            crate::projects::new("road", None, &r).unwrap(),
            advanced(&r),
        ] {
            let legacy = json!([
                {"id":"bottle","count":2,"clock_deg":90},
                {"id":"under","reference":"end","distance_mm":120,"clock_deg":-60,"count":1,"equipment":"bosses"},
                {"id":"top","tube":"top_tube","distance_mm":80,"clock_deg":35,"count":2,"equipment":"bosses"},
                {"id":"seat","tube":"seat_tube","distance_mm":160,"clock_deg":-90,"count":2},
                {"id":"head","tube":"head_tube","distance_mm":60,"clock_deg":170,"count":1,"equipment":"bosses"}
            ]);
            let (doc, before) = mounts(&doc, legacy.clone(), &r);
            let migrated: Vec<Value> = legacy
                .as_array()
                .unwrap()
                .iter()
                .zip(before["accessories"]["mounts"].as_array().unwrap())
                .map(|(m, resolved)| {
                    let mut m = m.clone();
                    let object = m.as_object_mut().unwrap();
                    for key in ["reference", "distance_mm", "clock_deg"] {
                        object.remove(key);
                    }
                    object.insert("placement".into(), resolved["migrated_placement"].clone());
                    m
                })
                .collect();
            let (moved, after) = mounts(&doc, json!(migrated), &r);
            assert!(moved["accessories"][0].get("clock_deg").is_none());
            for (a, b) in before["accessories"]["mounts"]
                .as_array()
                .unwrap()
                .iter()
                .zip(after["accessories"]["mounts"].as_array().unwrap())
            {
                for (x, y) in a["bosses"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(b["bosses"].as_array().unwrap())
                {
                    near(v(&x["base_mm"]), v(&y["base_mm"]), 1e-7);
                    assert_eq!(x["station_mm"], y["station_mm"]);
                }
            }
            let guides = json!([
                {"id":"g1","distance_mm":200,"clock_deg":45},
                {"id":"g2","tube":"top_tube","reference":"end","distance_mm":90,"clock_deg":-120},
                {"id":"g3","tube":"seat_tube","distance_mm":250,"clock_deg":180,"kind":"stop"}
            ]);
            let doc = assembly::set_cables(&doc, &json!({"guides":guides}), &r).unwrap();
            let before = assembly::solve(&doc, &r).unwrap();
            let mut changed = guides.clone();
            for (g, resolved) in changed
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .zip(before["cables"]["guides"].as_array().unwrap())
            {
                let object = g.as_object_mut().unwrap();
                for key in ["reference", "distance_mm", "clock_deg"] {
                    object.remove(key);
                }
                object.insert("placement".into(), resolved["migrated_placement"].clone());
            }
            let doc = assembly::set_cables(&doc, &json!({"guides":changed}), &r).unwrap();
            let after = assembly::solve(&doc, &r).unwrap();
            for (a, b) in before["cables"]["guides"]
                .as_array()
                .unwrap()
                .iter()
                .zip(after["cables"]["guides"].as_array().unwrap())
            {
                near(v(&a["surface_mm"]), v(&b["surface_mm"]), 1e-7);
                assert_eq!(a["station_mm"], b["station_mm"]);
            }
        }
    }

    /// Legacy bases: a mount at clock 0 sits on the frame's left side, a guide
    /// at clock 0 on the drive side, as the old resolver placed them.
    #[test]
    fn legacy_bases_match_the_old_resolver() {
        let r = resources();
        let doc = crate::projects::new("road", None, &r).unwrap();
        let (doc, solved) = mounts(
            &doc,
            json!([{"id":"left","clock_deg":0,"count":1,"equipment":"bosses"}]),
            &r,
        );
        let tube = &solved["geometry"]["tubes"]["down_tube"];
        let (start, end) = (v(&tube["start"]), v(&tube["end"]));
        let t = unit(sub(end, start)).unwrap();
        let radius = tube["stock"]["od"].as_f64().unwrap() / 2.;
        let boss = &solved["accessories"]["mounts"][0]["bosses"][0];
        let axis_point = add(start, scale(t, 130.));
        near(v(&boss["base_mm"]), add(axis_point, [0., radius, 0.]), 1e-9);
        let doc =
            assembly::set_cables(&doc, &json!({"guides":[{"id":"g","clock_deg":0}]}), &r).unwrap();
        let guide = &assembly::solve(&doc, &r).unwrap()["cables"]["guides"][0];
        near(
            v(&guide["surface_mm"]),
            add(axis_point, [0., -radius, 0.]),
            1e-9,
        );
        // In the new convention both report 90° from the projected top,
        // the right-hand rule around the forward-running down tube putting
        // the drive side at +90°.
        assert!((guide["placement"]["angle_deg"].as_f64().unwrap() - 90.).abs() < 1e-9);
        let left = solved["accessories"]["mounts"][0]["placement"]["angle_deg"]
            .as_f64()
            .unwrap();
        assert!((left + 90.).abs() < 1e-9);
    }

    /// Angle, perimeter and face modes on oval and rectangular overrides
    /// against closed forms built from the sampled section frame.
    #[test]
    fn oval_and_rectangular_surfaces_match_independent_geometry() {
        let r = resources();
        let doc = advanced(&r);
        let spec = crate::models::frame_spec(&doc["frame"]["geometry"]).unwrap();
        let place = |tube: &str, placement: Value| {
            let (_, solved) = mounts(
                &doc,
                json!([{"id":"f","tube":tube,"count":1,"equipment":"bosses","placement":placement}]),
                &r,
            );
            solved["accessories"]["mounts"][0]["placement"].clone()
        };
        let frame = assembly::solve(&doc, &r).unwrap()["geometry"].clone();
        let section = |tube: &str, s: f64| {
            let host = &frame["tubes"][tube];
            sample_section(
                &spec.tube_overrides[tube],
                v(&host["start"]),
                v(&host["end"]),
                s,
            )
            .unwrap()
        };
        // Oval top tube, rolled 30°: the angle sets a ray from the centre.
        for angle in [0., 40., -75., 150.] {
            let p = place(
                "top_tube",
                json!({"offset_mm":200,"around":"angle","angle_deg":angle}),
            );
            let sec = section("top_tube", 200.);
            let (o, t, u, w) = (
                v(&sec["origin_mm"]),
                v(&sec["tangent"]),
                v(&sec["axis_u"]),
                v(&sec["axis_v"]),
            );
            let (a, b) = (
                sec["section"]["width_mm"].as_f64().unwrap() / 2.,
                sec["section"]["height_mm"].as_f64().unwrap() / 2.,
            );
            let up = top(t).unwrap();
            let (sn, cs) = f64::to_radians(angle).sin_cos();
            let d = add(scale(up, cs), scale(cross(t, up), sn));
            let (x, y) = (dot(d, u), dot(d, w));
            let rho = a * b / (b * x).hypot(a * y) / x.hypot(y);
            let point = add(o, add(scale(u, rho * x), scale(w, rho * y)));
            near(v(&p["surface_mm"]), point, 1e-9);
            near(v(&p["radial"]), unit(sub(point, o)).unwrap(), 1e-9);
            // In-plane gradient normal; the taper only tilts it along t.
            let g = unit(add(
                scale(u, rho * x / (a * a)),
                scale(w, rho * y / (b * b)),
            ))
            .unwrap();
            let n = v(&p["normal"]);
            near(unit(sub(n, scale(t, dot(n, t)))).unwrap(), g, 1e-9);
            assert!((p["angle_deg"].as_f64().unwrap() - angle).abs() < 1e-9);
            // The normal is perpendicular to the surface along the tube.
            let at = |s: f64| {
                let sec = section("top_tube", s);
                let (o, u, w) = (v(&sec["origin_mm"]), v(&sec["axis_u"]), v(&sec["axis_v"]));
                let (a, b) = (
                    sec["section"]["width_mm"].as_f64().unwrap() / 2.,
                    sec["section"]["height_mm"].as_f64().unwrap() / 2.,
                );
                let rho = a * b / (b * x).hypot(a * y) / x.hypot(y);
                add(o, add(scale(u, rho * x), scale(w, rho * y)))
            };
            let along = unit(sub(at(200.5), at(199.5))).unwrap();
            assert!(dot(n, along).abs() < 1e-6, "{}", dot(n, along));
            // Perimeter from the top seam by an independent chord sum.
            let seam = {
                let (x, y) = (dot(up, u), dot(up, w));
                (y / b * (a * b / (b * x).hypot(a * y)))
                    .atan2(x / a * (a * b / (b * x).hypot(a * y)))
            };
            let theta = (rho * y / b).atan2(rho * x / a);
            let mut sweep = (theta - seam).rem_euclid(TAU);
            if sweep > TAU - 1e-12 {
                sweep = 0.;
            }
            let n_steps = 200_000;
            let chord: f64 = (0..n_steps)
                .map(|i| {
                    let t0 = seam + sweep * i as f64 / n_steps as f64;
                    let t1 = seam + sweep * (i + 1) as f64 / n_steps as f64;
                    (a * (t1.cos() - t0.cos())).hypot(b * (t1.sin() - t0.sin()))
                })
                .sum();
            assert!((p["perimeter_mm"].as_f64().unwrap() - chord).abs() < 1e-6);
            // Perimeter mode lands on the same point.
            let q = place(
                "top_tube",
                json!({"offset_mm":200,"around":"perimeter","perimeter_mm":p["perimeter_mm"]}),
            );
            near(v(&q["surface_mm"]), point, 1e-7);
            let h = ((a - b) / (a + b)).powi(2);
            let ramanujan = PI * (a + b) * (1. + 3. * h / (10. + (4. - 3. * h).sqrt()));
            assert!((p["perimeter_length_mm"].as_f64().unwrap() - ramanujan).abs() < 1e-8);
        }
        // Rectangular down tube: faces and offsets on the flats.
        for (face, offset) in [("top", 6.), ("left", -4.), ("bottom", 0.), ("right", 9.)] {
            let p = place(
                "down_tube",
                json!({"offset_mm":300,"around":"face","face":face,"face_offset_mm":offset}),
            );
            let sec = section("down_tube", 300.);
            let (o, t, u, w) = (
                v(&sec["origin_mm"]),
                v(&sec["tangent"]),
                v(&sec["axis_u"]),
                v(&sec["axis_v"]),
            );
            let half = [
                sec["section"]["width_mm"].as_f64().unwrap() / 2.,
                sec["section"]["height_mm"].as_f64().unwrap() / 2.,
            ];
            let up = top(t).unwrap();
            let candidates = [
                (u, half[0], w),
                (w, half[1], scale(u, -1.)),
                (scale(u, -1.), half[0], scale(w, -1.)),
                (scale(w, -1.), half[1], u),
            ];
            let pick = |direction: Vector| {
                *candidates
                    .iter()
                    .max_by(|a, b| dot(a.0, direction).total_cmp(&dot(b.0, direction)))
                    .unwrap()
            };
            let (n, depth, along) = match face {
                "top" => pick(up),
                "bottom" => pick(scale(up, -1.)),
                "left" => pick([0., 1., 0.]),
                _ => pick([0., -1., 0.]),
            };
            let point = add(o, add(scale(n, depth), scale(along, offset)));
            near(v(&p["surface_mm"]), point, 1e-9);
            let normal = v(&p["normal"]);
            near(
                unit(sub(normal, scale(t, dot(normal, t)))).unwrap(),
                n,
                1e-9,
            );
            assert_eq!(p["face"], face);
            assert!(dot(v(&p["radial"]), n) < 1. - 1e-6 || offset == 0.);
        }
        let err = assembly::set_accessories(
            &doc,
            &[
                json!({"id":"f","tube":"down_tube","count":1,"equipment":"bosses",
                "placement":{"offset_mm":300,"around":"face","face":"top","face_offset_mm":40}}),
            ],
            &r,
        )
        .unwrap_err();
        assert!(format!("{err:?}").contains("flat"));
    }

    /// Joint centres and percent on the standard frame and on custom
    /// overrides; miter edges where the miter study can develop the cut, and
    /// a clear refusal where it cannot (the rectangular custom down tube).
    #[test]
    fn joint_miter_and_percent_references_resolve() {
        let r = resources();
        for (doc, miters) in [
            (crate::projects::new("road", None, &r).unwrap(), true),
            (advanced(&r), false),
        ] {
            let frame = mounts(&doc, json!([]), &r).1["geometry"].clone();
            let tube = &frame["tubes"]["down_tube"];
            let (start, end) = (v(&tube["start"]), v(&tube["end"]));
            let length = frame["tubing"]["down_tube"]["path"]["length_mm"]
                .as_f64()
                .unwrap_or_else(|| distance(start, end));
            let t = unit(sub(end, start)).unwrap();
            let joint = v(&frame["points"]["down_head_joint"]);
            let mut features = vec![
                json!({"id":"j","count":1,"equipment":"bosses","placement":{"reference":"joint","joint":"down_head_joint","offset_mm":-150}}),
                json!({"id":"p","count":1,"equipment":"bosses","placement":{"reference":"percent","percent":40}}),
            ];
            let edges = [
                json!({"id":"m","count":1,"equipment":"bosses","placement":{"reference":"miter_end","offset_mm":25,"angle_deg":0}}),
                json!({"id":"s","count":1,"equipment":"bosses","placement":{"reference":"miter_start","offset_mm":30,"angle_deg":180}}),
            ];
            if miters {
                features.extend(edges.iter().cloned());
            } else {
                let err = assembly::set_accessories(&doc, &edges[..1], &r)
                    .and_then(|placed| assembly::solve(&placed, &r))
                    .unwrap_err();
                assert!(format!("{err:?}").contains("Miter development"), "{err:?}");
            }
            let (_, solved) = mounts(&doc, json!(features), &r);
            let rows = solved["accessories"]["mounts"].as_array().unwrap();
            let station = |i: usize| rows[i]["placement"]["station_mm"].as_f64().unwrap();
            let expected = dot(sub(joint, start), t).clamp(0., length) - 150.;
            assert!(
                (station(0) - expected).abs() < 1e-6,
                "{} {expected}",
                station(0)
            );
            assert!((station(1) - 0.4 * length).abs() < 1e-9);
            if !miters {
                continue;
            }
            let edge = rows[2]["placement"]["reference"]["edge_station_mm"]
                .as_f64()
                .unwrap();
            assert!((station(2) - (edge - 25.)).abs() < 1e-9);
            assert!(edge < length && edge > length - 120.);
            assert_eq!(rows[2]["placement"]["reference"]["joint"], "down_head");
            let edge = rows[3]["placement"]["reference"]["edge_station_mm"]
                .as_f64()
                .unwrap();
            assert!((station(3) - (edge + 30.)).abs() < 1e-9);
            assert!(edge > 0.);
        }
        // The miter edge at offset 0 lies on the head tube's outer cone.
        let doc = crate::projects::new("road", None, &r).unwrap();
        let (doc, solved) = mounts(
            &doc,
            json!([{"id":"m","count":1,"spacing_mm":20,"boss_diameter_mm":7,"equipment":"bosses",
            "placement":{"reference":"miter_end","offset_mm":3.5,"angle_deg":30}}]),
            &r,
        );
        let spec = crate::models::frame_spec(&doc["frame"]["geometry"]).unwrap();
        let study = crate::miters::study_resolved(
            &spec,
            &solved["geometry"],
            "down_head",
            None,
            false,
            Default::default(),
            false,
        )
        .unwrap();
        let p = &solved["accessories"]["mounts"][0]["placement"];
        let point = sub(v(&p["surface_mm"]), scale(v(&p["tangent"]), -3.5));
        let (a, b) = (
            v(&study["target"]["start_mm"]),
            v(&study["target"]["end_mm"]),
        );
        let ds = study["target"]["outside_diameters_mm"].as_array().unwrap();
        let axis = unit(sub(b, a)).unwrap();
        let along = dot(sub(point, a), axis);
        let radius = (ds[0].as_f64().unwrap()
            + (ds[1].as_f64().unwrap() - ds[0].as_f64().unwrap()) * along / distance(a, b))
            / 2.;
        let off = distance(sub(point, a), scale(axis, along));
        assert!((off - radius).abs() < 0.05, "{off} vs {radius}");
        // #233: with a TIG gap the edge is the method's cut, and the boss moves with it.
        let reference = |p: &Value| p["reference"].clone();
        assert_eq!(reference(p)["cut_basis"], "zero_gap_outer_cut");
        let mut gapped = doc.clone();
        gapped["frame"]["geometry"]["joining"] =
            json!({"default": {"method": "tig", "gap_mm": 0.4}});
        let solved = assembly::solve(&gapped, &r).unwrap();
        let q = &solved["accessories"]["mounts"][0]["placement"];
        assert_eq!(reference(q)["cut_basis"], "method_outer_cut");
        let edge = |p: &Value| reference(p)["edge_station_mm"].as_f64().unwrap();
        assert!(edge(p) - edge(q) > 0.4 - 1e-9, "{} {}", edge(p), edge(q));
        // Inside a lug the edge is the lug mouth, the socket depth past the square cut.
        let mut lugged = doc.clone();
        lugged["frame"]["geometry"]["joining"] =
            json!({"default": {"method": "lugged_brazed", "socket_depth_mm": 25}});
        let solved = assembly::solve(&lugged, &r).unwrap();
        let l = &solved["accessories"]["mounts"][0]["placement"];
        let spec = crate::models::frame_spec(&lugged["frame"]["geometry"]).unwrap();
        let study = crate::miters::study_resolved(
            &spec,
            &solved["geometry"],
            "down_head",
            None,
            false,
            Default::default(),
            false,
        )
        .unwrap();
        let profile = &study["cut_profile"];
        let mark = profile["socket_mark_mm"].as_f64().unwrap();
        assert_eq!(reference(l)["cut_basis"], "socket_mouth");
        assert!((reference(l)["cut_depth_mm"].as_f64().unwrap() - mark).abs() < 1e-9);
        assert!((mark - profile["end_station_mm"].as_f64().unwrap() - 25.).abs() < 1e-9);
        // Measured from the mouth, the boss sits 25 mm farther from the joint than the cut.
        assert!(edge(p) - edge(l) > 25. - 1e-9, "{} {}", edge(p), edge(l));
    }

    /// The developed perimeter matches the wrap template of a round tube.
    /// A legacy clock 0 boss faces exactly left, as before the shared
    /// placement: boss access compares insertion directions exactly.
    #[test]
    fn legacy_clock_zero_faces_exactly_left() {
        let r = resources();
        let doc = crate::projects::new("road", None, &r).unwrap();
        let (_, solved) = mounts(
            &doc,
            json!([{"id":"q","tube":"down_tube","count":1,"equipment":"bosses","clock_deg":0}]),
            &r,
        );
        let p = &solved["accessories"]["mounts"][0]["placement"];
        assert_eq!(p["normal"], json!([0., 1., 0.]), "{p}");
    }

    #[test]
    fn perimeter_matches_the_round_wrap_template() {
        let r = resources();
        let doc = crate::projects::new("road", None, &r).unwrap();
        let (doc, solved) = mounts(
            &doc,
            json!([{"id":"q","count":1,"equipment":"bosses",
            "placement":{"reference":"end","offset_mm":80,"angle_deg":90}}]),
            &r,
        );
        let spec = crate::models::frame_spec(&doc["frame"]["geometry"]).unwrap();
        let study = crate::miters::study_resolved(
            &spec,
            &solved["geometry"],
            "down_head",
            None,
            false,
            Default::default(),
            false,
        )
        .unwrap();
        let p = &solved["accessories"]["mounts"][0]["placement"];
        let wrap = study["wrap_mm"].as_f64().unwrap();
        assert!((p["perimeter_length_mm"].as_f64().unwrap() - wrap).abs() < 1e-9);
        assert!((p["perimeter_mm"].as_f64().unwrap() - wrap / 4.).abs() < 1e-9);
    }
}
