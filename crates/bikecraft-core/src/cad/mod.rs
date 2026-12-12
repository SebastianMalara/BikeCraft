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
pub(crate) mod rear;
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

const FRAME_SCOPE: &str =
    "CAD planning requires tubular chainstays without sleeves. Custom profiles require distinct stations and a separated planar sweep; sections the exact sweeps cannot describe are lofted through their resolved planes.";

/// Assembly sections CAD planning does not model. [plan] refuses a document
/// that populates one; [preview_mesh] leaves them out and names them.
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
        Some("power_unit") => studies::power_unit(document, resources),
        _ if document["geometry"]["topology"]["omit_seat_tube"] == true => {
            studies::seatless(document, resources)
        }
        _ => frame_plan(document, space, cope_tube_ends, resources),
    }?;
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
/// An assembly's attached geometry the plan does not model ([ATTACHED_SECTIONS],
/// such as a frame bag or a rack) is left out of the preview and named in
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
    let omitted: Vec<String> = ATTACHED_SECTIONS
        .iter()
        .filter(|key| present(&normalized[**key]))
        .map(|key| key.to_string())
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
    let plan = plan_with(document, space, cope_tube_ends, resources)?;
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
            "seat_tube" => "seat_tube",
            "head_tube" | "Head_tube_PROXY" => "head_tube",
            "bb_shell" | "BB_shell_PROXY" => "bb_shell",
            "seatstay_left" | "seatstay_drive" | "rear_seat_left" | "rear_seat_drive" => {
                "seat_stays"
            }
            "chainstay_left" | "chainstay_drive" | "rear_chain_left" | "rear_chain_drive" => {
                "chain_stays"
            }
            name if name.starts_with("front_end_")
                || name.starts_with("front_wheel_")
                || name.starts_with("rear_wheel_")
                || name.starts_with("bakfiets_")
                || name.starts_with("tandem_")
                || name == "power_unit_mount_plate" =>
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
fn fitted_ends(
    body: &mut Body,
    spec: &crate::models::FrameSpec,
    resolved: &Value,
    tube: &Value,
    joints: [&str; 2],
    limitations: &mut Vec<String>,
) -> CoreResult<()> {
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
        return Ok(());
    };
    let mut cuts = Vec::new();
    let mut volume_mm3 = number(tube, "volume_mm3")?;
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for joint in joints {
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
                return Ok(());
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
    Ok(())
}

/// Reasons for a CAD refusal that the editor can explain and link to a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCause {
    ChainstayLayout,
    RearTriangle,
    SlidingDropouts,
    SeatSleeve,
    TubeProfile,
}

/// Classify only the planner's scope errors. Keep the existing error messages
/// on the wire for other clients. A single frame can have several blockers.
pub fn scope_causes(document: &Value, message: &str) -> Vec<ScopeCause> {
    if !matches!(message, FRAME_SCOPE | rear::PLATE_SCOPE) {
        return Vec::new();
    }
    let assembly = document.get("assembly_version").is_some();
    let geometry = if assembly {
        crate::assembly::normalize(document).and_then(|n| crate::assembly::effective_geometry(&n))
    } else {
        documents::load_document(document).map(|d| d["geometry"].clone())
    };
    let Ok(g) = geometry else { return Vec::new() };
    let mut causes = frame_causes(
        &g,
        assembly
            || message == rear::PLATE_SCOPE
            || !rear::fixed_plates(&g["rear_triangle"]["dropouts"]),
    );
    // The remaining FRAME_SCOPE checks are the station and sweep checks in custom_tube.
    if causes.is_empty() && message == FRAME_SCOPE {
        causes.push(ScopeCause::TubeProfile);
    }
    causes
}

fn frame_causes(geometry: &Value, rear_refused: bool) -> Vec<ScopeCause> {
    let rear = &geometry["rear_triangle"];
    let mut causes = Vec::new();
    let legacy_yoke = geometry["chainstay_layout"] == "legacy_yoke" && !present(rear);
    if !legacy_yoke && geometry["chainstay_layout"] != "tubular" {
        causes.push(ScopeCause::ChainstayLayout);
    }
    if rear_refused && present(rear) {
        causes.push(if rear["dropouts"]["mode"] == "slider" {
            ScopeCause::SlidingDropouts
        } else {
            ScopeCause::RearTriangle
        });
    }
    if present(&geometry["seat_sleeve"]) || present(&geometry["seat_sleeve_lower"]) {
        causes.push(ScopeCause::SeatSleeve);
    }
    causes
}

fn frame_plan(
    document: &Value,
    space: Space,
    cope: bool,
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
    if assembly
        && ATTACHED_SECTIONS
            .iter()
            .any(|key| present(&normalized[key]))
    {
        return Err(rejected("CAD planning supports frame, wheel, front-end and frame feature geometry. Remove other attached geometry in a study copy."));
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
    for tube in resolved["extra_tubes"].as_array().into_iter().flatten() {
        let name = format!("extra_{}", text(tube, "id")?);
        let mut body = extra_tube(&name, tube)?;
        if present(&tube["material"]) {
            let id = text(tube, "id")?;
            let joints = ["start", "end"].map(|end| format!("extra:{id}:{end}"));
            let spec = crate::models::frame_spec(&geometry)?;
            fitted_ends(
                &mut body,
                &spec,
                resolved,
                tube,
                joints.each_ref().map(String::as_str),
                &mut limitations,
            )?;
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
                fitted_ends(
                    body,
                    &spec,
                    resolved,
                    &resolved["tubes"][name],
                    joints,
                    &mut limitations,
                )?;
            }
        }
    }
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
                bodies.push(Body::new(
                    format!("{side}_wheel_{role}"),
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
    }
    let mut plan = new_plan(&geometry["name"], profile, &interfaces["datums"], bodies)?;
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        if present(&geometry[key]) {
            omitted.push(key.into());
        }
    }
    plan.omitted = omitted;
    plan.limitations.extend(limitations);
    if let Some(features) = features {
        plan.study.insert("features".into(), features);
    }
    if let Some(fillets) = fillets {
        plan.study.insert("joint_fillets".into(), fillets);
    }
    if legacy_yoke {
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

    /// #268: each frame feature the plan refuses has its own cause code.
    #[test]
    fn frame_causes_name_each_refused_feature() {
        let fixed = json!({"dropouts": {"mode": "fixed", "slider_min_mm": 0, "slider_max_mm": 0}});
        let mut g = json!({"chainstay_layout": "tubular", "rear_triangle": fixed});
        assert!(rear::fixed_plates(&g["rear_triangle"]["dropouts"]));
        assert!(frame_causes(&g, false).is_empty(), "a frame's fixed plates");
        assert_eq!(frame_causes(&g, true), [ScopeCause::RearTriangle]);
        g["rear_triangle"]["dropouts"]["mode"] = json!("slider");
        assert!(!rear::fixed_plates(&g["rear_triangle"]["dropouts"]));
        g["seat_sleeve_lower"] = json!({"length_mm": 60});
        g["chainstay_layout"] = json!("monostay");
        let all = [
            ScopeCause::ChainstayLayout,
            ScopeCause::SlidingDropouts,
            ScopeCause::SeatSleeve,
        ];
        assert_eq!(frame_causes(&g, true), all);
        assert!(frame_causes(&json!({"chainstay_layout": "legacy_yoke"}), false).is_empty());
    }
}
