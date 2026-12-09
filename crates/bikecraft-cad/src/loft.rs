use crate::{
    Body, Bounds, Curve, LoftMode, LoftPiece, LoftPlane, OutlineEdge, PathSegment, Section,
    SectionKind, Shape, Station,
};
use std::collections::BTreeSet;

impl Section {
    /// Build a closed counterclockwise contour, starting at +u for an ellipse.
    pub fn outline(&self, inner: bool) -> Result<Vec<OutlineEdge>, &'static str> {
        use OutlineEdge::{Arc, Ellipse, Line, Spline};

        let wall = if inner { self.wall_mm } else { 0. };
        let (x, y) = (self.width_mm / 2. - wall, self.height_mm / 2. - wall);
        match self.kind {
            SectionKind::Round | SectionKind::Circle | SectionKind::Oval => {
                if x.min(y) <= 0. {
                    return Err("The section wall leaves no bore");
                }
                Ok(vec![Ellipse { a: x, b: y }])
            }
            SectionKind::Rectangular => {
                let r = (self.corner_radius_mm.unwrap_or_default() - wall).max(0.);
                if x.min(y) <= 0. || r >= x.min(y) - 1e-8 {
                    return Err("The rectangular section leaves no straight edge or bore");
                }
                if r <= 1e-9 {
                    return Ok(polygon_edges(&[[x, -y], [x, y], [-x, y], [-x, -y]]));
                }
                let corners = [
                    [x - r, y - r],
                    [-x + r, y - r],
                    [-x + r, -y + r],
                    [x - r, -y + r],
                ];
                let sides = [
                    ([x, -y + r], [x, y - r]),
                    ([x - r, y], [-x + r, y]),
                    ([-x, y - r], [-x, -y + r]),
                    ([-x + r, -y], [x - r, -y]),
                ];
                let mut edges = Vec::with_capacity(8);
                for (i, ((start, end), center)) in sides.into_iter().zip(corners).enumerate() {
                    edges.push(Line { start, end });
                    edges.push(Arc {
                        center,
                        radius: r,
                        start_deg: 90. * i as f64,
                        sweep_deg: 90.,
                    });
                }
                Ok(edges)
            }
            SectionKind::Aero => {
                let profile = self
                    .analytic_profile
                    .as_ref()
                    .ok_or("Missing aero contour")?;
                let contour = if inner {
                    &profile.inner
                } else {
                    &profile.outer
                };
                let dx = contour.start[0] - contour.center[0];
                let dy = contour.start[1] - contour.center[1];
                Ok(vec![
                    Arc {
                        center: contour.center,
                        radius: dx.hypot(dy),
                        start_deg: dy.atan2(dx).to_degrees(),
                        sweep_deg: contour.sweep_deg,
                    },
                    Line {
                        start: contour.end,
                        end: contour.tip,
                    },
                    Line {
                        start: contour.tip,
                        end: contour.start,
                    },
                ])
            }
            SectionKind::Blend | SectionKind::Outline => {
                let points = if inner { &self.inner } else { &self.outer };
                let points = points.as_ref().ok_or("Missing sampled contour")?;
                if self.kind == SectionKind::Blend {
                    Ok(polygon_edges(points))
                } else {
                    Ok(vec![Spline {
                        points: points.clone(),
                    }])
                }
            }
        }
    }

    fn same_shape(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.width_mm == other.width_mm
            && self.height_mm == other.height_mm
            && self.wall_mm == other.wall_mm
            && self.corner_radius_mm == other.corner_radius_mm
            && self.outer == other.outer
    }
}

fn polygon_edges(points: &[[f64; 2]]) -> Vec<OutlineEdge> {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(&start, &end)| OutlineEdge::Line { start, end })
        .collect()
}

/// Reference envelope of the resolved planes. Ellipses and rounded rectangles
/// use their analytic support, and teardrops use the full arc circle and tip.
pub fn section_envelope(sections: &[Station]) -> Bounds {
    let (mut lower, mut upper) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for plane in sections {
        let section = &plane.section;
        let (a, b) = (section.width_mm / 2., section.height_mm / 2.);
        let r = section.corner_radius_mm.unwrap_or_default();
        for k in 0..3 {
            let origin = plane.origin_mm[k];
            let u = plane.axis_u[k];
            let v = plane.axis_v[k];
            let (lo, hi) = match section.kind {
                SectionKind::Round | SectionKind::Oval | SectionKind::Circle => {
                    let extent = (a * u).hypot(b * v);
                    (origin - extent, origin + extent)
                }
                SectionKind::Rectangular => {
                    let extent = u.abs() * (a - r) + v.abs() * (b - r) + r * u.hypot(v);
                    (origin - extent, origin + extent)
                }
                SectionKind::Aero => {
                    let Some(profile) = &section.analytic_profile else {
                        continue;
                    };
                    let profile = &profile.outer;
                    let radius = (profile.start[0] - profile.center[0])
                        .hypot(profile.start[1] - profile.center[1]);
                    let center = origin + profile.center[0] * u + profile.center[1] * v;
                    let tip = origin + profile.tip[0] * u + profile.tip[1] * v;
                    let extent = radius * u.hypot(v);
                    ((center - extent).min(tip), (center + extent).max(tip))
                }
                SectionKind::Blend | SectionKind::Outline => section
                    .outer
                    .iter()
                    .flatten()
                    .map(|[x, y]| origin + x * u + y * v)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                        (lo.min(p), hi.max(p))
                    }),
            };
            lower[k] = lower[k].min(lo);
            upper[k] = upper[k].max(hi);
        }
    }
    [lower, upper]
}

/// Convert resolved planes into a loft, splitting at every material and path
/// boundary. Constant sections on bends use exact revolutions.
pub fn section_loft(
    name: &str,
    sections: &[Station],
    material_positions: impl IntoIterator<Item = f64>,
    segments: &[PathSegment],
    volume_mm3: f64,
    bbox_mm: Bounds,
) -> Result<Body, &'static str> {
    if sections.len() < 2 {
        return Err("A section loft requires two distinct planes");
    }
    let mut boundaries = BTreeSet::from([0, sections.len() - 1]);
    let path_positions = segments
        .iter()
        .flat_map(|segment| [segment.s0_mm, segment.s1_mm]);
    for s in material_positions.into_iter().chain(path_positions) {
        let index = sections
            .iter()
            .position(|plane| (plane.s_mm - s).abs() < 1e-7)
            .ok_or("Resolved planes omit a material or path boundary")?;
        boundaries.insert(index);
    }
    let mut pieces = Vec::with_capacity(boundaries.len() - 1);
    for (&first, &last) in boundaries.iter().zip(boundaries.iter().skip(1)) {
        let middle = (sections[first].s_mm + sections[last].s_mm) / 2.;
        let segment = segments
            .iter()
            .find(|seg| middle <= seg.s1_mm + 1e-9)
            .ok_or("Resolved planes extend beyond the path")?;
        let chain = &sections[first..=last];
        let constant = chain
            .iter()
            .all(|plane| plane.section.same_shape(&chain[0].section));
        let pressed = chain
            .iter()
            .any(|plane| plane.section.kind == SectionKind::Outline);
        let mode = match segment.curve {
            Curve::Line if constant || !pressed => LoftMode::Ruled {
                linear: chain
                    .iter()
                    .all(|plane| plane.section.kind == SectionKind::Blend),
            },
            Curve::Arc {
                center_mm,
                normal,
                radius_mm,
                ..
            } if constant => LoftMode::Revolve {
                center_mm,
                normal,
                angle_rad: (sections[last].s_mm - sections[first].s_mm) / radius_mm,
            },
            _ => LoftMode::Smooth,
        };
        pieces.push(LoftPiece { first, last, mode });
    }
    let sections = sections
        .iter()
        .map(|plane| {
            Ok(LoftPlane {
                s_mm: plane.s_mm,
                origin_mm: plane.origin_mm,
                tangent: plane.tangent,
                axis_u: plane.axis_u,
                axis_v: plane.axis_v,
                kind: plane.section.kind,
                outer: plane.section.outline(false)?,
                inner: plane.section.outline(true)?,
            })
        })
        .collect::<Result<_, &'static str>>()?;
    Ok(Body::new(
        name,
        Shape::SectionLoft {
            sections,
            pieces,
            volume_mm3,
            bbox_mm,
            volume_tolerance: 1e-3,
            bbox_tolerance_mm: 0.25,
        },
    ))
}
