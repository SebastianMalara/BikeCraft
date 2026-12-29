use super::{
    geometry::{self, Bend, EllipticSection},
    kernel_error, Measurement, Result,
};
use crate::{
    Bounds, Curve, LoftMode, LoftPiece, LoftPlane, OutlineEdge, Point2, SectionKind, Shape,
    Station, SweepSegment,
};
use cadrum::{DVec3, Solid, Tessellation};
use std::f64::consts::{PI, TAU};

const EXACT_VOLUME_TOLERANCE: f64 = 1e-7;
/// A joint fillet's smooth ring against its faceted sections (#234): the
/// B-spline runs inside the chords of each section's ball arc (about 4% at
/// an 8 mm fillet), so the check catches a turned or broken solid.
const JOINT_FILLET_VOLUME_TOLERANCE: f64 = 0.05;
const APPROX_VOLUME_TOLERANCE: f64 = 1e-3;
/// Relative error of the adaptive volume integral; the loft saddle reads back to 1e-5.
const ADAPTIVE_EPS: f64 = 1e-5;
const DECLARED_VOLUME_TOLERANCE: f64 = 1e-6;
const EXACT_BOUNDS_TOLERANCE: f64 = 1e-5;

pub(super) struct Reference {
    pub volume: f64,
    pub volume_tolerance: f64,
    pub method: Measurement,
    pub bounds: Option<Bounds>,
    pub bounds_tolerance: f64,
}

impl Reference {
    fn exact(volume: f64, bounds: Option<Bounds>) -> Self {
        Self {
            volume,
            volume_tolerance: EXACT_VOLUME_TOLERANCE,
            method: Measurement::KernelIntegral,
            bounds,
            bounds_tolerance: EXACT_BOUNDS_TOLERANCE,
        }
    }

    fn tessellated(volume: f64, bounds: Option<Bounds>, bounds_tolerance: f64) -> Self {
        Self {
            volume,
            volume_tolerance: APPROX_VOLUME_TOLERANCE,
            method: Measurement::Tessellation,
            bounds,
            bounds_tolerance,
        }
    }

    pub(super) fn from_shape(shape: &Shape) -> Result<Self> {
        let reference = match shape {
            Shape::Revolution {
                start,
                end,
                axis,
                profile,
            } => revolution(
                (*start).into(),
                geometry::revolve_axis(*start, *end, *axis)?,
                profile,
            )?,
            Shape::BbShell {
                width,
                diameter,
                bore,
            } => {
                if *width <= 0.0 || *bore <= 0.0 || diameter <= bore {
                    return Err("invalid bottom bracket dimensions".into());
                }
                let corner = [diameter / 2.0, width / 2.0, diameter / 2.0];
                Self::exact(
                    PI * (diameter.powi(2) - bore.powi(2)) * width / 4.0,
                    Some([corner.map(|v| -v), corner]),
                )
            }
            Shape::FittedTube {
                start,
                end,
                profile,
                cuts,
                volume_mm3,
                bbox_mm,
            } => {
                let stock = revolution(
                    (*start).into(),
                    geometry::revolve_axis(*start, Some(*end), None)?,
                    profile,
                )?;
                if cuts.is_empty() || *volume_mm3 >= stock.volume {
                    return Err("fitted tube must remove material from its stock".into());
                }
                // Trimmed revolutions can be bounded by their full support
                // surfaces in cadrum. Measure the actual trimmed faces.
                Self::tessellated(*volume_mm3, Some(*bbox_mm), 0.06)
            }
            Shape::BentTube {
                samples,
                radius,
                diameter,
                wall,
            } => {
                let section = EllipticSection::new(diameter / 2.0, diameter / 2.0, *wall)?;
                let bend = Bend::new(samples, *radius, section.a)?;
                let length = bend.line_in.length() + bend.line_out.length() + radius * bend.angle;
                Self::exact(area(section) * length, None)
            }
            Shape::CustomFillet {
                segments,
                volume_mm3,
                ..
            } => {
                let (volume, spline) = sweep_volume(segments)?;
                check_declared(*volume_mm3, volume, DECLARED_VOLUME_TOLERANCE)?;
                if spline {
                    Self::tessellated(volume, None, 0.06)
                } else {
                    Self::exact(volume, None)
                }
            }
            Shape::OvalLoft {
                stations,
                volume_mm3,
                bbox_mm,
                ..
            } => {
                let volume = oval_volume(stations)?;
                check_declared(*volume_mm3, volume, DECLARED_VOLUME_TOLERANCE)?;
                Self::tessellated(volume, Some(*bbox_mm), 0.06)
            }
            Shape::SectionLoft {
                sections,
                pieces,
                volume_mm3,
                bbox_mm,
                volume_tolerance,
                bbox_tolerance_mm,
            } => {
                if !(0.0 < *volume_tolerance
                    && *volume_tolerance <= APPROX_VOLUME_TOLERANCE
                    && 0.0 < *bbox_tolerance_mm
                    && *bbox_tolerance_mm <= 0.25)
                {
                    return Err("invalid section loft tolerances".into());
                }
                let sampled = section_volume(sections, pieces)?;
                check_declared(*volume_mm3, sampled, *volume_tolerance)?;
                let mut reference =
                    Self::tessellated(*volume_mm3, Some(*bbox_mm), *bbox_tolerance_mm);
                reference.volume_tolerance = *volume_tolerance;
                reference
            }
            Shape::DropoutPlate { .. } | Shape::MountingPlate { .. } => {
                geometry::with_plate(shape, |plate| {
                    if [plate.length, plate.height, plate.thickness]
                        .iter()
                        .any(|d| !positive(*d))
                    {
                        return Err("invalid plate dimensions".into());
                    }
                    let holes = plate.holes.iter().try_fold(0.0, |sum, hole| {
                        let r = hole.diameter_mm / 2.0;
                        if !(positive(r)
                            && hole.x_mm.abs() + r < plate.length / 2.0
                            && hole.y_mm.abs() + r < plate.height / 2.0)
                        {
                            return Err("hole must fit inside the plate".into());
                        }
                        Ok::<_, String>(sum + PI * r.powi(2))
                    })?;
                    let shift = plate.normal * plate.thickness;
                    let bounds = enclose(
                        plate
                            .corners()
                            .into_iter()
                            .flat_map(|point| [point, point + shift]),
                    );
                    Ok(Self::exact(
                        (plate.length * plate.height - holes) * plate.thickness,
                        Some(bounds),
                    ))
                })?
            }
            Shape::OpenBucket {
                min_mm,
                max_mm,
                wall_mm,
            } => {
                let size = DVec3::from(*max_mm) - DVec3::from(*min_mm);
                let inner = size - DVec3::new(2.0, 2.0, 1.0) * *wall_mm;
                if !positive(*wall_mm) || inner.min_element() <= 0.0 {
                    return Err("invalid bucket wall or bounds".into());
                }
                Self::exact(
                    size.element_product() - inner.element_product(),
                    Some([*min_mm, *max_mm]),
                )
            }
            Shape::Prism {
                origin_mm,
                x_axis,
                y_axis,
                z_axis,
                outline_mm,
                height_mm,
            } => {
                let [x, y, z] = [x_axis, y_axis, z_axis].map(|v| geometry::direction((*v).into()));
                let (x, y, z) = (x?, y?, z? * *height_mm);
                let origin = DVec3::from(*origin_mm);
                let points = outline_mm.iter().map(|&[u, v]| origin + x * u + y * v);
                let bounds = enclose(points.flat_map(|p| [p, p + z]));
                // The extrusion direction need not be normal to the outline plane.
                let area = crate::signed_area(outline_mm).abs() * x.cross(y).dot(z).abs();
                Self::exact(area, Some(bounds))
            }
            Shape::Trunnion {
                saddle_sections: sections,
                ..
            }
            | Shape::JointFillet { sections } => {
                let volume = crate::ring_volume(sections).abs();
                if !positive(volume) {
                    return Err("invalid ring sections".into());
                }
                // The smooth ring through the sections against the faceted
                // ring; its kernel box is the ring's own.
                Self {
                    volume,
                    volume_tolerance: JOINT_FILLET_VOLUME_TOLERANCE,
                    method: Measurement::KernelIntegral,
                    bounds: None,
                    bounds_tolerance: 0.06,
                }
            }
            Shape::SweptRevolution {
                start_mm,
                axis,
                radial,
                profile,
                sweep_deg,
            } => swept_revolution(
                (*start_mm).into(),
                geometry::revolve_axis(*start_mm, None, Some(*axis))?,
                DVec3::from(*radial).normalize_or_zero(),
                profile,
                *sweep_deg,
            )?,
            Shape::SolidLoft { sections } => {
                if sections.iter().any(|s| !(positive(s.a) && positive(s.b))) {
                    return Err("a solid loft needs ellipses with positive semi-axes".into());
                }
                // Python checks a saddle's box against its sections within 0.5 mm and
                // never its volume. The volume is the ruled loft's exact one, measured
                // on the B-rep by adaptive integration: the kernel's plain integral is
                // up to 20 % low on a loft through many sections, and a tessellation
                // is 0.16 % low on a 1 mm saddle, short by its sagitta over the width.
                Self {
                    volume: crate::solid_loft_volume(sections)?,
                    volume_tolerance: APPROX_VOLUME_TOLERANCE,
                    method: Measurement::AdaptiveIntegral,
                    bounds: Some(crate::solid_loft_bounds(sections)),
                    bounds_tolerance: 0.5,
                }
            }
            Shape::Bored {
                base,
                bores,
                removed_volume_mm3: removed,
            } => {
                let stock = Self::from_shape(base)?;
                if bores.is_empty()
                    || !positive(*removed)
                    || *removed >= stock.volume
                    || bores
                        .iter()
                        .any(|b| !positive(b.diameter_mm) || !positive(b.height_mm))
                {
                    return Err("a bored body needs tools that remove part of its stock".into());
                }
                // The producer integrates the removed wall as Python does and the cut
                // solid is measured on its tessellated surface: the kernel's integral
                // of a trimmed spline face is off by up to 0.2 % on a bent bridge. The
                // stock's own 0.1 % applies to the result.
                Self {
                    volume: stock.volume - removed,
                    method: Measurement::Tessellation,
                    bounds_tolerance: stock.bounds_tolerance.max(0.06),
                    ..stock
                }
            }
            Shape::Drilled { base, holes } => {
                let stock = Self::from_shape(base)?;
                let removed = holes.iter().try_fold(0.0, |sum, hole| {
                    Ok::<_, String>(sum + geometry::hole_estimate(base, hole)?)
                })?;
                if holes.is_empty() || removed >= stock.volume {
                    return Err("a drilled wall needs holes smaller than its stock".into());
                }
                // Each hole is checked against its estimate while cutting;
                // the body keeps the stock's bounds and measurement.
                let volume = stock.volume - removed;
                // A hole's trimmed faces can loosen the kernel's box a little.
                Self {
                    volume,
                    volume_tolerance: stock.volume_tolerance + 0.6 * removed / volume,
                    bounds_tolerance: stock.bounds_tolerance.max(0.06),
                    ..stock
                }
            }
        };
        if !positive(reference.volume)
            || reference.bounds.is_some_and(|bounds| !valid_bounds(bounds))
        {
            return Err("invalid reference volume or bounds".into());
        }
        Ok(reference)
    }

    pub(super) fn validate(&self, solid: &Solid) -> Result<(f64, Bounds)> {
        let (volume, bounds) = match self.method {
            Measurement::KernelIntegral => {
                (solid.volume(), solid.bounding_box().map(|p| p.to_array()))
            }
            Measurement::Tessellation => self.measure_mesh(solid)?,
            Measurement::AdaptiveIntegral => {
                // The integral assumes a closed, consistently oriented boundary, and the
                // STEP reader wraps even an open sewn shell in a solid.
                if !solid.is_closed().map_err(kernel_error("check the solid is closed"))? {
                    return Err("the solid is not closed".into());
                }
                let volume = solid
                    .volume_by_spans(ADAPTIVE_EPS)
                    .map_err(kernel_error("integrate the solid volume"))?;
                (volume, self.measure_bounds(solid)?)
            }
        };
        if !positive(volume) || relative_error(volume, self.volume) > self.volume_tolerance {
            return Err(format!(
                "volume {volume:.6} mm³ differs from {:.6} mm³ (tolerance {:.4}%)",
                self.volume,
                100.0 * self.volume_tolerance
            ));
        }
        if !valid_bounds(bounds) {
            return Err("invalid measured bounds".into());
        }
        if let Some(expected) = self.bounds {
            let delta = bounds_error(bounds, expected);
            if delta > self.bounds_tolerance {
                return Err(format!(
                    "bounds differ from the reference by {delta:.6} mm (tolerance {:.6} mm)",
                    self.bounds_tolerance
                ));
            }
        }
        Ok((volume, bounds))
    }

    /// The box of the solid's edges. A ruled loft joins corresponding points of
    /// consecutive section curves by straight lines, so every coordinate peaks on a
    /// section curve: the box of the sampled edges is the box of the solid, where the
    /// kernel's own box only encloses the control points of its spline faces and a
    /// tessellation of the surface falls short by its sagitta.
    fn measure_bounds(&self, solid: &Solid) -> Result<Bounds> {
        let points: Vec<DVec3> = solid
            .iter_edge()
            .flat_map(|edge| {
                edge.approximation_segments(Tessellation {
                    deflection_linear: 0.002,
                    deflection_angular: 0.1,
                    relative_linear: false,
                })
            })
            .collect();
        if points.is_empty() || points.iter().any(|p| !p.is_finite()) {
            return Err("invalid edge samples for the solid's bounds".into());
        }
        Ok(enclose(points))
    }

    fn measure_mesh(&self, solid: &Solid) -> Result<(f64, Bounds)> {
        // Use a common origin near the solid to avoid loss of precision for distant bodies.
        // Tighten the tessellation only where thin walls or a close tolerance need it.
        const DEFLECTIONS_MM: [f64; 3] = [0.01, 0.005, 0.002];
        for (index, linear) in DEFLECTIONS_MM.into_iter().enumerate() {
            let mesh = Solid::mesh(
                [solid],
                Tessellation {
                    deflection_linear: linear,
                    deflection_angular: 0.1,
                    relative_linear: false,
                },
            )
            .map_err(kernel_error("tessellate solid for volume validation"))?;
            let origin = *mesh
                .vertices
                .first()
                .ok_or("validation mesh has no vertices")?;
            if mesh.indices.is_empty() || mesh.vertices.iter().any(|p| !p.is_finite()) {
                return Err("invalid validation mesh".into());
            }
            let volume = mesh
                .indices
                .chunks_exact(3)
                .map(|indices| {
                    let a = mesh.vertices[indices[0]] - origin;
                    let b = mesh.vertices[indices[1]] - origin;
                    let c = mesh.vertices[indices[2]] - origin;
                    a.dot(b.cross(c)) / 6.0
                })
                .sum::<f64>();
            if relative_error(volume, self.volume) <= self.volume_tolerance
                || index + 1 == DEFLECTIONS_MM.len()
            {
                return Ok((volume, enclose(mesh.vertices)));
            }
        }
        unreachable!("the last deflection returns the measured volume")
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

pub(super) fn relative_error(measured: f64, expected: f64) -> f64 {
    (measured - expected).abs() / expected
}

fn valid_bounds([lo, hi]: Bounds) -> bool {
    lo.into_iter()
        .zip(hi)
        .all(|(a, b)| a.is_finite() && b.is_finite() && a < b)
}

pub(super) fn bounds_error(a: Bounds, b: Bounds) -> f64 {
    a.into_iter()
        .flatten()
        .zip(b.into_iter().flatten())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

fn enclose(points: impl IntoIterator<Item = DVec3>) -> Bounds {
    let (lo, hi) = points.into_iter().fold(
        (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), point| (lo.min(point), hi.max(point)),
    );
    [lo.to_array(), hi.to_array()]
}

fn check_declared(declared: f64, expected: f64, tolerance: f64) -> Result<()> {
    if !positive(declared) || !positive(expected) || relative_error(declared, expected) > tolerance
    {
        return Err(format!(
            "declared volume {declared:.6} mm³ disagrees with section geometry ({expected:.6} mm³)"
        ));
    }
    Ok(())
}

fn edges(points: &[Point2]) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}

fn revolution(origin: DVec3, axis: DVec3, profile: &[Point2]) -> Result<Reference> {
    if profile.len() < 3
        || profile
            .iter()
            .any(|&[s, r]| !s.is_finite() || !r.is_finite() || r < 0.0)
    {
        return Err("invalid meridian profile".into());
    }
    // Pappus: the polygon's first radial moment times 2π.
    let first_moment = edges(profile)
        .map(|([s0, r0], [s1, r1])| (s0 * r1 - s1 * r0) * (r0 + r1) / 6.0)
        .sum::<f64>();
    let radial = axis.to_array().map(|a| f64::sqrt((1.0 - a * a).max(0.0)));
    let radial = DVec3::from(radial);
    let bounds = enclose(profile.iter().flat_map(|&[s, r]| {
        let center = origin + axis * s;
        [center - radial * r, center + radial * r]
    }));
    Ok(Reference::exact(TAU * first_moment.abs(), Some(bounds)))
}

/// Pappus' volume and the exact envelope of a meridian polygon swept part of a turn:
/// each vertex's coordinate peaks at the ends of the sweep or where its tangent
/// vanishes, every half turn from `atan2(v, u)`.
fn swept_revolution(
    origin: DVec3,
    axis: DVec3,
    radial: DVec3,
    profile: &[Point2],
    sweep_deg: f64,
) -> Result<Reference> {
    let sweep = sweep_deg.to_radians();
    if profile.len() < 3
        || !(sweep > 0.0 && sweep < TAU)
        || radial == DVec3::ZERO
        || profile
            .iter()
            .any(|&[s, r]| !s.is_finite() || !r.is_finite() || r <= 0.0)
    {
        return Err("invalid swept revolution: the profile needs positive radii, clear of the axis".into());
    }
    let first_moment = edges(profile)
        .map(|([s0, r0], [s1, r1])| (s0 * r1 - s1 * r0) * (r0 + r1) / 6.0)
        .sum::<f64>();
    let tangent = axis.cross(radial);
    let mut angles = vec![0.0, sweep];
    for k in 0..3 {
        let base = tangent[k].atan2(radial[k]);
        angles.extend((-2..=4).map(|m| base + PI * f64::from(m)).filter(|a| (0.0..=sweep).contains(a)));
    }
    let bounds = enclose(profile.iter().flat_map(|&[s, r]| {
        let angles = &angles;
        angles.iter().map(move |&a| {
            origin + axis * s + (radial * a.cos() + tangent * a.sin()) * r
        })
    }));
    Ok(Reference::exact(sweep * first_moment.abs(), Some(bounds)))
}

fn area(section: EllipticSection) -> f64 {
    PI * section.wall * (section.a + section.b - section.wall)
}

fn sweep_volume(segments: &[SweepSegment]) -> Result<(f64, bool)> {
    let first = segments.first().ok_or("empty sweep")?;
    let section = EllipticSection::from_section(&first.station.section)?;
    let mut length = 0.0;
    for segment in segments {
        let current = EllipticSection::from_section(&segment.station.section)?;
        if (section.a - current.a)
            .abs()
            .max((section.b - current.b).abs())
            .max((section.wall - current.wall).abs())
            > 1e-9
        {
            return Err("a fillet sweep requires constant dimensions".into());
        }
        let start = DVec3::from(segment.path.start_mm);
        let end = DVec3::from(segment.path.end_mm);
        let segment_length = match segment.path.curve {
            Curve::Line => start.distance(end),
            Curve::Arc {
                center_mm,
                radius_mm,
                angle_rad,
                ..
            } => {
                if radius_mm <= section.a.max(section.b)
                    || !positive(angle_rad)
                    || angle_rad >= PI
                    || (start.distance(center_mm.into()) - radius_mm).abs() > 1e-6
                {
                    return Err("invalid fillet arc dimensions".into());
                }
                radius_mm * angle_rad
            }
        };
        if !positive(segment_length) {
            return Err("invalid fillet segment length".into());
        }
        length += segment_length;
    }
    Ok((
        area(section) * length,
        first.station.section.kind == SectionKind::Oval || section.a != section.b,
    ))
}

fn oval_volume(stations: &[Station]) -> Result<f64> {
    let first = stations
        .first()
        .filter(|_| stations.len() >= 2)
        .ok_or("oval loft needs at least two stations")?;
    let axis = geometry::direction(DVec3::from(first.axis_u).cross(first.axis_v.into()))?;
    stations.windows(2).try_fold(0.0, |sum, pair| {
        let a = EllipticSection::from_section(&pair[0].section)?;
        let b = EllipticSection::from_section(&pair[1].section)?;
        let offset = DVec3::from(pair[1].origin_mm) - DVec3::from(pair[0].origin_mm);
        let length = offset.dot(axis);
        if !positive(length) || (offset - axis * length).length() > 1e-6 {
            return Err("oval loft stations must advance along a straight axis".into());
        }
        let midpoint = EllipticSection {
            a: (a.a + b.a) / 2.0,
            b: (a.b + b.b) / 2.0,
            wall: (a.wall + b.wall) / 2.0,
        };
        // Linear semiaxes and wall yield a quadratic material area.
        Ok(sum + length * (area(a) + 4.0 * area(midpoint) + area(b)) / 6.0)
    })
}

fn polygon(outline: &[OutlineEdge]) -> Vec<Point2> {
    let mut points = Vec::new();
    for edge in outline {
        match *edge {
            OutlineEdge::Line { start, end } => points.extend((0..8).map(|i| {
                let t = i as f64 / 8.0;
                [
                    start[0] + (end[0] - start[0]) * t,
                    start[1] + (end[1] - start[1]) * t,
                ]
            })),
            OutlineEdge::Arc {
                center: [x, y],
                radius,
                start_deg,
                sweep_deg,
            } => points.extend((0..64).map(|i| {
                let angle = (start_deg + sweep_deg * i as f64 / 64.0).to_radians();
                [x + radius * angle.cos(), y + radius * angle.sin()]
            })),
            OutlineEdge::Ellipse { a, b } => points.extend((0..512).map(|i| {
                let angle = TAU * i as f64 / 512.0;
                [a * angle.cos(), b * angle.sin()]
            })),
            OutlineEdge::Spline {
                points: ref samples,
            } => points.extend(samples),
        }
    }
    points
}

fn area_moment(points: &[Point2]) -> (f64, Point2) {
    edges(points).fold((0.0, [0.0; 2]), |(area, [x, y]), ([x0, y0], [x1, y1])| {
        let cross = x0 * y1 - x1 * y0;
        (
            area + cross / 2.0,
            [x + (x0 + x1) * cross / 6.0, y + (y0 + y1) * cross / 6.0],
        )
    })
}

fn annulus([outer, inner]: &[Vec<Point2>; 2]) -> Result<(f64, Point2)> {
    let (a, [ax, ay]) = area_moment(outer);
    let (b, [bx, by]) = area_moment(inner);
    let area = a - b;
    if !positive(b) || !positive(area) {
        return Err("loft rings must enclose a positive material area".into());
    }
    Ok((area, [(ax - bx) / area, (ay - by) / area]))
}

// Independent estimate used by step_ocp: Pappus for constant bends, Simpson
// integration of corresponding rings on ruled pieces, and trapezoids along the
// resolved centroid path on smooth pieces.
fn section_volume(planes: &[LoftPlane], pieces: &[LoftPiece]) -> Result<f64> {
    if planes.len() < 2 || pieces.is_empty() {
        return Err("section loft needs planes and pieces".into());
    }
    let mut total = 0.0;
    let mut next = 0;
    for piece in pieces {
        if piece.first != next || piece.last <= piece.first || piece.last >= planes.len() {
            return Err("loft pieces must cover the planes in order".into());
        }
        next = piece.last;
        let chain = &planes[piece.first..=piece.last];
        let rings = chain
            .iter()
            .map(|p| [polygon(&p.outer), polygon(&p.inner)])
            .collect::<Vec<_>>();
        let stats = chain
            .iter()
            .zip(&rings)
            .map(|(plane, rings)| {
                let (area, centre) = annulus(rings)?;
                Ok((area, geometry::world(plane, centre)))
            })
            .collect::<Result<Vec<_>>>()?;
        if let LoftMode::Revolve {
            center_mm,
            normal,
            angle_rad,
        } = piece.mode
        {
            let normal = geometry::direction(normal.into())?;
            if !positive(angle_rad) || angle_rad >= PI || rings.iter().any(|ring| ring != &rings[0])
            {
                return Err(
                    "loft revolve requires a constant section and a bend under 180 degrees".into(),
                );
            }
            let q = stats[0].1 - DVec3::from(center_mm);
            total += stats[0].0 * q.cross(normal).length() * angle_rad;
            continue;
        }
        for (i, pair) in stats.windows(2).enumerate() {
            let [(a0, c0), (a1, c1)] = [pair[0], pair[1]];
            let (first, last) = (&rings[i], &rings[i + 1]);
            if matches!(piece.mode, LoftMode::Ruled { .. })
                && first.iter().zip(last).all(|(a, b)| a.len() == b.len())
            {
                let middle = std::array::from_fn(|ring| {
                    first[ring]
                        .iter()
                        .zip(&last[ring])
                        .map(|(a, b)| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
                        .collect()
                });
                let length =
                    DVec3::from(chain[i].origin_mm).distance(chain[i + 1].origin_mm.into());
                total += length * (a0 + 4.0 * annulus(&middle)?.0 + a1) / 6.0;
            } else {
                total += (a0 + a1) / 2.0 * c0.distance(c1);
            }
        }
    }
    if next != planes.len() - 1 {
        return Err("loft pieces must reach the last plane".into());
    }
    Ok(total)
}
