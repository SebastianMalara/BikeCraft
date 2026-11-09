//! Study-envelope distances for the fork and the down tube.
use super::{dot, prism_clearance, status, sub, Prism, EPSILON};
use crate::{
    interfaces::{add, cross, distance, scale, vector, Vector},
    CoreError, CoreResult,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn norm(v: Vector) -> f64 {
    distance(v, [0.; 3])
}

pub(crate) fn box_distance(
    point: Vector,
    center: Vector,
    axes: [Vector; 3],
    dimensions: Vector,
) -> f64 {
    let delta = sub(point, center);
    let d = [0, 1, 2].map(|i| dot(delta, axes[i]).abs() - dimensions[i] / 2.);
    let outside = d.map(|v| v.max(0.));
    outside[0].hypot(outside[1]).hypot(outside[2]) + d[0].max(d[1]).max(d[2]).min(0.)
}

pub(crate) fn elliptical_prism(
    start: Vector,
    end: Vector,
    u: Vector,
    v: Vector,
    a: f64,
    b: f64,
) -> Prism {
    let delta = sub(end, start);
    let height = norm(delta);
    Prism {
        origin: start,
        axes: [u, v, scale(delta, 1. / height)],
        height,
        outline: (0..24)
            .map(|i| {
                let (sn, cs) = (f64::from(i) * std::f64::consts::TAU / 24.).sin_cos();
                [a * cs, b * sn]
            })
            .collect(),
    }
}

struct Cylinder {
    start: Vector,
    axis: Vector,
    length: f64,
    radius: f64,
    prism: Prism,
}
impl Cylinder {
    fn parse(p: &Value) -> CoreResult<Self> {
        let start = vector(&p["start_mm"])?;
        let end = vector(&p["end_mm"])?;
        let delta = sub(end, start);
        let length = norm(delta);
        let axis = scale(delta, 1. / length);
        let radius = number(&p["diameter_mm"])? / 2.;
        let u = [1., 0., 0.];
        let prism = elliptical_prism(start, end, u, cross(axis, u), radius, radius);
        Ok(Self {
            start,
            axis,
            length,
            radius,
            prism,
        })
    }
    fn signed_distance(&self, point: Vector) -> f64 {
        cylinder_distance(point, self.start, self.axis, self.length, self.radius)
    }
}

pub(crate) fn cylinder_distance(
    point: Vector,
    start: Vector,
    axis: Vector,
    length: f64,
    radius: f64,
) -> f64 {
    let v = sub(point, start);
    let longitudinal = dot(v, axis);
    let radial = norm(sub(v, scale(axis, longitudinal))) - radius;
    let cap = (-longitudinal).max(longitudinal - length);
    radial.max(0.).hypot(cap.max(0.)) + radial.max(cap).min(0.)
}

fn number(v: &Value) -> CoreResult<f64> {
    v.as_f64()
        .ok_or_else(|| CoreError::geometry("Invalid resolved front clearance dimension"))
}

pub(crate) fn bounded_prism(
    prism: &Prism,
    target: impl Fn(Vector) -> f64,
    tolerance: f64,
    radius: f64,
) -> Value {
    let mut report = prism_clearance(prism, target, tolerance);
    let error = radius * (1. - (std::f64::consts::PI / 24.).cos());
    let lower = report["lower_mm"].as_f64().unwrap() - error;
    let upper = report["upper_mm"].as_f64().unwrap();
    report["lower_mm"] = json!(lower);
    report["status"] = json!(status(lower, upper));
    report["within_tolerance"] = json!(upper - lower <= tolerance + 2. * EPSILON);
    report
}

pub(crate) struct Span {
    grid: Vec<Vector>,
    length: f64,
    radius: f64,
}
struct Section {
    origin: Vector,
    width: f64,
    height: f64,
    station: f64,
}
pub(crate) enum FixedTube {
    Straight(Prism, f64),
    Envelope {
        spans: Vec<Span>,
        vertices: Vec<Vector>,
        centers: Vec<Vector>,
    },
}

impl FixedTube {
    pub(crate) fn frame(
        geometry: &Value,
        head_diameters: [f64; 2],
    ) -> CoreResult<Vec<(&'static str, Self)>> {
        let mut tubes = ["top_tube", "down_tube"]
            .into_iter()
            .filter(|id| geometry["tubes"][id].is_object())
            .map(|id| Ok((id, Self::parse(geometry, id)?)))
            .collect::<CoreResult<Vec<_>>>()?;
        tubes.push((
            "head_tube",
            Self::head(geometry, head_diameters[0], head_diameters[1])?,
        ));
        Ok(tubes)
    }

    /// Seat-tube envelope for the boss study. Standard bent seats remain
    /// unknown; custom paths use the existing conservative profile bounds.
    pub(crate) fn seat(geometry: &Value, diameter: f64) -> CoreResult<Option<Self>> {
        if geometry["tubing"]["seat_tube"].is_object() {
            return Ok(Some(Self::parse(geometry, "seat_tube")?));
        }
        if !geometry["seat_curve"]["radius"].is_null() {
            return Ok(None);
        }
        let start = vector(&geometry["points"]["bb"])?;
        let end = vector(&geometry["points"]["seat_top"])?;
        let axis = scale(sub(end, start), 1. / distance(start, end));
        let lateral = [0., 1., 0.];
        let radius = diameter / 2.;
        Ok(Some(Self::Straight(
            elliptical_prism(start, end, lateral, cross(axis, lateral), radius, radius),
            radius,
        )))
    }

    /// Filled head tube envelope. A taper uses conservative radius bounds per
    /// short span and witnesses on the actual conical surface or axis.
    pub(super) fn head(geometry: &Value, lower_od: f64, upper_od: f64) -> CoreResult<Self> {
        let start = vector(&geometry["points"]["head_bottom"])?;
        let end = vector(&geometry["points"]["head_top"])?;
        let delta = sub(end, start);
        let length = norm(delta);
        let axis = scale(delta, 1. / length);
        let u = [0., 1., 0.];
        let v = cross(axis, u);
        let (lower, upper) = (lower_od / 2., upper_od / 2.);
        if lower == upper {
            return Ok(Self::Straight(
                elliptical_prism(start, end, u, v, lower, lower),
                lower,
            ));
        }
        let n = ((length / 8.).ceil() as u32).max(1);
        let mut spans = Vec::new();
        let mut vertices = Vec::new();
        let mut centers = Vec::new();
        for i in 0..=n {
            let t = f64::from(i) / f64::from(n);
            let center = add(start, scale(delta, t));
            let radius = lower + t * (upper - lower);
            centers.push(center);
            for j in 0..24 {
                let angle = f64::from(j) * std::f64::consts::TAU / 24.;
                vertices.push(add(
                    center,
                    add(
                        scale(u, radius * angle.cos()),
                        scale(v, radius * angle.sin()),
                    ),
                ));
            }
            if i > 0 {
                let previous = f64::from(i - 1) / f64::from(n);
                let radius_bound = radius.max(lower + previous * (upper - lower));
                spans.push(Span {
                    grid: vec![centers[(i - 1) as usize], center],
                    length: length / f64::from(n),
                    radius: radius_bound,
                });
            }
        }
        Ok(Self::Envelope {
            spans,
            vertices,
            centers,
        })
    }

    pub(super) fn parse(geometry: &Value, id: &str) -> CoreResult<Self> {
        let custom = &geometry["tubing"][id];
        let lateral = [0., 1., 0.];
        if custom.is_null() {
            let tube = &geometry["tubes"][id];
            let (start, end) = (vector(&tube["start"])?, vector(&tube["end"])?);
            let axis = scale(sub(end, start), 1. / distance(start, end));
            let r = number(&tube["stock"]["od"])? / 2.;
            return Ok(Self::Straight(
                elliptical_prism(start, end, lateral, cross(axis, lateral), r, r),
                r,
            ));
        }
        let sections = custom["sections"]
            .as_array()
            .filter(|s| s.len() >= 2)
            .ok_or_else(|| CoreError::geometry("Missing fixed tube sections"))?;
        let segments = custom["path"]["segments"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing fixed tube path"))?;
        let profile = &sections[0]["section"];
        let elliptical = matches!(profile["kind"].as_str(), Some("round" | "oval"));
        let data: Vec<Section> = sections
            .iter()
            .map(|s| {
                Ok(Section {
                    origin: vector(&s["origin_mm"])?,
                    width: number(&s["section"]["width_mm"])? / 2.,
                    height: number(&s["section"]["height_mm"])? / 2.,
                    station: number(&s["s_mm"])?,
                })
            })
            .collect::<CoreResult<_>>()?;
        let first = &data[0];
        if segments.len() == 1
            && segments[0]["kind"] == "line"
            && elliptical
            && data
                .iter()
                .all(|s| s.width == first.width && s.height == first.height)
        {
            let prism = elliptical_prism(
                first.origin,
                data.last().unwrap().origin,
                vector(&sections[0]["axis_u"])?,
                vector(&sections[0]["axis_v"])?,
                first.width,
                first.height,
            );
            return Ok(Self::Straight(prism, first.width.max(first.height)));
        }
        let mut curvature = 0_f64;
        for segment in segments.iter().filter(|s| s["kind"] == "arc") {
            curvature = curvature.max(1. / number(&segment["radius_mm"])?);
        }
        let spans = data
            .windows(2)
            .map(|pair| {
                let [a, b] = [&pair[0], &pair[1]];
                let (w, h) = (a.width.max(b.width), a.height.max(b.height));
                let r = if elliptical { w.max(h) } else { w.hypot(h) };
                let radius = r + curvature * (b.station - a.station).powi(2) / 8.;
                let chord = distance(a.origin, b.origin);
                let n = ((chord / 8.).ceil() as u32).max(1);
                let delta = sub(b.origin, a.origin);
                let grid = (0..=n)
                    .map(|i| add(a.origin, scale(delta, f64::from(i) / f64::from(n))))
                    .collect();
                Span {
                    grid,
                    length: chord / f64::from(n),
                    radius,
                }
            })
            .collect();
        let mut vertices = Vec::new();
        for (s, geometry) in data.iter().zip(sections) {
            let [u, v] = [vector(&geometry["axis_u"])?, vector(&geometry["axis_v"])?];
            for p in geometry["section"]["outer"]
                .as_array()
                .into_iter()
                .flatten()
            {
                vertices.push(add(
                    s.origin,
                    add(scale(u, number(&p[0])?), scale(v, number(&p[1])?)),
                ));
            }
        }
        Ok(Self::Envelope {
            spans,
            vertices,
            centers: data.iter().map(|s| s.origin).collect(),
        })
    }

    fn motion_radius(&self, origin: Vector, axis: Vector) -> f64 {
        let radial = |p| norm(cross(sub(p, origin), axis));
        match self {
            Self::Straight(prism, radius) => {
                radial(prism.origin).max(radial(add(
                    prism.origin,
                    scale(prism.axes[2], prism.height),
                ))) + radius
            }
            Self::Envelope { spans, .. } => spans
                .iter()
                .map(|s| radial(s.grid[0]).max(radial(*s.grid.last().unwrap())) + s.radius)
                .fold(0., f64::max),
        }
    }

    pub(crate) fn clearance(&self, target: impl Fn(Vector) -> f64, tolerance: f64) -> Value {
        match self {
            Self::Straight(prism, r) => bounded_prism(prism, target, tolerance, *r),
            Self::Envelope {
                spans,
                vertices,
                centers,
            } => {
                let (witness, upper) = vertices
                    .iter()
                    .chain(centers)
                    .map(|&p| (p, target(p)))
                    .min_by_key(|(_, v)| (v * 1e8).round() as i64)
                    .unwrap();
                let upper = upper + EPSILON;
                let lower = spans
                    .iter()
                    .map(|span| {
                        let mut samples = span.grid.iter().copied().map(&target);
                        let mut a = samples.next().unwrap();
                        let mut lower = f64::INFINITY;
                        for b in samples {
                            let length = span.length;
                            lower =
                                lower.min((a - length).max(b - length).max((a + b - length) / 2.));
                            a = b;
                        }
                        lower - span.radius - EPSILON
                    })
                    .fold(f64::INFINITY, f64::min);
                json!({"lower_mm":lower,"upper_mm":upper,"status":status(lower,upper),
                    "witness_mm":witness,"within_tolerance":upper-lower <= tolerance+2.*EPSILON})
            }
        }
    }

    pub(crate) fn basis(&self) -> &'static str {
        match self {
            Self::Straight(..) => "straight_ellipse",
            Self::Envelope { .. } => "bounded_profile_envelope",
        }
    }

    fn vertices(&self) -> Vec<Vector> {
        match self {
            Self::Straight(prism, _) => prism.vertices(),
            Self::Envelope { vertices, .. } => vertices.clone(),
        }
    }
}

pub(crate) struct FrontStudy {
    tube: FixedTube,
    crown: Option<Cylinder>,
    pub(super) radii: BTreeMap<String, f64>,
}
impl FrontStudy {
    pub(crate) fn parse(solved: &Value, origin: Vector, axis: Vector) -> CoreResult<Self> {
        if !solved["geometry"]["tubes"]["down_tube"].is_object() {
            return Err(CoreError::geometry(
                "Down tube clearance study requires a present down tube",
            ));
        }
        let tube = FixedTube::parse(&solved["geometry"], "down_tube")?;
        let crown = solved["front_end"]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == "fork_crown")
            .map(Cylinder::parse)
            .transpose()?;
        let radius = tube.motion_radius(origin, axis);
        let mut radii = BTreeMap::from([("tire_to_down_tube".into(), radius)]);
        if crown.is_some() {
            radii.insert("crown_to_down_tube".into(), radius);
        }
        Ok(Self { tube, crown, radii })
    }

    pub(super) fn at(
        &self,
        tire: impl Fn(Vector) -> f64,
        inverse: &impl Fn(Vector) -> Vector,
        tolerance: f64,
    ) -> Map<String, Value> {
        let mut metrics = Map::new();
        metrics.insert(
            "tire_to_down_tube".into(),
            self.tube.clearance(tire, tolerance),
        );
        if let Some(crown) = &self.crown {
            metrics.insert(
                "crown_to_down_tube".into(),
                self.tube
                    .clearance(|p| crown.signed_distance(inverse(p)), tolerance),
            );
        }
        metrics
    }

    pub(crate) fn tire_clearances(
        &self,
        tire: impl Fn(Vector) -> f64,
        inverse: &impl Fn(Vector) -> Vector,
        rotate: &impl Fn(Vector) -> Vector,
        tolerance: f64,
    ) -> CoreResult<Map<String, Value>> {
        let mut metrics = Map::from_iter([(
            "tire_to_down_tube".into(),
            self.tube.clearance(|point| tire(inverse(point)), tolerance),
        )]);
        if let Some(crown) = &self.crown {
            let mut row = bounded_prism(&crown.prism, tire, tolerance, crown.radius);
            row["witness_mm"] = json!(rotate(vector(&row["witness_mm"])?));
            metrics.insert("crown_to_tire".into(), row);
        }
        Ok(metrics)
    }

    pub(crate) fn tube_scene(&self) -> Value {
        json!({"basis":self.tube.basis(),"vertices_mm":self.tube.vertices()})
    }

    pub(super) fn scene(
        &self,
        result: &mut Value,
        mut metrics: Map<String, Value>,
        rotate: &impl Fn(Vector) -> Vector,
        tire: impl Fn(Vector) -> f64,
        tolerance: f64,
    ) -> CoreResult<()> {
        let mut vertices = json!({"down_tube":self.tube.vertices()});
        if let Some(crown) = &self.crown {
            vertices["crown"] = json!(crown
                .prism
                .vertices()
                .into_iter()
                .map(rotate)
                .collect::<Vec<_>>());
            let mut row = bounded_prism(&crown.prism, tire, tolerance, crown.radius);
            row["witness_mm"] = json!(rotate(vector(&row["witness_mm"])?));
            metrics.insert("crown_to_tire".into(), row);
        }
        result["front_vertices_mm"] = vertices;
        result["front_clearances"] = json!(metrics);
        result["down_tube_basis"] = json!(self.tube.basis());
        Ok(())
    }
}
