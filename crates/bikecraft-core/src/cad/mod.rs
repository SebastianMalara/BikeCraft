//! Resolve a saved project to a typed, kernel-independent CAD plan.
//!
//! The `project.cad_plan` core operation accepts a `document` and optional
//! `space` (`"ground"` by default, or `"frame"`). Its result is the plan itself.
//! Native and WASM hosts can send the same request envelope. Rust callers can
//! call [plan] directly to pass typed bodies to a geometry backend.
//! `project.cad_mesh` accepts the same payload and returns a [PreviewMesh].
//! Rust viewers can call [preview_mesh] for typed vertex and index buffers.

mod features;
#[cfg(not(target_family = "wasm"))]
mod fillets;
#[cfg(not(target_family = "wasm"))]
mod python_build;
pub(crate) mod rear;
#[cfg(not(target_family = "wasm"))]
mod sections;
mod studies;

use crate::{
    appearance, dispatch, documents,
    geometry::{norm, sub},
    interfaces::vector,
    CoreError, CoreResult, Resources,
};
pub use bikecraft_cad::mesh::{write_obj, BodyMesh, PreviewMesh};
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub use bikecraft_cad::step::{BodyValidation, Measurement, StepExport, ValidationReport};
use bikecraft_cad::{
    section_envelope, section_loft, Curve, Datum, MajorAxis, PathSegment, SectionKind, Station,
    SweepSegment, Vector,
};
pub use bikecraft_cad::{Body, Plan, Shape};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

pub const ATTACHED_ERROR: &str = "CAD planning supports frame, wheel, front-end and frame feature geometry. Remove other attached geometry in a study copy.";

const FRAME_SCOPE: &str =
    "CAD planning requires tubular chainstays without sleeves. Custom profiles require distinct stations and a separated planar sweep; sections the exact sweeps cannot describe are lofted through their resolved planes.";

/// Assembly sections that have attached geometry in an assembly document. The plan
/// builds those in [MODELLED_SECTIONS]; [plan] refuses a document that populates
/// any other, and [preview_scope] and [plan_partial] leave it out and name it.
/// Accessory mounts and cable fittings are frame features (#231): the plan
/// models them and lists what it can only mark.
pub const ATTACHED_SECTIONS: [&str; 7] = [
    "seating",
    "drivetrain",
    "brakes",
    "fenders",
    "pump",
    "rack",
    "cargo",
];

/// The [ATTACHED_SECTIONS] whose bodies the plan builds (see `sections.rs`).
/// One lane per family adds its name here and its bodies there. The web build
/// keeps its startup module small and models none: its preview leaves them out.
#[cfg(not(target_family = "wasm"))]
pub const MODELLED_SECTIONS: &[&str] = &["seating", "drivetrain", "brakes", "fenders", "pump", "rack", "cargo"];
#[cfg(target_family = "wasm")]
pub const MODELLED_SECTIONS: &[&str] = &[];

#[cfg(not(target_family = "wasm"))]
thread_local! {
    static MODELLED_FOR_TESTS: std::cell::Cell<Option<&'static [&'static str]>> =
        const { std::cell::Cell::new(None) };
}

/// Run `f` as if the plan modelled only `sections` on this thread. Every native
/// build models all of [ATTACHED_SECTIONS], so this is the only way to exercise what
/// the web build does with the sections it leaves out.
#[doc(hidden)]
#[cfg(not(target_family = "wasm"))]
pub fn with_modelled_sections<R>(sections: &'static [&'static str], f: impl FnOnce() -> R) -> R {
    struct Restore(Option<&'static [&'static str]>);
    impl Drop for Restore {
        fn drop(&mut self) {
            MODELLED_FOR_TESTS.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(MODELLED_FOR_TESTS.with(|cell| cell.replace(Some(sections))));
    f()
}

/// The sections the plan builds on this thread.
fn modelled() -> &'static [&'static str] {
    #[cfg(not(target_family = "wasm"))]
    if let Some(sections) = MODELLED_FOR_TESTS.with(|cell| cell.get()) {
        return sections;
    }
    MODELLED_SECTIONS
}

/// The attached sections the plan does not model.
fn unmodelled() -> impl Iterator<Item = &'static str> {
    ATTACHED_SECTIONS
        .into_iter()
        .filter(|section| !modelled().contains(section))
}

/// Placement of a regular frame or assembly. Saved study profiles use their
/// solver's nominal frame coordinates.
#[derive(Clone, Copy, Debug, Default)]
pub enum Space {
    Frame,
    #[default]
    Ground,
}

impl Space {
    fn name(self) -> &'static str {
        match self {
            Self::Frame => "frame",
            Self::Ground => "ground",
        }
    }
}

fn rejected(message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", "/payload/document", message)
}

fn read<T: DeserializeOwned>(value: &Value, field: &str) -> CoreResult<T> {
    T::deserialize(value).map_err(|error| CoreError::geometry(format!("Invalid {field}: {error}")))
}

fn array<'a>(value: &'a Value, field: &str) -> CoreResult<&'a [Value]> {
    value[field]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| CoreError::geometry(format!("Missing {field} array")))
}

fn number(value: &Value, key: &str) -> CoreResult<f64> {
    value[key]
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| CoreError::geometry(format!("Missing finite {key}")))
}

fn text<'a>(value: &'a Value, key: &str) -> CoreResult<&'a str> {
    value[key]
        .as_str()
        .ok_or_else(|| CoreError::geometry(format!("Missing {key}")))
}

fn present(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Array(values) => !values.is_empty(),
        Value::Object(values) => !values.is_empty(),
        _ => true,
    }
}

fn new_plan(label: &Value, profile: &str, datums: &Value, bodies: Vec<Body>) -> CoreResult<Plan> {
    Ok(Plan {
        version: 1,
        units: "mm".into(),
        label: read(label, "plan label")?,
        profile: profile.into(),
        datums: read(datums, "datums")?,
        bodies,
        omitted: Vec::new(),
        limitations: Vec::new(),
        study: Default::default(),
    })
}

fn datum(origin_mm: Vector, x_axis: Vector, z_axis: Vector) -> Datum {
    Datum {
        origin_mm,
        x_axis,
        z_axis,
        evidence: Default::default(),
    }
}

/// Resolve the nominal bodies from Python's `make_freecad_plan` and Studio's
/// legacy yoke study envelope, with optional paint from the frame appearance.
pub fn plan(document: &Value, space: Space, resources: &Resources) -> CoreResult<Plan> {
    plan_with(document, space, false, resources)
}

/// [plan], with `cope_tube_ends` (#265): the top and down tubes' ends cut at
/// their joints with the joint method's cutters, as the workshop's miter
/// templates. The 3D view and the exports share the switch; off by default.
pub fn plan_with(
    document: &Value,
    space: Space,
    cope_tube_ends: bool,
    resources: &Resources,
) -> CoreResult<Plan> {
    let options = Options {
        cope_tube_ends,
        ..Options::default()
    };
    plan_options(document, space, options, resources)
}

/// What a plan or a STEP export does beyond the document's own bodies.
#[derive(Clone, Copy, Default)]
pub struct Options {
    /// Cut the top and down tube ends at their joints (#265).
    pub cope_tube_ends: bool,
    /// Leave out the attached sections the plan does not model and name them in
    /// [Plan::omitted] (#353 U7), instead of refusing the document.
    pub omit_attached_sections: bool,
    /// Describe a frame, assembly or power-unit plan as Python's SolidCraft build
    /// does: its body names (`Head_tube_PROXY`, `wheel_front_tire`) and the study
    /// keys `warnings` and `miter_joints`. The plan's own JSON is unchanged without it.
    pub python_build: bool,
}

/// [plan_with] for an assembly whose populated [ATTACHED_SECTIONS] the plan does not
/// model: they are left out and named in [Plan::omitted] with a limitation, so the
/// frame, wheels and front end are built and nothing is dropped silently (#353 U7).
pub fn plan_partial(
    document: &Value,
    space: Space,
    cope_tube_ends: bool,
    resources: &Resources,
) -> CoreResult<Plan> {
    let options = Options {
        cope_tube_ends,
        omit_attached_sections: true,
        ..Options::default()
    };
    plan_options(document, space, options, resources)
}

/// The plan of `document` under `options`.
pub fn plan_options(
    document: &Value,
    space: Space,
    options: Options,
    resources: &Resources,
) -> CoreResult<Plan> {
    if !options.omit_attached_sections {
        return plan_scoped(document, space, options, resources);
    }
    let (scoped, omitted) = preview_scope(document)?;
    let mut plan = plan_scoped(scoped.as_ref().unwrap_or(document), space, options, resources)?;
    if !omitted.is_empty() {
        plan.limitations.push(format!(
            "Attached sections the CAD plan does not model are left out: {}.",
            omitted.join(", ")
        ));
        plan.omitted.extend(omitted);
    }
    Ok(plan)
}

fn plan_scoped(
    document: &Value,
    space: Space,
    options: Options,
    resources: &Resources,
) -> CoreResult<Plan> {
    if !document.is_object() {
        return Err(rejected("Expected a project document"));
    }
    if present(&document["special_frame"]) {
        return Err(rejected(
            "Use the applied special frame family study CAD exporter",
        ));
    }
    let mut plan = match document["kind"].as_str() {
        Some("tandem") => studies::tandem(document, resources),
        Some("bakfiets") => studies::bakfiets(document, resources),
        Some("beam") => studies::beam(document, resources),
        Some("graph") => studies::graph(document, resources),
        Some("power_unit") => studies::power_unit(document, options.python_build, resources),
        _ if document["geometry"]["topology"]["omit_seat_tube"] == true => {
            studies::seatless(document, resources)
        }
        _ => frame_plan(
            document,
            space,
            options.cope_tube_ends,
            options.python_build,
            resources,
        ),
    }
    .map_err(|mut error| {
        if error.path == "/payload/study" {
            error.path = "/payload/document".into();
        }
        error
    })?;
    let look = document
        .get("appearance")
        .or_else(|| document.pointer("/frame/appearance"))
        .or_else(|| document.pointer("/document/appearance"))
        .or_else(|| document.pointer("/reference_assembly/frame/appearance"));
    if let Some(look) = look {
        let look = appearance::read(look)?;
        apply_paint(&mut plan.bodies, &look);
    }
    Ok(plan)
}

/// Resolve a saved project directly to the typed, upload-ready preview mesh.
///
/// An assembly's attached geometry the plan does not model ([ATTACHED_SECTIONS]
/// less [MODELLED_SECTIONS]: none on native builds, every
/// section on the web) is left out of the preview and named in
/// [PreviewMesh::omitted], so the frame, wheels and front end stay visible.
/// [plan] and the native exports keep refusing such a document.
pub fn preview_mesh(
    document: &Value,
    space: Space,
    resources: &Resources,
) -> CoreResult<PreviewMesh> {
    preview_mesh_with(document, space, false, resources)
}

/// [preview_mesh] with [plan_with]'s `cope_tube_ends`.
pub fn preview_mesh_with(
    document: &Value,
    space: Space,
    cope_tube_ends: bool,
    resources: &Resources,
) -> CoreResult<PreviewMesh> {
    let (scoped, omitted) = preview_scope(document)?;
    let plan = plan_with(
        scoped.as_ref().unwrap_or(document),
        space,
        cope_tube_ends,
        resources,
    )?;
    let mut mesh = bikecraft_cad::mesh::tessellate(&plan).map_err(CoreError::geometry)?;
    mesh.omitted.extend(omitted);
    if let Some(markers) = plan.study.get("features").map(|f| &f["markers"]) {
        mesh.markers = read(markers, "feature markers")?;
    }
    Ok(mesh)
}

/// The preview's copy of an assembly without its populated [ATTACHED_SECTIONS]
/// (`None` when nothing is left out) and the names of the sections it dropped.
/// Their geometry does not move the frame, wheels or front end.
fn preview_scope(document: &Value) -> CoreResult<(Option<Value>, Vec<String>)> {
    if document.get("assembly_version").is_none() || present(&document["special_frame"]) {
        return Ok((None, Vec::new()));
    }
    let normalized = crate::assembly::normalize(document)?;
    let omitted: Vec<String> = unmodelled()
        .filter(|key| present(&normalized[*key]))
        .map(str::to_owned)
        .collect();
    if omitted.is_empty() {
        return Ok((None, omitted));
    }
    let mut scoped = document.clone();
    if let Some(sections) = scoped.as_object_mut() {
        for key in &omitted {
            sections.remove(key);
        }
    }
    Ok((Some(scoped), omitted))
}

/// Resolve the nominal CAD plan and export all its bodies or one named solid.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub fn export_step(
    document: &Value,
    space: Space,
    body_name: Option<&str>,
    resources: &Resources,
) -> CoreResult<StepExport> {
    export_step_with(document, space, body_name, false, resources)
}

/// [export_step] with [plan_with]'s `cope_tube_ends`.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub fn export_step_with(
    document: &Value,
    space: Space,
    body_name: Option<&str>,
    cope_tube_ends: bool,
    resources: &Resources,
) -> CoreResult<StepExport> {
    let options = Options {
        cope_tube_ends,
        ..Options::default()
    };
    export_step_options(document, space, body_name, options, resources)
}

/// [export_step_with] of [plan_partial].
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub fn export_step_partial(
    document: &Value,
    space: Space,
    body_name: Option<&str>,
    cope_tube_ends: bool,
    resources: &Resources,
) -> CoreResult<StepExport> {
    let options = Options {
        cope_tube_ends,
        omit_attached_sections: true,
        ..Options::default()
    };
    export_step_options(document, space, body_name, options, resources)
}

/// The STEP export of [plan_options]; `body_name` is a name of that plan.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub fn export_step_options(
    document: &Value,
    space: Space,
    body_name: Option<&str>,
    options: Options,
    resources: &Resources,
) -> CoreResult<StepExport> {
    export_plan(plan_options(document, space, options, resources)?, body_name)
}

#[cfg(all(feature = "step", not(target_family = "wasm")))]
fn export_plan(plan: Plan, body_name: Option<&str>) -> CoreResult<StepExport> {
    if let Some(name) = body_name {
        if !plan.bodies.iter().any(|body| body.name == name) {
            return Err(CoreError::new(
                "validation_error",
                "/payload/body_name",
                format!("Unknown STEP body {name:?}"),
            ));
        }
    }
    bikecraft_cad::step::export(&plan, body_name)
        .map_err(|error| CoreError::new("step_export_error", "/payload/document", error))
}

fn apply_paint(bodies: &mut [Body], look: &appearance::Appearance) {
    // solidcraft.frame_color_commands runs on frame bodies before wheel,
    // front-end and study extras are appended. CAD plan names differ for
    // the proxy and stayed members.
    for body in bodies {
        let role = match body.name.as_str() {
            "top_tube" => "top_tube",
            "down_tube" => "down_tube",
            "seat_tube" | "seat_tube_CUSTOM" | "Bent_seat_tube_PROXY" => "seat_tube",
            "head_tube" | "Head_tube_PROXY" => "head_tube",
            "bb_shell" | "BB_shell_PROXY" => "bb_shell",
            "seatstay_left" | "seatstay_drive" | "rear_seat_left" | "rear_seat_drive"
            | "Left_seatstay_PROXY" | "Drive_seatstay_PROXY" => "seat_stays",
            "chainstay_left" | "chainstay_drive" | "rear_chain_left" | "rear_chain_drive"
            | "Left_chainstay_PROXY" | "Drive_chainstay_PROXY" => "chain_stays",
            name if name.starts_with("front_end_")
                || name.starts_with("front_wheel_")
                || name.starts_with("rear_wheel_")
                || name.starts_with("wheel_front_")
                || name.starts_with("wheel_rear_")
                || name.starts_with("bakfiets_")
                || name.starts_with("tandem_")
                || name.starts_with("power_unit_")
                || ATTACHED_SECTIONS.iter().any(|section| {
                    name.strip_prefix(section)
                        .is_some_and(|rest| rest.starts_with('_'))
                }) =>
            {
                continue
            }
            _ => "",
        };
        body.color = look.colors.get(role).or(look.base.as_ref()).cloned();
    }
}

fn revolution(name: &str, start: Vector, end: Vector, profile: Vec<[f64; 2]>) -> Body {
    Body::new(
        name,
        Shape::Revolution {
            start,
            end: Some(end),
            axis: None,
            profile,
        },
    )
}

fn round_profile(length: f64, diameter: f64, walls: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let radius = diameter / 2.;
    let mut profile = vec![[0., radius], [length, radius]];
    profile.extend(walls.iter().rev().map(|&[s, wall]| [s, radius - wall]));
    profile
}

fn straight(name: &str, start: Vector, end: Vector, diameter: f64, wall: f64) -> Body {
    let length = norm(sub(end, start));
    revolution(
        name,
        start,
        end,
        round_profile(length, diameter, &[[0., wall], [length, wall]]),
    )
}

/// A seat sleeve: the revolution of its bore profile thickened by its wall, as
/// Python's `compile_frame` builds it. The profile's volume must agree with the
/// sleeve's resolved volume within 0.1 %, Python's `validate_seat_sleeve` limit.
#[cfg(not(target_family = "wasm"))]
fn seat_sleeve(name: &str, sleeve: &Value) -> CoreResult<Body> {
    let bore: Vec<[f64; 2]> = read(&sleeve["bore_profile_mm"], "sleeve bore profile")?;
    let wall = number(sleeve, "wall_mm")?;
    let mut profile: Vec<[f64; 2]> = bore.iter().map(|&[s, r]| [s, r + wall]).collect();
    profile.extend(bore.iter().rev());
    let volume = std::f64::consts::PI / 3.
        * (0..profile.len())
            .map(|i| {
                let ([s0, r0], [s1, r1]) = (profile[i], profile[(i + 1) % profile.len()]);
                (s0 * r1 - s1 * r0) * (r0 + r1)
            })
            .sum::<f64>()
            .abs();
    let declared = number(sleeve, "volume_mm3")?;
    let agrees = (volume - declared).abs() <= 1e-3 * declared;
    if !agrees {
        return Err(CoreError::geometry(format!(
            "The {name} profile volume differs from its resolved volume."
        )));
    }
    Ok(Body::new(
        name,
        Shape::Revolution {
            start: vector(&sleeve["start_mm"])?,
            end: None,
            axis: Some(vector(&sleeve["axis"])?),
            profile,
        },
    ))
}

fn constant_tube(name: &str, path: &Value, diameter: f64, wall: f64) -> CoreResult<Body> {
    if let Some(radius) = path["radius"].as_f64() {
        return Ok(Body::new(
            name,
            Shape::BentTube {
                samples: read(&path["samples"], "bend samples")?,
                radius,
                diameter,
                wall,
            },
        ));
    }
    let points = array(path, "points")?;
    let [first, .., last] = points else {
        return Err(CoreError::geometry("A tube requires two endpoints"));
    };
    Ok(straight(
        name,
        vector(first)?,
        vector(last)?,
        diameter,
        wall,
    ))
}

fn catalog_tube(name: &str, tube: &Value) -> CoreResult<Body> {
    let walls: Vec<[f64; 2]> = read(&tube["profile"], "wall profile")?;
    Ok(revolution(
        name,
        vector(&tube["start"])?,
        vector(&tube["end"])?,
        round_profile(
            number(tube, "length")?,
            number(&tube["stock"], "od")?,
            &walls,
        ),
    ))
}

fn extra_tube(name: &str, tube: &Value) -> CoreResult<Body> {
    Ok(straight(
        name,
        vector(&tube["start"])?,
        vector(&tube["end"])?,
        number(tube, "diameter_mm")?,
        number(tube, "wall_mm")?,
    ))
}

fn head(name: &str, geometry: &Value, start: Vector, end: Vector, length: f64) -> CoreResult<Body> {
    let lower = number(geometry, "head_od")? / 2.;
    let upper = geometry["head_upper_od"].as_f64().unwrap_or(lower * 2.) / 2.;
    let bore = number(geometry, "head_id")? / 2.;
    Ok(revolution(
        name,
        start,
        end,
        vec![[0., lower], [length, upper], [length, bore], [0., bore]],
    ))
}

fn bb(name: &str, geometry: &Value, wall: f64) -> CoreResult<Body> {
    let diameter = number(geometry, "bb_od")?;
    Ok(Body::new(
        name,
        Shape::BbShell {
            width: number(geometry, "bb_width")?,
            diameter,
            bore: geometry["bb_bore"].as_f64().unwrap_or(diameter - 2. * wall),
        },
    ))
}

fn oval_major(stations: &[Station], separation: f64) -> Option<MajorAxis> {
    if stations
        .iter()
        .all(|s| s.section.width_mm - s.section.height_mm > separation)
    {
        Some(MajorAxis::U)
    } else if stations
        .iter()
        .all(|s| s.section.height_mm - s.section.width_mm > separation)
    {
        Some(MajorAxis::V)
    } else {
        None
    }
}

fn alternating(segments: &[PathSegment]) -> bool {
    segments.len() % 2 == 1
        && segments
            .iter()
            .enumerate()
            .all(|(i, s)| matches!(s.curve, Curve::Line) == (i % 2 == 0))
}

fn custom_tube(name: &str, tube: &Value, stock: &Value) -> CoreResult<Body> {
    let path = &tube["path"];
    let trim = number(tube, "trim_start_mm")?;
    let length = number(path, "length_mm")?;
    let interior = if present(&stock["centreline_stations"]) {
        array(stock, "centreline_stations")?
            .iter()
            .map(|s| Ok(number(s, "at")? * length))
            .collect::<CoreResult<Vec<_>>>()?
    } else {
        let stock_length = number(stock, "stock_length_mm")?;
        array(stock, "stations")?
            .iter()
            .map(|s| {
                let at = number(s, "s_mm")?;
                Ok(if stock["reverse"] == true {
                    stock_length - at
                } else {
                    at
                })
            })
            .collect::<CoreResult<Vec<_>>>()?
    }
    .iter()
    .filter(|&&s| trim < s && s < trim + length)
    .count();
    let stations: Vec<Station> = read(&tube["stations"], "material stations")?;
    if tube["continuous_envelope"]["status"] != "separated" || stations.len() != 2 + interior {
        return Err(rejected(FRAME_SCOPE));
    }

    let segments: Vec<PathSegment> = read(&path["segments"], "tube path")?;
    let volume_mm3 = number(tube, "volume_mm3")?;
    let kind = stations[0].section.kind;
    if let [segment] = segments.as_slice() {
        if matches!(segment.curve, Curve::Line) && kind == SectionKind::Round {
            let outer = stations.iter().map(|s| [s.s_mm, s.section.width_mm / 2.]);
            let inner = stations
                .iter()
                .rev()
                .map(|s| [s.s_mm, s.section.width_mm / 2. - s.section.wall_mm]);
            return Ok(revolution(
                name,
                segment.start_mm,
                segment.end_mm,
                outer.chain(inner).collect(),
            ));
        }
    }

    let samples: Vec<Station> = read(&tube["sections"], "resolved tube sections")?;
    if let [segment] = segments.as_slice() {
        if matches!(segment.curve, Curve::Line) && kind == SectionKind::Oval {
            if let Some(major) = oval_major(&stations, 0.) {
                return Ok(Body::new(
                    name,
                    Shape::OvalLoft {
                        major,
                        stations,
                        volume_mm3,
                        bbox_mm: section_envelope(&samples),
                    },
                ));
            }
        }
    } else if alternating(&segments) && !tube["minimum_section_wall_exact_mm"].is_null() {
        let major = oval_major(&stations[..1], 1e-6);
        if (kind == SectionKind::Round
            && stations[0].section.width_mm == stations[0].section.height_mm)
            || (kind == SectionKind::Oval && major.is_some())
        {
            let segments = segments
                .into_iter()
                .map(|path| {
                    let station = samples
                        .iter()
                        .rfind(|sample| sample.s_mm == path.s0_mm)
                        .ok_or_else(|| rejected(FRAME_SCOPE))?
                        .clone();
                    Ok(SweepSegment { path, station })
                })
                .collect::<CoreResult<Vec<_>>>()?;
            return Ok(Body::new(
                name,
                Shape::CustomFillet {
                    major,
                    segments,
                    volume_mm3,
                },
            ));
        }
    }
    section_loft(
        name,
        &samples,
        stations.iter().map(|s| s.s_mm),
        &segments,
        volume_mm3,
        section_envelope(&samples),
    )
    .map_err(|error| rejected(format!("{name}: {error}")))
}

/// Use the same joint method and finite cutters as the 1:1 wraps. The frame
/// has already been solved in the requested space, including ground pitch.
/// Returns which of the two `joints` were cut.
fn fitted_ends(
    body: &mut Body,
    spec: &crate::models::FrameSpec,
    resolved: &Value,
    tube: &Value,
    joints: [&str; 2],
    limitations: &mut Vec<String>,
) -> CoreResult<[bool; 2]> {
    let Shape::Revolution {
        start,
        end: Some(end),
        profile,
        ..
    } = &mut body.shape
    else {
        limitations.push(format!(
            "{}: ends not coped (wall holes or a custom section).",
            body.name
        ));
        return Ok([false; 2]);
    };
    let mut cuts = Vec::new();
    let mut done = [false; 2];
    let mut volume_mm3 = number(tube, "volume_mm3")?;
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for (index, joint) in joints.into_iter().enumerate() {
        let study = crate::miters::study_resolved(
            spec,
            resolved,
            joint,
            None,
            true,
            Default::default(),
            false,
        );
        let report = match study {
            Err(error) if !joint.starts_with("extra:") && error.code == "geometry_error" => {
                limitations.push(format!(
                    "{}: ends not coped ({}).",
                    body.name, error.message
                ));
                return Ok([false; 2]);
            }
            result => result?,
        };
        let overlap = &report["solid_overlap"];
        let [lo, hi]: [Vector; 2] = read(&overlap["end_bounds_mm"], "end bounds")?;
        for i in 0..3 {
            bounds[0][i] = bounds[0][i].min(lo[i]);
            bounds[1][i] = bounds[1][i].max(hi[i]);
        }
        if report["status"] == "incomplete" {
            // Extra members require both fits. A main tube may have one
            // printable wrap (e.g. Albarda's top_head) and one plain end.
            if joint.starts_with("extra:") {
                return Err(rejected(format!("{joint}: incomplete end cut")));
            }
            limitations.push(format!(
                "{joint}: no complete miter template, end left plain."
            ));
            continue;
        }
        let removed = number(overlap, "volume_mm3")?;
        if removed <= 0. || number(overlap, "refinement_delta_mm3")? > 0.2_f64.max(removed * 0.001)
        {
            return Err(rejected(format!("{joint}: unresolved cut volume")));
        }
        for cutter in array(&report["cut_profile"], "cutters")? {
            cuts.push(read(cutter, "end cut")?);
        }
        volume_mm3 -= removed;
        done[index] = true;
    }
    if !cuts.is_empty() {
        body.shape = Shape::FittedTube {
            start: *start,
            end: *end,
            profile: std::mem::take(profile),
            cuts,
            volume_mm3,
            bbox_mm: bounds,
        };
    }
    Ok(done)
}

/// Reasons for a CAD refusal that the editor can explain and link to a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCause {
    RearTriangle,
    /// Only the web preview refuses a drilled bridge now.
    DrilledBridge,
    TubeProfile,
}

/// Only classify the failed operation. Sleeves and sliding dropouts are
/// omissions in a partial model, never reasons to reject a tube profile.
pub fn scope_cause(message: &str) -> Option<ScopeCause> {
    match message {
        FRAME_SCOPE => Some(ScopeCause::TubeProfile),
        rear::PLATE_SCOPE => Some(ScopeCause::RearTriangle),
        #[cfg(target_family = "wasm")]
        rear::BRIDGE_SCOPE => Some(ScopeCause::DrilledBridge),
        _ => None,
    }
}

#[cfg_attr(target_family = "wasm", allow(unused_variables))]
fn frame_plan(
    document: &Value,
    space: Space,
    cope: bool,
    python_build: bool,
    resources: &Resources,
) -> CoreResult<Plan> {
    let assembly = document.get("assembly_version").is_some();
    let normalized = if assembly {
        crate::assembly::normalize(document)?
    } else {
        documents::load_document(document)?
    };
    let frame = if assembly {
        &normalized["frame"]
    } else {
        &normalized
    };
    if present(&frame["geometry"]["front_cargo"]) {
        return Err(rejected(
            "Front cargo CAD requires modeled steering linkage pivots",
        ));
    }
    if assembly && unmodelled().any(|key| present(&normalized[key])) {
        return Err(rejected(ATTACHED_ERROR));
    }
    let geometry = if assembly {
        crate::assembly::effective_geometry(&normalized)?
    } else {
        frame["geometry"].clone()
    };
    let legacy_yoke =
        geometry["chainstay_layout"] == "legacy_yoke" && !present(&geometry["rear_triangle"]);
    let solved = if assembly {
        dispatch(
            "assembly.solve",
            &json!({"document":normalized,"space":space.name()}),
            resources,
        )?
    } else {
        dispatch(
            "frame.solve",
            &json!({"document":frame,"space":space.name()}),
            resources,
        )?
    };
    let resolved = if assembly {
        &solved["geometry"]
    } else {
        &solved
    };
    let mut frame = frame.clone();
    frame["geometry"] = geometry.clone();
    let interfaces = dispatch(
        "frame.interfaces",
        &json!({"document":frame,"space":space.name()}),
        resources,
    )?;
    let points = &resolved["points"];
    let proxies = &resolved["study_proxies"];
    let custom = &resolved["tubing"];
    let mut bodies = Vec::new();
    for (name, tube) in resolved["tubes"].as_object().into_iter().flatten() {
        if custom.get(name).is_none() {
            bodies.push(catalog_tube(name, tube)?);
        }
    }
    for (name, tube) in custom.as_object().into_iter().flatten() {
        bodies.push(custom_tube(name, tube, &geometry["tube_overrides"][name])?);
    }
    let mut limitations = Vec::new();
    // The joints actually cut, for Python's `miter_joints`: the tube-end selection,
    // then the fitted extra tubes' ends. Python refuses a selection it cannot cut
    // completely; a joint left plain here is not listed.
    #[cfg(not(target_family = "wasm"))]
    let mut selected: Vec<String> = Vec::new();
    #[cfg(not(target_family = "wasm"))]
    let mut fitted: Vec<String> = Vec::new();
    for tube in resolved["extra_tubes"].as_array().into_iter().flatten() {
        let name = format!("extra_{}", text(tube, "id")?);
        let mut body = extra_tube(&name, tube)?;
        if present(&tube["material"]) {
            let id = text(tube, "id")?;
            let joints = ["start", "end"].map(|end| format!("extra:{id}:{end}"));
            let spec = crate::models::frame_spec(&geometry)?;
            let _cut = fitted_ends(
                &mut body,
                &spec,
                resolved,
                tube,
                joints.each_ref().map(String::as_str),
                &mut limitations,
            )?;
            #[cfg(not(target_family = "wasm"))]
            fitted.extend(joints.into_iter().zip(_cut).filter(|(_, cut)| *cut).map(|(joint, _)| joint));
        }
        bodies.push(body);
    }
    bodies.push(head(
        "head_tube",
        &geometry,
        vector(&points["head_bottom"])?,
        vector(&points["head_top"])?,
        number(&geometry, "head_length")?,
    )?);
    bodies.push(bb(
        "bb_shell",
        &geometry,
        number(proxies, "bb_default_wall")?,
    )?);
    #[cfg(not(target_family = "wasm"))]
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if present(&resolved[key]) {
            bodies.push(seat_sleeve(key, &resolved[key])?);
        }
    }
    if custom.get("seat_tube").is_none() {
        bodies.push(constant_tube(
            "seat_tube",
            &resolved["seat_curve"],
            number(&geometry, "seat_od")?,
            number(&geometry, "seat_wall")?,
        )?);
    }
    let mut omitted = Vec::new();
    if present(&resolved["rear_triangle"]) {
        // Explicit stays supersede the layout proxies, including the legacy yoke.
        bodies.extend(rear::bodies(
            &resolved["rear_triangle"],
            Some(&mut omitted),
        )?);
    } else {
        for (side, path) in resolved["chainstay_paths"]
            .as_object()
            .into_iter()
            .flatten()
        {
            let role = side.to_ascii_lowercase();
            let chain = &proxies["chainstay"];
            let seat = &proxies["seatstays"][side];
            let chain_name = format!("chainstay_{role}");
            let diameter = number(chain, "od")?;
            let wall = number(chain, "wall")?;
            if legacy_yoke && side == "Drive" {
                // Studio's _compile_frame uses the first leg as a solid
                // clearance cylinder and starts the hollow stay at its end.
                let [start, junction, end]: [Vector; 3] =
                    read(&path["points"], "legacy drive chainstay points")?;
                let length = norm(sub(junction, start));
                let radius = number(&proxies["legacy_yoke"], "diameter")? / 2.;
                bodies.push(revolution(
                    "Drive_yoke_ENVELOPE_ONLY",
                    start,
                    junction,
                    vec![[0., 0.], [0., radius], [length, radius], [length, 0.]],
                ));
                bodies.push(straight(&chain_name, junction, end, diameter, wall));
            } else {
                bodies.push(constant_tube(&chain_name, path, diameter, wall)?);
            }
            bodies.push(straight(
                &format!("seatstay_{role}"),
                vector(&seat["start"])?,
                vector(&seat["end"])?,
                number(seat, "od")?,
                number(seat, "wall")?,
            ));
        }
    }

    let features = if (assembly
        && ["accessories", "cables"]
            .iter()
            .any(|k| present(&normalized[k])))
        || present(&resolved["seat_slot"])
        || present(&resolved["gussets"])
    {
        Some(features::add(&mut bodies, &solved, resolved)?)
    } else {
        None
    };
    if cope {
        let spec = crate::models::frame_spec(&geometry)?;
        for (name, joints) in [
            ("top_tube", ["top_seat", "top_head"]),
            ("down_tube", ["down_bb_seat", "down_head"]),
        ] {
            if let Some(body) = bodies.iter_mut().find(|b| b.name == name) {
                let _cut = fitted_ends(
                    body,
                    &spec,
                    resolved,
                    &resolved["tubes"][name],
                    joints,
                    &mut limitations,
                )?;
                #[cfg(not(target_family = "wasm"))]
                selected.extend(joints.into_iter().zip(_cut).filter(|(_, cut)| *cut).map(|(joint, _)| joint.to_owned()));
            }
        }
        // Python lists the selection in its own joint order.
        #[cfg(not(target_family = "wasm"))]
        {
            let order = ["top_seat", "top_head", "down_head", "down_bb_seat"];
            selected.sort_by_key(|joint| order.iter().position(|name| name == joint));
        }
    }
    #[cfg(not(target_family = "wasm"))]
    let miter_joints: Vec<String> = selected.into_iter().chain(fitted).collect();
    // #234: fillet bodies in native builds (Q170: not in the web preview).
    #[cfg(not(target_family = "wasm"))]
    let fillets = fillets::add(&mut bodies, &geometry, resolved, resources)?;
    #[cfg(target_family = "wasm")]
    let fillets: Option<Value> = None;
    let mut profile = "frame";
    if assembly {
        profile = "frame_and_wheels";
        for (side, wheel) in solved["wheels"].as_object().into_iter().flatten() {
            for (role, profile) in wheel["profiles"].as_object().into_iter().flatten() {
                let name = format!("{side}_wheel_{role}");
                #[cfg(not(target_family = "wasm"))]
                let name = if python_build {
                    format!("wheel_{side}_{role}")
                } else {
                    name
                };
                bodies.push(Body::new(
                    name,
                    Shape::Revolution {
                        start: vector(&wheel["center_mm"])?,
                        end: None,
                        axis: Some(vector(&wheel["axis"])?),
                        profile: read(profile, "wheel profile")?,
                    },
                ));
            }
        }
        if present(&solved["front_end"]) {
            profile = "frame_wheels_and_front_end";
            for primitive in array(&solved["front_end"], "primitives")? {
                if primitive["kind"] != "cylinder" {
                    return Err(rejected("Unsupported CAD front-end primitive"));
                }
                let start = vector(&primitive["start_mm"])?;
                let end = vector(&primitive["end_mm"])?;
                let radius = number(primitive, "diameter_mm")? / 2.;
                let length = norm(sub(end, start));
                let name = format!("front_end_{}", text(primitive, "id")?);
                bodies.push(revolution(
                    &name,
                    start,
                    end,
                    vec![[0., 0.], [0., radius], [length, radius], [length, 0.]],
                ));
            }
        }
        #[cfg(not(target_family = "wasm"))]
        sections::add(&mut bodies, &solved, &mut limitations)?;
    }
    // Python's report belongs to the MCP build tools, not the web build.
    #[cfg(not(target_family = "wasm"))]
    if python_build {
        python_build::body_names(&mut bodies, present(&custom["seat_tube"]));
    }
    let mut plan = new_plan(&geometry["name"], profile, &interfaces["datums"], bodies)?;
    #[cfg(not(target_family = "wasm"))]
    if python_build {
        plan.study.insert("warnings".into(), resolved["warnings"].clone());
        if !miter_joints.is_empty() {
            plan.study.insert("miter_joints".into(), json!(miter_joints));
        }
    }
    // The web preview does not draw sleeves; it names them.
    #[cfg(target_family = "wasm")]
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if present(&geometry[key]) {
            omitted.push(key.into());
        }
    }
    plan.omitted = omitted;
    #[cfg(not(target_family = "wasm"))]
    if python_build {
        plan.limitations =
            python_build::limitations(&geometry, resolved, assembly, present(&solved["front_end"]));
    }
    plan.limitations.extend(limitations);
    if let Some(features) = features {
        plan.study.insert("features".into(), features);
    }
    if let Some(fillets) = fillets {
        plan.study.insert("joint_fillets".into(), fillets);
    }
    if legacy_yoke && !python_build {
        plan.limitations.push(
            "Yoke is a cylindrical envelope only; catalog yokes/dropouts are not automatically fitted."
                .into(),
        );
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The volume of a revolved `[s, r]` polygon (Pappus), as `seat_sleeve` checks it.
    #[cfg(not(target_family = "wasm"))]
    fn revolved_volume(profile: &[[f64; 2]]) -> f64 {
        std::f64::consts::PI / 3.
            * (0..profile.len())
                .map(|i| {
                    let ([s0, r0], [s1, r1]) = (profile[i], profile[(i + 1) % profile.len()]);
                    (s0 * r1 - s1 * r0) * (r0 + r1)
                })
                .sum::<f64>()
                .abs()
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_seat_sleeve_is_its_bore_thickened_by_its_wall_and_must_match_its_volume() {
        let mut sleeve = json!({
            "start_mm": [0., 0., 0.], "axis": [0., 0., 1.], "wall_mm": 1.,
            "bore_profile_mm": [[0., 15.], [60., 15.]],
            "volume_mm3": std::f64::consts::PI * (16. * 16. - 15. * 15.) * 60.,
        });
        let body = seat_sleeve("seat_sleeve", &sleeve).unwrap();
        let Shape::Revolution { profile, end: None, .. } = &body.shape else {
            panic!("a sleeve is a revolution")
        };
        assert_eq!(profile, &[[0., 16.], [60., 16.], [60., 15.], [0., 15.]]);
        assert!((revolved_volume(profile) - sleeve["volume_mm3"].as_f64().unwrap()).abs() < 1e-6);
        // Python's limit: the profile's volume within 0.1 % of the resolved volume.
        sleeve["volume_mm3"] = json!(sleeve["volume_mm3"].as_f64().unwrap() * 1.002);
        assert!(seat_sleeve("seat_sleeve", &sleeve).is_err());
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_stepped_bore_is_its_steps_with_the_bore_cut_back_to_the_origin() {
        let primitive = json!({
            "id": "bore", "kind": "stepped_bore", "origin_mm": [1., 2., 3.], "axis": [0., 1., 0.],
            "steps_mm": [[10., 5.], [20., 4.]], "bore_length_mm": 25., "bore_radius_mm": 3.,
        });
        let Shape::Revolution { start, end: None, axis, profile } =
            features::primitive(&primitive).unwrap()
        else {
            panic!("a stepped bore is a revolution")
        };
        assert_eq!((start, axis), ([1., 2., 3.], Some([0., 1., 0.])));
        assert_eq!(
            profile,
            [[0., 5.], [10., 5.], [10., 4.], [30., 4.], [30., 0.], [25., 0.], [25., 3.], [0., 3.]]
        );
        // Python's expected volume: pi (sum of length r^2 - bore length r_bore^2).
        let expected = std::f64::consts::PI * (10. * 25. + 20. * 16. - 25. * 9.);
        assert!((revolved_volume(&profile) - expected).abs() < 1e-6);
    }

    #[test]
    fn only_a_failed_operation_gets_a_refusal_link() {
        assert_eq!(scope_cause(FRAME_SCOPE), Some(ScopeCause::TubeProfile));
        #[cfg(target_family = "wasm")]
        assert_eq!(
            scope_cause(rear::BRIDGE_SCOPE),
            Some(ScopeCause::DrilledBridge)
        );
        assert_eq!(
            scope_cause(rear::PLATE_SCOPE),
            Some(ScopeCause::RearTriangle)
        );
        assert_eq!(scope_cause("Unknown error"), None);
    }
}
