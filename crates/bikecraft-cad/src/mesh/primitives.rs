use super::*;
use crate::{Curve, PlateHole, Section, SectionKind, Shape, Station, SweepSegment};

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
            ..
        } => revolution(mesh, *start, sub(*end, *start), profile),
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
        // Wall holes are outlined over the preview; STEP cuts them.
        Shape::Drilled { base, .. } => build(mesh, base),
        Shape::Trunnion {
            saddle_sections, ..
        } => ring(mesh, saddle_sections),
        #[cfg(not(target_family = "wasm"))]
        Shape::JointFillet { sections, .. } => ring(mesh, sections),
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
    if outline.len() < 3 || crate::signed_area(outline) == 0. {
        return Err("A prism needs a closed outline");
    }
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
