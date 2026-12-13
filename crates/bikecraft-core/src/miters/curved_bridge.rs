//! Cope between a rear bridge and a curved stay, or between a curved bridge and a cylinder.
use super::{bridge_target, decode_point, Options, Point, Section, Target, Template, EPS, STEPS};

mod arc_target;
mod blend_target;
use crate::{
    geometry::{add, cross, dot, norm, scale, sub, unit},
    CoreError, CoreResult,
};
use arc_target::ArcTarget;
pub(super) use blend_target::BlendTarget;
use serde_json::{json, Value};
use std::f64::consts::TAU;

struct BridgeStock {
    origin: Point,
    radial: Point,
    tangent: Point,
    normal: Point,
    radius: f64,
    length: f64,
    semiaxes: [f64; 2],
    wall: f64,
}

impl BridgeStock {
    fn offset(&self, station: f64, u: f64, v: f64) -> Point {
        if self.radius.is_infinite() {
            return add(
                add(scale(self.radial, u), scale(self.normal, v)),
                scale(self.tangent, station),
            );
        }
        let angle = station / self.radius;
        let radius = self.radius + u;
        // cos(angle) - 1 loses the radial change on a very shallow bend.
        let radial_change = u - 2. * radius * (angle / 2.).sin().powi(2);
        add(
            add(
                scale(self.radial, radial_change),
                scale(self.tangent, radius * angle.sin()),
            ),
            scale(self.normal, v),
        )
    }

    fn velocity(&self, station: f64, u: f64) -> Point {
        let (sin, cos) = (station / self.radius).sin_cos();
        scale(
            add(scale(self.radial, -sin), scale(self.tangent, cos)),
            1. + u / self.radius,
        )
    }

    fn section_point(&self, angle: f64, inset: f64) -> (f64, f64) {
        let (sin, cos) = angle.sin_cos();
        (
            (self.semiaxes[0] - inset) * cos,
            (self.semiaxes[1] - inset) * sin,
        )
    }

    fn contact_limit(&self, target: &Target) -> CoreResult<f64> {
        let max_radius = self.semiaxes[0].max(self.semiaxes[1]);
        let project = |p| sub(p, scale(target.axis, dot(target.axis, p)));
        let projected_tangent = project(self.tangent);
        let direction = unit(projected_tangent).map_err(|_| unproven())?;
        let travel = |s| dot(self.offset(s, 0., 0.), direction);
        let margin = target.radius + max_radius + 1e-5;
        if max_radius >= target.radius - EPS || travel(self.length) <= margin {
            return Err(unproven());
        }

        // A sinusoid over a bridge arc of less than π starts with positive
        // slope and has at most one stationary point, which is a maximum.
        // Once the projection passes the margin it remains above it.
        let limit = bisect_exit(self.length, |s| travel(s) > margin);
        let cap_station = dot(sub(self.origin, target.origin), target.axis);
        if cap_station.min(target.length - cap_station) <= limit + max_radius {
            return Err(CoreError::geometry(
                "Curved bridge miter may reach a mating stay segment end",
            ));
        }

        // Prove strict convexity of the squared radial distance for every
        // generator. The largest projection of its unit tangent onto the
        // target axis can occur at the endpoints or at the sinusoid extremum.
        let at_start = dot(self.tangent, target.axis);
        let slope = -dot(self.radial, target.axis);
        let end_angle = limit / self.radius;
        let (sin, cos) = end_angle.sin_cos();
        let mut max_axial = at_start.abs().max((at_start * cos + slope * sin).abs());
        let extreme = slope.atan2(at_start).rem_euclid(std::f64::consts::PI);
        if extreme <= end_angle {
            max_axial = at_start.hypot(slope);
        }
        let min_speed = 1. - max_radius / self.radius;
        let acceleration = (1. + max_radius / self.radius) / self.radius;
        if min_speed.powi(2) * (1. - max_axial.powi(2))
            <= (limit + max_radius + 1e-6) * acceleration
        {
            return Err(unproven());
        }
        Ok(limit)
    }

    fn cut_station(&self, target: &Target, limit: f64, u: f64, v: f64) -> f64 {
        bisect_exit(limit, |s| {
            let q = add(sub(self.origin, target.origin), self.offset(s, u, v));
            let radial = sub(q, scale(target.axis, dot(q, target.axis)));
            dot(radial, radial) > target.radius.powi(2)
        })
    }

    fn volume(&self, cut: &impl Fn(f64, f64) -> f64, angles: u32, layers: u32) -> f64 {
        let step = TAU / f64::from(angles);
        let mut volume = 0.;
        for i in 0..angles {
            let angle = (f64::from(i) + 0.5) * step;
            let (sin, cos) = angle.sin_cos();
            for j in 0..=layers {
                let inset = self.wall * f64::from(j) / f64::from(layers);
                let (u, v) = self.section_point(angle, inset);
                let jacobian = (self.semiaxes[0] - inset) * sin.powi(2)
                    + (self.semiaxes[1] - inset) * cos.powi(2);
                let weight = match j {
                    0 => 1.,
                    j if j == layers => 1.,
                    j if j % 2 == 1 => 4.,
                    _ => 2.,
                };
                volume += weight * jacobian * (1. + u / self.radius) * cut(u, v);
            }
        }
        volume * step * self.wall / (3. * f64::from(layers))
    }
}

fn unproven() -> CoreError {
    CoreError::geometry("Curved bridge miter cannot prove one continuous cut at this attachment")
}

fn bisect_exit(mut hi: f64, outside: impl Fn(f64) -> bool) -> f64 {
    let mut lo = 0.;
    for _ in 0..36 {
        let mid = (lo + hi) / 2.;
        if outside(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

pub(super) fn arc_at(frame: &Value, role: &str, origin: Point) -> Option<ArcTarget> {
    let stay = &frame["rear_triangle"]["stays"][role];
    for (index, segment) in stay["segments"].as_array()?.iter().enumerate() {
        if segment["kind"] != "arc" {
            continue;
        }
        let start = decode_point(&segment["start_mm"]);
        let center = decode_point(&segment["center_mm"]);
        let normal = decode_point(&segment["normal"]);
        let radius = segment["radius_mm"].as_f64()?;
        let angle = segment["angle_rad"].as_f64()?;
        let rel = sub(origin, center);
        if dot(rel, normal).abs() > 1e-6 || (norm(rel) - radius).abs() > 1e-6 {
            continue;
        }
        let radial = scale(sub(start, center), 1. / radius);
        let phase = dot(rel, cross(normal, radial)).atan2(dot(rel, radial));
        if (-EPS..=angle + EPS).contains(&phase) {
            return Some(ArcTarget {
                center,
                normal,
                start,
                end: decode_point(&segment["end_mm"]),
                bend_radius: radius,
                angle,
                tube_radius: stay["diameter_mm"].as_f64()? / 2.,
                segment_index: index,
            });
        }
    }
    None
}

pub(super) struct Joint<'a> {
    pub name: &'a str,
    pub label: &'a str,
    pub role: &'a str,
    pub host: &'a str,
    pub at_end: bool,
}

enum Mating {
    Line(Target),
    Arc(ArcTarget),
    Blend(Box<BlendTarget>),
}

pub(super) enum BridgeTarget {
    Arc(ArcTarget),
    Blend(Box<BlendTarget>),
}

pub(super) fn study(
    frame: &Value,
    bridge: &Value,
    joint: Joint<'_>,
    special_target: Option<BridgeTarget>,
    measure_volume: bool,
    output: Options,
    render_svg: bool,
) -> CoreResult<Value> {
    let Options {
        format: export,
        language,
        holes: _,
        geometry,
        ..
    } = output;
    let render_svg = render_svg && !crate::STARTUP;
    let export = if crate::STARTUP { None } else { export };
    let Joint {
        name,
        label,
        role,
        host,
        at_end,
    } = joint;
    let segment = &bridge["segments"][0];
    let [a, b] = ["start_mm", "end_mm"].map(|key| decode_point(&bridge[key]));
    let [origin, far] = if at_end { [b, a] } else { [a, b] };
    let diameter = bridge["diameter_mm"].as_f64().unwrap();
    let normal_diameter = bridge["normal_diameter_mm"].as_f64().unwrap_or(diameter);
    let oval = diameter != normal_diameter;
    let radius = segment["radius_mm"].as_f64().unwrap_or(f64::INFINITY);
    let curved = radius.is_finite();
    let tangent_line = unit(sub(far, origin))?;
    let up = unit(sub([0., 0., 1.], scale(tangent_line, tangent_line[2])))?;
    let side = cross(unit(sub(b, a))?, up);
    let (radial, tangent, normal) = if curved {
        let radial = unit(sub(origin, decode_point(&segment["center_mm"])))?;
        let normal = decode_point(&segment["normal"]);
        (
            radial,
            scale(cross(normal, radial), if at_end { -1. } else { 1. }),
            normal,
        )
    } else if oval {
        let first = &bridge["sections"][0];
        (
            decode_point(&first["axis_u"]),
            tangent_line,
            decode_point(&first["axis_v"]),
        )
    } else {
        (up, tangent_line, side)
    };
    let stock = BridgeStock {
        origin,
        radial,
        tangent,
        normal,
        radius,
        length: bridge["length_mm"].as_f64().unwrap(),
        semiaxes: [diameter / 2., normal_diameter / 2.],
        wall: bridge["wall_mm"].as_f64().unwrap(),
    };
    let (target, target_report, limit) = if let Some(BridgeTarget::Blend(blend)) = special_target {
        let limit = blend.contact_limit(&stock)?;
        let report = blend.report(host);
        (Mating::Blend(blend), report, limit)
    } else if let Some(BridgeTarget::Arc(arc)) = special_target {
        let limit = arc.contact_limit(&stock)?;
        let report = json!({
            "start_mm":arc.start, "end_mm":arc.end, "outside_diameters_mm":[2.*arc.tube_radius, 2.*arc.tube_radius],
            "diameter_basis":"project", "mating_stay_role":host, "mating_segment_index":arc.segment_index,
            "path_kind":"arc", "center_mm":arc.center, "normal":arc.normal,
            "radius_mm":arc.bend_radius, "angle_rad":arc.angle
        });
        (Mating::Arc(arc), report, limit)
    } else {
        let (start, end, diameters, index) = bridge_target(frame, host, origin)?;
        let target = Target::new(start, end, diameters)?;
        let limit = stock.contact_limit(&target)?;
        let report = json!({
            "start_mm":start, "end_mm":end, "outside_diameters_mm":diameters,
            "diameter_basis":"project", "mating_stay_role":host, "mating_segment_index":index
        });
        (Mating::Line(target), report, limit)
    };
    let cut = |u, v| match &target {
        Mating::Line(target) => stock.cut_station(target, limit, u, v),
        Mating::Arc(target) => target.cut_station(&stock, limit, u, v),
        Mating::Blend(target) => target.cut_station(&stock, limit, u, v),
    };
    let section = Section {
        axes: [radial, normal],
        radii: stock.semiaxes,
        oval,
    };
    // Keep the 3D study on the arc. On paper use the stock's end
    // tangent and the same finite mating surface, from the TOP seam.
    let up = crate::placement::top(tangent)?;
    let side = cross(up, tangent);
    let tangent_stock = BridgeStock {
        radius: f64::INFINITY,
        ..stock
    };
    let stations = if render_svg {
        Section {
            oval: true,
            ..section
        }
        .developed_generators(up, side, true)
    } else if curved {
        (0..=STEPS)
            .map(|i| (TAU * i as f64 / STEPS as f64, 0.))
            .collect()
    } else {
        section.developed_generators(up, side, true)
    };
    let flat_limit = if curved && render_svg {
        match &target {
            Mating::Line(t) => tangent_stock.contact_limit(t)?,
            Mating::Arc(t) => t.contact_limit(&tangent_stock)?,
            Mating::Blend(t) => t.contact_limit(&tangent_stock)?,
        }
    } else {
        limit
    };
    let clock = std::array::from_fn(|i| stations[i * (STEPS / 4)].1);
    let mut ranges = [[f64::INFINITY, 0.0_f64]; 2];
    let mut profiles = [Vec::new(), Vec::new()];
    let mut samples = Vec::with_capacity(STEPS + 1);
    for (angle, wrap) in stations {
        let [outer, inner] = std::array::from_fn(|skin| {
            let (u, v) = stock.section_point(angle, skin as f64 * stock.wall);
            let station = cut(u, v);
            ranges[skin][0] = ranges[skin][0].min(station);
            ranges[skin][1] = ranges[skin][1].max(station);
            if render_svg || export.is_some() {
                let depth = if curved {
                    match &target {
                        Mating::Line(t) => tangent_stock.cut_station(t, flat_limit, u, v),
                        Mating::Arc(t) => t.cut_station(&tangent_stock, flat_limit, u, v),
                        Mating::Blend(t) => t.cut_station(&tangent_stock, flat_limit, u, v),
                    }
                } else {
                    station
                };
                profiles[skin].push([wrap, depth]);
            }
            json!({
                "axial_mm":station, "point_mm":add(origin, stock.offset(station, u, v)),
                "on_target_end":false, "entry_mm":0.
            })
        });
        samples.push(if curved {
            json!({"section_parameter_deg":angle.to_degrees(),"outer":outer,"inner":inner})
        } else {
            json!({"wrap_mm":wrap,"outer":outer,"inner":inner})
        });
    }
    let [outer, inner] = profiles;
    let depths: Vec<_> = outer.iter().take(STEPS).map(|p| p[1]).collect();
    let view = crate::bench::EndView::from_depths(&depths, dot(cross(tangent, up), side) > 0.);
    let template = (render_svg || export.is_some()).then(|| {
        Template::new(label, false, clock, [outer, inner], None)
            .localized(language, name)
            .section([diameter, normal_diameter], Some(stock.wall))
            .with_guides(side, "round", curved.then_some(0.), false)
            .identified(&output, name, view)
    });
    let mut result = json!({
        "joint":name, "end_view":view, "status":"lateral_contact",
        "sample_step_deg":(curved || !oval).then_some(360. / STEPS as f64),
        "source":{
            "role":role, "stock_code":"DECLARED", "stock_source":"declared rear bridge",
            "origin_mm":origin, "inward_axis":tangent,
            "path_kind":if curved { "arc" } else { "line" },
            "wall_stations_from_joint_mm":[[0.,stock.wall],[stock.length,stock.wall]],
            "developed_length_mm":stock.length, "center_to_center_mm":norm(sub(b,a)),
            "study_scope":if at_end { "bridge_end" } else { "bridge_start" }
        },
        "target":target_report,
        "outer_depth_range_mm":ranges[0], "inner_depth_range_mm":ranges[1],
        "template_svg":template.as_ref().map(Template::svg), "samples":samples,
        "limitations":["Sampled profiles. Verify against actual stock. No weld allowances or structural assessment."]
    });
    if curved {
        result["source"]["bend_radius_mm"] = json!(stock.radius);
        result["limitations"].as_array_mut().unwrap().push(json!(
            "3D depths follow the arc. The paper wrap projects the local tangent at the end."
        ));
        result["source"]["bend_start_mm"] = json!(0.);
    }
    if !curved || render_svg {
        result["target"]["shape"] = json!("round");
        result["source"]["straight_span_mm"] = json!(if curved { 0. } else { stock.length });
        result["source"]["seam_direction"] = json!(up);
        result["source"]["quarter_turn_direction"] = json!(side);
        result["source"]["diameter_mm"] = json!((!oval).then_some(diameter));
        result["wrap_mm"] = json!(clock[4]);
        if oval {
            result["source"]["outside_section"] = json!({
                "kind":"oval","width_mm":diameter,"height_mm":normal_diameter,
                "axis_u":radial,"axis_v":normal
            });
            result["clock_wrap_mm"] = json!(clock);
        }
    }
    if geometry {
        if let Some(template) = &template {
            result["template_geometry"] = template.geometry();
        }
    }
    if curved || export.is_some() {
        result["template_export"] = match (export, template) {
            (Some(format), Some(template)) => {
                template.export(format, name, "DECLARED", [diameter, normal_diameter])
            }
            _ => Value::Null,
        };
    }
    if measure_volume {
        let coarse = stock.volume(&cut, 360, 4);
        let volume = stock.volume(&cut, 1440, 8);
        let interval = if at_end {
            [stock.length - limit, stock.length]
        } else {
            [0., limit]
        };
        result["solid_overlap"] = json!({
            "volume_mm3":volume, "refinement_delta_mm3":(volume-coarse).abs(),
            "source_axis_interval_mm":interval
        });
    }
    Ok(result)
}
