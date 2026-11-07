//! Intersect the generators of a straight round tube with a finite mating envelope.
use std::{f64::consts::TAU, fmt::Write, ops::Range};

use serde::Serialize;
use serde_json::{json, Value};

use crate::{
    geometry::{self, add, dot, norm, scale, sub, unit},
    models::FrameSpec,
    CoreError, CoreResult, Resources,
};

type Point = [f64; 3];
const STEPS: usize = 720;
const EPS: f64 = 1e-8;

struct Target {
    origin: Point,
    axis: Point,
    length: f64,
    radius: f64,
    taper: f64,
}

impl Target {
    fn new(start: Point, end: Point, diameters: [f64; 2]) -> CoreResult<Self> {
        let axis = unit(sub(end, start))?;
        let length = norm(sub(end, start));
        Ok(Self {
            origin: start,
            axis,
            length,
            radius: diameters[0] / 2.,
            taper: (diameters[1] - diameters[0]) / (2. * length),
        })
    }

    fn intersection(
        &self,
        point: Point,
        direction: Point,
        range: Range<f64>,
        hits: &mut Vec<Range<f64>>,
    ) {
        let relative = sub(point, self.origin);
        let station = dot(relative, self.axis);
        let speed = dot(direction, self.axis);
        let mut span = range;
        if speed.abs() < EPS {
            if station < -EPS || station > self.length + EPS {
                return;
            }
        } else {
            let first = -station / speed;
            let last = (self.length - station) / speed;
            span.start = span.start.max(first.min(last));
            span.end = span.end.min(first.max(last));
        }
        if span.end - span.start <= EPS {
            return;
        }

        let p = sub(relative, scale(self.axis, station));
        let v = sub(direction, scale(self.axis, speed));
        let r = self.radius + self.taper * station;
        let dr = self.taper * speed;
        let a = dot(v, v) - dr * dr;
        let b = dot(p, v) - r * dr;
        let c = dot(p, p) - r * r;
        let mut bounds = vec![span.start, span.end];
        let mut insert = |root: f64| {
            if span.contains(&root) {
                bounds.push(root);
            }
        };
        if a.abs() < 1e-12 {
            if b.abs() >= 1e-12 {
                insert(-c / (2. * b));
            }
        } else {
            let discriminant = b * b - a * c;
            if discriminant > 0. {
                let q = -b - discriminant.sqrt().copysign(b);
                insert(q / a);
                insert(c / q);
            }
        }
        bounds.sort_by(f64::total_cmp);
        for pair in bounds.windows(2) {
            let [start, end] = [pair[0], pair[1]];
            let mid = (start + end) / 2.;
            if end - start > EPS && (a * mid + 2. * b) * mid + c <= 0. {
                if let Some(last) = hits.last_mut().filter(|last| start <= last.end + EPS) {
                    last.end = end;
                } else {
                    hits.push(start..end);
                }
            }
        }
    }

    fn on_end(&self, point: Point) -> bool {
        let station = dot(sub(point, self.origin), self.axis);
        station.abs() <= EPS || (station - self.length).abs() <= EPS
    }
}

#[derive(Serialize)]
struct Cut {
    axial_mm: f64,
    point_mm: Point,
    on_target_end: bool,
    entry_mm: f64,
}

struct Source {
    origin: Point,
    axis: Point,
    radius: f64,
    profile: Vec<[f64; 2]>,
}

impl Source {
    fn length(&self) -> f64 {
        self.profile.last().unwrap()[0]
    }

    fn wall_volume_on_ray(&self, radial: Point, target: &Target, depth: f64) -> f64 {
        let mut total = 0.;
        let mut hits = Vec::new();
        for pair in self.profile.windows(2) {
            let [[s0, w0], [s1, w1]] = [pair[0], pair[1]];
            let slope = (w1 - w0) / (s1 - s0);
            let point = add(
                self.origin,
                scale(radial, self.radius - depth * (w0 - slope * s0)),
            );
            let direction = sub(self.axis, scale(radial, depth * slope));
            target.intersection(point, direction, s0..s1, &mut hits);
            let jacobian = |s| {
                let wall = w0 + slope * (s - s0);
                (self.radius - depth * wall) * wall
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

    fn overlap_volume(
        &self,
        target: &Target,
        up: Point,
        side: Point,
        angles: u32,
        depths: u32,
    ) -> f64 {
        let step = TAU / f64::from(angles);
        let mut volume = 0.;
        for i in 0..angles {
            let (sin, cos) = ((f64::from(i) + 0.5) * step).sin_cos();
            let radial = add(scale(up, cos), scale(side, sin));
            for j in 0..=depths {
                let weight = if j == 0 || j == depths {
                    1.
                } else if j % 2 == 1 {
                    4.
                } else {
                    2.
                };
                volume += weight
                    * self.wall_volume_on_ray(radial, target, f64::from(j) / f64::from(depths));
            }
        }
        volume * step / (3. * f64::from(depths))
    }

    fn cut(&self, radial: Point, target: &Target, inner: bool) -> Option<Cut> {
        let mut hits = Vec::new();
        for pair in self.profile.windows(2) {
            let [[s0, w0], [s1, w1]] = [pair[0], pair[1]];
            let slope = if inner { (w1 - w0) / (s1 - s0) } else { 0. };
            let radius = self.radius - if inner { w0 - slope * s0 } else { 0. };
            let point = add(self.origin, scale(radial, radius));
            let direction = sub(self.axis, scale(radial, slope));
            target.intersection(point, direction, s0..s1, &mut hits);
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
            scale(radial, self.radius - wall),
        );
        Some(Cut {
            axial_mm,
            point_mm,
            on_target_end: target.on_end(point_mm),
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

pub(crate) fn study(
    spec: &FrameSpec,
    resources: &Resources,
    joint: &str,
    head_diameters: Option<[f64; 2]>,
    measure_volume: bool,
) -> CoreResult<Value> {
    let (role, is_head, label) = match joint {
        "top_head" => ("top_tube", true, "Orizzontale → sterzo"),
        "down_head" => ("down_tube", true, "Obliquo → sterzo"),
        "down_bb" => ("down_tube", false, "Obliquo → movimento"),
        _ => return Err(CoreError::validation("Unknown miter joint")),
    };
    if let Some(ds) = head_diameters {
        if !is_head || ds.iter().any(|d| !(30. ..=90.).contains(d)) {
            return Err(CoreError::validation(
                "Head diameters must be 30–90 mm and apply only to head joints",
            ));
        }
    }
    let frame = geometry::solve(spec, resources)?;
    if let Some(stock) = spec.tube_overrides.get(role) {
        let sections = frame["tubing"][role]["stations"]
            .as_array()
            .expect("resolved stock stations");
        let diameter = sections[0]["section"]["width_mm"]
            .as_f64()
            .expect("resolved width");
        if !stock.bends.is_empty()
            || sections.iter().any(|station| {
                let section = &station["section"];
                section["kind"] != "round"
                    || (section["width_mm"].as_f64().expect("resolved width") - diameter).abs()
                        > EPS
            })
        {
            return Err(CoreError::geometry(
                "Miter development requires a straight round source of constant outer diameter",
            ));
        }
    }
    let tube = &frame["tubes"][role];
    let decode_point = |v: &Value| -> Point {
        std::array::from_fn(|i| v[i].as_f64().expect("resolved geometry point"))
    };
    let a = decode_point(&tube["start"]);
    let b = decode_point(&tube["end"]);
    let (origin, far) = if is_head { (b, a) } else { (a, b) };
    let axis = unit(sub(far, origin))?;
    let length = norm(sub(far, origin));
    let radius = tube["stock"]["od"].as_f64().unwrap() / 2.;
    let mut profile: Vec<[f64; 2]> =
        serde_json::from_value(tube["profile"].clone()).expect("resolved wall profile");
    if is_head {
        profile.reverse();
        for station in &mut profile {
            station[0] = length - station[0];
        }
    }
    let source = Source {
        origin,
        axis,
        radius,
        profile,
    };
    let (start, end, diameters) = if is_head {
        (
            decode_point(&frame["points"]["head_bottom"]),
            decode_point(&frame["points"]["head_top"]),
            head_diameters.unwrap_or([spec.head_od; 2]),
        )
    } else {
        (
            [0., -spec.bb_width / 2., 0.],
            [0., spec.bb_width / 2., 0.],
            [spec.bb_od; 2],
        )
    };
    let target = Target::new(start, end, diameters)?;
    let side = [0., 1., 0.];
    let up = unit(sub([0., 0., 1.], scale(axis, axis[2])))?;
    let circumference = TAU * radius;
    let samples: Vec<_> = (0..=STEPS)
        .map(|i| {
            let t = i as f64 / STEPS as f64;
            let (sin, cos) = (TAU * t).sin_cos();
            let radial = add(scale(up, cos), scale(side, sin));
            Sample {
                wrap_mm: circumference * t,
                outer: source.cut(radial, &target, false),
                inner: source.cut(radial, &target, true),
            }
        })
        .collect();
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
    let status = if missing > 0 {
        "incomplete"
    } else if edge > 0 {
        "target_end_contact"
    } else {
        "lateral_contact"
    };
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
    let svg = (missing == 0).then(|| template(label, status, circumference, &samples));
    let mut result = json!({
        "joint": joint, "status":status, "sample_step_deg":360. / STEPS as f64,
        "source": {"role":role, "stock_code":tube["stock"]["code"], "stock_source":tube["stock"]["source_id"], "diameter_mm":2. * radius,
            "center_to_center_mm":length, "stock_length_mm":tube["stock"]["length"],
            "trim_start_mm":tube["trim_start"],"trim_end_mm":tube["trim_end"],
            "origin_mm":origin, "inward_axis":axis, "seam_direction":up, "quarter_turn_direction":side,
            "wall_stations_from_joint_mm":source.profile},
        "target":{"start_mm":start,"end_mm":end,"outside_diameters_mm":diameters,
            "diameter_basis":if head_diameters.is_some() {"explicit_analysis_input"} else {"project"}},
        "wrap_mm":circumference, "outer_depth_range_mm":range(false), "inner_depth_range_mm":range(true),
        "missing_generators":missing, "end_contact_generators":edge,
        "samples":samples, "template_svg":svg,
        "limitations":["Sampled curves for one joint; verify on actual stock and print at 100%.",
            "The mating envelope is finite and solid for this study. End contact does not establish a weldable fit.",
            "No secondary notch, weld allowance, structural assessment or change to the STEP model."]
    });
    if measure_volume {
        let coarse = source.overlap_volume(&target, up, side, 360, 4);
        let volume = source.overlap_volume(&target, up, side, 1440, 8);
        // Project the entire finite envelope on the original tube direction.
        // This conservative interval is used to reject competing cuts.
        let axis = unit(sub(b, a))?;
        let radial_projection = (1. - dot(axis, target.axis).powi(2)).max(0.).sqrt();
        let [lower, upper] = [start, end].map(|point| dot(sub(point, a), axis));
        let max_radius = diameters[0].max(diameters[1]) / 2.;
        result["solid_overlap"] = json!({
            "volume_mm3":volume,
            "refinement_delta_mm3":(volume - coarse).abs(),
            "source_axis_interval_mm":[
                (lower.min(upper) - max_radius * radial_projection).clamp(0., length),
                (lower.max(upper) + max_radius * radial_projection).clamp(0., length)
            ]
        });
    }
    Ok(result)
}

fn template(label: &str, status: &str, width: f64, samples: &[Sample]) -> String {
    let deepest = samples
        .iter()
        .flat_map(|p| [&p.outer, &p.inner])
        .filter_map(Option::as_ref)
        .map(|c| c.axial_mm)
        .fold(0., f64::max);
    let paper_width = width.max(115.) + 20.;
    let paper_height = deepest + 66.;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{paper_width:.6}mm" height="{paper_height:.6}mm" viewBox="0 0 {paper_width:.6} {paper_height:.6}" role="img" aria-label="{label}"><rect width="100%" height="100%" fill="white"/><g font-family="sans-serif" font-size="3.2" fill="#172d26"><text x="10" y="8">{label} · Studio di sgolatura</text><text x="10" y="14">Esterno continuo · interno tratteggiato · stampa al 100%</text>"##
    );
    if status == "target_end_contact" {
        svg.push_str(r##"<text x="10" y="20" fill="#963a00">Il profilo raggiunge un bordo del tubo bersaglio.</text>"##);
    }
    let _ = write!(
        svg,
        r#"<text x="10" y="27">Alto</text><text x="{:.6}" y="27" text-anchor="middle">Basso</text><text x="{:.6}" y="27" text-anchor="end">Alto</text></g><g fill="none" stroke-width="0.25">"#,
        10. + width / 2.,
        10. + width
    );
    for (i, dash) in [(false, ""), (true, r#" stroke-dasharray="1.5 1""#)] {
        let _ = write!(svg, r##"<polyline stroke="#172d26"{dash} points=""##);
        for sample in samples {
            let cut = if i {
                sample.inner.as_ref()
            } else {
                sample.outer.as_ref()
            }
            .unwrap();
            let _ = write!(
                svg,
                "{:.6},{:.6} ",
                10. + sample.wrap_mm,
                30. + cut.axial_mm
            );
        }
        svg.push_str(r#""/>"#);
    }
    let bottom = deepest + 35.;
    let ruler = bottom + 9.;
    for fraction in [0., 0.25, 0.5, 0.75, 1.] {
        let x = 10. + width * fraction;
        let _ = write!(
            svg,
            r##"<path d="M{x:.6},30 V{bottom:.6}" stroke="#6c7771" stroke-dasharray="1 1"/>"##
        );
    }
    let _ = write!(
        svg,
        r##"<path id="scale-100mm" d="M10,{ruler:.6} h100 m0,-2 v4 M10,{:.6} v4" stroke="#172d26"/></g><g fill="#172d26" font-family="sans-serif" font-size="3.2"><text x="10" y="{:.6}">Controllo stampa · 100 mm</text><text x="10" y="{:.6}">Sviluppo esterno · {width:.3} mm</text></g></svg>"##,
        ruler - 2.,
        ruler + 6.,
        ruler + 12.
    );
    svg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coaxial_overlap_integrates_a_known_annular_volume() {
        let target = Target::new([20., 0., 0.], [35., 0., 0.], [40.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            radius: 12.,
            profile: vec![[0., 1.], [24., 1.], [80., 1.]],
        };
        let actual = source.overlap_volume(&target, [0., 0., 1.], [0., 1., 0.], 360, 4);
        let expected = 15. * std::f64::consts::PI * (12_f64.powi(2) - 11_f64.powi(2));
        assert!((actual - expected).abs() < EPS);
    }

    #[test]
    fn perpendicular_cylinders_have_known_extrema() {
        let target = Target::new([0., 0., -40.], [0., 0., 40.], [40.; 2]).unwrap();
        let source = Source {
            origin: [0.; 3],
            axis: [1., 0., 0.],
            radius: 12.,
            profile: vec![[0., 1.], [80., 1.]],
        };
        let top = source.cut([0., 0., 1.], &target, false).unwrap();
        let side = source.cut([0., 1., 0.], &target, false).unwrap();
        let inner_side = source.cut([0., 1., 0.], &target, true).unwrap();
        assert!((top.axial_mm - 20.).abs() < EPS);
        assert!((side.axial_mm - 16.).abs() < EPS);
        assert!((inner_side.axial_mm - 279_f64.sqrt()).abs() < EPS);
        assert!(!side.on_target_end);
    }
}
