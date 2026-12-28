//! Intersect the generators of a straight circular or elliptical tube with a finite mating envelope.
use std::f64::consts::{PI, TAU};

use bikecraft_cad::cutter::{self, merge_intervals};
use std::ops::Range;

use serde::Serialize;
use serde_json::{json, Value};

#[cfg(test)]
use crate::{geometry, Resources};
use crate::{
    geometry::{add, cross, dot, norm, scale, sub, unit},
    miter_exports::{Language, Options, Template},
    models::FrameSpec,
    CoreError, CoreResult,
};

mod curved_bridge;
#[cfg(test)]
mod method_tests;
pub(crate) mod wrap;

type Point = [f64; 3];
const STEPS: usize = 720;
const EPS: f64 = 1e-8;

// Wraps may use a sampled host instead of the CAD envelope.
/// The Italian title of a standard joint; `miter_exports` has the other five.
fn italian_title(joint: &str) -> Option<&'static str> {
    Some(match joint {
        "seat_bb" => "Piantone → movimento",
        "top_head" => "Orizzontale → tubo sterzo",
        "top_seat" => "Orizzontale → piantone",
        "down_head" => "Obliquo → tubo sterzo",
        "down_bb" => "Obliquo → movimento",
        "down_bb_seat" => "Obliquo → movimento e piantone",
        "seat_left_seat" => "Fodero alto sinistro → piantone",
        "seat_drive_seat" => "Fodero alto destro → piantone",
        "chain_left_bb" => "Fodero basso sinistro → movimento",
        "chain_drive_bb" => "Fodero basso destro → movimento",
        "seat_left_dropout" => "Fodero alto sinistro → forcellino",
        "seat_drive_dropout" => "Fodero alto destro → forcellino",
        "chain_left_dropout" => "Fodero basso sinistro → forcellino",
        "chain_drive_dropout" => "Fodero basso destro → forcellino",
        "seat_bridge_drive" => "Ponticello foderi alti → fodero destro",
        "seat_bridge_left" => "Ponticello foderi alti → fodero sinistro",
        "chain_bridge_drive" => "Ponticello foderi bassi → fodero destro",
        "chain_bridge_left" => "Ponticello foderi bassi → fodero sinistro",
        _ => return None,
    })
}

/// "Added tube → host", for the tube `id` of the frame.
fn extra_title(language: Language, spec: &FrameSpec, id: &str, host: &str) -> String {
    let tubes = crate::FamilyTubes::of_spec(spec);
    let name = crate::hole_wrap::host_name(language, &tubes, id);
    // A tube the person named keeps its id apart; the title is the general one.
    let name = if name == id {
        language.extra_tube().into()
    } else {
        name
    };
    let host = if host == "seat_tube" && spec.tandem_variant.is_some() {
        "stoker-seat"
    } else {
        host.strip_prefix("rear_").unwrap_or(host)
    };
    format!("{name} → {}", crate::hole_wrap::host_name(language, &tubes, host))
}

/// The title a joint's template prints, for lists that name it elsewhere.
pub fn joint_title(language: usize, spec: &FrameSpec, joint: &str) -> String {
    use Language::*;
    let language = [It, En, De, Es, Fr, Pt][language];
    let extra = joint.strip_prefix("extra:").and_then(|j| j.rsplit_once(':'));
    let Some((id, end)) = extra else {
        return language.label(joint, italian_title(joint).unwrap_or(joint)).to_owned();
    };
    let topology = spec.topology.as_ref();
    let host = topology.and_then(|topology| {
        let tube = topology.extra_tubes.iter().find(|tube| tube.id == id)?;
        let attachment = if end == "start" { &tube.start } else { &tube.end };
        Some(topology.mating_host(&tube.id, attachment))
    });
    extra_title(language, spec, id, host.unwrap_or_default())
}

struct Target {
    envelope: cutter::Target,
    surface: Option<(std::rc::Rc<[wrap::Plane]>, f64)>,
}

impl std::ops::Deref for Target {
    type Target = cutter::Target;

    fn deref(&self) -> &Self::Target {
        &self.envelope
    }
}

impl Target {
    fn new(start: Point, end: Point, diameters: [f64; 2]) -> CoreResult<Self> {
        Ok(Self {
            envelope: cutter::Target::new(start, end, diameters).map_err(CoreError::geometry)?,
            surface: None,
        })
    }

    fn intersection(
        &self,
        point: Point,
        direction: Point,
        range: Range<f64>,
        hits: &mut Vec<Range<f64>>,
    ) {
        if let Some((planes, gap)) = &self.surface {
            wrap::Plane::intersect(planes, *gap, point, direction, range, hits);
        } else {
            self.envelope.intersection(point, direction, range, hits);
        }
    }

    fn on_end(&self, point: Point) -> bool {
        match &self.surface {
            Some((planes, _)) => wrap::Plane::on_end(planes, point),
            None => self.envelope.on_end(point),
        }
    }
}

#[derive(Serialize)]
struct Cut {
    axial_mm: f64,
    point_mm: Point,
    on_target_end: bool,
    entry_mm: f64,
}

struct Section {
    axes: [Point; 2],
    radii: [f64; 2],
    oval: bool,
}

struct Generator {
    components: [Point; 2],
    radii: [f64; 2],
    sin_squared: f64,
    cos_squared: f64,
}

impl Generator {
    fn offset(&self, inset: f64) -> Point {
        add(
            scale(self.components[0], self.radii[0] - inset),
            scale(self.components[1], self.radii[1] - inset),
        )
    }

    fn inset_direction(&self) -> Point {
        add(self.components[0], self.components[1])
    }

    fn wall_jacobian(&self, inset: f64) -> f64 {
        self.radii[0] * self.sin_squared + self.radii[1] * self.cos_squared - inset
    }
}

impl Section {
    fn round(up: Point, side: Point, radius: f64) -> Self {
        Self {
            axes: [up, side],
            radii: [radius; 2],
            oval: false,
        }
    }

    fn generator(&self, angle: f64) -> Generator {
        let (sin, cos) = angle.sin_cos();
        Generator {
            components: [scale(self.axes[0], cos), scale(self.axes[1], sin)],
            radii: self.radii,
            sin_squared: sin * sin,
            cos_squared: cos * cos,
        }
    }

    fn bearing_parameter(&self, direction: Point) -> f64 {
        (dot(direction, self.axes[1]) / self.radii[1])
            .atan2(dot(direction, self.axes[0]) / self.radii[0])
    }

    fn arc(&self, first: f64, last: f64) -> f64 {
        let speed = |angle: f64| {
            let (sin, cos) = angle.sin_cos();
            (self.radii[0] * sin).hypot(self.radii[1] * cos)
        };
        let (a, b) = (first.min(last), first.max(last));
        let m = (a + b) / 2.;
        adaptive_arc(
            &speed,
            [[a, speed(a)], [m, speed(m)], [b, speed(b)]],
            1e-9,
            12,
        )
    }

    fn developed_generators(&self, up: Point, side: Point, measure_arc: bool) -> Vec<(f64, f64)> {
        if !self.oval {
            return (0..=STEPS)
                .map(|i| {
                    let t = i as f64 / STEPS as f64;
                    (TAU * t, TAU * self.radii[0] * t)
                })
                .collect();
        }
        let [u, v] = self.axes;
        let sign = (dot(u, up) * dot(v, side) - dot(u, side) * dot(v, up)).signum();
        let top = self.bearing_parameter(up);
        let left = top + sign * (sign * (self.bearing_parameter(side) - top)).rem_euclid(TAU);
        let stops = [
            top,
            left,
            top + sign * PI,
            left + sign * PI,
            top + sign * TAU,
        ];
        let per_quadrant = STEPS / 4;
        let mut result = vec![(top, 0.)];
        for endpoints in stops.windows(2) {
            let [start, end] = [endpoints[0], endpoints[1]];
            for i in 1..=per_quadrant {
                let angle = if i == per_quadrant {
                    end
                } else {
                    start + (end - start) * i as f64 / per_quadrant as f64
                };
                let (previous, developed) = *result.last().unwrap();
                let wrap_mm = if measure_arc {
                    developed + self.arc(previous, angle)
                } else {
                    0.
                };
                result.push((angle, wrap_mm));
            }
        }
        result
    }
}

fn adaptive_arc(
    speed: &impl Fn(f64) -> f64,
    nodes: [[f64; 2]; 3],
    tolerance: f64,
    depth: u8,
) -> f64 {
    let [a, m, b] = nodes;
    let x = (a[0] + m[0]) / 2.;
    let y = (m[0] + b[0]) / 2.;
    let left = [a, [x, speed(x)], m];
    let right = [m, [y, speed(y)], b];
    let simpson = |[[a, fa], [_, fm], [b, fb]]: [[f64; 2]; 3]| (b - a) * (fa + 4. * fm + fb) / 6.;
    let refined = simpson(left) + simpson(right);
    let delta = refined - simpson(nodes);
    if depth == 0 || delta.abs() <= 15. * tolerance {
        refined + delta / 15.
    } else {
        adaptive_arc(speed, left, tolerance / 2., depth - 1)
            + adaptive_arc(speed, right, tolerance / 2., depth - 1)
    }
}

struct Source {
    origin: Point,
    axis: Point,
    section: Section,
    profile: Vec<[f64; 2]>,
    taper: f64,
}

impl Source {
    fn length(&self) -> f64 {
        self.profile.last().unwrap()[0]
    }

    fn wall_volume_on_ray(&self, ray: &Generator, targets: &[Target], depth: f64) -> f64 {
        let mut total = 0.;
        let mut hits = Vec::new();
        for pair in self.profile.windows(2) {
            let [[s0, w0], [s1, w1]] = [pair[0], pair[1]];
            let slope = (w1 - w0) / (s1 - s0);
            let point = add(self.origin, ray.offset(depth * (w0 - slope * s0)));
            let direction = add(
                self.axis,
                scale(ray.inset_direction(), self.taper - depth * slope),
            );
            for target in targets {
                target.intersection(point, direction, s0..s1, &mut hits);
            }
            if targets.len() > 1 || targets[0].surface.is_some() {
                merge_intervals(&mut hits);
            }
            let jacobian = |s| {
                let wall = w0 + slope * (s - s0);
                ray.wall_jacobian(depth * wall - self.taper * s) * wall
            };
            for span in hits.drain(..) {
                let mid = (span.start + span.end) / 2.;
                // The polar wall Jacobian is quadratic on each stock interval.
                total += (span.end - span.start)
                    * (jacobian(span.start) + 4. * jacobian(mid) + jacobian(span.end))
                    / 6.;
            }
        }
        total
    }

    fn overlap_volume(&self, targets: &[Target], angles: u32, depths: u32) -> f64 {
        let step = TAU / f64::from(angles);
        let mut volume = 0.;
        for i in 0..angles {
            let ray = self.section.generator((f64::from(i) + 0.5) * step);
            for j in 0..=depths {
                let weight = if j == 0 || j == depths {
                    1.
                } else if j % 2 == 1 {
                    4.
                } else {
                    2.
                };
                volume += weight
                    * self.wall_volume_on_ray(&ray, targets, f64::from(j) / f64::from(depths));
            }
        }
        volume * step / (3. * f64::from(depths))
    }

    fn cut(&self, ray: &Generator, targets: &[Target], inner: bool) -> Option<Cut> {
        self.cut_generator(ray, targets, inner, false)
    }

    fn cut_generator(
        &self,
        ray: &Generator,
        targets: &[Target],
        inner: bool,
        retain_untouched: bool,
    ) -> Option<Cut> {
        let mut hits = Vec::new();
        let mut exits = Vec::new();
        for pair in self.profile.windows(2) {
            let [[s0, w0], [s1, w1]] = [pair[0], pair[1]];
            let slope = if inner { (w1 - w0) / (s1 - s0) } else { 0. };
            let inset = if inner { w0 - slope * s0 } else { 0. };
            let point = add(self.origin, ray.offset(inset));
            let direction = add(self.axis, scale(ray.inset_direction(), self.taper - slope));
            for target in targets {
                let first = hits.len();
                target.intersection(point, direction, s0..s1, &mut hits);
                exits.extend(hits[first..].iter().map(|span| (span.end, target)));
            }
        }
        merge_intervals(&mut hits);
        if retain_untouched && hits.is_empty() {
            return Some(Cut {
                axial_mm: 0.,
                point_mm: add(
                    self.origin,
                    ray.offset(if inner { self.profile[0][1] } else { 0. }),
                ),
                on_target_end: false,
                entry_mm: 0.,
            });
        }
        let [span] = hits.as_slice() else { return None };
        let axial_mm = span.end;
        if axial_mm >= self.length() - EPS {
            return None;
        }
        let wall = if inner {
            let pair = self
                .profile
                .windows(2)
                .find(|pair| axial_mm <= pair[1][0] + EPS)?;
            let [[s0, w0], [s1, w1]] = [pair[0], pair[1]];
            w0 + (w1 - w0) * (axial_mm - s0) / (s1 - s0)
        } else {
            0.
        };
        let point_mm = add(
            add(self.origin, scale(self.axis, axial_mm)),
            ray.offset(wall - self.taper * axial_mm),
        );
        Some(Cut {
            axial_mm,
            point_mm,
            on_target_end: exits
                .iter()
                .filter(|(exit, _)| (exit - axial_mm).abs() <= EPS)
                .all(|(_, target)| target.on_end(point_mm)),
            entry_mm: span.start,
        })
    }
}

#[derive(Serialize)]
struct Sample {
    wrap_mm: f64,
    outer: Option<Cut>,
    inner: Option<Cut>,
}

/// #295: does the developed cut trace mirror front to back (the generator at
/// `θ` against the one at `180° − θ`)? Only then are the FRONT and BACK sides
/// of a seat-tube cope interchangeable.
fn front_back_symmetric(samples: &[Sample]) -> bool {
    let steps = samples.len() - 1;
    let depth = |cut: &Option<Cut>| cut.as_ref().map(|c| c.axial_mm);
    samples[..steps].iter().enumerate().all(|(i, sample)| {
        let mirror = &samples[(steps + steps / 2 - i) % steps];
        [
            (&sample.outer, &mirror.outer),
            (&sample.inner, &mirror.inner),
        ]
        .into_iter()
        .all(|(a, b)| match (depth(a), depth(b)) {
            (Some(a), Some(b)) => (a - b).abs() <= 1e-6,
            (a, b) => a.is_none() && b.is_none(),
        })
    })
}

/// Bounds of a round CAD end. At the intersection of two cutters (BB and
/// seat tube), a sharp extremum can lie between the half-degree wrap samples.
/// Refine only around the sampled extrema, keeping the printed wrap unchanged.
fn end_bounds(source: &Source, cutters: &[Target], samples: &[Sample], plain: bool) -> [Point; 2] {
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    if plain {
        for (i, axis) in source.axis.into_iter().enumerate() {
            let extent = source.section.radii[0] * (1. - axis.powi(2)).max(0.).sqrt();
            bounds[0][i] = source.origin[i] - extent;
            bounds[1][i] = source.origin[i] + extent;
        }
        return bounds;
    }
    let mut extrema = [[0; 3]; 2];
    let mut include = |index, point: Point| {
        for (i, p) in point.into_iter().enumerate() {
            if p < bounds[0][i] {
                bounds[0][i] = p;
                extrema[0][i] = index;
            }
            if p > bounds[1][i] {
                bounds[1][i] = p;
                extrema[1][i] = index;
            }
        }
    };
    for (i, sample) in samples.iter().enumerate() {
        for cut in [&sample.outer, &sample.inner].into_iter().flatten() {
            include(i, cut.point_mm);
        }
    }
    if cutters.len() > 1 {
        for i in extrema.into_iter().flatten() {
            for j in -15..=15 {
                let ray = source
                    .section
                    .generator((i as f64 + f64::from(j) / 16.) * TAU / STEPS as f64);
                for inner in [false, true] {
                    if let Some(cut) = source.cut(&ray, cutters, inner) {
                        for (k, p) in cut.point_mm.into_iter().enumerate() {
                            bounds[0][k] = bounds[0][k].min(p);
                            bounds[1][k] = bounds[1][k].max(p);
                        }
                    }
                }
            }
        }
    }
    bounds
}

#[derive(Serialize)]
struct FlangeCheck {
    center_angle_deg: f64,
    sweep_deg: f64,
    contact_range_from_center_deg: Option<[f64; 2]>,
    stock_start_station_range_mm: Option<[f64; 2]>,
    contact_station_range_mm: Option<[f64; 2]>,
    status: &'static str,
}

fn flange_axial_contact(
    source: &Source,
    target: &Target,
    along: Point,
    across_offset: f64,
    tube_radius: f64,
) -> Option<[f64; 2]> {
    const PRECISION_MM: f64 = 1e-6;
    let relative = sub(source.origin, target.origin);
    let speed = source.axis[0].hypot(source.axis[2]);
    let slope = dot(source.axis, target.axis) / speed;
    let along_offset = dot(relative, along);
    let offset = dot(relative, target.axis) - slope * along_offset;
    let rim = tube_radius / speed;
    let radius = target.radius;
    let furthest = across_offset.abs() + tube_radius;
    let radial_min = ((radius - furthest) * (radius + furthest)).sqrt();
    let root_sensitivity = furthest / radial_min;
    let roundoff = 64.
        * f64::EPSILON
        * (offset.abs()
            + slope.abs() * (along_offset.abs() + radius * (1. + root_sensitivity))
            + rim
            + 1.);
    if !roundoff.is_finite() || roundoff > PRECISION_MM {
        return None;
    }

    // In the source cross-section use q across the inward XZ projection
    // and t along the orthogonal direction in the plane of the axes.
    // For fixed q the lateral exit station is affine in t, so both extrema
    // of the entire wall occur on the outer rim t = ±r sin(theta).
    let q = |theta: f64| across_offset + tube_radius * theta.cos();
    let station =
        |abs_q: f64| offset + slope * ((radius - abs_q) * (radius + abs_q)).max(0.).sqrt();
    let mut best = [f64::INFINITY, f64::NEG_INFINITY];
    let mut budget = 65_536;
    for sign in [-1., 1.] {
        let evaluate = |theta: f64| station(q(theta).abs()) + sign * rim * theta.sin();
        let mut intervals = vec![[0., PI]];
        for angle in [0., PI / 2., PI] {
            let y = evaluate(angle);
            best = [best[0].min(y), best[1].max(y)];
        }
        while let Some([a, b]) = intervals.pop() {
            // Cosine is monotone on this interval domain. Independently
            // bound the square root and sine on [a,b]; this encloses every
            // exit even when their extrema are attained at different angles.
            let [ql, qh] = [q(b), q(a)];
            let nearest = 0_f64.clamp(ql, qh).abs();
            let [y0, y1] = [station(nearest), station(ql.abs().max(qh.abs()))];
            let [s0, s1] = [a.sin(), b.sin()];
            let max_sin = if a <= PI / 2. && b >= PI / 2. {
                1.
            } else {
                s0.max(s1)
            };
            let [t0, t1] = [sign * rim * s0.min(s1), sign * rim * max_sin];
            if y0.min(y1) + t0.min(t1) >= best[0] - PRECISION_MM
                && y0.max(y1) + t0.max(t1) <= best[1] + PRECISION_MM
            {
                continue;
            }
            if budget == 0 {
                return None;
            }
            budget -= 1;
            let mid = (a + b) / 2.;
            let y = evaluate(mid);
            best = [best[0].min(y), best[1].max(y)];
            intervals.extend([[a, mid], [mid, b]]);
        }
    }
    let padding = PRECISION_MM + roundoff;
    Some([best[0] - padding, best[1] + padding])
}

fn flange_check(
    source: &Source,
    target: &Target,
    sector: &Value,
    incomplete: bool,
    cap: bool,
) -> FlangeCheck {
    let center = sector["center_angle_deg"]
        .as_f64()
        .expect("resolved flange center");
    let sweep = sector["sweep_deg"].as_f64().expect("resolved flange sweep");
    let footprint = (|| {
        let along = unit([source.axis[0], 0., source.axis[2]]).ok()?;
        let across = [-along[2], 0., along[0]];
        // Each generator has a constant across-coordinate in the XZ plane.
        // At the far root along the inward ray, its radial direction makes
        // asin(across / R) with the inward projection. The outer rim spans
        // the whole range of across-coordinates for every wall depth.
        let mean = dot(sub(source.origin, target.origin), across);
        let tube_radius = source.section.radii[0];
        let [lo, hi] = [mean - tube_radius, mean + tube_radius].map(|q| q / target.radius);
        if lo <= -1. || hi >= 1. {
            return None;
        }
        let [lo, hi] = [lo.asin().to_degrees(), hi.asin().to_degrees()];
        let midpoint = along[2].atan2(along[0]).to_degrees() + (lo + hi) / 2.;
        let delta = (midpoint - center + 180.).rem_euclid(360.) - 180.;
        let half = (hi - lo) / 2.;
        let relative = sub(source.origin, target.origin);
        let start = dot(relative, target.axis);
        let start_extent = tube_radius * source.axis[0].hypot(source.axis[2]);
        Some((
            [delta - half, delta + half],
            [start - start_extent, start + start_extent],
            flange_axial_contact(source, target, along, mean, tube_radius),
        ))
    })();
    let (contact, stock_start, exit) = match footprint {
        Some((angular, start, exit)) => (Some(angular), Some(start), exit),
        None => (None, None, None),
    };
    let extends_past_cap = stock_start
        .is_some_and(|[lo, hi]| lo < -EPS || hi > target.length + EPS)
        || exit.is_some_and(|[lo, hi]| lo <= EPS || hi >= target.length - EPS);
    let status = match (contact, exit) {
        _ if cap || extends_past_cap => "axial_edge",
        _ if incomplete => "incomplete_contact",
        (None, _) | (_, None) => "unresolved_footprint",
        (Some([lo, hi]), Some(_))
            if sweep < 360. && (lo < -sweep / 2. - EPS || hi > sweep / 2. + EPS) =>
        {
            "outside_sector"
        }
        _ => "within_sector",
    };
    FlangeCheck {
        center_angle_deg: center,
        sweep_deg: sweep,
        contact_range_from_center_deg: contact,
        stock_start_station_range_mm: stock_start,
        contact_station_range_mm: exit,
        status,
    }
}

fn head_setup(source: &Source, target: &Target, samples: &[Sample], cap_contact: bool) -> Value {
    let top = samples[0].outer.as_ref().unwrap();
    let bottom = samples[STEPS / 2].outer.as_ref().unwrap();
    let local = |cut: &Cut| {
        let relative = sub(cut.point_mm, target.origin);
        let station = dot(relative, target.axis).clamp(0., target.length);
        let diameter = 2. * (target.radius + target.taper * station);
        (station, diameter)
    };
    let edge = |cut: &Cut| {
        let (station, diameter) = local(cut);
        json!({"target_station_mm":station, "target_diameter_mm":diameter,
            "on_target_end":cut.on_target_end})
    };
    // The opposite clock generators lie in the frame's side plane. The
    // chord between their cut points follows the cone's near-side generator
    // only when both exit on the same lateral side.
    let radial = |cut: &Cut| {
        let p = sub(cut.point_mm, target.origin);
        sub(p, scale(target.axis, dot(p, target.axis)))
    };
    let cuts = samples
        .iter()
        .flat_map(|s| [s.outer.as_ref().unwrap(), s.inner.as_ref().unwrap()]);
    let guide = if cap_contact
        || dot(radial(top), radial(bottom)) <= 0.
        || cuts.clone().any(|cut| cut.entry_mm > EPS)
    {
        Value::Null
    } else if let Ok(generator) = unit(sub(top.point_mm, bottom.point_mm)) {
        let [min, max] = cuts
            .map(|cut| local(cut).1)
            .fold([f64::INFINITY, 0_f64], |[lo, hi], d| [lo.min(d), hi.max(d)]);
        let angle = dot(generator, source.axis)
            .abs()
            .min(1.)
            .acos()
            .to_degrees();
        json!({"angle_to_source_axis_deg":angle, "sampled_target_diameter_range_mm":[min,max]})
    } else {
        Value::Null
    };
    json!({"outer_top":edge(top), "outer_bottom":edge(bottom), "precut_reference":guide})
}

#[cfg(test)]
pub(crate) fn study(
    spec: &FrameSpec,
    resources: &Resources,
    joint: &str,
    head_diameters: Option<[f64; 2]>,
    measure_volume: bool,
    output: Options,
) -> CoreResult<Value> {
    let frame = geometry::solve(spec, resources)?;
    study_resolved(
        spec,
        &frame,
        joint,
        head_diameters,
        measure_volume,
        output,
        true,
    )
}

fn decode_point(v: &Value) -> Point {
    std::array::from_fn(|i| v[i].as_f64().expect("resolved geometry point"))
}

fn bridge_target(
    frame: &Value,
    host: &str,
    attachment: Point,
) -> CoreResult<(Point, Point, [f64; 2], usize)> {
    let stay = &frame["rear_triangle"]["stays"][host];
    let segments = stay["segments"]
        .as_array()
        .ok_or_else(|| CoreError::geometry("Missing bridge mating stay"))?;
    for (index, segment) in segments
        .iter()
        .enumerate()
        .filter(|(_, segment)| segment["kind"] == "line")
    {
        let start = decode_point(&segment["start_mm"]);
        let end = decode_point(&segment["end_mm"]);
        let delta = sub(end, start);
        let relative = sub(attachment, start);
        let fraction = dot(relative, delta) / dot(delta, delta);
        if (-EPS..=1. + EPS).contains(&fraction)
            && norm(sub(relative, scale(delta, fraction))) <= 1e-6
        {
            return Ok((
                start,
                end,
                [stay["diameter_mm"].as_f64().unwrap(); 2],
                index,
            ));
        }
    }
    Err(CoreError::geometry(
        "Bridge miters require a straight mating stay segment at the attachment",
    ))
}

fn seat_envelope(
    spec: &FrameSpec,
    frame: &Value,
    upper: bool,
) -> CoreResult<(Point, Point, [f64; 2])> {
    let custom = &frame["tubing"]["seat_tube"];
    if custom.is_null() {
        let curve = &frame["seat_curve"];
        let samples = curve["samples"].as_array().expect("resolved seat samples");
        let (start, end) = match (curve["radius"].is_null(), upper) {
            (true, _) => (&samples[0], &samples[samples.len() - 1]),
            (false, true) => (&samples[samples.len() - 2], &samples[samples.len() - 1]),
            (false, false) => (&samples[0], &samples[1]),
        };
        return Ok((decode_point(start), decode_point(end), [spec.seat_od; 2]));
    }
    let stations = custom["stations"]
        .as_array()
        .expect("resolved seat stations");
    let diameter = stations[0]["section"]["width_mm"]
        .as_f64()
        .expect("resolved width");
    if stations.iter().any(|station| {
        let section = &station["section"];
        section["kind"] != "round"
            || (section["width_mm"].as_f64().expect("resolved width") - diameter).abs() > EPS
    }) {
        return Err(CoreError::geometry(
            "Miter development requires a round seat target of constant outer diameter",
        ));
    }
    let segments = custom["path"]["segments"]
        .as_array()
        .expect("resolved seat segments");
    let segment = if upper {
        &segments[segments.len() - 1]
    } else {
        &segments[0]
    };
    Ok((
        decode_point(&segment["start_mm"]),
        decode_point(&segment["end_mm"]),
        [diameter; 2],
    ))
}

/// #295: the seat tube as a straight source along its tangent at the bottom
/// bracket. The standard bent tube uses its lower straight (BB to the bend
/// entry); a custom seat tube uses the end tangent of its first path segment.
fn seat_source(spec: &FrameSpec, frame: &Value) -> CoreResult<Value> {
    let bb = decode_point(&frame["points"]["bb"]);
    let custom = &frame["tubing"]["seat_tube"];
    let (start, length, tangent, diameter, profile, code, source_id): (
        Point,
        f64,
        Point,
        f64,
        Vec<Value>,
        &str,
        String,
    ) = if custom.is_null() {
        let curve = &frame["seat_curve"];
        let samples = curve["samples"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat samples"))?;
        let first = samples
            .first()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat samples"))?;
        let next = samples
            .get(1)
            .ok_or_else(|| CoreError::geometry("Missing resolved seat samples"))?;
        let start = decode_point(first);
        let tangent = unit(sub(decode_point(next), start))?;
        let length = norm(sub(decode_point(&frame["points"]["seat_top"]), bb));
        (
            start,
            length,
            tangent,
            spec.seat_od,
            vec![json!([0., spec.seat_wall]), json!([length, spec.seat_wall])],
            "DECLARED",
            "resolved seat tube".into(),
        )
    } else {
        let stations = custom["stations"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat stations"))?;
        let first = stations
            .first()
            .and_then(|station| station["section"]["width_mm"].as_f64())
            .ok_or_else(|| CoreError::geometry("Missing resolved seat diameter"))?;
        if stations.iter().any(|station| {
            let section = &station["section"];
            section["kind"] != "round"
                || (section["width_mm"].as_f64().expect("resolved width") - first).abs() > EPS
        }) {
            return Err(CoreError::new(
                "miter_seat_source",
                "/payload/document/geometry/tube_overrides/seat_tube",
                "The seat tube needs a constant round outside diameter for this bottom bracket wrap.",
            ));
        }
        let segments = custom["path"]["segments"]
            .as_array()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat segments"))?;
        let segment = segments
            .first()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat segments"))?;
        let start = decode_point(&segment["start_mm"]);
        let tangent = if segment["kind"] == "arc" {
            let centre = decode_point(&segment["center_mm"]);
            unit(cross(decode_point(&segment["normal"]), sub(start, centre)))?
        } else {
            unit(sub(decode_point(&segment["end_mm"]), start))?
        };
        let length = custom["path"]["length_mm"]
            .as_f64()
            .ok_or_else(|| CoreError::geometry("Missing resolved seat length"))?;
        let profile = stations
            .iter()
            .map(|station| {
                json!([
                    station["s_mm"].as_f64(),
                    station["section"]["wall_mm"].as_f64()
                ])
            })
            .collect();
        (
            start,
            length,
            tangent,
            first,
            profile,
            "CUSTOM",
            custom["source"]
                .as_str()
                .unwrap_or("project seat tube")
                .into(),
        )
    };
    let end = add(start, scale(tangent, length));
    Ok(
        json!({"start":start,"end":end,"length":length,"profile":profile,
        "stock":{"code":code, "source_id":source_id, "od":diameter, "length":length},
        "trim_start":0., "trim_end":0.}),
    )
}

/// The same finite mating surfaces drive snapping, developments and CAD cutters.
pub fn extra_host_envelope(
    spec: &FrameSpec,
    frame: &Value,
    host: &str,
) -> Option<([f64; 3], [f64; 3], [f64; 2])> {
    let points = &frame["points"];
    if let Some(custom) = frame["tubing"].get(host) {
        let [segment] = custom["path"]["segments"].as_array()?.as_slice() else {
            return None;
        };
        if segment["kind"] != "line" {
            return None;
        }
        let stations = custom["stations"].as_array()?;
        let first = &stations.first()?["section"];
        let start = decode_point(&segment["start_mm"]);
        let end = decode_point(&segment["end_mm"]);
        let length = norm(sub(end, start));
        let d1 = first["width_mm"].as_f64()?;
        let d2 = stations.last()?["section"]["width_mm"].as_f64()?;
        for station in stations {
            let section = &station["section"];
            let nominal = d1 + (d2 - d1) * station["s_mm"].as_f64()? / length;
            if section["kind"] != "round" || (section["width_mm"].as_f64()? - nominal).abs() > EPS {
                return None;
            }
        }
        return Some((start, end, [d1, d2]));
    }
    match host {
        "head_tube" => Some((
            decode_point(&points["head_bottom"]),
            decode_point(&points["head_top"]),
            spec.head_diameters(),
        )),
        "bb_shell" => Some((
            [0., -spec.bb_width / 2., 0.],
            [0., spec.bb_width / 2., 0.],
            [spec.bb_od; 2],
        )),
        "seat_tube"
            if frame["seat_curve"]["radius"].is_null() && frame["tubing"][host].is_null() =>
        {
            Some((
                decode_point(&points["bb"]),
                decode_point(&points["seat_top"]),
                [spec.seat_od; 2],
            ))
        }
        "top_tube" | "down_tube" if frame["tubing"][host].is_null() => {
            let tube = &frame["tubes"][host];
            Some((
                decode_point(tube.get("start")?),
                decode_point(&tube["end"]),
                [tube["stock"]["od"].as_f64()?; 2],
            ))
        }
        _ => {
            if let Some(key) = host.strip_prefix("rear_") {
                let stay = &frame["rear_triangle"]["stays"][key];
                let [line] = stay["segments"].as_array()?.as_slice() else {
                    return None;
                };
                let d = stay["diameter_mm"].as_f64()?;
                if line["kind"] != "line"
                    || stay["normal_diameter_mm"]
                        .as_f64()
                        .is_some_and(|other| other != d)
                {
                    return None;
                }
                return Some((
                    decode_point(&line["start_mm"]),
                    decode_point(&line["end_mm"]),
                    [d; 2],
                ));
            }
            let tube = frame["extra_tubes"]
                .as_array()?
                .iter()
                .find(|t| t["id"] == host)?;
            Some((
                decode_point(&tube["start"]),
                decode_point(&tube["end"]),
                [tube["diameter_mm"].as_f64()?; 2],
            ))
        }
    }
}

/// Sample a joint's outside rim from already solved geometry for drawings.
pub fn resolved_miter_profile(spec: &FrameSpec, frame: &Value, joint: &str) -> CoreResult<Value> {
    study_output(
        spec,
        frame,
        joint,
        None,
        false,
        Default::default(),
        Output::Drawing,
    )
}

/// Saw angles and offsets belong only to shop drawings. The resolved
/// cutters also cross the CAD boundary, which has its own stable schema.
#[cfg(feature = "shop-sheet-data")]
pub fn bench_profile(spec: &FrameSpec, frame: &Value, joint: &str) -> CoreResult<Value> {
    study_output(
        spec,
        frame,
        joint,
        None,
        false,
        Default::default(),
        Output::Bench,
    )
}

enum Output {
    Study {
        render_svg: bool,
    },
    Availability,
    IntersectionCut,
    #[cfg(feature = "shop-sheet-data")]
    Bench,
    Drawing,
}

/// The finite part of the stock and the cutters needed by the size-run check.
pub(crate) fn intersection_cut(spec: &FrameSpec, frame: &Value, joint: &str) -> CoreResult<Value> {
    study_output(
        spec,
        frame,
        joint,
        None,
        false,
        Options::default(),
        Output::IntersectionCut,
    )
}

/// Reuse the resolved frame and the actual cut checks. A menu needs
/// failure reasons, not 720 samples, volumes and paper artwork per joint.
pub(crate) fn unavailable_joints(spec: &FrameSpec, frame: &Value, ids: &[Value]) -> Value {
    let mut errors = json!({});
    for joint in ids.iter().filter_map(Value::as_str) {
        match study_output(
            spec,
            frame,
            joint,
            None,
            false,
            Options::default(),
            Output::Availability,
        ) {
            Ok(report) if report["status"] == "incomplete" => errors[joint] = report,
            Err(error) => errors[joint] = json!(error.message),
            _ => {}
        }
    }
    errors
}

pub(crate) fn study_resolved(
    spec: &FrameSpec,
    frame: &Value,
    joint: &str,
    head_diameters: Option<[f64; 2]>,
    measure_volume: bool,
    options: Options,
    render_svg: bool,
) -> CoreResult<Value> {
    study_output(
        spec,
        frame,
        joint,
        head_diameters,
        measure_volume,
        options,
        Output::Study { render_svg },
    )
}

fn study_output(
    spec: &FrameSpec,
    frame: &Value,
    joint: &str,
    head_diameters: Option<[f64; 2]>,
    measure_volume: bool,
    output: Options,
    mode: Output,
) -> CoreResult<Value> {
    let render_svg = !crate::STARTUP
        && matches!(
            mode,
            Output::Availability | Output::Study { render_svg: true }
        );
    let drawing = matches!(mode, Output::Drawing);
    let Options {
        format: export,
        language,
        holes: ref drill_rows,
        geometry,
        ..
    } = output;
    let export = if crate::STARTUP { None } else { export };
    let extra = if let Some(name) = joint.strip_prefix("extra:") {
        let (id, end) = name
            .rsplit_once(':')
            .ok_or_else(|| CoreError::validation("Invalid extra tube joint"))?;
        let tube = frame["extra_tubes"]
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|t| {
                    t["id"] == id
                        && (render_svg || !t["material"].is_null())
                        && t["wall_mm"].is_number()
                })
            })
            .ok_or_else(|| CoreError::validation("Unknown fitted tube"))?;
        if !matches!(end, "start" | "end") {
            return Err(CoreError::validation("Unknown tube end"));
        }
        Some((tube, end))
    } else {
        None
    };
    let extra_role;
    let (role, rear) = match joint {
        "seat_bb" => ("seat_tube", false),
        "top_head" | "top_seat" => ("top_tube", false),
        "down_head" | "down_bb" | "down_bb_seat" => ("down_tube", false),
        "seat_left_seat" | "seat_left_dropout" => ("seat_left", true),
        "seat_drive_seat" | "seat_drive_dropout" => ("seat_drive", true),
        "chain_left_bb" | "chain_left_dropout" => ("chain_left", true),
        "chain_drive_bb" | "chain_drive_dropout" => ("chain_drive", true),
        "seat_bridge_drive" | "seat_bridge_left" => ("seat_bridge", true),
        "chain_bridge_drive" | "chain_bridge_left" => ("chain_bridge", true),
        _ if extra.is_some() => {
            extra_role = format!("extra_tube_{}", extra.unwrap().0["id"].as_str().unwrap());
            (extra_role.as_str(), false)
        }
        _ => return Err(CoreError::validation("Unknown miter joint")),
    };
    let label = italian_title(joint).unwrap_or(joint);
    let is_head = matches!(joint, "top_head" | "down_head");
    let dropout = joint.ends_with("_dropout");
    let bridge = extra.is_none() && role.ends_with("_bridge");
    let reverse = extra.is_some_and(|(_, end)| end == "end")
        || is_head
        || dropout
        || (bridge && joint.ends_with("_left"));
    if role == "top_tube" && !spec.has_top_tube() {
        return Err(CoreError::geometry(
            "The standard top tube is absent from this topology",
        ));
    }
    if role == "down_tube" && !spec.has_down_tube() {
        return Err(CoreError::geometry(
            "The standard down tube is absent from this topology",
        ));
    }
    if let Some(ds) = head_diameters {
        if !is_head || ds.iter().any(|d| !(30. ..=90.).contains(d)) {
            return Err(CoreError::validation(
                "Head diameters must be 30–90 mm and apply only to head joints",
            ));
        }
    }
    let stay = &frame["rear_triangle"][if bridge { "bridges" } else { "stays" }][role];
    let proxy = rear && frame["rear_triangle"]["proxy"] == true;
    let bend = if render_svg {
        wrap::bend_distance(frame, role, stay, reverse)
    } else {
        None
    };
    if bridge && !stay.is_null() && !proxy {
        let (family, _) = role.split_once('_').unwrap();
        let side = if reverse { "left" } else { "drive" };
        let host = format!("{family}_{side}");
        let origin = decode_point(&stay[if reverse { "end_mm" } else { "start_mm" }]);
        let joint = || curved_bridge::Joint {
            name: joint,
            label,
            role,
            host: &host,
            at_end: reverse,
        };
        let diameter = stay["diameter_mm"].as_f64().unwrap();
        let normal = stay["normal_diameter_mm"].as_f64().unwrap_or(diameter);
        if let Some(blend) =
            curved_bridge::BlendTarget::near(frame, &host, origin, diameter.max(normal) / 2.)
        {
            let target = curved_bridge::BridgeTarget::Blend(Box::new(blend));
            if let Ok(result) = curved_bridge::study(
                frame,
                stay,
                joint(),
                Some(target),
                measure_volume,
                output.clone(),
                render_svg,
            ) {
                return Ok(result);
            }
        }
        let arc = curved_bridge::arc_at(frame, &host, origin);
        if arc.is_some() || stay["segments"][0]["kind"] == "arc" {
            return curved_bridge::study(
                frame,
                stay,
                joint(),
                arc.map(curved_bridge::BridgeTarget::Arc),
                measure_volume,
                output.clone(),
                render_svg,
            );
        }
    }
    let rear_tube;
    let seat_tube;
    let tube = if let Some((t, _)) = extra {
        rear_tube = json!({"start":t["start"], "end":t["end"],"profile":[[0.,t["wall_mm"]],[t["length_mm"],t["wall_mm"]]],
            "stock":{"code":t["material"],"source_id":"declared","od":t["diameter_mm"]}});
        &rear_tube
    } else if rear {
        if stay.is_null() {
            if bridge {
                return Err(CoreError::geometry(
                    "Bridge miters require a declared bridge",
                ));
            }
            return Err(CoreError::geometry(
                "Stay miters require a declared rear triangle",
            ));
        }
        let segments = stay["segments"].as_array().expect("resolved stay segments");
        let segment = if dropout {
            segments.last().unwrap()
        } else {
            &segments[0]
        };
        if segment["kind"] != "line" && !render_svg {
            return Err(CoreError::geometry(
                "Stay miters require a straight terminal segment",
            ));
        }
        let length = norm(sub(
            decode_point(&segment["end_mm"]),
            decode_point(&segment["start_mm"]),
        ));
        let wall = stay["wall_mm"].as_f64().expect("resolved stay wall");
        let source_id = if proxy {
            "study proxy"
        } else if bridge {
            "declared rear bridge"
        } else {
            "declared rear stay"
        };
        rear_tube = json!({"start":segment["start_mm"],"end":segment["end_mm"],
            "profile":[[0.,wall],[length,wall]],
            "stock":{"code":"DECLARED", "source_id":source_id, "od":stay["diameter_mm"]}});
        &rear_tube
    } else if joint == "seat_bb" {
        // #295: the seat tube's own BB cope, developed from the tangent at the
        // bottom-bracket end (a bent or curved tube does not follow its chord).
        seat_tube = seat_source(spec, frame)?;
        &seat_tube
    } else {
        &frame["tubes"][role]
    };
    let a = decode_point(&tube["start"]);
    let b = decode_point(&tube["end"]);
    let (origin, far) = if reverse { (b, a) } else { (a, b) };
    let mut axis = unit(sub(far, origin))?;
    let mut length = norm(sub(far, origin));
    fn end_plane(rows: &Value, reverse: bool) -> &Value {
        if reverse {
            rows.as_array().unwrap().last().unwrap()
        } else {
            &rows[0]
        }
    }
    if render_svg && bend.is_some() {
        let custom = &frame["tubing"][role];
        if custom.is_object() {
            axis = scale(
                decode_point(&end_plane(&custom["stations"], reverse)["tangent"]),
                if reverse { -1. } else { 1. },
            );
            length = custom["path"]["length_mm"].as_f64().unwrap();
        } else if rear && bend == Some(0.) {
            let arc = end_plane(&stay["segments"], reverse);
            axis = unit(cross(
                decode_point(&arc["normal"]),
                sub(origin, decode_point(&arc["center_mm"])),
            ))?;
            if reverse {
                axis = scale(axis, -1.);
            }
        }
    }
    // #295: the seat tube's seam is its forward generator (FRONT on the wrap),
    // also when the tube stands vertical.
    let ref_up = if joint == "seat_bb" || (extra.is_some() && axis[2].abs() > 0.99) {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let up = if render_svg && joint != "seat_bb" {
        crate::placement::top(axis)?
    } else {
        unit(sub(ref_up, scale(axis, dot(ref_up, axis))))?
    };
    // Use the same positive quarter turn for both ends, the machine
    // coordinates and the end-on diagram. Template::paper accounts for
    // the printed face and inward axis once, including any hole outlines.
    let side = if bridge || extra.is_some() {
        cross(if reverse { scale(axis, -1.) } else { axis }, up)
    } else if rear {
        let quarter = cross(axis, up);
        if quarter[1] < 0. {
            scale(quarter, -1.)
        } else {
            quarter
        }
    } else {
        [0., 1., 0.]
    };
    let mut section = Section::round(up, side, tube["stock"]["od"].as_f64().unwrap() / 2.);
    if bridge {
        if let Some(normal) = stay["normal_diameter_mm"].as_f64() {
            let first = &stay["sections"][0];
            let radial = stay["diameter_mm"].as_f64().unwrap();
            if normal != radial {
                section = Section {
                    axes: [
                        decode_point(&first["axis_u"]),
                        decode_point(&first["axis_v"]),
                    ],
                    radii: [radial / 2., normal / 2.],
                    oval: true,
                };
            }
        }
    }
    if rear && !bridge && stay["section_profile"].is_object() {
        // A profiled stay (#166) is developed with the section at its joint,
        // using the local ellipse on paper. CAD needs a constant terminal section.
        let segments = stay["segments"].as_array().expect("resolved stay segments");
        let segment = if dropout {
            segments.last().unwrap()
        } else {
            &segments[0]
        };
        let (s0, s1) = (
            segment["s0_mm"].as_f64().unwrap(),
            segment["s1_mm"].as_f64().unwrap(),
        );
        let planes: Vec<&Value> = stay["sections"]
            .as_array()
            .expect("resolved stay sections")
            .iter()
            .filter(|plane| {
                let s = plane["s_mm"].as_f64().unwrap();
                s >= s0 - 1e-9 && s <= s1 + 1e-9
            })
            .collect();
        let dims = |plane: &Value| {
            ["width_mm", "height_mm"].map(|key| plane["section"][key].as_f64().unwrap())
        };
        let first = if dropout {
            *planes.last().unwrap()
        } else {
            planes[0]
        };
        let [width, height] = dims(first);
        if !render_svg
            && planes.iter().any(|plane| {
                let [w, h] = dims(plane);
                (w - width).abs() > EPS || (h - height).abs() > EPS
            })
        {
            return Err(CoreError::geometry(
                "Stay miters require a constant section along the terminal straight",
            ));
        }

        section = if (width - height).abs() <= EPS {
            Section::round(up, side, width / 2.)
        } else {
            Section {
                axes: [
                    decode_point(&first["axis_u"]),
                    decode_point(&first["axis_v"]),
                ],
                radii: [width / 2., height / 2.],
                oval: true,
            }
        };
    }
    let mut taper = 0.;
    // #295: the seat-tube cope is developed from a synthetic straight source
    // along the end tangent, so a custom curved tube needs no taper check.
    if let Some(stock) = spec.tube_overrides.get(role).filter(|_| joint != "seat_bb") {
        let stations = frame["tubing"][role]["stations"]
            .as_array()
            .expect("resolved stock stations");
        // A bent tube's paper references only its terminal straight.
        // Never extend a cone through a bend to find the opposite end.
        let stations = if bend.is_some() {
            std::slice::from_ref(if reverse {
                stations.last().unwrap()
            } else {
                &stations[0]
            })
        } else {
            stations.as_slice()
        };
        let first = &stations[0];
        let dimensions = |station: &Value| {
            ["width_mm", "height_mm"].map(|key| {
                station["section"][key]
                    .as_f64()
                    .expect("resolved section dimension")
            })
        };
        let [width, height] = dimensions(first);
        let [end_width, _] = dimensions(stations.last().unwrap());
        let round = first["section"]["kind"] == "round";
        let drift = end_width - width;
        if (!stock.bends.is_empty() && !render_svg)
            || !matches!(first["section"]["kind"].as_str(), Some("round" | "oval"))
            || stations.iter().any(|station| {
                let [w, h] = dimensions(station);
                if round {
                    let fraction = station["s_mm"].as_f64().unwrap() / length;
                    (w - width - drift * fraction).abs() > EPS || (h - w).abs() > EPS
                } else {
                    (w - width).abs() > EPS || (h - height).abs() > EPS
                }
            })
        {
            return Err(CoreError::geometry(
                "Miter development requires a straight source with a constant round or elliptical section, or a single linear round taper",
            ));
        }
        if round && (bend.is_some() || drift.abs() > EPS) {
            taper = if is_head { -drift } else { drift } / (2. * length);
            section = Section::round(up, side, if is_head { end_width } else { width } / 2.);
        }
        if first["section"]["kind"] == "oval" {
            let first = if reverse {
                stations.last().unwrap()
            } else {
                first
            };
            section = Section {
                axes: [
                    decode_point(&first["axis_u"]),
                    decode_point(&first["axis_v"]),
                ],
                radii: [width / 2., height / 2.],
                oval: true,
            };
        }
    }
    let mut profile: Vec<[f64; 2]> =
        serde_json::from_value(tube["profile"].clone()).expect("resolved wall profile");
    if reverse {
        profile.reverse();
        for station in &mut profile {
            station[0] = length - station[0];
        }
    }
    let source = Source {
        origin,
        axis,
        section,
        profile,
        taper,
    };
    let flange = &stay["dropout_flange"];
    let declared_flange = dropout && !flange.is_null();
    let mut bridge_contact = None;
    let mut sampled = None;
    let mut host_surface = |host: &str, upper: Option<bool>| -> CoreResult<_> {
        if let Some(upper) = upper {
            if !render_svg || frame["tubing"]["seat_tube"].is_null() {
                return seat_envelope(spec, frame, upper);
            }
        }
        let profiled = host
            .strip_prefix("rear_")
            .is_some_and(|id| frame["rear_triangle"]["stays"][id]["section_profile"].is_object());
        if !render_svg || !profiled {
            if let Some(surface) = extra_host_envelope(spec, frame, host) {
                return Ok(surface);
            }
        }
        if !render_svg {
            return Err(CoreError::geometry(format!(
                "No finite CAD mating surface for {host}"
            )));
        }
        let planes = wrap::planes(frame, host, spec)?;
        let envelope = wrap::Plane::envelope(&planes);
        sampled = Some(std::rc::Rc::<[wrap::Plane]>::from(planes));
        Ok(envelope)
    };
    let extra_label;
    let mut label = label;
    let (start, end, diameters) = if let Some((t, end)) = extra {
        let anchor = spec.topology.as_ref().and_then(|topology| {
            let tube = topology.extra_tubes.iter().find(|r| t["id"] == r.id)?;
            let attachment = if end == "start" {
                &tube.start
            } else {
                &tube.end
            };
            Some(topology.mating_host(&tube.id, attachment))
        });
        let host = t[format!("{end}_host")].as_str().or(anchor).unwrap_or("");
        extra_label = extra_title(language, spec, t["id"].as_str().unwrap(), host);
        label = &extra_label;
        host_surface(host, None)?
    } else if bridge {
        let (family, _) = role.split_once('_').unwrap();
        let side = if reverse { "left" } else { "drive" };
        let host = format!("{family}_{side}");
        let (start, end, diameters, index) = bridge_target(frame, &host, origin)?;
        let surface = if render_svg
            && frame["rear_triangle"]["stays"][&host]["section_profile"].is_object()
        {
            host_surface(&format!("rear_{host}"), None)?
        } else {
            (start, end, diameters)
        };
        bridge_contact = Some((host, index));
        surface
    } else if is_head {
        (
            decode_point(&frame["points"]["head_bottom"]),
            decode_point(&frame["points"]["head_top"]),
            head_diameters.unwrap_or_else(|| spec.head_diameters()),
        )
    } else if dropout {
        let side = if role.ends_with("_left") {
            "left"
        } else {
            "drive"
        };
        let hood = if declared_flange {
            flange
        } else {
            &frame["rear_triangle"]["dropouts"]["hood_envelopes"][side]
        };
        let diameter = hood["diameter_mm"].as_f64().ok_or_else(|| {
            CoreError::geometry("Dropout miters require a declared hood cylinder on this side")
        })?;
        (
            decode_point(&hood["start_mm"]),
            decode_point(&hood["end_mm"]),
            [diameter; 2],
        )
    } else if matches!(joint, "top_seat" | "seat_left_seat" | "seat_drive_seat") {
        host_surface("seat_tube", Some(true))?
    } else {
        (
            [0., -spec.bb_width / 2., 0.],
            [0., spec.bb_width / 2., 0.],
            [spec.bb_od; 2],
        )
    };
    let mut envelopes = vec![(start, end, diameters)];
    if joint == "down_bb_seat" {
        envelopes.push(host_surface("seat_tube", Some(false))?);
    }
    let shape = sampled.as_ref().map_or_else(
        || {
            if envelopes.iter().any(|(_, _, d)| d[0] != d[1]) {
                "tapered"
            } else {
                "round"
            }
        },
        |p| wrap::Plane::shape(p),
    );
    let build_targets = |rows: &[(Point, Point, [f64; 2])], gap: f64| -> CoreResult<Vec<Target>> {
        let mut targets = rows
            .iter()
            .map(|&(a, b, d)| Target::new(a, b, d))
            .collect::<CoreResult<Vec<_>>>()?;
        // The sampled host is always last. A square socket can replace
        // the first cutter, including the only cutter on a simple joint.
        if let Some(planes) = &sampled {
            if rows.last().unwrap().0 == envelopes.last().unwrap().0 {
                targets.last_mut().unwrap().surface = Some((planes.clone(), gap));
            }
        }
        Ok(targets)
    };
    let targets = build_targets(&envelopes, 0.)?;
    let intersection_cut = matches!(mode, Output::IntersectionCut);
    let developed = source
        .section
        .developed_generators(up, side, !intersection_cut);
    let circumference = developed.last().unwrap().1;
    let clock = std::array::from_fn(|i| developed[i * (STEPS / 4)].1);
    // At a shared end (e.g. deck rail to cross tube) only part of the
    // circumference overlaps the finite host. Preserve the rest at datum.
    let keep_square = proxy || (render_svg && extra.is_some());
    let sample = |cutters: &[Target]| -> Vec<Sample> {
        developed
            .iter()
            .map(|&(angle, wrap_mm)| {
                let ray = source.section.generator(angle);
                Sample {
                    wrap_mm,
                    outer: source.cut_generator(&ray, cutters, false, keep_square),
                    inner: source.cut_generator(&ray, cutters, true, keep_square),
                }
            })
            .collect()
    };
    // #233: the joint method decides the cutters. A miter clears the mating
    // envelope by the fit-up gap; a lug or sleeve end is cut square where the
    // zero-gap miter is deepest, or (partial) square against the main host and
    // mitered with the gap against a second tube inside the lug.
    let rule = crate::joining::cut_rule(spec, joint);
    let gap = rule.map_or(0., |r| r.gap_mm);
    let socket = rule.filter(|r| r.depth_mm > 0.);
    let partial = socket.is_some_and(|r| r.partial) && envelopes.len() > 1;
    let mut samples = sample(&targets);
    let mut cut_envelopes: Vec<(Point, Point, [f64; 2])> = if socket.is_none() && gap > 0. {
        envelopes
            .iter()
            .map(|&(a, b, [d0, d1])| (a, b, [d0 + 2. * gap, d1 + 2. * gap]))
            .collect()
    } else {
        envelopes.clone()
    };
    let mut square = None;
    if socket.is_some() {
        let primary = if partial {
            sample(&targets[..1])
        } else {
            std::mem::take(&mut samples)
        };
        let deepest = primary
            .iter()
            .flat_map(|p| [&p.outer, &p.inner])
            .map(|cut| cut.as_ref().map(|c| c.axial_mm))
            .try_fold(0_f64, |deepest, axial| Some(deepest.max(axial?)));
        if let Some(station) = deepest {
            let reach =
                source.section.radii[0].max(source.section.radii[1]) + (taper * length).abs() + 1.;
            cut_envelopes = vec![(
                sub(origin, axis),
                add(origin, scale(axis, station)),
                [2. * reach; 2],
            )];
            if partial {
                let (a, b, [d0, d1]) = envelopes[1];
                cut_envelopes.push((a, b, [d0 + 2. * gap, d1 + 2. * gap]));
            }
            square = Some(station);
        } else if !partial {
            samples = primary;
        }
    }
    let cutters = build_targets(&cut_envelopes, gap)?;
    if gap > 0. || square.is_some() {
        samples = sample(&cutters);
    }
    if let Some(station) = square {
        // The square cutter's end face is the cut, not an edge of the host.
        for cut in samples
            .iter_mut()
            .flat_map(|p| [p.outer.as_mut(), p.inner.as_mut()])
            .flatten()
        {
            cut.on_target_end &= cut.axial_mm > station + EPS;
        }
    }
    let mark = square.zip(socket).map(|(station, r)| station + r.depth_mm);
    let missing = samples[..STEPS]
        .iter()
        .filter(|p| p.outer.is_none() || p.inner.is_none())
        .count();
    let edge = samples[..STEPS]
        .iter()
        .filter(|p| {
            p.outer.as_ref().is_some_and(|c| c.on_target_end)
                || p.inner.as_ref().is_some_and(|c| c.on_target_end)
        })
        .count();
    let detached = if rear || extra.is_some() {
        samples[..STEPS]
            .iter()
            .filter(|p| {
                [p.outer.as_ref(), p.inner.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|cut| cut.entry_mm > EPS)
            })
            .count()
    } else {
        0
    };
    // The proxy seatstay starts on the *outside* of the seat tube. Open
    // the few grazing cuts to the end of the stock, leaving rays that miss
    // the seat tube square. Declared stays still require continuous contact.
    let open_cope = proxy && matches!(joint, "seat_left_seat" | "seat_drive_seat");
    let incomplete = (keep_square
        && !samples
            .iter()
            .any(|p| p.outer.as_ref().is_some_and(|c| c.axial_mm > EPS)))
        || missing > 0
        || (detached > 0 && !open_cope)
        || (bridge && edge > 0);
    let sector_check =
        declared_flange.then(|| flange_check(&source, &targets[0], flange, incomplete, edge > 0));
    let status = if incomplete
        || sector_check
            .as_ref()
            .is_some_and(|check| check.status != "within_sector")
    {
        "incomplete"
    } else if edge > 0 {
        "target_end_contact"
    } else {
        "lateral_contact"
    };
    if matches!(mode, Output::Availability) {
        return Ok(json!({"status":status,"target":{"flange_sector":sector_check}}));
    }
    if intersection_cut {
        if incomplete {
            return Err(CoreError::geometry("No complete intersection cut"));
        }
        let depth = samples
            .iter()
            .flat_map(|sample| [&sample.outer, &sample.inner])
            .flatten()
            .map(|cut| cut.axial_mm)
            .fold(0., f64::max);
        let radius = source.section.radii[0].max(source.section.radii[1]);
        let diameters = [2. * radius, 2. * (radius + source.taper * depth)];
        return Ok(
            json!({"scope":[origin, add(origin, scale(axis, depth)), diameters],
            "cutters":cut_envelopes}),
        );
    }
    let range = |inside: bool| {
        let cuts = samples.iter().filter_map(|p| {
            if inside {
                p.inner.as_ref()
            } else {
                p.outer.as_ref()
            }
        });
        let min = cuts.clone().map(|c| c.axial_mm).reduce(f64::min);
        let max = cuts.map(|c| c.axial_mm).reduce(f64::max);
        min.zip(max).map(|(min, max)| [min, max])
    };
    if drawing {
        if detached > 0
            || (bridge && edge > 0)
            || sector_check
                .as_ref()
                .is_some_and(|check| check.status != "within_sector")
        {
            return Err(CoreError::geometry("No continuous drawing cope"));
        }
        // A ray that misses the cutter keeps its stock end. A ray with multiple
        // intervals or no usable exit still has no continuous end profile.
        let rim: Option<Vec<_>> = samples[..STEPS]
            .iter()
            .zip(&developed)
            .map(|(sample, &(angle, _))| {
                let uncut;
                let cut = if let Some(cut) = &sample.outer {
                    cut
                } else {
                    uncut = source.cut_generator(
                        &source.section.generator(angle),
                        &cutters,
                        false,
                        true,
                    )?;
                    &uncut
                };
                Some((cut.axial_mm, cut.point_mm))
            })
            .collect();
        let rim = rim.ok_or_else(|| CoreError::geometry("No continuous drawing cope"))?;
        let bounds = rim
            .iter()
            .fold([f64::INFINITY, 0_f64], |[min, max], &(depth, _)| {
                [min.min(depth), max.max(depth)]
            });
        if bounds[1] <= EPS {
            return Err(CoreError::geometry("No continuous drawing cope"));
        }
        #[cfg_attr(not(feature = "shop-sheet-data"), allow(unused_mut))]
        let mut drawing = json!({
            "drawing_outer": rim.into_iter().step_by(6).collect::<Vec<_>>(),
            "outer_depth_range_mm": bounds,
            "source": {"origin_mm": origin, "inward_axis": axis},
            "taper": [source.section.radii[0], taper],
        });
        #[cfg(feature = "shop-sheet-data")]
        {
            drawing["source"]["seam_direction"] = json!(up);
            drawing["source"]["quarter_turn_direction"] = json!(side);
        }
        return Ok(drawing);
    }
    // #295: the seat-tube cope marks the frame-plane generators: the seam
    // (wrap 0) is the forward one, see `ref_up`. A trace that does not mirror
    // front to back needs its front side called out.
    let frame_plane =
        (joint == "seat_bb").then(|| (0., circumference / 2., !front_back_symmetric(&samples)));
    let template = (status != "incomplete" && (render_svg || export.is_some())).then(|| {
        let outer = samples
            .iter()
            .map(|sample| [sample.wrap_mm, sample.outer.as_ref().unwrap().axial_mm])
            .collect();
        let inner = samples
            .iter()
            .map(|sample| [sample.wrap_mm, sample.inner.as_ref().unwrap().axial_mm])
            .collect();
        let mark = mark.map(|at| {
            (
                samples.iter().map(|p| [p.wrap_mm, at]).collect(),
                at - square.unwrap(),
            )
        });
        if taper != 0. {
            return Template::conical(
                label,
                status == "target_end_contact",
                source.section.radii[0],
                taper,
                length,
                [outer, inner],
                mark,
            );
        }
        let template = Template::new(
            label,
            status == "target_end_contact",
            clock,
            [outer, inner],
            mark,
        );
        match frame_plane {
            Some((front, back, asymmetric)) => template.with_frame_plane(front, back, asymmetric),
            None => template,
        }
    });
    // #230: the member's holes on this end's half, on a round cylindrical
    // wrap of the same length (an oval or tapered host has a drill wrap).
    let holes = if taper == 0.
        && !source.section.oval
        && bend.is_none()
        && !stay["section_profile"].is_object()
    {
        let wrap = crate::hole_wrap::Wrap {
            origin,
            inward: axis,
            seam: up,
            side,
            length: circumference,
        };
        let hood_side = if role.ends_with("_left") {
            "left"
        } else {
            "drive"
        };
        let only_front = rear
            && !dropout
            && !bridge
            && flange.is_null()
            && frame["rear_triangle"]["dropouts"]["hood_envelopes"][hood_side].is_null();
        let rows: Vec<&Value> = drill_rows
            .iter()
            .filter(|r| r["host"] == role || extra.is_some_and(|(tube, _)| r["host"] == tube["id"]))
            .filter(|r| {
                (r["perimeter_length_mm"].as_f64().unwrap_or(f64::NAN) - circumference).abs() <= 0.5
            })
            .filter(|r| {
                crate::interfaces::vector(&r["surface_mm"]).is_ok_and(|at| {
                    let y = dot(sub(at, origin), axis);
                    only_front || y < length / 2. || (y == length / 2. && !reverse)
                })
            })
            .collect();
        crate::hole_wrap::place(drill_rows, &rows, &wrap, false, language)
    } else {
        Vec::new()
    };
    let depths: Option<Vec<_>> = samples[..STEPS]
        .iter()
        .map(|s| Some(s.outer.as_ref()?.axial_mm))
        .collect();
    let mut view = crate::bench::EndView::from_depths(
        depths.as_deref().unwrap_or_default(),
        dot(cross(axis, up), side) > 0.,
    );
    if template.is_some() && crate::bench::order(joint).1 == 2 {
        let first = match joint {
            "top_seat" => "top_head",
            "down_bb" | "down_bb_seat" => "down_head",
            "chain_left_dropout" => "chain_left_bb",
            "chain_drive_dropout" => "chain_drive_bb",
            "seat_left_seat" => "seat_left_dropout",
            "seat_drive_seat" => "seat_drive_dropout",
            "chain_bridge_left" => "chain_bridge_drive",
            "seat_bridge_left" => "seat_bridge_drive",
            _ => &joint.replace(":end", ":start"),
        };
        if let Ok(report) =
            study_resolved(spec, frame, first, None, false, Options::default(), false)
        {
            view.first_deg = report["end_view"]["centre_deg"].as_f64();
        }
    }
    let template = template.map(|value| {
        value
            .localized(
                language,
                if joint == "seat_bb" && spec.tandem_variant.is_some() {
                    "stoker_bb"
                } else {
                    joint
                },
            )
            .with_holes(holes.clone())
            .with_guides(side, shape, bend, proxy)
            .identified(&output, joint, view)
            .section(
                source.section.radii.map(|r| 2. * r),
                source.profile.first().map(|s| s[1]),
            )
    });
    let (svg, unavailable) = match &template {
        Some(template) => template.svg_unless_refused(&output)?,
        None => (None, None),
    };
    let oval = source.section.oval;
    let [width, height] = source.section.radii.map(|radius| 2. * radius);
    let basis = if head_diameters.is_some() {
        "explicit_analysis_input"
    } else if declared_flange {
        "declared_dropout_flange"
    } else if dropout && proxy {
        "proxy_dropout_hood"
    } else if dropout {
        "declared_dropout_hood"
    } else {
        "project"
    };
    let mut result = json!({
        "joint": joint, "end_view": view, "status":status, "sample_step_deg":(!oval).then_some(360. / STEPS as f64),
        "source": {"role":role, "stock_code":tube["stock"]["code"], "stock_source":tube["stock"]["source_id"], "diameter_mm":(!oval && taper == 0.).then_some(width),
            "center_to_center_mm":length, "stock_length_mm":tube["stock"]["length"],
            "trim_start_mm":tube["trim_start"],"trim_end_mm":tube["trim_end"],
            "origin_mm":origin, "inward_axis":axis, "seam_direction":up, "quarter_turn_direction":side,
            "wall_stations_from_joint_mm":source.profile},
        "target":{"start_mm":start,"end_mm":end,"outside_diameters_mm":diameters,
            "diameter_basis":basis},
        "wrap_mm":circumference, "outer_depth_range_mm":range(false), "inner_depth_range_mm":range(true),
        "missing_generators":missing, "end_contact_generators":edge,
        "samples":samples, "template_svg":svg,
        "limitations":["Sampled curves for one joint; verify on actual stock and print at 100%.",
            "The mating envelope is finite and solid for this study. End contact does not establish a weldable fit.",
            if rule.is_some() {"The cut follows the joint's method: nominal fabrication guidance, not a structural assessment."}
            else {"No weld allowance, structural assessment or change to the STEP model."}]
    });
    // The resolved cut profile (#233) that templates, CNC, the CAD end cuts,
    // feature placement (#225) and the cut list (#235) read.
    let cutter_rows: Vec<Value> = cut_envelopes
        .iter()
        .enumerate()
        .map(|(i, (a, b, d))| {
            let basis = match (square, i, gap > 0.) {
                (Some(_), 0, _) => "socket_square_cut",
                (_, _, true) => "fit_up_gap",
                _ if i == 0 => basis,
                _ => "project",
            };
            let row =
                json!({"start_mm":a, "end_mm":b, "outside_diameters_mm":d, "diameter_basis":basis});
            #[cfg(feature = "shop-sheet-data")]
            if matches!(mode, Output::Bench) {
                let mut row = row;
                let target = &cutters[i];
                let angle = dot(axis, target.axis).abs().min(1.).acos().to_degrees();
                // The common normal is the shortest displacement to the cutter axis.
                let offset = unit(cross(axis, target.axis))
                    .map(|n| scale(n, dot(n, sub(*a, origin))))
                    .unwrap_or([0.; 3]);
                row["angle_deg"] = json!(angle);
                row["offset_left_mm"] = json!(dot(offset, side));
                row["offset_top_mm"] = json!(dot(offset, up));
                return row;
            }
            row
        })
        .collect();
    result["cut_profile"] = json!({
        "joint": if joint == "down_bb" {"down_bb_seat"} else {joint},
        "method": rule.map(|r| r.method),
        "kind": match (socket, partial) {(None, _) => "miter", (Some(_), false) => "square", _ => "partial"},
        "gap_mm": gap,
        "depth_mm": socket.map(|r| r.depth_mm),
        "depth_kind": socket.map(|r| if r.method == crate::joining::Method::Sleeved {"overlap"} else {"socket"}),
        "end_station_mm": square, "socket_mark_mm": mark,
        "partial_without_internal_target": socket.is_some_and(|r| r.partial) && !partial,
        "cutters": cutter_rows,
    });
    if render_svg {
        result["target"]["shape"] = json!(shape);
        result["source"]["bend_start_mm"] = json!(bend);
        result["source"]["proxy"] = json!(proxy);
    }
    if let Some((front, back, asymmetric)) = frame_plane {
        result["template_frame_plane"] = json!({
            "front_wrap_mm":front, "back_wrap_mm":back, "asymmetric":asymmetric
        });
    }
    if !holes.is_empty() {
        result["holes"] = crate::hole_wrap::report(&holes, false);
        if holes.iter().any(|h| h.braze.is_some()) {
            result["placements"] = crate::hole_wrap::report(&holes, true);
        }
    }
    if extra.is_some() && sampled.is_none() {
        result["estimated_removed_mm3"] = json!(source.overlap_volume(&cutters, 180, 4));
    }
    if rear {
        let full_start = decode_point(&stay["start_mm"]);
        let full_end = decode_point(&stay["end_mm"]);
        result["source"]["center_to_center_mm"] = json!(norm(sub(full_end, full_start)));
        result["source"]["straight_span_mm"] = json!(length);
        result["source"]["declared_stay_length_mm"] = stay["length_mm"].clone();
        result["source"]["study_scope"] = json!(if bridge {
            if reverse {
                "bridge_end"
            } else {
                "bridge_start"
            }
        } else if dropout {
            "end_segment"
        } else {
            "start_segment"
        });
        result["detached_generators"] = json!(detached);
    }
    if let Some((role, index)) = bridge_contact {
        result["target"]["mating_stay_role"] = json!(role);
        result["target"]["mating_segment_index"] = json!(index);
    }
    if let Some(check) = sector_check {
        result["target"]["flange_sector"] = json!(check);
        result["limitations"].as_array_mut().unwrap().push(json!(
            "Angular and axial footprint bounds cover the continuous tube wall on the declared cylindrical flange. The template uses the outside surface without edge radii or cutter overlap volume."
        ));
    } else if dropout {
        result["limitations"].as_array_mut().unwrap().push(json!(
            "The cylinder spans a full circle. Verify the real flange sector before cutting."
        ));
    }
    if is_head && missing == 0 {
        result["head_setup"] = head_setup(&source, &targets[0], &samples, edge > 0);
    }
    if taper != 0. {
        let end_diameter = width + 2. * taper * length;
        result["source"]["outside_section"] = json!({
            "kind":"round_taper", "joint_diameter_mm":width, "far_diameter_mm":end_diameter,
            "sector_angle_deg":360. * taper.abs() / taper.hypot(1.),
        });
    }
    if oval {
        result["source"]["outside_section"] = json!({
            "kind":"oval", "width_mm":width, "height_mm":height,
            "axis_u":source.section.axes[0], "axis_v":source.section.axes[1],
        });
        result["clock_wrap_mm"] = json!(clock);
    }
    if let Some(why) = unavailable {
        result["template_unavailable"] = why;
    }
    if let [_, (start, end, diameters)] = envelopes.as_slice() {
        result["additional_target"] = json!({"start_mm":start,"end_mm":end,
            "outside_diameters_mm":diameters,"diameter_basis":"project"});
    }
    if geometry {
        if let Some(template) = &template {
            result["template_geometry"] = template.geometry();
        }
    }
    if let Some(export) = export {
        let stock_code = if proxy {
            "PROXY"
        } else {
            tube["stock"]["code"]
                .as_str()
                .map_or("CUSTOM", crate::parts::label)
        };
        result["template_export"] = template
            .map(|template| template.export(export, joint, stock_code, [width, height]))
            .unwrap_or(Value::Null);
    }
    let flange_tool =
        declared_flange && flange["wall_mm"].is_number() && status == "lateral_contact";
    if measure_volume && (!declared_flange || flange_tool) {
        let coarse = source.overlap_volume(&cutters, 360, 4);
        let volume = source.overlap_volume(&cutters, 1440, 8);
        // Project the entire finite envelope on the original tube direction.
        // This conservative interval is used to reject competing cuts.
        let axis = unit(sub(b, a))?;
        let mut interval = [length, 0_f64];
        for (&(start, end, diameters), target) in cut_envelopes.iter().zip(&cutters) {
            let radial_projection = (1. - dot(axis, target.axis).powi(2)).max(0.).sqrt();
            let [lower, upper] = [start, end].map(|point| dot(sub(point, a), axis));
            let max_radius = diameters[0].max(diameters[1]) / 2.;
            let padding = max_radius * radial_projection;
            let (mut lo, mut hi) = (lower.min(upper) - padding, lower.max(upper) + padding);
            if (cutters.len() > 1 || bridge || extra.is_some()) && radial_projection > EPS {
                // A point on the source can reach the cylinder only while its
                // centerline is within the sum of the two radii.
                let perpendicular = |p| sub(p, scale(target.axis, dot(p, target.axis)));
                let direction = perpendicular(axis);
                let center =
                    -dot(perpendicular(sub(a, start)), direction) / dot(direction, direction);
                let [a, b] = source.section.radii;
                let half = (a.max(b) + (taper * length).max(0.) + max_radius) / radial_projection;
                lo = lo.max(center - half);
                hi = hi.min(center + half);
            }
            if lo <= hi {
                interval[0] = interval[0].min(lo.clamp(0., length));
                interval[1] = interval[1].max(hi.clamp(0., length));
            }
        }
        let overlap_key = if flange_tool {
            "cutter_overlap"
        } else {
            "solid_overlap"
        };
        result[overlap_key] = json!({
            "volume_mm3":volume,
            "refinement_delta_mm3":(volume - coarse).abs(),
            "source_axis_interval_mm":interval,
        });
        if !render_svg && !oval {
            result[overlap_key]["end_bounds_mm"] =
                json!(end_bounds(&source, &cutters, &samples, incomplete));
        }
        if cutters.len() > 1 && square.is_none() {
            // A wholly contained target leaves no distinct face for CAD to verify.
            let bb = source.overlap_volume(&cutters[..1], 1440, 8);
            let seat = source.overlap_volume(&cutters[1..], 1440, 8);
            result["solid_overlap"]["active_targets"] = json!(if volume - bb <= EPS {
                vec!["target"]
            } else if volume - seat <= EPS {
                vec!["additional_target"]
            } else {
                vec!["target", "additional_target"]
            });
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_templates_name_the_bridge_in_italian() {
        let catalog =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = Resources::from_catalog(&catalog).unwrap();
        let document: Value = serde_json::from_str(include_str!(
            "../../../tests/fixtures/core_contract/v1/bridge_miters.json"
        ))
        .unwrap();
        let document = crate::documents::load_document(&document).unwrap();
        let spec = crate::models::frame_spec(&document["geometry"]).unwrap();
        for (joint, name) in [
            (
                "chain_bridge_drive",
                "Ponticello foderi bassi → fodero destro",
            ),
            (
                "seat_bridge_left",
                "Ponticello foderi alti → fodero sinistro",
            ),
        ] {
            let options = Default::default();
            let report = study(&spec, &resources, joint, None, false, options).unwrap();
            assert!(report.to_string().contains(name), "{joint}");
        }
    }

    #[test]
    fn coaxial_overlap_integrates_a_known_annular_volume() {
        let target = Target::new([20., 0., 0.], [35., 0., 0.], [40.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            section: Section::round([0., 0., 1.], [0., 1., 0.], 12.),
            taper: 0.,
            profile: vec![[0., 1.], [24., 1.], [80., 1.]],
        };
        let actual = source.overlap_volume(&[target], 360, 4);
        let expected = 15. * std::f64::consts::PI * (12_f64.powi(2) - 11_f64.powi(2));
        assert!((actual - expected).abs() < EPS);
    }

    #[test]
    fn tapered_wall_overlap_matches_a_difference_of_frusta() {
        let target = Target::new([20., 0., 0.], [35., 0., 0.], [50.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            section: Section::round([0., 0., 1.], [0., 1., 0.], 12.),
            profile: vec![[0., 1.], [80., 2.]],
            taper: 0.02,
        };
        let frustum = |a: f64, b: f64| PI * 15. / 3. * (a * a + a * b + b * b);
        let expected = frustum(12.4, 12.7) - frustum(12.4 - 1.25, 12.7 - 1.4375);
        let actual = source.overlap_volume(&[target], 360, 4);
        assert!((actual - expected).abs() < EPS);
    }

    #[test]
    fn elliptical_wall_overlap_matches_an_analytic_annulus() {
        let target = Target::new([20., 0., 0.], [35., 0., 0.], [50.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            section: Section {
                axes: [[0., 0., 1.], [0., 1., 0.]],
                radii: [13., 17.],
                oval: true,
            },
            taper: 0.,
            profile: vec![[0., 1.], [80., 1.]],
        };
        let actual = source.overlap_volume(&[target], 360, 4);
        let expected = 15. * PI * (13. * 17. - 12. * 16.);
        assert!((actual - expected).abs() < EPS);
    }

    #[test]
    fn compound_intersections_merge_overlap_and_keep_gaps() {
        let target = |start, end| Target::new([start, 0., 0.], [end, 0., 0.], [40.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            section: Section::round([0., 0., 1.], [0., 1., 0.], 12.),
            taper: 0.,
            profile: vec![[0., 1.], [24., 1.], [80., 1.]],
        };
        let up = source.section.generator(0.);
        let area = std::f64::consts::PI * (12_f64.powi(2) - 11_f64.powi(2));
        let overlap = [target(20., 35.), target(30., 50.)];
        let cut = source.cut(&up, &overlap, false).unwrap();
        assert_eq!(
            (cut.entry_mm, cut.axial_mm, cut.on_target_end),
            (20., 50., true)
        );
        assert!((source.overlap_volume(&overlap, 360, 4) - 30. * area).abs() < EPS);
        let separate = [target(40., 50.), target(20., 35.)];
        assert!(source.cut(&up, &separate, false).is_none());
        assert!((source.overlap_volume(&separate, 360, 4) - 25. * area).abs() < EPS);
    }

    #[test]
    fn flange_axial_bound_covers_oblique_exit_at_the_outboard_edge() {
        let source = Source {
            origin: [0.; 3],
            axis: [0.8, 0.6, 0.],
            section: Section::round([0., 0., 1.], [-0.6, 0.8, 0.], 4.),
            taper: 0.,
            profile: vec![[0., 1.], [80., 1.]],
        };
        let sector = json!({"center_angle_deg":0., "sweep_deg":90.});
        let wide = Target::new([0., -15., 0.], [0., 15., 0.], [20.; 2]).unwrap();
        let result = flange_check(&source, &wide, &sector, false, false);
        let [lo, hi] = result.contact_station_range_mm.unwrap();
        assert!((lo - 17.5).abs() < 2e-6);
        assert!((hi - 27.5).abs() < 2e-6);
        assert_eq!(result.status, "within_sector");
        let narrow = Target::new([0., -15., 0.], [0., 12.4, 0.], [20.; 2]).unwrap();
        let result = flange_check(&source, &narrow, &sector, false, false);
        assert!(result.stock_start_station_range_mm.unwrap()[1] < narrow.length);
        assert!(result.contact_station_range_mm.unwrap()[1] > narrow.length);
        assert_eq!(result.status, "axial_edge");
    }

    #[test]
    fn flange_bearing_wraps_at_the_negative_x_axis() {
        let target = Target::new([0., -10., 0.], [0., 10., 0.], [20.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [-1., 0., 0.],
            section: Section::round([0., 0., 1.], [0., 1., 0.], 4.),
            taper: 0.,
            profile: vec![[0., 1.], [80., 1.]],
        };
        let sector = json!({"center_angle_deg":-179., "sweep_deg":60.});
        let result = flange_check(&source, &target, &sector, false, false);
        let [lo, hi] = result.contact_range_from_center_deg.unwrap();
        let extent = 0.4_f64.asin().to_degrees();
        assert!((lo + 1. + extent).abs() < EPS);
        assert!((hi + 1. - extent).abs() < EPS);
        assert_eq!(result.status, "within_sector");
        assert_eq!(
            flange_check(&source, &target, &sector, false, true).status,
            "axial_edge"
        );
    }

    #[test]
    fn perpendicular_cylinders_have_known_extrema() {
        let target = Target::new([0., 0., -40.], [0., 0., 40.], [40.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            section: Section::round([0., 0., 1.], [0., 1., 0.], 12.),
            taper: 0.,
            profile: vec![[0., 1.], [80., 1.]],
        };
        let targets = [target];
        let top = source
            .cut(&source.section.generator(0.), &targets, false)
            .unwrap();
        let side = source
            .cut(&source.section.generator(PI / 2.), &targets, false)
            .unwrap();
        let inner_side = source
            .cut(&source.section.generator(PI / 2.), &targets, true)
            .unwrap();
        assert!((top.axial_mm - 20.).abs() < EPS);
        assert!((side.axial_mm - 16.).abs() < EPS);
        assert!((inner_side.axial_mm - 279_f64.sqrt()).abs() < EPS);
        assert!(!side.on_target_end);
    }
}
