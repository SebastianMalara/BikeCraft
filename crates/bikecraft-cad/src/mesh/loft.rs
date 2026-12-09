use super::primitives::{append_arc, face, tube_walls, SectionRings};
use super::*;
use crate::{LoftMode, LoftPiece, LoftPlane, OutlineEdge};

pub(super) fn build(mesh: &mut Builder, planes: &[LoftPlane], pieces: &[LoftPiece]) -> MeshResult {
    if planes.len() < 2 || planes.windows(2).any(|p| p[0].s_mm >= p[1].s_mm) {
        return Err("Loft planes must advance along the path");
    }

    // Use one contour parameter schedule per skin throughout the loft. Analytic
    // edge junctions and spline knots survive sampling, including at a seam
    // where a circular section transitions into a pressed outline.
    let outer = sample_track(planes.iter().map(|p| p.outer.as_slice()))?;
    let inner = sample_track(planes.iter().map(|p| p.inner.as_slice()))?;
    let mut front = None;
    let mut back = None;
    let rings: Vec<SectionRings> = planes
        .iter()
        .zip(outer.into_iter().zip(inner))
        .enumerate()
        .map(|(i, (plane, (outer, inner)))| {
            let contours = [outer, inner];
            let ring = contours.each_ref().map(|points| {
                points
                    .iter()
                    .map(|&p| basis_point(plane.origin_mm, [plane.axis_u, plane.axis_v], p))
                    .collect()
            });
            if i == 0 {
                front = Some(contours);
            } else if i == planes.len() - 1 {
                back = Some(contours);
            }
            ring
        })
        .collect();

    let mut sections = vec![rings[0].clone()];
    let mut next = 0;
    for piece in pieces {
        let LoftPiece { first, last, mode } = *piece;
        if first != next || last <= first || last >= rings.len() {
            return Err("Invalid loft piece boundaries");
        }
        let chain = &rings[first..=last];
        match mode {
            LoftMode::Ruled { linear: true } => sections.push(rings[last].clone()),
            LoftMode::Ruled { linear: false } => sections.extend_from_slice(&chain[1..]),
            LoftMode::Revolve {
                center_mm,
                normal,
                angle_rad,
            } => {
                append_arc(
                    &mut sections,
                    &rings[first],
                    center_mm,
                    normal,
                    angle_rad,
                    Some(&rings[last]),
                )?;
            }
            LoftMode::Smooth => smooth(&mut sections, chain, &planes[first..=last]),
        }
        next = last;
    }
    if next != planes.len() - 1 {
        return Err("Loft pieces must reach the last plane");
    }
    tube_walls(mesh, &sections)?;
    face(mesh, &front.unwrap(), &rings[0], true)?;
    face(mesh, &back.unwrap(), &rings[next], false)
}

fn sample_track<'a>(
    outlines: impl Iterator<Item = &'a [OutlineEdge]> + Clone,
) -> MeshResult<Vec<Vec<Point2>>> {
    let mut schedule = Vec::new();
    for outline in outlines.clone() {
        if outline.is_empty() {
            return Err("Empty loft outline");
        }
        for (i, edge) in outline.iter().enumerate() {
            let steps = match edge {
                OutlineEdge::Line { .. } => 1,
                OutlineEdge::Arc {
                    radius, sweep_deg, ..
                } => arc_steps(*radius, sweep_deg.to_radians()),
                OutlineEdge::Ellipse { a, b } => arc_steps(a.max(*b), TAU),
                OutlineEdge::Spline { points } if points.len() >= 3 => points.len(),
                OutlineEdge::Spline { .. } => {
                    return Err("A closed spline requires at least three points")
                }
            };
            for step in 0..steps {
                schedule.push((i as f64 + step as f64 / steps as f64) / outline.len() as f64);
            }
        }
    }
    schedule.sort_unstable_by(f64::total_cmp);
    schedule.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
    if schedule.len() < 3 {
        return Err("A closed outline requires at least three vertices");
    }
    Ok(outlines
        .map(|edges| {
            schedule
                .iter()
                .map(|t| {
                    let t = t * edges.len() as f64;
                    let edge = (t + 1e-12).floor() as usize;
                    sample(&edges[edge], (t - edge as f64).max(0.))
                })
                .collect()
        })
        .collect())
}

fn sample(edge: &OutlineEdge, t: f64) -> Point2 {
    match *edge {
        OutlineEdge::Line { start, end } => {
            std::array::from_fn(|i| start[i] + t * (end[i] - start[i]))
        }
        OutlineEdge::Arc {
            center,
            radius,
            start_deg,
            sweep_deg,
        } => {
            let [x, y] = circle(radius, radius, (start_deg + t * sweep_deg).to_radians());
            [center[0] + x, center[1] + y]
        }
        OutlineEdge::Ellipse { a, b } => circle(a, b, t * TAU),
        OutlineEdge::Spline { ref points } => {
            let count = points.len();
            let t = t * count as f64;
            let at = t.floor() as usize;
            let [a, b, c, d] = [at + count - 1, at, at + 1, at + 2].map(|i| points[i % count]);
            let t = t.fract();
            std::array::from_fn(|i| cubic(b[i], c[i], (c[i] - a[i]) / 2., (d[i] - b[i]) / 2., t))
        }
    }
}

fn cubic(a: f64, b: f64, da: f64, db: f64, t: f64) -> f64 {
    let delta = b - a;
    a + t * (da + t * (3. * delta - 2. * da - db + t * (da + db - 2. * delta)))
}

/// Interpolate the resolved points with a local cubic in path arclength.
/// Keep the original section rings and bound subdivision using the cubic's
/// second derivative, whose norm reaches its maximum at an endpoint.
fn smooth(output: &mut Vec<SectionRings>, rings: &[SectionRings], planes: &[LoftPlane]) {
    let n = rings.len();
    let lengths: Vec<_> = planes.windows(2).map(|p| p[1].s_mm - p[0].s_mm).collect();
    let tangent = |slot: usize, skin: usize, id: usize| {
        let slope = |i: usize| {
            scale(
                sub(rings[i + 1][skin][id], rings[i][skin][id]),
                1. / lengths[i],
            )
        };
        if n == 2 {
            return slope(0);
        }
        let i = slot.saturating_sub(1).min(n - 3);
        let (a, b) = (lengths[i], lengths[i + 1]);
        let weight = match slot - i {
            0 => -a,
            1 => a,
            _ => a + 2. * b,
        } / (a + b);
        add(scale(slope(i), 1. - weight), scale(slope(i + 1), weight))
    };
    for (i, &span) in lengths.iter().enumerate() {
        let controls = [0, 1].map(|skin| {
            rings[i][skin]
                .iter()
                .zip(&rings[i + 1][skin])
                .enumerate()
                .map(|(id, (&a, &b))| {
                    [
                        a,
                        b,
                        scale(tangent(i, skin, id), span),
                        scale(tangent(i + 1, skin, id), span),
                    ]
                })
                .collect::<Vec<_>>()
        });
        let curvature = controls
            .iter()
            .flatten()
            .map(|&[a, b, da, db]| {
                let chord = scale(sub(b, a), 6.);
                length(sub(chord, add(scale(da, 4.), scale(db, 2.))))
                    .max(length(sub(chord, add(scale(da, 2.), scale(db, 4.)))))
            })
            .fold(0., f64::max);
        let steps = (curvature / (8. * DEFAULT_TOLERANCE_MM))
            .sqrt()
            .ceil()
            .clamp(1., 2048.) as usize;
        for step in 1..steps {
            let t = step as f64 / steps as f64;
            output.push(controls.each_ref().map(|skin| {
                skin.iter()
                    .map(|[a, b, da, db]| {
                        std::array::from_fn(|i| cubic(a[i], b[i], da[i], db[i], t))
                    })
                    .collect()
            }));
        }
        output.push(rings[i + 1].clone());
    }
}
