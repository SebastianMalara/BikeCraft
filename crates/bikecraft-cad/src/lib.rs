//! Kernel-independent BikeCraft body plans.
//!
//! The serde representation follows Python's `make_freecad_plan` v1. A body
//! may also carry an optional paint colour. World points use x forward, y to
//! the left, and z up in the frame or ground space selected by the
//! producer. Lengths are in millimetres and vectors used as axes are unit length.

pub mod cutter;
mod loft;
pub mod mesh;
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub mod step;
pub use loft::{section_envelope, section_loft};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A world point or direction, in x, y, z order.
pub type Vector = [f64; 3];
/// A profile point in local coordinates.
pub type Point2 = [f64; 2];
/// Opposite corners of the reference envelope, min then max.
pub type Bounds = [Vector; 2];

/// A resolved model with stable body names and an ordered build inventory.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Plan {
    /// Wire format version, currently 1.
    pub version: u32,
    /// Length unit, currently `mm`.
    pub units: String,
    /// Project name, if supplied.
    pub label: Option<String>,
    /// Identifies the nominal model or study included in the plan.
    pub profile: String,
    /// Reference coordinate frames keyed by datum id.
    pub datums: BTreeMap<String, Datum>,
    /// Bodies in build order.
    pub bodies: Vec<Body>,
    /// Frame features excluded from every representation of this plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted: Vec<String>,
    /// Scope of a study profile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limitations: Vec<String>,
    /// Study reports such as the mounting interface or declared graph joints.
    #[serde(flatten)]
    pub study: Map<String, Value>,
}

/// Right-handed reference plane. Its y axis is z cross x.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Datum {
    pub origin_mm: Vector,
    pub x_axis: Vector,
    pub z_axis: Vector,
    /// Reference provenance supplied by the solver, when available.
    #[serde(flatten)]
    pub evidence: Map<String, Value>,
}

/// Named material body. Paint is resolved from the document as a hex sRGB colour.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Body {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(flatten)]
    pub shape: Shape,
}

impl Body {
    pub fn new(name: impl Into<String>, shape: Shape) -> Self {
        Self {
            name: name.into(),
            color: None,
            shape,
        }
    }
}

/// Geometry and any cuts necessary to build a single body.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    /// Revolve a closed meridian polygon. Each point is `[axial distance, radius]`
    /// relative to start. An endpoint or an explicit axis supplies direction.
    Revolution {
        start: Vector,
        #[serde(skip_serializing_if = "Option::is_none")]
        end: Option<Vector>,
        #[serde(skip_serializing_if = "Option::is_none")]
        axis: Option<Vector>,
        profile: Vec<Point2>,
    },
    /// A hollow round tube swept on the circular arc through the ordered samples.
    BentTube {
        samples: Vec<Vector>,
        radius: f64,
        diameter: f64,
        wall: f64,
    },
    /// A tube swept along tangent lines and circular bends with constant section.
    CustomFillet {
        /// Ellipse major axis, null for a circular section.
        major: Option<MajorAxis>,
        segments: Vec<SweepSegment>,
        volume_mm3: f64,
    },
    /// Straight ruled elliptical loft with section planes at the material knots.
    OvalLoft {
        major: MajorAxis,
        stations: Vec<Station>,
        volume_mm3: f64,
        bbox_mm: Bounds,
    },
    /// Piecewise loft of outer and inner outlines. See [LoftMode].
    SectionLoft {
        sections: Vec<LoftPlane>,
        pieces: Vec<LoftPiece>,
        volume_mm3: f64,
        bbox_mm: Bounds,
        volume_tolerance: f64,
        bbox_tolerance_mm: f64,
    },
    /// Revolved round stock with a finite mating-envelope subtraction at each end.
    FittedTube {
        start: Vector,
        end: Vector,
        profile: Vec<Point2>,
        cuts: Vec<EndCut>,
        volume_mm3: f64,
        bbox_mm: Bounds,
    },
    /// Annular shell centred on the world origin, along the y axis.
    BbShell {
        width: f64,
        diameter: f64,
        bore: f64,
    },
    /// Rectangular plate centred about a through-hole, extruded from its reference face.
    DropoutPlate {
        origin: Vector,
        x_axis: Vector,
        y_axis: Vector,
        length: f64,
        height: f64,
        thickness: f64,
        hole_diameter: f64,
    },
    /// Centred rectangular plate with through-holes at local plane coordinates.
    MountingPlate {
        origin_mm: Vector,
        x_axis: Vector,
        y_axis: Vector,
        normal_axis: Vector,
        length_mm: f64,
        height_mm: f64,
        thickness_mm: f64,
        holes: Vec<PlateHole>,
    },
    /// Axis-aligned box with its inside subtracted, leaving the top (+z) open.
    OpenBucket {
        min_mm: Vector,
        max_mm: Vector,
        wall_mm: f64,
    },
    /// A simple closed outline in the local (x, y) plane at `origin_mm`,
    /// extruded `height_mm` along `z_axis`.
    Prism {
        origin_mm: Vector,
        x_axis: Vector,
        y_axis: Vector,
        z_axis: Vector,
        outline_mm: Vec<Point2>,
        height_mm: f64,
    },
    /// Holes and slots cut through one wall of a tube or shell.
    Drilled {
        base: Box<Shape>,
        holes: Vec<WallHole>,
    },
    /// One hollow braze-on. The preview uses the projected outer and bore
    /// contours. STEP cuts the nominal M5 bore and the local tube seat.
    Trunnion {
        saddle_sections: Vec<Vec<Vector>>,
        center_mm: Vector,
        axis: Vector,
        x_axis: Vector,
        height_mm: f64,
        radius_mm: f64,
        square: bool,
        origin_mm: Vector,
        tangent: Vector,
        tube_radius_mm: f64,
        axis_u: Option<Vector>,
        oval: Option<Point2>,
        polygon: Vec<Point2>,
    },
    /// A joint's nominal fillet or bead (#234): a closed ring through closed
    /// sections of equal size, smooth (periodic B-spline) in STEP and faceted
    /// in the preview. The STEP body matches the faceted ring's volume.
    /// Native builds only: the web leaves fillets out (decision Q170).
    #[cfg(not(target_family = "wasm"))]
    JointFillet { sections: Vec<Vec<Vector>> },
    /// A base body with round tools subtracted, as Python cuts a rear
    /// bridge's brake hole and nut recess. `removed_volume_mm3` is the
    /// producer's integral of the material the tools take away; the base
    /// body's bounds are kept. The preview draws the base alone.
    /// Native builds only (the web preview refuses such a bridge).
    #[cfg(not(target_family = "wasm"))]
    Bored {
        base: Box<Shape>,
        bores: Vec<Bore>,
        removed_volume_mm3: f64,
    },
    /// A solid ruled loft through ellipse sections with flat end caps. Python lofts a
    /// saddle smoothly; the saddle's sections are dense enough for the ruled solid to
    /// match it (see `saddle_shell`). Native builds only.
    #[cfg(not(target_family = "wasm"))]
    SolidLoft { sections: Vec<EllipseSection> },
    /// A closed meridian polygon `[axial, radius]` swept `sweep_deg` about the axis
    /// through `start_mm`, from the unit `radial` direction towards `axis x radial`
    /// (right-handed about `axis`). Every radius must be positive: a profile touching
    /// the axis has no clean sweep and is refused by the mesh and the STEP alike.
    /// Python's fender shell.
    #[cfg(not(target_family = "wasm"))]
    SweptRevolution {
        start_mm: Vector,
        axis: Vector,
        radial: Vector,
        profile: Vec<Point2>,
        sweep_deg: f64,
    },
}

/// One ellipse of a [Shape::SolidLoft]: semi-axes `a` along `axis_u` and `b` along
/// `axis_v` about `origin_mm`.
#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EllipseSection {
    pub origin_mm: Vector,
    pub axis_u: Vector,
    pub axis_v: Vector,
    pub a: f64,
    pub b: f64,
}

/// The volume of the ruled solid loft through `sections`, exactly: the ellipses of
/// consecutive sections are joined point to point by straight lines, so between two
/// sections `h` apart along the common normal the semi-axes run linearly and the
/// cross-section area `pi a(t) b(t)` is quadratic in `t`:
/// `pi h ((a0 b0 + a1 b1) / 2 - (a1 - a0)(b1 - b0) / 6)`. An endpoint trapezoid of
/// the areas overstates a taper where both semi-axes change.
///
/// The sections must share their axes (unit, orthogonal; parallel planes, aligned
/// ellipses) and advance
/// strictly in one direction along the normal; anything else has no such formula.
#[cfg(not(target_family = "wasm"))]
pub fn solid_loft_volume(sections: &[EllipseSection]) -> Result<f64, String> {
    let first = sections.first().ok_or("a solid loft needs two or more ellipses")?;
    let dot = |a: Vector, b: Vector| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
    let [u, v] = [first.axis_u, first.axis_v];
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = dot(normal, normal).sqrt();
    if sections.len() < 2 || !length.is_finite() || length <= 1e-9 {
        return Err("a solid loft needs two or more ellipses".into());
    }
    // The semi-axes are lengths along unit, orthogonal axes: the cross-section area is
    // pi a b only then, and the stations are distances only along a unit normal.
    if (dot(u, u) - 1.).abs() > 1e-6 || (dot(v, v) - 1.).abs() > 1e-6 || dot(u, v).abs() > 1e-6 {
        return Err("the ellipse axes of a solid loft must be orthogonal unit vectors".into());
    }
    if sections.iter().any(|s| {
        (0..3).any(|k| (s.axis_u[k] - u[k]).abs() > 1e-6 || (s.axis_v[k] - v[k]).abs() > 1e-6)
    }) {
        return Err("the sections of a solid loft must lie in parallel planes with aligned axes".into());
    }
    let station = |s: &EllipseSection| dot(s.origin_mm, normal) / length;
    let direction = (station(&sections[1]) - station(&sections[0])).signum();
    sections
        .windows(2)
        .map(|pair| {
            let height = (station(&pair[1]) - station(&pair[0])) * direction;
            if !height.is_finite() || height <= 1e-9 {
                return Err("the sections of a solid loft must advance along one direction".to_string());
            }
            let ([a0, b0], [a1, b1]) = ([pair[0].a, pair[0].b], [pair[1].a, pair[1].b]);
            Ok(std::f64::consts::PI
                * height
                * ((a0 * b0 + a1 * b1) / 2. - (a1 - a0) * (b1 - b0) / 6.))
        })
        .sum()
}

/// The bounds of the ellipses themselves, as Python's seating check measures a saddle.
#[cfg(not(target_family = "wasm"))]
pub fn solid_loft_bounds(sections: &[EllipseSection]) -> Bounds {
    let (mut lower, mut upper) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in sections {
        for k in 0..3 {
            let extent = (s.a * s.axis_u[k]).hypot(s.b * s.axis_v[k]);
            lower[k] = lower[k].min(s.origin_mm[k] - extent);
            upper[k] = upper[k].max(s.origin_mm[k] + extent);
        }
    }
    [lower, upper]
}

/// A round cutting tool: `height_mm` long from `base_mm` along the unit `axis`.
#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Bore {
    pub base_mm: Vector,
    pub axis: Vector,
    pub diameter_mm: f64,
    pub height_mm: f64,
}

/// The volume of the faceted ring through closed `sections` of equal size,
/// the last joined to the first: positive when the normal along a section,
/// then on to the next section, points out of the ring.
pub fn ring_volume(sections: &[Vec<Vector>]) -> f64 {
    let size = sections.first().map_or(0, Vec::len);
    let point = |i: usize, j: usize| sections[i % sections.len()][j % size];
    let tetra = |a: Vector, b: Vector, c: Vector| {
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    let mut sum = 0.;
    for i in 0..sections.len() {
        for j in 0..size {
            let (a, b, c, d) = (
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            );
            sum += tetra(a, b, c) + tetra(a, c, d);
        }
    }
    sum / 6.
}

/// The signed area of a closed polygon, positive when counterclockwise.
pub fn signed_area(outline: &[Point2]) -> f64 {
    outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f64>()
        / 2.
}

/// A hole or slot through one wall: a rounded slot `length_mm` × `width_mm`
/// with `end_radius_mm` corners, normal to the outward tool `axis` at the
/// outer surface point, swept inward by `depth_mm` (to about the host's
/// centreline, so the far wall stays whole).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WallHole {
    pub id: String,
    pub center_mm: Vector,
    pub axis: Vector,
    /// Outward surface normal; a tilted tool crosses a longer wall.
    pub normal: Vector,
    /// The slot's long side, normal to `axis`.
    pub long_axis: Vector,
    pub length_mm: f64,
    pub width_mm: f64,
    pub end_radius_mm: f64,
    pub depth_mm: f64,
}

impl WallHole {
    /// The tool profile, counterclockwise about `axis` in (long, across)
    /// millimetres: corner arcs sampled every `step` radians.
    pub fn outline(&self, steps: usize) -> Vec<Point2> {
        let (a, b) = (self.length_mm / 2., self.width_mm / 2.);
        let r = self.end_radius_mm.clamp(0., a.min(b));
        let mut out = Vec::new();
        for (cx, cy, start) in [
            (a - r, b - r, 0.),
            (r - a, b - r, 1.),
            (r - a, r - b, 2.),
            (a - r, r - b, 3.),
        ] {
            for i in 0..=steps {
                let t = std::f64::consts::FRAC_PI_2 * (start + i as f64 / steps as f64);
                out.push([cx + r * t.cos(), cy + r * t.sin()]);
            }
        }
        out.dedup_by(|p, q| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-9);
        if out.len() > 1
            && (out[0][0] - out[out.len() - 1][0]).hypot(out[0][1] - out[out.len() - 1][1]) < 1e-9
        {
            out.pop();
        }
        out
    }

    /// Profile area, exact for the rounded slot.
    pub fn area(&self) -> f64 {
        let r = self
            .end_radius_mm
            .clamp(0., (self.length_mm / 2.).min(self.width_mm / 2.));
        self.length_mm * self.width_mm - (4. - std::f64::consts::PI) * r * r
    }
}

/// Outline basis direction of an ellipse's larger semiaxis.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorAxis {
    U,
    V,
}

/// Starting section and centreline of one exact sweep segment.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SweepSegment {
    #[serde(flatten)]
    pub path: PathSegment,
    pub station: Station,
}

/// A tangent centreline segment, with arclength measured from the tube start.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PathSegment {
    pub start_mm: Vector,
    pub end_mm: Vector,
    pub s0_mm: f64,
    pub s1_mm: f64,
    #[serde(flatten)]
    pub curve: Curve,
}

/// Analytic path between two section planes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Curve {
    Line,
    /// Counterclockwise about the supplied normal, through angle_rad.
    Arc {
        center_mm: Vector,
        normal: Vector,
        radius_mm: f64,
        angle_rad: f64,
    },
}

/// A resolved section at arclength `s_mm`, with optional stock coordinate.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Station {
    pub s_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_s_mm: Option<f64>,
    pub origin_mm: Vector,
    pub tangent: Vector,
    pub axis_u: Vector,
    pub axis_v: Vector,
    pub section: Section,
}

/// Section dimensions and optional outlines or solver evidence. Width is along
/// u, height along v, and sampled outlines are in (u, v) coordinates.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Section {
    pub kind: SectionKind,
    pub width_mm: f64,
    pub height_mm: f64,
    pub wall_mm: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner_radius_mm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outer: Option<Vec<Point2>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<Vec<Point2>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analytic_profile: Option<AeroProfile>,
    /// Solver measurements, including section area and wall bounds, when available.
    #[serde(flatten)]
    pub evidence: Map<String, Value>,
}

/// Cross-section family at a resolved plane.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    Round,
    Circle,
    Oval,
    Rectangular,
    Aero,
    Outline,
    Blend,
}

/// The two closed contours of a teardrop section.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AeroProfile {
    pub outer: AeroContour,
    pub inner: AeroContour,
}

/// Teardrop outline from a circular arc and two lines to the tip.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AeroContour {
    pub center: Point2,
    pub start: Point2,
    pub end: Point2,
    pub tip: Point2,
    pub sweep_deg: f64,
}

/// A pair of closed, counterclockwise contours in the (u, v) plane.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LoftPlane {
    pub s_mm: f64,
    pub origin_mm: Vector,
    pub tangent: Vector,
    pub axis_u: Vector,
    pub axis_v: Vector,
    pub kind: SectionKind,
    pub outer: Vec<OutlineEdge>,
    pub inner: Vec<OutlineEdge>,
}

/// Analytic or interpolated edge in local section coordinates.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OutlineEdge {
    /// Closed ellipse starting on +u, with semiaxes a and b.
    Ellipse {
        a: f64,
        b: f64,
    },
    Line {
        start: Point2,
        end: Point2,
    },
    Arc {
        center: Point2,
        radius: f64,
        start_deg: f64,
        sweep_deg: f64,
    },
    /// Closed spline through these points in order.
    Spline {
        points: Vec<Point2>,
    },
}

/// A contiguous sequence of loft sections, indexed inclusively.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LoftPiece {
    pub first: usize,
    pub last: usize,
    #[serde(flatten)]
    pub mode: LoftMode,
}

/// How to interpolate the contours between the indexed loft planes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum LoftMode {
    Ruled {
        /// When true, use only the end planes. Intermediate shapes are linear blends.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        linear: bool,
    },
    Revolve {
        center_mm: Vector,
        normal: Vector,
        angle_rad: f64,
    },
    Smooth,
}

/// Finite solid cutter along the mating tube axis. Its outside diameter may
/// vary along the axis. The remaining fields describe solver provenance.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EndCut {
    pub start_mm: Vector,
    pub end_mm: Vector,
    pub outside_diameters_mm: [f64; 2],
    #[serde(flatten)]
    pub evidence: Map<String, Value>,
}

/// Circular through-hole in a mounting plate, in the local (x, y) plane.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct PlateHole {
    pub x_mm: f64,
    pub y_mm: f64,
    pub diameter_mm: f64,
}
