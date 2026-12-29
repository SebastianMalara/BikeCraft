use super::{
    alternating, array, number, present, read, rejected, straight, Body, CoreError, CoreResult,
    Curve, PathSegment, SectionKind, Shape, Station, SweepSegment, Value,
};
use crate::{
    geometry::{cross, scale, sub, unit},
    interfaces::vector,
    stay_deformation::{face_direction, press_section, Deformation},
    stay_section::{frame, path_frame, SectionStation, StaySection},
    steering::rotation,
};
use bikecraft_cad::{section_loft, Bounds, PlateHole, Section};
use serde_json::json;
use std::f64::consts::PI;

/// The web preview keeps refusing a drilled bridge; native builds cut it.
#[cfg(target_family = "wasm")]
pub(super) const BRIDGE_SCOPE: &str =
    "CAD planning requires bridges without brake holes or nut recesses.";
pub(super) const PLATE_SCOPE: &str = "CAD planning requires four stays and fixed dropout plates without flanges or hub seat recesses.";

pub(super) fn bodies(rear: &Value, omitted: Option<&mut Vec<String>>) -> CoreResult<Vec<Body>> {
    let dropouts = &rear["dropouts"];
    let stays = &rear["stays"];
    let roles = ["chain_drive", "chain_left", "seat_drive", "seat_left"];
    if stays.as_object().is_none_or(|o| o.len() != 4)
        || roles.iter().any(|role| stays.get(role).is_none())
    {
        return Err(rejected(PLATE_SCOPE));
    }
    let mut bodies = Vec::new();
    for role in roles {
        bodies.push(stay_body(&format!("rear_{role}"), &stays[role])?);
    }
    if let Some(bridges) = rear["bridges"].as_object() {
        let mut bridges: Vec<_> = bridges.iter().collect();
        bridges.sort_by_key(|(role, _)| *role);
        for (role, bridge) in bridges {
            bodies.push(bridge_body(&format!("rear_{role}"), bridge)?);
        }
    }
    if fixed_plates(dropouts) {
        bodies.extend(plates(dropouts, false)?);
    } else if let Some(omitted) = omitted {
        omitted.push(if dropouts["mode"] == "slider" {
            "sliding_dropouts".into()
        } else {
            "dropout_plates".into()
        });
    } else {
        return Err(rejected(
            "CAD planning requires fixed dropout plates without hub seat recesses.",
        ));
    }
    if present(&rear["kickstand_plate"]) {
        bodies.push(kickstand_plate(&rear["kickstand_plate"])?);
    }
    Ok(bodies)
}

/// The kickstand plate (#246): its mid-plane through the stay centrelines, so
/// the body starts half a thickness below it and extrudes along the normal.
pub(crate) fn kickstand_plate(plate: &Value) -> CoreResult<Body> {
    let normal = vector(&plate["normal"])?;
    let thickness = number(plate, "thickness_mm")?;
    let holes = array(plate, "holes")?
        .iter()
        .map(|h| {
            Ok(PlateHole {
                x_mm: number(h, "x_mm")?,
                y_mm: number(h, "y_mm")?,
                diameter_mm: number(h, "diameter_mm")?,
            })
        })
        .collect::<CoreResult<_>>()?;
    Ok(Body::new(
        "rear_kickstand_plate",
        Shape::MountingPlate {
            origin_mm: sub(vector(&plate["center_mm"])?, scale(normal, thickness / 2.)),
            x_axis: vector(&plate["x_axis"])?,
            y_axis: vector(&plate["y_axis"])?,
            normal_axis: normal,
            length_mm: number(plate, "length_mm")?,
            height_mm: number(plate, "width_mm")?,
            thickness_mm: thickness,
            holes,
        },
    ))
}

pub(super) fn fixed_plates(dropouts: &Value) -> bool {
    dropouts["mode"] == "fixed"
        && dropouts["slider_min_mm"] == dropouts["slider_max_mm"]
        && dropouts["hub_seat_diameter_mm"].is_null()
}

/// The two plates from the shared 2D profile ([`crate::dropout_plate`]): the
/// legacy one-hole plate, or a plate with its fitting holes. A hole at plate
/// offset (x, z) sits at local (x, z × sign), since the local y axis is the
/// plate z axis times `sign`.
pub(crate) fn plates(dropouts: &Value, beam: bool) -> CoreResult<[Body; 2]> {
    let carrier = vector(&dropouts["carrier_origin_mm"])?;
    let axis = |key| dropouts.get(key).filter(|_| !beam).map(vector).transpose();
    let x_axis = axis("plate_x_axis")?.unwrap_or([1., 0., 0.]);
    let z_axis = axis("plate_z_axis")?.unwrap_or([0., 0., 1.]);
    let thickness = number(dropouts, "plate_thickness_mm")?;
    let [left, drive] = crate::dropout_plate::profiles(dropouts)?;
    let plate = |profile: crate::dropout_plate::Profile, sign: f64| {
        let side = profile.side;
        let y = number(dropouts, &format!("{side}_reference_y_mm"))?;
        let origin = [carrier[0], y, carrier[2]];
        let y_axis = scale(z_axis, sign);
        let shape = if let [axle] = profile.holes.as_slice() {
            Shape::DropoutPlate {
                origin,
                x_axis,
                y_axis,
                length: profile.length_mm,
                height: profile.height_mm,
                thickness,
                hole_diameter: axle.diameter_mm,
            }
        } else {
            Shape::MountingPlate {
                origin_mm: origin,
                x_axis,
                y_axis,
                normal_axis: cross(x_axis, y_axis),
                length_mm: profile.length_mm,
                height_mm: profile.height_mm,
                thickness_mm: thickness,
                holes: profile
                    .holes
                    .iter()
                    .map(|h| PlateHole {
                        x_mm: h.x_mm,
                        y_mm: h.z_mm * sign,
                        diameter_mm: h.diameter_mm,
                    })
                    .collect(),
            }
        };
        Ok(Body::new(format!("rear_dropout_{side}"), shape))
    };
    Ok([plate(left, -1.)?, plate(drive, 1.)?])
}

fn section(width_mm: f64, height_mm: f64, wall_mm: f64) -> Section {
    Section {
        kind: if width_mm == height_mm {
            SectionKind::Round
        } else {
            SectionKind::Oval
        },
        width_mm,
        height_mm,
        wall_mm,
        corner_radius_mm: None,
        inner: None,
        outer: None,
        analytic_profile: None,
        evidence: Default::default(),
    }
}

fn stay_body(name: &str, stay: &Value) -> CoreResult<Body> {
    let profile = &stay["section_profile"];
    if present(profile) {
        if present(&stay["dropout_flange"]) {
            return Err(rejected(
                "CAD planning requires explicit rear stays without dropout flanges.",
            ));
        }
        let loft = &profile["loft"];
        let segments: Vec<PathSegment> = read(&loft["path"]["segments"], "stay loft path")?;
        let sections: Vec<Station> = read(&loft["sections"], "stay loft planes")?;
        let knots = stations(loft)?;
        return section_loft(
            name,
            &sections,
            knots.iter().copied(),
            &segments,
            number(loft, "volume_mm3")?,
            profiled_bounds(stay, &knots, &sections)?,
        )
        .map_err(|error| rejected(format!("{name}: {error}")));
    }

    let diameter = number(stay, "diameter_mm")?;
    let wall = number(stay, "wall_mm")?;
    if stay["normal_diameter_mm"].as_f64().unwrap_or(diameter) != diameter
        || present(&stay["dropout_flange"])
        || present(&stay["brake_hole"])
    {
        return Err(rejected("CAD planning requires explicit rear stays with round sections and without flanges or brake holes."));
    }
    let segments: Vec<PathSegment> = read(&stay["segments"], "rear stay path")?;
    if let [path] = segments.as_slice() {
        if matches!(path.curve, Curve::Line) {
            return Ok(straight(name, path.start_mm, path.end_mm, diameter, wall));
        }
    }
    if segments.len() < 3 || !alternating(&segments) {
        return Err(rejected(
            "CAD planning requires rear stays with alternating tangent lines and arcs.",
        ));
    }
    let first = array(stay, "sections")?
        .first()
        .ok_or_else(|| CoreError::geometry("Missing rear stay section"))?;
    let (mut u, mut v) = (vector(&first["axis_u"])?, vector(&first["axis_v"])?);
    let mut sweep = Vec::new();
    for path in segments {
        let tangent = match path.curve {
            Curve::Line => unit(sub(path.end_mm, path.start_mm))?,
            Curve::Arc {
                normal,
                center_mm,
                radius_mm,
                angle_rad,
            } => {
                if radius_mm <= 0. || !(0. < angle_rad && angle_rad < PI) {
                    return Err(rejected(
                        "Rear arc requires a positive radius and an angle in (0, pi).",
                    ));
                }
                unit(cross(normal, sub(path.start_mm, center_mm)))?
            }
        };
        let station = Station {
            s_mm: path.s0_mm,
            stock_s_mm: None,
            origin_mm: path.start_mm,
            tangent,
            axis_u: u,
            axis_v: v,
            section: section(diameter, diameter, wall),
        };
        if let Curve::Arc {
            normal, angle_rad, ..
        } = path.curve
        {
            let rotate = rotation([0.; 3], normal, angle_rad.to_degrees());
            (u, v) = (rotate(u), rotate(v));
        }
        sweep.push(SweepSegment { path, station });
    }
    let volume_mm3 = PI * wall * (diameter - wall) * number(stay, "length_mm")?;
    Ok(Body::new(
        name,
        Shape::CustomFillet {
            major: None,
            segments: sweep,
            volume_mm3,
        },
    ))
}

fn stations(loft: &Value) -> CoreResult<Vec<f64>> {
    array(loft, "stations")?
        .iter()
        .map(|s| number(s, "s_mm"))
        .collect()
}

fn profiled_bounds(stay: &Value, knots: &[f64], sections: &[Station]) -> CoreResult<Bounds> {
    let profile = &stay["section_profile"];
    let geometry = StaySection {
        stations: array(profile, "stations")?
            .iter()
            .map(|s| {
                Ok(SectionStation {
                    from_tip_mm: number(s, "from_tip_mm")?,
                    side_mm: number(s, "side_mm")?,
                    plan_mm: number(s, "plan_mm")?,
                })
            })
            .collect::<CoreResult<_>>()?,
        clock_deg: number(profile, "clock_deg")?,
        source: None,
        assumed: Vec::new(),
    };
    let length = number(stay, "length_mm")?;
    let tip_cut = number(profile, "tip_cut_mm")?;
    let wall = number(profile, "wall_mm")?;
    let segments = array(stay, "segments")?;
    let mut pressed = Vec::new();
    for item in profile["deformations"].as_array().into_iter().flatten() {
        let fields = [
            "from_tip_mm",
            "length_mm",
            "depth_mm",
            "shape",
            "radius_mm",
            "transition_mm",
            "face_deg",
        ];
        let input = Value::Object(
            fields
                .iter()
                .map(|&field| (field.into(), item[field].clone()))
                .collect(),
        );
        pressed.push((
            number(item, "s_start_mm")?,
            number(item, "s_end_mm")?,
            read::<Deformation>(&input, "stay deformation")?,
        ));
    }
    let mut positions = knots.to_vec();
    positions.extend(
        sections
            .iter()
            .map(|s| s.s_mm)
            .filter(|s| pressed.iter().any(|(start, end, _)| start < s && s < end)),
    );
    for segment in segments {
        if segment["kind"] == "arc" {
            let count = (number(segment, "angle_rad")?.to_degrees() / 0.5)
                .ceil()
                .max(2.) as u32;
            let start = number(segment, "s0_mm")?;
            let span = number(segment, "s1_mm")? - start;
            positions.extend((0..=count).map(|i| start + span * f64::from(i) / f64::from(count)));
        }
    }
    let (mut lower, mut upper) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in positions {
        let (origin, tangent) = path_frame(segments, s)?;
        let (u, v) = frame(tangent, geometry.clock_deg)?;
        let from_tip = length - s + tip_cut;
        let (side, plan) = geometry.dims(from_tip);
        if let Some((_, _, deformation)) = pressed
            .iter()
            .find(|(start, end, _)| *start < s && s < *end)
        {
            let local = face_direction(
                tangent,
                u,
                v,
                number(profile, "inboard")?,
                deformation.face_deg,
            )?;
            let depth = deformation.depth_at(from_tip);
            let outline = press_section(
                side / 2.,
                plan / 2.,
                wall,
                local,
                depth,
                deformation.radius(),
            );
            for [x, y] in outline.outer {
                for k in 0..3 {
                    let p = origin[k] + x * u[k] + y * v[k];
                    lower[k] = lower[k].min(p);
                    upper[k] = upper[k].max(p);
                }
            }
        } else {
            for k in 0..3 {
                let extent = (side / 2. * u[k]).hypot(plan / 2. * v[k]);
                lower[k] = lower[k].min(origin[k] - extent);
                upper[k] = upper[k].max(origin[k] + extent);
            }
        }
    }
    Ok([lower, upper])
}

fn bridge_body(name: &str, bridge: &Value) -> CoreResult<Body> {
    #[cfg(target_family = "wasm")]
    if present(&bridge["brake_hole"]) {
        return Err(rejected(BRIDGE_SCOPE));
    }
    let a = number(bridge, "diameter_mm")?;
    let b = bridge["normal_diameter_mm"].as_f64().unwrap_or(a);
    let wall = number(bridge, "wall_mm")?;
    let segments: Vec<PathSegment> = read(&bridge["segments"], "bridge path")?;
    let mut planes = Vec::<Station>::new();
    // The reference bridge profile keeps the last segment's endpoints.
    let last = segments
        .last()
        .ok_or_else(|| CoreError::geometry("Missing bridge path"))?;
    for sample in array(bridge, "sections")? {
        let s = number(sample, "s_mm")?;
        if [last.s0_mm, last.s1_mm]
            .iter()
            .any(|end| (end - s).abs() < 1e-9)
        {
            let mut plane = sample.clone();
            plane["section"] = json!(section(a, b, wall));
            planes.push(read(&plane, "bridge section")?);
        }
    }
    let volume =
        PI * (a * b / 4. - (a / 2. - wall) * (b / 2. - wall)) * number(bridge, "length_mm")?;
    #[cfg_attr(target_family = "wasm", allow(unused_mut))]
    let mut body = section_loft(
        name,
        &planes,
        [],
        &segments,
        volume,
        bridge_bounds(bridge, &segments, a / 2., b / 2.)?,
    )
    .map_err(|error| rejected(format!("{name}: {error}")))?;
    #[cfg(not(target_family = "wasm"))]
    if present(&bridge["brake_hole"]) {
        body.shape = drilled::bore(bridge, body.shape)?;
    }
    Ok(body)
}

/// Python's brake hole and nut recess of a rear bridge: two round cuts through
/// the lofted tube, and the material they remove, integrated as Python does.
#[cfg(not(target_family = "wasm"))]
mod drilled {
    use super::{number, rejected, CoreResult, Shape, Value};
    use crate::interfaces::vector;
    use bikecraft_cad::Bore;
    use std::f64::consts::PI;

    const COUNT: usize = 96;

    pub(super) fn bore(bridge: &Value, base: Shape) -> CoreResult<Shape> {
        let hole = &bridge["brake_hole"];
        let axis = vector(&hole["axis"])?;
        let (start, end) = (vector(&hole["start_face_mm"])?, vector(&hole["end_face_mm"])?);
        let mut bores = vec![Bore {
            base_mm: [start[0] - axis[0], start[1] - axis[1], start[2] - axis[2]],
            axis,
            diameter_mm: number(hole, "diameter_mm")?,
            height_mm: ((end[0] - start[0]).powi(2)
                + (end[1] - start[1]).powi(2)
                + (end[2] - start[2]).powi(2))
            .sqrt()
                + 2.,
        }];
        let mut removed = hole_volume(bridge)?;
        let recess = &hole["nut_recess"];
        if recess.is_object() {
            let depth = number(recess, "depth_mm")?;
            bores.push(Bore {
                base_mm: vector(&recess["floor_center_mm"])?,
                axis: vector(&recess["axis"])?,
                diameter_mm: number(recess, "diameter_mm")?,
                height_mm: depth + 1.,
            });
            removed += recess_volume(bridge, recess)?;
        }
        Ok(Shape::Bored {
            base: Box::new(base),
            bores,
            removed_volume_mm3: removed,
        })
    }

    /// Simpson weights over `COUNT` intervals.
    fn weights() -> Vec<f64> {
        let mut weights = vec![1.];
        weights.extend((1..COUNT).map(|i| if i % 2 == 1 { 4. } else { 2. }));
        weights.push(1.);
        weights
    }

    /// The difference of the radii of a bent bridge, kept precise for shallow bends.
    fn radial(bend: f64, u: f64, t: f64) -> f64 {
        if bend == 0. {
            u
        } else {
            (2. * bend * u + u * u + t * t) / ((bend + u).hypot(t) + bend)
        }
    }

    fn root(value: f64) -> CoreResult<f64> {
        if value < -1e-9 {
            return Err(rejected("The bridge brake hole does not fit its section."));
        }
        Ok(value.max(0.).sqrt())
    }

    fn dimensions(bridge: &Value) -> CoreResult<(f64, f64, f64)> {
        let a = number(bridge, "diameter_mm")? / 2.;
        let b = bridge["normal_diameter_mm"]
            .as_f64()
            .map_or(a, |normal| normal / 2.);
        let bend = bridge["segments"][0]["radius_mm"].as_f64().unwrap_or(0.);
        Ok((a, b, bend))
    }

    /// Both walls over the drill disc, in the midsection coordinates.
    fn hole_volume(bridge: &Value) -> CoreResult<f64> {
        let (a, b, bend) = dimensions(bridge)?;
        let wall = number(bridge, "wall_mm")?;
        let radius = number(&bridge["brake_hole"], "diameter_mm")? / 2.;
        let half_walls = |u: f64, t: f64| -> CoreResult<f64> {
            let r = radial(bend, u, t);
            Ok(b * root(1. - (r / a).powi(2))? - (b - wall) * root(1. - (r / (a - wall)).powi(2))?)
        };
        let weights = weights();
        let mut total = 0.;
        for (i, weight) in weights.iter().enumerate() {
            let angle = PI * (i as f64 / COUNT as f64 - 0.5);
            let (u, span) = (radius * angle.sin(), radius * angle.cos());
            let mut slice = 0.;
            for (j, w) in weights.iter().enumerate() {
                slice += w * half_walls(u, span * j as f64 / COUNT as f64)?;
            }
            total += weight * span * span * slice;
        }
        Ok(4. * PI * total / (9. * (COUNT * COUNT) as f64))
    }

    /// The extra wall between the through hole and the nut recess.
    fn recess_volume(bridge: &Value, recess: &Value) -> CoreResult<f64> {
        let (a, b, bend) = dimensions(bridge)?;
        let floor = b - number(recess, "depth_mm")?;
        let inner = number(&bridge["brake_hole"], "diameter_mm")? / 2.;
        let outer = number(recess, "diameter_mm")? / 2.;
        let step = (outer - inner) / COUNT as f64;
        let weights = weights();
        let mut total = 0.;
        for (i, weight) in weights.iter().enumerate() {
            let angle = PI * i as f64 / COUNT as f64;
            let (cos, sin) = (angle.cos(), angle.sin());
            for (j, radial_weight) in weights.iter().enumerate() {
                let rho = inner + step * j as f64;
                let u = radial(bend, rho * cos, rho * sin);
                let height = b * root(1. - (u / a).powi(2))? - floor;
                total += weight * radial_weight * rho * height;
            }
        }
        Ok(total * 2. * PI / COUNT as f64 * step / 9.)
    }
}

fn bridge_bounds(bridge: &Value, segments: &[PathSegment], a: f64, b: f64) -> CoreResult<Bounds> {
    let (mut lower, mut upper) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for segment in segments {
        let start = segment.start_mm;
        let end = segment.end_mm;
        match segment.curve {
            Curve::Line => {
                let tangent = unit(sub(end, start))?;
                let plane = &bridge["sections"][0];
                for k in 0..3 {
                    let extent = if bridge.get("normal_diameter_mm").is_some() {
                        (a * vector(&plane["axis_u"])?[k]).hypot(b * vector(&plane["axis_v"])?[k])
                    } else {
                        a * (1. - tangent[k] * tangent[k]).max(0.).sqrt()
                    };
                    lower[k] = lower[k].min(start[k].min(end[k]) - extent);
                    upper[k] = upper[k].max(start[k].max(end[k]) + extent);
                }
            }
            Curve::Arc {
                center_mm,
                normal,
                radius_mm,
                angle_rad,
            } => {
                let radial = unit(sub(start, center_mm))?;
                let tangent = cross(normal, radial);
                for k in 0..3 {
                    let phase = tangent[k].atan2(radial[k]);
                    let extrema = (-2..4)
                        .map(|i| phase + f64::from(i) * PI)
                        .filter(|&t| 0. < t && t < angle_rad);
                    let (lo, hi) = [0., angle_rad]
                        .into_iter()
                        .chain(extrema)
                        .map(|t| radial[k] * t.cos() + tangent[k] * t.sin())
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                            (lo.min(p), hi.max(p))
                        });
                    lower[k] =
                        lower[k].min(center_mm[k] + radius_mm * lo - (a * lo).hypot(b * normal[k]));
                    upper[k] =
                        upper[k].max(center_mm[k] + radius_mm * hi + (a * hi).hypot(b * normal[k]));
                }
            }
        }
    }
    Ok([lower, upper])
}
