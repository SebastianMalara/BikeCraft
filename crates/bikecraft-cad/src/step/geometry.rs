use super::tasks::{primitive_size, MAX_PRIMITIVE_MM};
use super::{kernel_error, Result};
use crate::{
    Curve, EndCut, LoftMode, LoftPiece, LoftPlane, OutlineEdge, PlateHole, Point2, Section,
    SectionKind, Shape, Station, SweepSegment, Vector, WallHole,
};
use cadrum::{Boundary, DVec3, Edge, Solid};
use std::f64::consts::TAU;

// The kernel's primitive constructors are infallible across the FFI, and OCCT raises
// a C++ exception (which aborts the process) for a degenerate size. Every primitive
// goes through these, which return an error for a size the kernel cannot build.

/// A cylinder of `radius` along `axis` (its length is the axis length), at the origin.
fn cylinder(radius: f64, axis: DVec3) -> Result<Solid> {
    primitive_size("cylinder length", axis.length())?;
    Ok(Solid::cylinder(
        primitive_size("cylinder radius", radius)?,
        axis,
    ))
}

fn cone(r1: f64, r2: f64, axis: DVec3) -> Result<Solid> {
    primitive_size("cone length", axis.length())?;
    Ok(Solid::cone(
        primitive_size("cone radius", r1)?,
        primitive_size("cone radius", r2)?,
        axis,
    ))
}

/// A box between two corners, each extent a size the kernel builds.
fn cube(lo: DVec3, hi: DVec3) -> Result<Solid> {
    for (axis, extent) in (hi - lo).to_array().into_iter().enumerate() {
        primitive_size(&format!("box extent {axis}"), extent)?;
    }
    if lo.abs().max_element() > MAX_PRIMITIVE_MM || hi.abs().max_element() > MAX_PRIMITIVE_MM {
        return Err("box corner is outside the kernel's range".into());
    }
    Ok(Solid::cube(lo, hi))
}

pub(super) fn direction(vector: DVec3) -> Result<DVec3> {
    vector
        .try_normalize()
        .ok_or_else(|| "invalid direction".into())
}

fn radial_seed(axis: DVec3) -> DVec3 {
    let seed = if axis.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    (seed - axis * seed.dot(axis)).normalize()
}

// With cadrum 0.9.3 there is no analytic ellipse edge. Fix the seam at +u,
// so matching loft rings still pair correctly when the major axis changes.
fn ellipse(origin: DVec3, u: DVec3, v: DVec3, a: f64, b: f64) -> Result<Edge> {
    if !a.is_finite() || !b.is_finite() || a.min(b) <= 0.0 {
        return Err("ellipse needs positive semiaxes".into());
    }
    const POINTS: usize = 96;
    let points = (0..POINTS)
        .map(|i| {
            let angle = TAU * i as f64 / POINTS as f64;
            origin + u * (a * angle.cos()) + v * (b * angle.sin())
        })
        .collect::<Vec<_>>();
    Edge::bspline(&points, Boundary::Periodic).map_err(kernel_error("interpolate ellipse"))
}

fn cut(a: &Solid, b: &Solid) -> Result<Solid> {
    (a - b)
        .build()
        .and_then(|solid| solid.clean())
        .map_err(kernel_error("subtract solids"))
}

fn join(pieces: impl IntoIterator<Item = Result<Solid>>) -> Result<Solid> {
    let mut pieces = pieces.into_iter();
    let first = pieces.next().ok_or("no solid pieces")??;
    pieces.try_fold(first, |a, b| {
        (&a + &b?)
            .build()
            .and_then(|solid| solid.clean())
            .map_err(kernel_error("join solid pieces"))
    })
}

pub(super) fn revolve_axis(
    start: Vector,
    end: Option<Vector>,
    axis: Option<Vector>,
) -> Result<DVec3> {
    let axis = axis
        .map(DVec3::from)
        .or_else(|| end.map(|end| DVec3::from(end) - DVec3::from(start)));
    direction(axis.ok_or("revolution requires an axis or endpoint")?)
}

fn revolve_profile(origin: DVec3, axis: DVec3, profile: &[Point2]) -> Result<Solid> {
    let radial = radial_seed(axis);
    let points = profile
        .iter()
        .map(|&[s, r]| origin + axis * s + radial * r)
        .collect::<Vec<_>>();
    let edges = Edge::polygon(&points).map_err(kernel_error("make meridian polygon"))?;
    Solid::revolve(&edges, origin, axis, TAU).map_err(kernel_error("revolve meridian"))
}

fn fitted_tube(start: Vector, end: Vector, profile: &[Point2], cuts: &[EndCut]) -> Result<Solid> {
    let mut solid = revolve_profile(start.into(), revolve_axis(start, Some(end), None)?, profile)?;
    for cut_spec in cuts {
        let start = DVec3::from(cut_spec.start_mm);
        let vector = DVec3::from(cut_spec.end_mm) - start;
        direction(vector)?;
        let [a, b] = cut_spec.outside_diameters_mm.map(|d| d / 2.0);
        if a.min(b) <= 0.0 || !a.is_finite() || !b.is_finite() {
            return Err("cutter needs positive radii".into());
        }
        let tool = if a == b {
            cylinder(a, vector)?
        } else {
            cone(a, b, vector)?
        };
        solid = cut(&solid, &tool.translate(start))?;
    }
    Ok(solid)
}

#[derive(Clone, Copy)]
pub(super) struct EllipticSection {
    pub a: f64,
    pub b: f64,
    pub wall: f64,
}

impl EllipticSection {
    pub(super) fn new(a: f64, b: f64, wall: f64) -> Result<Self> {
        if [a, b, wall].iter().any(|value| !value.is_finite()) || wall <= 0.0 || a.min(b) <= wall {
            return Err("invalid elliptic section dimensions".into());
        }
        Ok(Self { a, b, wall })
    }

    pub(super) fn from_section(section: &Section) -> Result<Self> {
        match section.kind {
            SectionKind::Round | SectionKind::Circle | SectionKind::Oval => Self::new(
                section.width_mm / 2.0,
                section.height_mm / 2.0,
                section.wall_mm,
            ),
            _ => Err("expected a round or oval section".into()),
        }
    }

    fn ring(self, station: &Station, inner: bool) -> Result<Edge> {
        let wall = if inner { self.wall } else { 0.0 };
        let origin = station.origin_mm.into();
        let (a, b) = (self.a - wall, self.b - wall);
        if station.section.kind != SectionKind::Oval && a == b {
            return Edge::circle(a, station.tangent.into())
                .map(|circle| circle.translate(origin))
                .map_err(kernel_error("make circle"));
        }
        ellipse(origin, station.axis_u.into(), station.axis_v.into(), a, b)
    }
}

pub(super) struct Bend {
    pub entry: DVec3,
    pub incoming: DVec3,
    pub centre: DVec3,
    pub normal: DVec3,
    pub angle: f64,
    pub line_in: DVec3,
    pub line_out: DVec3,
    pub exit: DVec3,
    pub outgoing: DVec3,
}

impl Bend {
    pub(super) fn new(samples: &[Vector], radius: f64, outer_radius: f64) -> Result<Self> {
        if samples.len() < 4 || !radius.is_finite() || radius <= outer_radius {
            return Err("invalid bent tube radius or path".into());
        }
        let [start, entry, exit, end] = [
            samples[0],
            samples[1],
            samples[samples.len() - 2],
            samples[samples.len() - 1],
        ]
        .map(DVec3::from);
        let line_in = entry - start;
        let line_out = end - exit;
        let incoming = direction(line_in)?;
        let outgoing = direction(line_out)?;
        let turn = incoming.cross(outgoing);
        let normal = direction(turn)?;
        let angle = turn.length().atan2(incoming.dot(outgoing));
        let centre = entry + normal.cross(incoming) * radius;
        let expected_exit = centre - normal.cross(outgoing) * radius;
        if exit.distance(expected_exit) > 1e-6 {
            return Err("bent tube lines do not meet the arc".into());
        }
        Ok(Self {
            entry,
            incoming,
            centre,
            normal,
            angle,
            line_in,
            line_out,
            exit,
            outgoing,
        })
    }

    fn solid(&self, section: EllipticSection) -> Result<Solid> {
        let rings = |origin: DVec3, axis| {
            [section.a, section.a - section.wall]
                .map(|r| {
                    Edge::circle(r, axis)
                        .map(|circle| circle.translate(origin))
                        .map_err(kernel_error("make circle"))
                })
                .into_iter()
                .collect::<Result<Vec<_>>>()
        };
        let in_rings = rings(self.entry, self.incoming)?;
        join([
            Solid::extrude(
                &rings(self.entry - self.line_in, self.incoming)?,
                self.line_in,
            )
            .map_err(kernel_error("extrude entry")),
            Solid::revolve(&in_rings, self.centre, self.normal, self.angle)
                .map_err(kernel_error("revolve bend")),
            Solid::extrude(&rings(self.exit, self.outgoing)?, self.line_out)
                .map_err(kernel_error("extrude exit")),
        ])
    }
}

fn custom_fillet(segments: &[SweepSegment]) -> Result<Solid> {
    join(segments.iter().map(|segment| {
        let station = &segment.station;
        let section = EllipticSection::from_section(&station.section)?;
        let rings = [section.ring(station, false)?, section.ring(station, true)?];
        match segment.path.curve {
            Curve::Line => Solid::extrude(
                &rings,
                DVec3::from(segment.path.end_mm) - DVec3::from(segment.path.start_mm),
            ),
            Curve::Arc {
                center_mm,
                normal,
                angle_rad,
                ..
            } => Solid::revolve(&rings, center_mm.into(), normal.into(), angle_rad),
        }
        .map_err(kernel_error("sweep section"))
    }))
}

fn hollow_loft(rings: impl Fn(bool) -> Result<Vec<Vec<Edge>>>, ruled: bool) -> Result<Solid> {
    let loft = |inner| {
        let rings = rings(inner)?;
        Solid::loft(&rings, ruled).map_err(kernel_error("loft rings"))
    };
    cut(&loft(false)?, &loft(true)?)
}

fn oval_loft(stations: &[Station]) -> Result<Solid> {
    hollow_loft(
        |inner| {
            stations
                .iter()
                .map(|station| {
                    let section = EllipticSection::from_section(&station.section)?;
                    // Keep a consistent single-edge seam in all elliptic loft rings.
                    let wall = if inner { section.wall } else { 0.0 };
                    Ok(vec![ellipse(
                        station.origin_mm.into(),
                        station.axis_u.into(),
                        station.axis_v.into(),
                        section.a - wall,
                        section.b - wall,
                    )?])
                })
                .collect()
        },
        true,
    )
}

pub(super) fn outline(plane: &LoftPlane, inner: bool) -> &[OutlineEdge] {
    if inner {
        &plane.inner
    } else {
        &plane.outer
    }
}

pub(super) fn world(plane: &LoftPlane, [x, y]: Point2) -> DVec3 {
    DVec3::from(plane.origin_mm) + DVec3::from(plane.axis_u) * x + DVec3::from(plane.axis_v) * y
}

fn wire(plane: &LoftPlane, inner: bool) -> Result<Vec<Edge>> {
    outline(plane, inner)
        .iter()
        .map(|edge| {
            match *edge {
                OutlineEdge::Line { start, end } => {
                    Edge::line(world(plane, start), world(plane, end))
                }
                OutlineEdge::Arc {
                    center: [x, y],
                    radius,
                    start_deg,
                    sweep_deg,
                } => {
                    let at = |fraction| {
                        let angle = f64::to_radians(start_deg + sweep_deg * fraction);
                        world(plane, [x + radius * angle.cos(), y + radius * angle.sin()])
                    };
                    Edge::arc_3pts(at(0.0), at(0.5), at(1.0))
                }
                OutlineEdge::Ellipse { a, b } => {
                    return ellipse(
                        plane.origin_mm.into(),
                        plane.axis_u.into(),
                        plane.axis_v.into(),
                        a,
                        b,
                    )
                }
                OutlineEdge::Spline { ref points } => {
                    let mut points = points
                        .iter()
                        .map(|&point| world(plane, point))
                        .collect::<Vec<_>>();
                    if points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-9 {
                        points.pop();
                    }
                    Edge::bspline(&points, Boundary::Periodic)
                }
            }
            .map_err(kernel_error("build outline edge"))
        })
        .collect()
}

fn section_loft(planes: &[LoftPlane], pieces: &[LoftPiece]) -> Result<Solid> {
    // Piece indices and coverage are checked against the analytic reference before building.
    join(pieces.iter().map(|piece| {
        let chain = &planes[piece.first..=piece.last];
        match piece.mode {
            LoftMode::Revolve {
                center_mm,
                normal,
                angle_rad,
            } => {
                let mut loops = wire(&chain[0], false)?;
                loops.extend(wire(&chain[0], true)?);
                Solid::revolve(&loops, center_mm.into(), normal.into(), angle_rad)
                    .map_err(kernel_error("revolve outline"))
            }
            mode => hollow_loft(
                |inner| {
                    if matches!(mode, LoftMode::Ruled { linear: true }) {
                        return [piece.first, piece.last]
                            .into_iter()
                            .map(|i| wire(&planes[i], inner))
                            .collect();
                    }
                    chain.iter().map(|plane| wire(plane, inner)).collect()
                },
                matches!(mode, LoftMode::Ruled { .. }),
            ),
        }
    }))
}

pub(super) struct Plate<'a> {
    pub origin: DVec3,
    pub x: DVec3,
    pub y: DVec3,
    pub normal: DVec3,
    pub length: f64,
    pub height: f64,
    pub thickness: f64,
    pub holes: &'a [PlateHole],
}

impl Plate<'_> {
    pub(super) fn corners(&self) -> [DVec3; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
            self.origin + self.x * (x * self.length / 2.0) + self.y * (y * self.height / 2.0)
        })
    }

    fn solid(&self) -> Result<Solid> {
        let edges = Edge::polygon(&self.corners()).map_err(kernel_error("make plate outline"))?;
        let mut plate = Solid::extrude(&edges, self.normal * self.thickness)
            .map_err(kernel_error("extrude plate"))?;
        for hole in self.holes {
            let centre = self.origin + self.x * hole.x_mm + self.y * hole.y_mm;
            let tool = cylinder(hole.diameter_mm / 2.0, self.normal * (self.thickness + 2.0))?
                .translate(centre - self.normal);
            plate = cut(&plate, &tool)?;
        }
        Ok(plate)
    }
}

pub(super) fn with_plate<T>(shape: &Shape, run: impl FnOnce(Plate<'_>) -> Result<T>) -> Result<T> {
    match shape {
        Shape::DropoutPlate {
            origin,
            x_axis,
            y_axis,
            length,
            height,
            thickness,
            hole_diameter,
        } => {
            let x = direction((*x_axis).into())?;
            let y = direction((*y_axis).into())?;
            run(Plate {
                origin: (*origin).into(),
                x,
                y,
                normal: x.cross(y),
                length: *length,
                height: *height,
                thickness: *thickness,
                holes: &[PlateHole {
                    x_mm: 0.0,
                    y_mm: 0.0,
                    diameter_mm: *hole_diameter,
                }],
            })
        }
        Shape::MountingPlate {
            origin_mm,
            x_axis,
            y_axis,
            normal_axis,
            length_mm,
            height_mm,
            thickness_mm,
            holes,
        } => run(Plate {
            origin: (*origin_mm).into(),
            x: direction((*x_axis).into())?,
            y: direction((*y_axis).into())?,
            normal: direction((*normal_axis).into())?,
            length: *length_mm,
            height: *height_mm,
            thickness: *thickness_mm,
            holes,
        }),
        _ => unreachable!("checked plate kind"),
    }
}

pub(super) fn prism(
    origin: Vector,
    [x, y, z]: [Vector; 3],
    outline: &[Point2],
    height: f64,
) -> Result<Solid> {
    let (x, y) = (direction(x.into())?, direction(y.into())?);
    let points = outline
        .iter()
        .map(|&[u, v]| DVec3::from(origin) + x * u + y * v)
        .collect::<Vec<_>>();
    let edges = Edge::polygon(&points).map_err(kernel_error("make prism outline"))?;
    Solid::extrude(&edges, direction(z.into())? * height).map_err(kernel_error("extrude prism"))
}

/// Independent estimate from the faceted stock at the actual tool station.
pub(super) fn hole_estimate(base: &Shape, hole: &WallHole) -> Result<f64> {
    let (wall, _) = hole
        .wall_span(base)
        .map_err(|error| format!("hole {}: {error}", hole.id))?;
    Ok(hole.area() * wall)
}

/// The tool for one wall hole, from above the surface to its depth.
pub(super) fn hole_tool(hole: &WallHole) -> Result<Solid> {
    let axis = direction(hole.axis.into())?;
    let long = DVec3::from(hole.long_axis);
    let long = direction(long - axis * long.dot(axis))?;
    let across = axis.cross(long);
    let lead = 1.0 + hole.length_mm.max(hole.width_mm);
    let top = DVec3::from(hole.center_mm) + axis * lead;
    let (a, b) = (hole.length_mm / 2.0, hole.width_mm / 2.0);
    let r = hole.end_radius_mm.clamp(0.0, a.min(b));
    if a.min(b) <= 0.0 || hole.depth_mm <= 0.0 {
        return Err(format!("{}: invalid hole size or depth", hole.id));
    }
    let at = |[x, y]: Point2| top + long * x + across * y;
    let edges = if (a - b).abs() < 1e-9 && (r - a).abs() < 1e-9 {
        vec![Edge::circle(r, axis).map(|c| c.translate(top))]
    } else {
        let corners = [
            (a - r, b - r),
            (r - a, b - r),
            (r - a, r - b),
            (a - r, r - b),
        ];
        let mut edges = Vec::new();
        for (k, &(cx, cy)) in corners.iter().enumerate() {
            let point = |t: f64| {
                let t = std::f64::consts::FRAC_PI_2 * (k as f64 + t);
                at([cx + r * t.cos(), cy + r * t.sin()])
            };
            if r > 1e-9 {
                edges.push(Edge::arc_3pts(point(0.0), point(0.5), point(1.0)));
            }
            let (nx, ny) = corners[(k + 1) % 4];
            let t = std::f64::consts::FRAC_PI_2 * (k as f64 + 1.0);
            let next = at([nx + r * t.cos(), ny + r * t.sin()]);
            if point(1.0).distance(next) > 1e-9 {
                edges.push(Edge::line(point(1.0), next));
            }
        }
        edges
    }
    .into_iter()
    .collect::<std::result::Result<Vec<_>, _>>()
    .map_err(kernel_error("make hole profile"))?;
    Solid::extrude(&edges, -axis * (lead + hole.depth_mm))
        .map_err(kernel_error("extrude hole tool"))
}

/// Cut each hole and check it removed about the wall it crosses: a tool
/// that misses the wall, or cuts the far one, is refused by name.
fn drilled(base: &Shape, holes: &[WallHole]) -> Result<Solid> {
    let mut solid = build(base)?;
    for hole in holes {
        let expected = hole_estimate(base, hole)?;
        let tool = hole_tool(hole)?;
        // Subtracting two whole-body integrals on trimmed spline surfaces
        // loses the volume of small holes. Measure the one plug directly.
        let removed = (&solid * &tool)
            .build()
            .map_err(|error| format!("hole {}: expected one wall crossing: {error:?}", hole.id))?
            .volume();
        if !(0.6 * expected..=1.6 * expected).contains(&removed) {
            return Err(format!(
                "hole {} removed {removed:.3} mm³ of wall, expected about {expected:.3} mm³",
                hole.id
            ));
        }
        solid = cut(&solid, &tool)?;
    }
    Ok(solid)
}

pub(super) fn build(shape: &Shape) -> Result<Solid> {
    match shape {
        Shape::Revolution {
            start,
            end,
            axis,
            profile,
        } => revolve_profile((*start).into(), revolve_axis(*start, *end, *axis)?, profile),
        Shape::BbShell {
            width,
            diameter,
            bore,
        } => revolve_profile(
            DVec3::new(0.0, -width / 2.0, 0.0),
            DVec3::Y,
            &[
                [0.0, diameter / 2.0],
                [*width, diameter / 2.0],
                [*width, bore / 2.0],
                [0.0, bore / 2.0],
            ],
        ),
        Shape::FittedTube {
            start,
            end,
            profile,
            cuts,
            ..
        } => fitted_tube(*start, *end, profile, cuts),
        Shape::BentTube {
            samples,
            radius,
            diameter,
            wall,
        } => {
            let section = EllipticSection::new(diameter / 2.0, diameter / 2.0, *wall)?;
            Bend::new(samples, *radius, section.a)?.solid(section)
        }
        Shape::CustomFillet { segments, .. } => custom_fillet(segments),
        Shape::OvalLoft { stations, .. } => oval_loft(stations),
        Shape::SectionLoft {
            sections, pieces, ..
        } => section_loft(sections, pieces),
        Shape::DropoutPlate { .. } | Shape::MountingPlate { .. } => {
            with_plate(shape, |plate| plate.solid())
        }
        Shape::OpenBucket {
            min_mm,
            max_mm,
            wall_mm,
        } => {
            let (lo, hi) = (DVec3::from(*min_mm), DVec3::from(*max_mm));
            let outer = cube(lo, hi)?;
            let cavity = cube(
                lo + DVec3::splat(*wall_mm),
                DVec3::new(hi.x - wall_mm, hi.y - wall_mm, hi.z + 1.0),
            )?;
            cut(&outer, &cavity)
        }
        Shape::Prism {
            origin_mm,
            x_axis,
            y_axis,
            z_axis,
            outline_mm,
            height_mm,
        } => prism(
            *origin_mm,
            [*x_axis, *y_axis, *z_axis],
            outline_mm,
            *height_mm,
        ),
        Shape::Drilled { base, holes } => drilled(base, holes),
        Shape::Trunnion {
            center_mm,
            axis,
            x_axis,
            height_mm,
            radius_mm: r,
            square,
            origin_mm,
            tangent,
            tube_radius_mm,
            axis_u,
            oval,
            polygon,
            ..
        } => {
            let z = direction((*axis).into())?;
            let x = direction((*x_axis).into())?;
            let y = z.cross(x);
            let base = DVec3::from(*center_mm);
            let start = base - z * r;
            let h = height_mm + r;
            let block = |lo: f64, hi: f64| {
                prism(
                    start.into(),
                    [x.into(), y.into(), z.into()],
                    &[[-2. * r, lo], [2. * r, lo], [2. * r, hi], [-2. * r, hi]],
                    h,
                )
            };
            let mut blank = if *square {
                prism(
                    start.into(),
                    [x.into(), y.into(), z.into()],
                    &[[-r, -r], [*r, -r], [*r, *r], [-r, *r]],
                    h,
                )?
            } else {
                let stock = cylinder(*r, z * h)?.translate(start);
                let top = cut(&stock, &block(0.8 * r, 2. * r)?)?;
                cut(&top, &block(-2. * r, -0.8 * r)?)?
            };
            let bore = cylinder(2.5, z * (h + 2.))?.translate(start - z);
            blank = cut(&blank, &bore)?;
            let t = direction((*tangent).into())?;
            let u = axis_u.map(DVec3::from).unwrap_or_else(|| radial_seed(t));
            let v = t.cross(u);
            let origin = DVec3::from(*origin_mm) - t * 40.;
            let tool = if let Some([a, b]) = oval {
                Solid::extrude(&[ellipse(origin, u, v, *a, *b)?], t * 80.)
                    .map_err(kernel_error("extrude oval saddle"))?
            } else if !polygon.is_empty() {
                prism(origin.into(), [u.into(), v.into(), t.into()], polygon, 80.)?
            } else {
                cylinder(*tube_radius_mm, t * 80.)?.translate(origin)
            };
            cut(&blank, &tool)
        }
        Shape::JointFillet { sections, .. } => joint_fillet(sections),
        Shape::SolidLoft { sections } => {
            let rings = sections
                .iter()
                .map(|s| {
                    Ok(vec![ellipse(
                        s.origin_mm.into(),
                        s.axis_u.into(),
                        s.axis_v.into(),
                        s.a,
                        s.b,
                    )?])
                })
                .collect::<Result<Vec<_>>>()?;
            Solid::loft(&rings, true).map_err(kernel_error("loft saddle sections"))
        }
        Shape::SweptRevolution {
            start_mm,
            axis,
            radial,
            profile,
            sweep_deg,
        } => {
            let (origin, axis, radial) = (
                DVec3::from(*start_mm),
                direction((*axis).into())?,
                direction((*radial).into())?,
            );
            let points = profile
                .iter()
                .map(|&[s, r]| origin + axis * s + radial * r)
                .collect::<Vec<_>>();
            let edges = Edge::polygon(&points).map_err(kernel_error("make meridian polygon"))?;
            Solid::revolve(&edges, origin, axis, sweep_deg.to_radians())
                .map_err(kernel_error("revolve fender shell"))
        }
        Shape::Bored { base, bores, .. } => bores.iter().try_fold(build(base)?, |solid, bore| {
            let axis = direction(bore.axis.into())? * bore.height_mm;
            cut(
                &solid,
                &cylinder(bore.diameter_mm / 2.0, axis)?.translate(bore.base_mm.into()),
            )
        }),
    }
}

/// The fillet ring: one B-spline face, periodic round the joint and round
/// each section, closed on itself. The face's own normal must point out of
/// the ring: a solid the kernel turns over reopens inside out from STEP.
fn joint_fillet(sections: &[Vec<Vector>]) -> Result<Solid> {
    let size = sections.first().map_or(0, Vec::len);
    if sections.iter().any(|s| s.len() != size) {
        return Err("joint fillet sections differ in size".into());
    }
    // `ring_volume` is positive when the face's normal points out.
    let point = |i: usize, j: usize| DVec3::from(sections[i % sections.len()][j % size]);
    let reverse = crate::ring_volume(sections) < 0.0;
    Solid::bspline(sections.len(), size, true, true, |i, j| {
        point(i, if reverse { size - 1 - j } else { j })
    })
    .map_err(kernel_error("build joint fillet"))
}
