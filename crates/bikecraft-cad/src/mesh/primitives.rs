use super::*;
use crate::cutter::{merge_intervals, Target};
use crate::{Curve, EndCut, PlateHole, Section, SectionKind, Shape, Station, SweepSegment};

pub(super) fn build(mesh: &mut Builder, shape: &Shape) -> MeshResult {
    match shape {
        Shape::Revolution {
            start,
            end,
            axis,
            profile,
        } => {
            let axis = axis
                .or_else(|| end.map(|end| sub(end, *start)))
                .ok_or("Missing revolution axis")?;
            revolution(mesh, *start, axis, profile)
        }
        Shape::FittedTube {
            start,
            end,
            profile,
            cuts,
            ..
        } => fitted_tube(mesh, *start, *end, profile, cuts),
        Shape::BbShell {
            width,
            diameter,
            bore,
        } => {
            if *bore <= 0. || bore >= diameter || *width <= 0. {
                return Err("Invalid bottom bracket shell dimensions");
            }
            revolution(
                mesh,
                [0., -*width / 2., 0.],
                [0., 1., 0.],
                &[
                    [0., diameter / 2.],
                    [*width, diameter / 2.],
                    [*width, bore / 2.],
                    [0., bore / 2.],
                ],
            )
        }
        Shape::BentTube {
            samples,
            radius,
            diameter,
            wall,
        } => bent_tube(mesh, samples, *radius, *diameter, *wall),
        Shape::CustomFillet { segments, .. } => custom_fillet(mesh, segments),
        Shape::OvalLoft { stations, .. } => oval_loft(mesh, stations),
        Shape::SectionLoft {
            sections, pieces, ..
        } => loft::build(mesh, sections, pieces),
        Shape::DropoutPlate {
            origin,
            x_axis,
            y_axis,
            length,
            height,
            thickness,
            hole_diameter,
        } => plate(
            mesh,
            *origin,
            [*x_axis, *y_axis],
            cross(*x_axis, *y_axis),
            [*length, *height, *thickness],
            &[PlateHole {
                x_mm: 0.,
                y_mm: 0.,
                diameter_mm: *hole_diameter,
            }],
        ),
        Shape::MountingPlate {
            origin_mm,
            x_axis,
            y_axis,
            normal_axis,
            length_mm,
            height_mm,
            thickness_mm,
            holes,
        } => plate(
            mesh,
            *origin_mm,
            [*x_axis, *y_axis],
            *normal_axis,
            [*length_mm, *height_mm, *thickness_mm],
            holes,
        ),
        Shape::OpenBucket {
            min_mm,
            max_mm,
            wall_mm,
        } => bucket(mesh, *min_mm, *max_mm, *wall_mm),
        Shape::Prism {
            origin_mm,
            x_axis,
            y_axis,
            z_axis,
            outline_mm,
            height_mm,
        } => prism(
            mesh,
            *origin_mm,
            [*x_axis, *y_axis],
            scale(unit(*z_axis)?, *height_mm),
            outline_mm,
        ),
        Shape::Drilled { base, holes } => {
            build(mesh, base)?;
            holes.iter().try_for_each(|h| drill::drill(mesh, h))
        }
        Shape::Trunnion {
            saddle_sections, ..
        } => ring(mesh, saddle_sections),
        #[cfg(not(target_family = "wasm"))]
        Shape::JointFillet { sections, .. } => ring(mesh, sections),
        #[cfg(not(target_family = "wasm"))]
        Shape::Bored { base, .. } => build(mesh, base),
        #[cfg(not(target_family = "wasm"))]
        Shape::SolidLoft { sections } => solid_loft(mesh, sections),
        #[cfg(not(target_family = "wasm"))]
        Shape::SweptRevolution {
            start_mm,
            axis,
            radial,
            profile,
            sweep_deg,
        } => swept_revolution(mesh, *start_mm, *axis, *radial, profile, *sweep_deg),
    }
}

/// Quads between consecutive closed sections, the last joined to the first,
/// turned so the ring encloses a positive volume.
fn ring(mesh: &mut Builder, sections: &[Vec<Vector>]) -> MeshResult {
    let size = sections.first().map_or(0, Vec::len);
    if sections.len() < 3 || size < 3 || sections.iter().any(|s| s.len() != size) {
        return Err("A ring needs three or more sections of three or more equal points");
    }
    let inside_out = crate::ring_volume(sections) > 0.;
    for (section, next) in sections.iter().zip(sections.iter().cycle().skip(1)) {
        quad_sides(mesh, section, next, inside_out);
    }
    Ok(())
}

fn prism(
    mesh: &mut Builder,
    origin: Vector,
    basis: [Vector; 2],
    height: Vector,
    outline: &[Point2],
) -> MeshResult {
    let area = crate::signed_area(outline);
    if outline.len() < 3 || area == 0. {
        return Err("A prism needs a closed outline");
    }
    // The cap triangulator ignores the winding but the walls follow it: make the
    // outline counterclockwise. An extrusion against x cross y turns caps and walls
    // inside out together, which the mesh's final volume sign corrects.
    let outline: Vec<Point2> = if area < 0. {
        outline.iter().rev().copied().collect()
    } else {
        outline.to_vec()
    };
    let outline = &outline;
    let at = |origin| {
        vec![outline
            .iter()
            .map(|&p| basis_point(origin, basis, p))
            .collect::<Vec<_>>()]
    };
    let (front, back) = (at(origin), at(add(origin, height)));
    let contours = [outline.to_vec()];
    face(mesh, &contours, &front, true)?;
    face(mesh, &contours, &back, false)?;
    quad_sides(mesh, &front[0], &back[0], false);
    Ok(())
}

/// Rings of ellipse points joined strip by strip, the first and last section capped flat.
#[cfg(not(target_family = "wasm"))]
fn solid_loft(mesh: &mut Builder, sections: &[crate::EllipseSection]) -> MeshResult {
    const POINTS: usize = 48;
    if sections.len() < 2
        || sections
            .iter()
            .any(|s| !(s.a.is_finite() && s.b.is_finite() && s.a > 0. && s.b > 0.))
    {
        return Err("A solid loft needs two or more ellipses with positive semi-axes");
    }
    let angles = || (0..POINTS).map(|i| TAU * i as f64 / POINTS as f64);
    let rings: Vec<Vec<Vector>> = sections
        .iter()
        .map(|s| {
            angles()
                .map(|t| {
                    let (u, v) = (s.a * t.cos(), s.b * t.sin());
                    std::array::from_fn(|k| s.origin_mm[k] + s.axis_u[k] * u + s.axis_v[k] * v)
                })
                .collect()
        })
        .collect();
    for pair in rings.windows(2) {
        let (a, b) = (mesh.ring(&pair[0]), mesh.ring(&pair[1]));
        mesh.strip(&a, &b, false);
    }
    let cap = |s: &crate::EllipseSection| -> Vec<Point2> {
        angles().map(|t| [s.a * t.cos(), s.b * t.sin()]).collect()
    };
    let (first, last) = (&sections[0], &sections[sections.len() - 1]);
    face(mesh, &[cap(first)], &[rings[0].clone()], true)?;
    face(mesh, &[cap(last)], &[rings[rings.len() - 1].clone()], false)
}

/// The meridian polygon at each angle step, strips between consecutive copies and the
/// polygon itself as the two end caps.
#[cfg(not(target_family = "wasm"))]
fn swept_revolution(
    mesh: &mut Builder,
    origin: Vector,
    axis: Vector,
    radial: Vector,
    profile: &[Point2],
    sweep_deg: f64,
) -> MeshResult {
    let sweep = sweep_deg.to_radians();
    let area = crate::signed_area(profile);
    if profile.len() < 3
        || area == 0.
        || !(sweep > 0. && sweep < TAU)
        || profile.iter().any(|&[s, r]| !s.is_finite() || !r.is_finite() || r <= 0.)
    {
        return Err("Invalid swept revolution: the profile needs positive radii, clear of the axis");
    }
    // Counterclockwise in (axial, radial), whose normal is the sweep direction.
    let outline: Vec<Point2> = if area < 0. {
        profile.iter().rev().copied().collect()
    } else {
        profile.to_vec()
    };
    let (axis, radial) = (unit(axis)?, unit(radial)?);
    let radius = outline.iter().map(|p| p[1]).fold(0., f64::max);
    let steps = arc_steps(radius, sweep);
    let rings: Vec<Vec<Vector>> = (0..=steps)
        .map(|i| {
            let turned = rotate(radial, axis, sweep * i as f64 / steps as f64);
            outline
                .iter()
                .map(|&[s, r]| add(add(origin, scale(axis, s)), scale(turned, r)))
                .collect()
        })
        .collect();
    for pair in rings.windows(2) {
        let (a, b) = (mesh.ring(&pair[0]), mesh.ring(&pair[1]));
        mesh.strip(&a, &b, false);
    }
    let contours = [outline];
    face(mesh, &contours, &[rings[0].clone()], true)?;
    face(mesh, &contours, &[rings[steps].clone()], false)
}

fn revolution(mesh: &mut Builder, origin: Vector, axis: Vector, profile: &[Point2]) -> MeshResult {
    if profile.len() < 3
        || profile
            .iter()
            .any(|&[z, r]| r < 0. || !r.is_finite() || !z.is_finite())
    {
        return Err("Invalid revolution profile");
    }
    let axis = unit(axis)?;
    let basis = radial_axes(axis)?;
    let radius = profile.iter().map(|p| p[1]).fold(0., f64::max);
    let steps = arc_steps(radius, TAU);
    let circle: Vec<_> = (0..steps)
        .map(|i| circle(1., 1., TAU * i as f64 / steps as f64))
        .collect();
    let rings: Vec<Vec<_>> = profile
        .iter()
        .map(|&[z, r]| {
            let center = add(origin, scale(axis, z));
            if r == 0. {
                vec![center]
            } else {
                circle
                    .iter()
                    .map(|&[c, s]| basis_point(center, basis, [r * c, r * s]))
                    .collect()
            }
        })
        .collect();
    for (a, b) in rings.iter().zip(rings.iter().cycle().skip(1)) {
        if a == b || (a.len() == 1 && b.len() == 1) {
            continue;
        }
        let a = mesh.ring(a);
        let b = mesh.ring(b);
        mesh.strip(&a, &b, false);
    }
    Ok(())
}

/// Fitted stock (#265): the revolved profile with each generator trimmed
/// where it enters an end cutter, with the miter wraps' envelope math, so the
/// preview's coped ends follow the STEP cuts and the printed templates.
fn fitted_tube(
    mesh: &mut Builder,
    start: Vector,
    end: Vector,
    profile: &[Point2],
    cuts: &[EndCut],
) -> MeshResult {
    let length = length(sub(end, start));
    let axis = unit(sub(end, start))?;
    let basis = radial_axes(axis)?;
    let targets = cuts
        .iter()
        .map(|cut| Target::new(cut.start_mm, cut.end_mm, cut.outside_diameters_mm))
        .collect::<Result<Vec<_>, _>>()?;
    let radius = profile.iter().map(|p| p[1]).fold(0., f64::max);
    // Stock profiles run out along the outside and back down the bore.
    // Split at the end face so a tapered tube keeps both of its skins.
    let split = profile
        .windows(2)
        .position(|p| p[0][0] >= p[1][0])
        .ok_or("Invalid fitted tube profile")?
        + 1;
    let (outer, bore) = profile.split_at(split);
    if outer.len() < 2 || bore.len() < 2 {
        return Err("Invalid fitted tube profile");
    }
    let bore: Vec<_> = bore.iter().rev().copied().collect();
    let skins = [outer, bore.as_slice()];
    // A compound cope has a sharp seam between the BB and seat cutters.
    let steps = if cuts.len() > 2 {
        360
    } else {
        arc_steps(radius, TAU)
    };
    let mut rings: Vec<Vec<_>> = profile.iter().map(|_| Vec::with_capacity(steps)).collect();
    for i in 0..steps {
        let [c, s] = circle(1., 1., TAU * i as f64 / steps as f64);
        let out = basis_point([0.; 3], basis, [c, s]);
        let kept = skins.map(|skin| kept_span(start, axis, out, skin, length, &targets));
        for (j, (ring, &[z, r])) in rings.iter_mut().zip(profile).enumerate() {
            let skin = usize::from(j >= split);
            let [lo, hi] = kept[skin];
            // A point a cut moves along the axis takes its skin's radius there.
            let cut = z.clamp(lo, hi);
            let (z, r) = if cut == z {
                (z, r)
            } else {
                (cut, radius_at(skins[skin], cut))
            };
            ring.push(add(add(start, scale(axis, z)), scale(out, r)));
        }
    }
    // Reuse a vertex when the cut passes a wall station on just part
    // of the circumference. An extra coincident vertex has no normal.
    for skin in [&rings[..split], &rings[split..]] {
        let mut previous = mesh.ring(&skin[0]);
        for pair in skin.windows(2) {
            let next: Vec<_> = pair[1]
                .iter()
                .enumerate()
                .map(|(i, &point)| {
                    if point == pair[0][i] {
                        previous[i]
                    } else {
                        mesh.vertex(point)
                    }
                })
                .collect();
            mesh.strip(&previous, &next, false);
            previous = next;
        }
    }
    for (a, b) in [(split - 1, split), (profile.len() - 1, 0)] {
        let a = mesh.ring(&rings[a]);
        let b = mesh.ring(&rings[b]);
        mesh.strip(&a, &b, false);
    }
    Ok(())
}

fn radius_at(skin: &[Point2], z: f64) -> f64 {
    let pair = skin
        .windows(2)
        .find(|pair| z <= pair[1][0])
        .unwrap_or(&skin[skin.len() - 2..]);
    let [[z0, r0], [z1, r1]] = [pair[0], pair[1]];
    if z1 > z0 {
        r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    } else {
        r1
    }
}

/// The axial span of one generator left after the end cutters: the spans
/// inside a cutter that touch either end are removed.
fn kept_span(
    start: Vector,
    axis: Vector,
    out: Vector,
    skin: &[Point2],
    length: f64,
    targets: &[Target],
) -> [f64; 2] {
    let mut hits = Vec::new();
    for pair in skin.windows(2) {
        let [[z0, r0], [z1, r1]] = [pair[0], pair[1]];
        if z1 <= z0 {
            continue;
        }
        let slope = (r1 - r0) / (z1 - z0);
        let point = add(start, scale(out, r0 - slope * z0));
        let direction = add(axis, scale(out, slope));
        for target in targets {
            target.intersection(point, direction, z0..z1, &mut hits);
        }
    }
    merge_intervals(&mut hits);
    const TOUCH: f64 = 1e-6;
    let lo = hits
        .first()
        .filter(|span| span.start <= TOUCH)
        .map_or(0., |span| span.end);
    let hi = hits
        .last()
        .filter(|span| span.end >= length - TOUCH)
        .map_or(length, |span| span.start);
    if lo < hi {
        [lo, hi]
    } else {
        // Cut through: collapse the generator where the cuts meet.
        let mid = (lo + hi) / 2.;
        [mid, mid]
    }
}

pub(super) type SectionRings = [Vec<Vector>; 2];

/// The outer wall and bore stay continuous through every material and path
/// boundary. Only the first and last sections get annular end faces.
pub(super) fn tube_walls(mesh: &mut Builder, sections: &[SectionRings]) -> MeshResult {
    if sections.len() < 2 {
        return Err("A tube needs at least two sections");
    }
    for skin in 0..2 {
        let mut previous = mesh.ring(&sections[0][skin]);
        for section in &sections[1..] {
            let current = mesh.ring(&section[skin]);
            mesh.strip(&previous, &current, skin == 1);
            previous = current;
        }
    }
    Ok(())
}

fn annular_end(mesh: &mut Builder, [outer, inner]: &SectionRings, reverse: bool) {
    let outer = mesh.ring(outer);
    let inner = mesh.ring(inner);
    mesh.strip(&outer, &inner, reverse);
}

fn oval_dimensions(section: &Section) -> MeshResult<[f64; 3]> {
    let (a, b, wall) = (
        section.width_mm / 2.,
        section.height_mm / 2.,
        section.wall_mm,
    );
    if !matches!(
        section.kind,
        SectionKind::Round | SectionKind::Circle | SectionKind::Oval
    ) || wall <= 0.
        || wall >= a.min(b)
    {
        return Err("Expected an elliptical or round section with a bore");
    }
    Ok([a, b, wall])
}

fn ellipse_section(
    origin: Vector,
    basis: [Vector; 2],
    [a, b, wall]: [f64; 3],
    steps: usize,
) -> SectionRings {
    [0., wall].map(|inset| {
        (0..steps)
            .map(|i| {
                let t = TAU * i as f64 / steps as f64;
                basis_point(origin, basis, circle(a - inset, b - inset, t))
            })
            .collect()
    })
}

pub(super) fn append_arc(
    sections: &mut Vec<SectionRings>,
    start: &SectionRings,
    center: Vector,
    normal: Vector,
    angle: f64,
    end: Option<&SectionRings>,
) -> MeshResult {
    let axis = unit(normal)?;
    let radius = start
        .iter()
        .flatten()
        .map(|&p| length(sub(p, center)))
        .fold(0., f64::max);
    let steps = arc_steps(radius, angle);
    for i in 1..=steps {
        if let Some(end) = end.filter(|_| i == steps) {
            sections.push(end.clone());
        } else {
            let angle = angle * i as f64 / steps as f64;
            sections.push(std::array::from_fn(|skin| {
                start[skin]
                    .iter()
                    .map(|&p| rotate_about(p, center, axis, angle))
                    .collect()
            }));
        }
    }
    Ok(())
}

fn bent_tube(
    mesh: &mut Builder,
    samples: &[Vector],
    radius: f64,
    diameter: f64,
    wall: f64,
) -> MeshResult {
    if samples.len() < 4 || wall <= 0. || wall >= diameter / 2. || radius <= diameter / 2. {
        return Err("Invalid bent tube dimensions or path");
    }
    let [start, entry, exit, end] = [
        samples[0],
        samples[1],
        samples[samples.len() - 2],
        samples[samples.len() - 1],
    ];
    let incoming = unit(sub(entry, start))?;
    let outgoing = unit(sub(end, exit))?;
    let turn = cross(incoming, outgoing);
    let normal = unit(turn)?;
    let angle = length(turn).atan2(dot(incoming, outgoing));
    let center = add(entry, scale(cross(normal, incoming), radius));
    let basis = radial_axes(incoming)?;
    let end_basis = basis.map(|axis| rotate(axis, normal, angle));
    let a = diameter / 2.;
    let steps = arc_steps(a, TAU);
    let ring = |origin, basis| ellipse_section(origin, basis, [a, a, wall], steps);
    let entry = ring(entry, basis);
    let exit = ring(exit, end_basis);
    let mut sections = vec![ring(start, basis), entry.clone()];
    append_arc(&mut sections, &entry, center, normal, angle, Some(&exit))?;
    sections.push(ring(end, end_basis));
    close_elliptical_tube(mesh, &sections)
}

fn custom_fillet(mesh: &mut Builder, segments: &[SweepSegment]) -> MeshResult {
    let first = segments.first().ok_or("Empty tube sweep")?;
    let [a, b, wall] = oval_dimensions(&first.station.section)?;
    let steps = arc_steps(a.max(b), TAU);
    let mut sections = vec![ellipse_section(
        first.station.origin_mm,
        [first.station.axis_u, first.station.axis_v],
        [a, b, wall],
        steps,
    )];
    for segment in segments {
        let station = &segment.station;
        match segment.path.curve {
            Curve::Line => sections.push(ellipse_section(
                segment.path.end_mm,
                [station.axis_u, station.axis_v],
                [a, b, wall],
                steps,
            )),
            Curve::Arc {
                center_mm,
                normal,
                angle_rad,
                ..
            } => {
                let start = sections.last().ok_or("Empty tube sweep")?.clone();
                append_arc(&mut sections, &start, center_mm, normal, angle_rad, None)?;
            }
        }
    }
    close_elliptical_tube(mesh, &sections)
}

fn oval_loft(mesh: &mut Builder, stations: &[Station]) -> MeshResult {
    let steps = arc_steps(
        stations
            .iter()
            .map(|s| s.section.width_mm.max(s.section.height_mm) / 2.)
            .fold(0., f64::max),
        TAU,
    );
    let sections = stations
        .iter()
        .map(|station| {
            Ok(ellipse_section(
                station.origin_mm,
                [station.axis_u, station.axis_v],
                oval_dimensions(&station.section)?,
                steps,
            ))
        })
        .collect::<MeshResult<Vec<_>>>()?;
    close_elliptical_tube(mesh, &sections)
}

fn close_elliptical_tube(mesh: &mut Builder, sections: &[SectionRings]) -> MeshResult {
    tube_walls(mesh, sections)?;
    annular_end(mesh, &sections[0], true);
    annular_end(mesh, &sections[sections.len() - 1], false);
    Ok(())
}

/// Tessellate a planar face from a CCW exterior and any interior contours.
pub(super) fn face(
    mesh: &mut Builder,
    contours: &[Vec<Point2>],
    points: &[Vec<Vector>],
    reverse: bool,
) -> MeshResult {
    let mut holes = Vec::new();
    let mut xy = Vec::new();
    for (i, contour) in contours.iter().enumerate() {
        if i != 0 {
            holes.push(xy.len() / 2);
        }
        xy.extend(contour.iter().flatten().copied());
    }
    let triangles =
        earcutr::earcut(&xy, &holes, 2).map_err(|_| "Could not triangulate the planar face")?;
    let vertices: Vec<_> = points.iter().flatten().map(|&p| mesh.vertex(p)).collect();
    for tri in triangles.chunks_exact(3) {
        mesh.triangle(
            [vertices[tri[0]], vertices[tri[1]], vertices[tri[2]]],
            reverse,
        );
    }
    Ok(())
}

fn plate(
    mesh: &mut Builder,
    origin: Vector,
    basis: [Vector; 2],
    normal: Vector,
    size: Vector,
    holes: &[PlateHole],
) -> MeshResult {
    let [w, h, thickness] = size;
    if size.iter().any(|s| *s <= 0.) {
        return Err("Invalid plate dimensions");
    }
    let mut contours = vec![vec![
        [-w / 2., -h / 2.],
        [w / 2., -h / 2.],
        [w / 2., h / 2.],
        [-w / 2., h / 2.],
    ]];
    for hole in holes {
        let r = hole.diameter_mm / 2.;
        if r <= 0. || hole.x_mm.abs() + r >= w / 2. || hole.y_mm.abs() + r >= h / 2. {
            return Err("A plate hole must lie inside its face");
        }
        let steps = arc_steps(r, TAU);
        contours.push(
            (0..steps)
                .map(|i| {
                    let [x, y] = circle(r, r, TAU * i as f64 / steps as f64);
                    [hole.x_mm + x, hole.y_mm + y]
                })
                .collect(),
        );
    }
    let at = |origin| {
        contours
            .iter()
            .map(|contour| {
                contour
                    .iter()
                    .map(|&p| basis_point(origin, basis, p))
                    .collect()
            })
            .collect::<Vec<Vec<_>>>()
    };
    let front = at(origin);
    let back = at(add(origin, scale(unit(normal)?, thickness)));
    face(mesh, &contours, &front, true)?;
    face(mesh, &contours, &back, false)?;
    quad_sides(mesh, &front[0], &back[0], false);
    for (a, b) in front[1..].iter().zip(&back[1..]) {
        let a = mesh.ring(a);
        let b = mesh.ring(b);
        mesh.strip(&a, &b, true);
    }
    Ok(())
}

fn quad_sides(mesh: &mut Builder, a: &[Vector], b: &[Vector], reverse: bool) {
    for i in 0..a.len() {
        let j = (i + 1) % a.len();
        let indices = [a[i], a[j], b[j], b[i]].map(|point| mesh.vertex(point));
        mesh.triangle([indices[0], indices[1], indices[2]], reverse);
        mesh.triangle([indices[0], indices[2], indices[3]], reverse);
    }
}

fn bucket(mesh: &mut Builder, min: Vector, max: Vector, wall: f64) -> MeshResult {
    if wall <= 0. || (max[0] - min[0]).min(max[1] - min[1]) <= 2. * wall || max[2] - min[2] <= wall
    {
        return Err("The bucket wall leaves no interior");
    }
    let corners = |z, w| {
        [
            [min[0] + w, min[1] + w, z],
            [max[0] - w, min[1] + w, z],
            [max[0] - w, max[1] - w, z],
            [min[0] + w, max[1] - w, z],
        ]
    };
    let base = corners(min[2], 0.);
    let rim = corners(max[2], 0.);
    let inner_base = corners(min[2] + wall, wall);
    let inner_rim = corners(max[2], wall);
    quad_sides(mesh, &base, &rim, false);
    quad_sides(mesh, &inner_base, &inner_rim, true);
    quad_sides(mesh, &rim, &inner_rim, false);
    for (points, reverse) in [(base, true), (inner_base, false)] {
        let [a, b, c, d] = points.map(|p| mesh.vertex(p));
        mesh.triangle([a, b, c], reverse);
        mesh.triangle([a, c, d], reverse);
    }
    Ok(())
}
