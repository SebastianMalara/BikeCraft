//! Kernel-independent BikeCraft body plans.
//!
//! The serde representation follows Python's `make_freecad_plan` v1. A body
//! may also carry an optional paint colour. World points use x forward, y to
//! the left, and z up in the frame or ground space selected by the
//! producer. Lengths are in millimetres and vectors used as axes are unit length.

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
