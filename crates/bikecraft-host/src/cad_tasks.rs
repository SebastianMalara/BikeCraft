//! STEP tasks on cadrum (#365), the ports of Python's SolidCraft scripts
//! `project_tasks` (supplied yoke import), `reference_mount` (supplied yoke,
//! supplied accessory and catalog reference mounts) and `tube_interior`.
//!
//! A mount builds the project's STEP as [crate::cad_build] does, places the
//! supplied solid at its declared datum, checks the requested clearances on the
//! solids read back from the written file, and writes a new folder: the study
//! STEP, any retained source or licence, and `reference-report.json` with each
//! file's SHA-256. A refused or failed task writes nothing. Section checks only
//! read a verified build folder.
//!
//! Errors carry `task_refused` (rejected input, including the core's `validation_error`)
//! or `task_failed` (everything else, including the shared writer's `build_failed`); the
//! section checks carry `invalid_section` or `section_failed`.
//!
//! Python also wrote a native SolidCraft study; cadrum writes only STEP. A project
//! whose CAD plan omits parts (sliding dropouts, dropout plates) is refused, as the study would hide them.

use bikecraft_cad::step::tasks::{self as kernel, Solid};
use bikecraft_core::Resources;
use cap_std::fs::{Dir, OpenOptions};
use serde_json::{json, Map, Value};

use crate::asset_verify::{self, AssetError};
use crate::cad_build::{publish_error, Root};
use crate::json::sha256_hex;
use crate::HostError;

/// Python's names for two bodies, kept in the reports so clients that select or join
/// bodies by name keep working. The Rust plan and the study STEP name them
/// `rear_wheel_tire` and `seat_tube`.
const TIRE_BODY: &str = "rear_wheel_tire";
const EXTERNAL_TIRE_BODY: &str = "wheel_rear_tire";

fn external_body(role: &str) -> &str {
    if role == "seat_tube" {
        "seat_tube_CUSTOM"
    } else {
        role
    }
}

/// The kernel the reports name, in place of Python's SolidCraft backend identity.
pub const CAD_BACKEND: &str = "cadrum 0.9.3 (OCCT)";

fn refused(message: impl Into<String>) -> HostError {
    HostError::new("task_refused", message)
}

fn failed(message: impl Into<String>) -> HostError {
    HostError::new("task_failed", message)
}

/// A core or writer error under the task keys: the core's rejected input is
/// `task_refused`, every other failure (geometry, export, writing) `task_failed`.
/// The section tools keep `invalid_section` and `section_failed`.
fn task_error(error: HostError) -> HostError {
    match error.key.as_str() {
        "validation_error" | "task_refused" => refused(error.message),
        _ => failed(error.message),
    }
}

/// One core operation (as [crate::run]) with its errors under the task keys.
fn run(operation: &str, payload: Value, resources: &Resources) -> Result<Value, HostError> {
    crate::run(operation, payload, resources).map_err(task_error)
}

fn text(value: &Value) -> Vec<u8> {
    format!("{}\n", serde_json::to_string_pretty(value).expect("JSON")).into_bytes()
}

fn vector(value: &Value) -> Option<[f64; 3]> {
    let v: [f64; 3] = serde_json::from_value(value.clone()).ok()?;
    v.iter().all(|x| x.is_finite()).then_some(v)
}

fn number(value: &Value, low: f64, high: f64, open_low: bool) -> Option<f64> {
    let v = value.as_f64()?;
    (v <= high && if open_low { v > low } else { v >= low }).then_some(v)
}

/// A trimmed note of 1 to 1000 characters (Python's `Note`).
fn note(value: &Value) -> Option<String> {
    let v = value.as_str()?.trim();
    (1..=1000)
        .contains(&v.chars().count())
        .then(|| v.to_owned())
}

/// Exactly `keys` (the optional ones may be missing) and nothing else.
fn only(value: &Value, keys: &[&str], optional: &[&str]) -> bool {
    value.as_object().is_some_and(|o| {
        o.keys()
            .all(|k| keys.contains(&k.as_str()) || optional.contains(&k.as_str()))
            && keys.iter().all(|k| o.contains_key(*k))
    })
}

fn invalid(what: &str) -> HostError {
    refused(format!("Invalid {what}."))
}

fn normalize(document: &Value, resources: &Resources) -> Result<Value, HostError> {
    Ok(run(
        "document.normalize",
        json!({"document": document}),
        resources,
    )?["document"]
        .take())
}

// ---------- Supplied STEP measurement (Python `_measure_supplied_step`) ----------

/// Check `parameters` (Python's `SuppliedStep`): provenance metadata, the declared
/// X/Y/Z size and its tolerance.
fn supplied(parameters: &Value) -> Result<([f64; 3], f64), HostError> {
    let size =
        vector(&parameters["expected_size_mm"]).filter(|s| s.iter().all(|&x| x > 0. && x <= 2000.));
    let tolerance = number(&parameters["size_tolerance_mm"], 0., 5., true);
    match (size, tolerance) {
        (Some(size), Some(tolerance))
            if only(
                parameters,
                &["metadata", "expected_size_mm", "size_tolerance_mm"],
                &[],
            ) && asset_verify::validate_metadata(&parameters["metadata"]).is_ok() =>
        {
            Ok((size, tolerance))
        }
        _ => Err(invalid("supplied STEP parameters")),
    }
}

/// The one closed solid of a supplied STEP, after its provenance check.
fn supplied_solid(
    parameters: &Value,
    data: &[u8],
    label: &str,
) -> Result<(Solid, Value), HostError> {
    let provenance = asset_verify::verify_asset_bytes(data, &parameters["metadata"], true)
        .map_err(|e| match e {
            AssetError::InvalidMetadata => invalid("supplied STEP metadata"),
            AssetError::InvalidAsset(message) => refused(message),
        })?;
    let mut solids =
        kernel::read(data).map_err(|_| refused("The supplied STEP could not be read."))?;
    // The reader wraps even an open sewn shell in a solid, so check the topology.
    match solids.pop() {
        Some(solid) if solids.is_empty() && kernel::is_closed(&solid) => Ok((solid, provenance)),
        _ => Err(refused(format!(
            "A {label} import requires one closed STEP solid."
        ))),
    }
}

/// Measure one supplied solid against its declared size, as Python's evidence.
pub fn measure_supplied_step(
    parameters: &Value,
    data: &[u8],
    label: &str,
) -> Result<Value, HostError> {
    let (solid, provenance) = supplied_solid(parameters, data, label)?;
    measurement(&solid, parameters, provenance)
}

fn measurement(solid: &Solid, parameters: &Value, provenance: Value) -> Result<Value, HostError> {
    let (size_wanted, tolerance) = supplied(parameters)?;
    let (volume, [low, high]) = kernel::measure(solid);
    let size: Vec<f64> = (0..3).map(|i| high[i] - low[i]).collect();
    if !volume.is_finite() || volume <= 0. || size.iter().any(|x| !x.is_finite() || *x <= 0.) {
        return Err(refused(
            "The imported STEP has no measurable solid volume or extent.",
        ));
    }
    let error = (0..3)
        .map(|i| (size[i] - size_wanted[i]).abs())
        .fold(0., f64::max);
    Ok(json!({
        "status": if error <= tolerance { "passed" } else { "failed" },
        "closed_body_count": 1,
        "volume_mm3": volume,
        "bbox_mm": {"min": low, "max": high},
        "size_mm": size,
        "max_size_error_mm": error,
        "asset_verification": provenance,
        "cad_backend": CAD_BACKEND,
        "scope": "STEP imported and measured in isolation. Datum and rights are declared. Assembly fit is outside this check.",
    }))
}

/// `context` as Python's `TaskContext` dumps it: decisions, assumptions and sources.
fn task_context(context: &Value) -> Result<Value, HostError> {
    let keys = ["decisions", "assumptions", "sources"];
    if !only(context, &[], &keys) {
        return Err(invalid("task context"));
    }
    let mut out = Map::new();
    for key in keys {
        let notes = match &context[key] {
            Value::Null => Some(Vec::new()),
            Value::Array(items) if items.len() <= 20 => items.iter().map(note).collect(),
            _ => None,
        };
        out.insert(
            key.into(),
            json!(notes.ok_or_else(|| invalid("task context"))?),
        );
    }
    Ok(Value::Object(out))
}

/// Import a supplied self-contained millimetre STEP and check its single closed
/// solid against the declared X/Y/Z size (`project_task_import_yoke`). Returns
/// `{"report": ...}` as Python does without `archive`.
pub fn project_task_import_yoke(
    document: &Value,
    parameters: &Value,
    step: &[u8],
    context: &Value,
    resources: &Resources,
) -> Result<Value, HostError> {
    let original = normalize(document, resources)?;
    let context = task_context(context)?;
    let evidence = measure_supplied_step(parameters, step, "yoke")?;
    let engine = bikecraft_core::engine_metadata();
    Ok(json!({"report": {
        "schema_version": 1,
        "task": "import_yoke",
        "parameters": parameters,
        "context": context,
        "core": {"id": engine["engine"]["id"], "version": engine["engine"]["version"],
                 "generator_versions": engine["generator_versions"]},
        "input_document": original,
        "document": original,
        "evidence": evidence,
        "document_changed": false,
        "step_sha256": sha256_hex(step),
    }}))
}

// ---------- Clearance classification (Python `_classify_clearance`) ----------

fn classify(
    result: Result<kernel::Clearance, String>,
    reference: &str,
    envelope: &str,
    scope: &str,
) -> Value {
    let mut report = json!({"status": "unknown", "reference_body": reference,
                            "envelope_body": envelope, "scope": scope});
    match result {
        Ok(c) if c.overlap_mm3 > kernel::MIN_OVERLAP_MM3 => {
            report["status"] = json!("envelope_overlap");
            report["overlap_volume_mm3"] = json!(c.overlap_mm3);
        }
        Ok(kernel::Clearance {
            distance_mm: Some(d),
            ..
        }) if d.is_finite() && d >= 0. => {
            report["status"] = json!(if d > 1e-6 {
                "separated"
            } else {
                "contact_or_near"
            });
            report["distance_mm"] = json!(d);
        }
        _ => {}
    }
    report
}

/// Python `_part_clearance_status`: every part classified, the worst wins.
fn parts_status(parts: &Map<String, Value>) -> &'static str {
    let statuses: Vec<&str> = parts
        .values()
        .filter_map(|p| p["status"].as_str())
        .collect();
    if statuses.len() != parts.len() || statuses.contains(&"unknown") {
        "unknown"
    } else if statuses.contains(&"envelope_overlap") {
        "envelope_overlap"
    } else if statuses.contains(&"contact_or_near") {
        "contact_or_near"
    } else {
        "separated"
    }
}

fn min_distance(parts: &Map<String, Value>) -> Value {
    json!(parts
        .values()
        .filter_map(|p| p["distance_mm"].as_f64())
        .fold(f64::INFINITY, f64::min))
}

const TIRE_SCOPE: &str = "Nominal supplied solid versus the mounted rear tire study solid in its saved pose. Tread, deformation, mud, tolerances and motion are unverified.";
const CHAINRING_SCOPE: &str = "Nominal supplied solid versus declared full disc only. Envelope overlap is not proof of physical chainring interference; teeth, tolerances and motion are unverified.";
const CRANK_SCOPE: &str = "Nominal supplied solid versus one modeled crank arm at the saved phase. Arm shape, spindle, pedal, motion and tolerances are unverified.";
const CRANK_SWEEP_SCOPE: &str = "Nominal supplied solid versus the exact full revolution of a modeled rectangular crank arm. Commercial arm shape, spindle, pedal, flex and tolerances are unverified.";
const CHAINSTAY_SWEEP_SCOPE: &str = "Nominal explicit chainstay solid versus the exact full revolution of a modeled rectangular crank arm. Commercial arm shape, spindle, pedal, flex and tolerances are unverified.";
/// The explicit chainstay bodies the chainstay crank sweep is checked against.
const CHAINSTAYS: [&str; 2] = ["rear_chain_left", "rear_chain_drive"];
const CORRIDOR_SCOPE: &str = "Supplied STEP solid versus the declared finite cylindrical approach only; capsule end caps, other obstacles, real tool shape and physical access are not checked.";
const CAPSULE_SCOPE: &str = "Supplied STEP solid versus one nominal capsule (finite cylinder and two spheres); other obstacles, real tool shape and physical access are not checked. Per-part overlaps are not additive because the solids overlap.";
const FASTENER_SCOPE: &str = "Supplied STEP versus declared coaxial fastener cylinders, seated and along a straight axial insertion. No checks of threads, the host, other obstacles or the tool.";

/// A cylinder as the reports describe it: start, unit axis, length and radius.
/// None when the kernel cannot build it; the clearance is then `unknown`, as in
/// Python when its envelope fails.
fn cylinder_solid(c: &Value) -> Option<Solid> {
    kernel::cylinder(
        vector(&c["start_mm"])?,
        vector(&c["axis"])?,
        c["length_mm"].as_f64()?,
        c["radius_mm"].as_f64()?,
    )
    .ok()
}

/// A full revolution about the Y axis as the reports describe it: centre, thickness
/// along Y and radius (Python's `axial_cylinder`).
fn axial_solid(envelope: &Value) -> Option<Solid> {
    let [x, y, z] = vector(&envelope["center_mm"])?;
    let thickness = envelope["thickness_mm"].as_f64()?;
    cylinder_solid(&json!({
        "start_mm": [x, y - thickness / 2., z], "axis": [0, 1, 0],
        "length_mm": thickness, "radius_mm": envelope["radius_mm"],
    }))
}

/// One clearance check on the reopened study: the reference against a study
/// body or a temporary envelope.
enum Check {
    /// The chainring's declared outer envelope.
    Chainring(Value),
    /// The two modelled crank arms and the crank phase.
    CrankArms(Value),
    /// Each crank arm's full revolution, by side.
    CrankSweep(Value),
    /// The same revolutions against the explicit chainstays.
    ChainstaySweep(Value),
    RearTire(Value),
    Corridor(Value),
    Capsule(Value),
    Fastener(Value),
}

/// Run the clearance checks of `reference`, the study body called `name`.
fn run_checks(
    checks: &[Check],
    name: &str,
    reference: &Solid,
    study: &[(String, Solid)],
) -> Map<String, Value> {
    let against = |solid: Option<Solid>, envelope: &str, scope: &str| {
        let result = solid
            .ok_or_else(|| "no envelope".to_owned())
            .and_then(|s| kernel::clearance(reference, &s));
        classify(result, name, envelope, scope)
    };
    // The one study body called `body`, if there is exactly one.
    let unique = |body: &str| {
        let found: Vec<_> = study.iter().filter(|(n, _)| n == body).collect();
        match found[..] {
            [(_, solid)] => Some(solid),
            _ => None,
        }
    };
    let mut evidence = Map::new();
    for check in checks {
        match check {
            Check::Chainring(envelope) => {
                let mut report =
                    against(axial_solid(envelope), "chainring_envelope", CHAINRING_SCOPE);
                report["envelope"] = envelope.clone();
                evidence.insert("chainring_envelope".into(), report);
            }
            Check::CrankArms(cranks) => {
                let mut sides = Map::new();
                for (side, arm) in cranks["arms"].as_object().into_iter().flatten() {
                    let body = format!("drivetrain_{}", arm["id"].as_str().unwrap_or_default());
                    let result = unique(&body)
                        .ok_or_else(|| "the crank arm body is not unique".to_owned())
                        .and_then(|solid| kernel::clearance(reference, solid));
                    let mut report = classify(result, name, &body, CRANK_SCOPE);
                    report["arm"] = arm.clone();
                    sides.insert(side.clone(), report);
                }
                evidence.insert(
                    "crank_arm_clearance".into(),
                    json!({"phase_deg": cranks["phase_deg"], "sides": sides}),
                );
            }
            Check::CrankSweep(sweeps) => {
                let mut sides = Map::new();
                for (side, sweep) in sweeps.as_object().into_iter().flatten() {
                    let mut report = against(
                        axial_solid(sweep),
                        "crank_sweep_envelope",
                        CRANK_SWEEP_SCOPE,
                    );
                    report["envelope"] = sweep.clone();
                    sides.insert(side.clone(), report);
                }
                evidence.insert(
                    "crank_sweep_clearance".into(),
                    json!({"rotation_deg": 360, "sides": sides}),
                );
            }
            Check::ChainstaySweep(sweeps) => {
                let mut sides = Map::new();
                for (side, sweep) in sweeps.as_object().into_iter().flatten() {
                    let envelope = axial_solid(sweep);
                    let mut stays = Map::new();
                    for stay in CHAINSTAYS {
                        let result = match (unique(stay), &envelope) {
                            (Some(body), Some(envelope)) => kernel::clearance(body, envelope),
                            _ => Err("no unique stay or no envelope".into()),
                        };
                        let mut report =
                            classify(result, stay, "crank_sweep_envelope", CHAINSTAY_SWEEP_SCOPE);
                        report["envelope"] = sweep.clone();
                        stays.insert(stay.into(), report);
                    }
                    sides.insert(side.clone(), Value::Object(stays));
                }
                evidence.insert(
                    "chainstay_crank_sweep_clearance".into(),
                    json!({"rotation_deg": 360, "sides": sides}),
                );
            }
            Check::RearTire(tire) => {
                let found: Vec<_> = study.iter().filter(|(n, _)| *n == TIRE_BODY).collect();
                let result = match found[..] {
                    [(_, solid)] => kernel::clearance(reference, solid),
                    _ => Err("the rear tire body is not unique".into()),
                };
                let mut report = classify(result, name, EXTERNAL_TIRE_BODY, TIRE_SCOPE);
                report["tire"] = tire.clone();
                evidence.insert("rear_tire_clearance".into(), report);
            }
            Check::Corridor(corridor) => {
                let mut report = against(
                    cylinder_solid(&corridor["cylinder"]),
                    "tool_cylinder",
                    CORRIDOR_SCOPE,
                );
                report
                    .as_object_mut()
                    .expect("object")
                    .extend(corridor.as_object().cloned().unwrap_or_default());
                evidence.insert("boss_cylinder_clearance".into(), report);
            }
            Check::Capsule(corridor) => {
                let c = &corridor["cylinder"];
                let (start, axis) = (
                    vector(&c["start_mm"]).unwrap_or_default(),
                    vector(&c["axis"]).unwrap_or_default(),
                );
                let (length, radius) = (
                    c["length_mm"].as_f64().unwrap_or(0.),
                    c["radius_mm"].as_f64().unwrap_or(0.),
                );
                let end: [f64; 3] = std::array::from_fn(|i| start[i] + length * axis[i]);
                let mut parts = Map::new();
                for (label, solid) in [
                    ("cylinder", cylinder_solid(c)),
                    ("start_sphere", kernel::sphere(start, radius).ok()),
                    ("end_sphere", kernel::sphere(end, radius).ok()),
                ] {
                    parts.insert(
                        label.into(),
                        against(solid, &format!("tool_capsule_{label}"), CAPSULE_SCOPE),
                    );
                }
                let status = parts_status(&parts);
                let mut report = json!({"status": status, "scope": CAPSULE_SCOPE});
                report
                    .as_object_mut()
                    .expect("object")
                    .extend(corridor.as_object().cloned().unwrap_or_default());
                report["capsule"] = json!({"start_mm": start, "end_mm": end, "radius_mm": radius,
                                           "end_caps": "hemispherical"});
                if status == "separated" {
                    report["distance_mm"] = min_distance(&parts);
                }
                report["parts"] = Value::Object(parts);
                evidence.insert("boss_capsule_clearance".into(), report);
            }
            Check::Fastener(fastener) => {
                let mut report = fastener.clone();
                report["scope"] = json!(FASTENER_SCOPE);
                let travel = fastener["dimensions"]["insertion_travel_mm"]
                    .as_f64()
                    .unwrap_or(0.);
                for (phase, travel) in [("seated", 0.), ("insertion_sweep", travel)] {
                    let mut parts = Map::new();
                    for (label, cylinder) in fastener["seated_cylinders"]
                        .as_object()
                        .into_iter()
                        .flatten()
                    {
                        // A coaxial cylinder translated along its axis sweeps a longer one.
                        let mut envelope = cylinder.clone();
                        envelope["length_mm"] =
                            json!(cylinder["length_mm"].as_f64().unwrap_or(0.) + travel);
                        let mut part = against(
                            cylinder_solid(&envelope),
                            &format!("fastener_{label}"),
                            FASTENER_SCOPE,
                        );
                        part["envelope"] = envelope;
                        parts.insert(label.clone(), part);
                    }
                    let status = parts_status(&parts);
                    let mut pose =
                        json!({"status": if parts.len() == 2 { status } else { "unknown" }});
                    if pose["status"] == "separated" {
                        pose["distance_mm"] = min_distance(&parts);
                    }
                    pose["parts"] = Value::Object(parts);
                    report[phase] = pose;
                }
                evidence.insert("boss_fastener_clearance".into(), report);
            }
        }
    }
    evidence
}

// ---------- The study: baseline STEP plus one placed reference ----------

struct Study {
    folder: std::path::PathBuf,
    evidence: Map<String, Value>,
    project_sha256: String,
    artifacts: Map<String, Value>,
}

/// Build the project's STEP, add `source` placed by `matrix` as `name`, check the
/// reopened file and the clearances, and write the folder with `extra` files and
/// the report `report(study)` completes.
#[allow(clippy::too_many_arguments)]
fn mount(
    document: &Value,
    source: Solid,
    name: &str,
    matrix: &[f64; 12],
    checks: &[Check],
    extra: Vec<(&'static str, Vec<u8>)>,
    prefix: &str,
    resources: &Resources,
    root: &dyn Root,
    report: impl FnOnce(Study) -> Value,
) -> Result<Value, HostError> {
    let payload = json!({"document": document});
    let mut export = run("project.cad_step", payload, resources)?;
    let names: Vec<String> = export["report"]["bodies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b["name"].as_str().map(str::to_owned))
        .collect();
    // A baseline that leaves parts out (sliding dropouts, dropout plates, attached
    // sections) is refused: the mount reserialises only the bodies, so it would drop
    // that warning from the study.
    let omitted: Vec<&str> = export["report"]["omitted"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !omitted.is_empty() {
        return Err(refused(format!(
            "The project's CAD build is partial (omitted: {}), so a reference study of it would hide missing parts.",
            omitted.join(", ")
        )));
    }
    let step = export["step"].take();
    let baseline = kernel::read(step.as_str().unwrap_or_default().as_bytes()).map_err(failed)?;
    if baseline.len() != names.len() || names.iter().any(|n| n == name) {
        return Err(failed("The project STEP does not match its plan."));
    }
    let placed = kernel::place(source, matrix).map_err(failed)?;
    let mut bodies: Vec<(&str, &Solid)> = names.iter().map(String::as_str).zip(&baseline).collect();
    bodies.push((name, &placed));
    let (study_step, reopened) = kernel::write(&bodies).map_err(failed)?;
    // Every original body and the reference come back with their volume and bounds.
    let same = |a: &Solid, b: &Solid| {
        let ((va, ba), (vb, bb)) = (kernel::measure(a), kernel::measure(b));
        (va - vb).abs() <= 1e-6 * vb.abs().max(1.)
            && ba
                .iter()
                .flatten()
                .zip(bb.iter().flatten())
                .all(|(x, y)| (x - y).abs() <= 1e-6)
    };
    if reopened.len() != bodies.len() || !bodies.iter().zip(&reopened).all(|((_, a), b)| same(a, b))
    {
        return Err(failed(
            "The study STEP did not reopen with the same bodies.",
        ));
    }
    let mut reopened = reopened;
    let reference = reopened.pop().expect("reference body");
    let study: Vec<(String, Solid)> = names.into_iter().zip(reopened).collect();
    let mut evidence = Map::new();
    evidence.insert("original_bodies".into(), json!(study.len()));
    evidence.insert("reference_bodies".into(), json!(1));
    evidence.insert("step_reopened".into(), json!(true));
    evidence.extend(run_checks(checks, name, &reference, &study));

    let document_text = text(document);
    let project_sha256 = sha256_hex(&document_text);
    let mut files = vec![("reference.step", study_step.into_bytes())];
    files.extend(extra);
    let artifacts: Map<String, Value> = files
        .iter()
        .map(|(n, b)| {
            (
                n.to_string(),
                json!({"sha256": sha256_hex(b), "bytes": b.len()}),
            )
        })
        .collect();
    let mut result = Value::Null;
    root.open()
        .map_err(task_error)?
        .publish_with(&format!("{prefix}-{}", &project_sha256[..12]), |folder| {
            result = report(Study {
                folder: folder.to_owned(),
                evidence,
                project_sha256,
                artifacts,
            });
            files.push(("reference-report.json", text(&result)));
            files
        })
        .map_err(|e| task_error(publish_error(&e)))?;
    Ok(result)
}

/// The report fields every mount shares, with paths in `folder`.
fn study_report(study: Study, names: &[(&str, &str)], scope: &str) -> Value {
    let path = |file: &str| study.folder.join(file).to_string_lossy().into_owned();
    let mut report = json!({
        "schema_version": 1,
        "status": "complete",
        "project_sha256": study.project_sha256,
        "cad_backend": CAD_BACKEND,
        "evidence": study.evidence,
        "scope": scope,
        "directory": study.folder.to_string_lossy(),
        "report": path("reference-report.json"),
        "artifacts": study.artifacts,
    });
    for (key, file) in names {
        report[*key] = json!(path(file));
    }
    report
}

/// The rigid transform Python's `component.place` gives from a declared
/// source datum to the target datum, row-major 3×4.
fn place_datums(
    source: &Value,
    target: &Value,
    kind: &str,
    resources: &Resources,
) -> Result<(Value, [f64; 12]), HostError> {
    let datum = |d: &Value, name: &str| {
        json!({"name": name, "origin_mm": d["origin_mm"], "x_axis": d["x_axis"], "z_axis": d["z_axis"],
               "basis": "proxy", "note": "User-declared reference; physical interface not independently verified."})
    };
    let request = json!({"source": datum(source, &format!("supplied_{kind}")), "target": datum(target, "frame_target")});
    let mut placement = run("component.place", json!({"request": request}), resources)?;
    let rows: Vec<[f64; 4]> = serde_json::from_value(placement["matrix4x4"].clone())
        .map_err(|_| failed("Invalid placement."))?;
    let core: [f64; 12] = std::array::from_fn(|i| rows[i / 4][i % 4]);
    let mut matrix = kernel::correct_rotation(&core).map_err(failed)?;
    if matrix != core {
        // The corrected rotation sends the source origin to the target point (the target
        // origin moved along its Z axis by the offset), and the report says so: the
        // matrices of both fields and the residual are those of the transform applied.
        let origin =
            vector(&placement["source_datum"]["origin_mm"]).ok_or_else(invalid_placement)?;
        let target =
            vector(&placement["target_datum"]["origin_mm"]).ok_or_else(invalid_placement)?;
        let z = vector(&placement["target_datum"]["z_axis"]).ok_or_else(invalid_placement)?;
        let offset = placement["offset_mm"]
            .as_f64()
            .ok_or_else(invalid_placement)?;
        let point: [f64; 3] = std::array::from_fn(|i| target[i] + offset * z[i]);
        let send = |m: &[f64; 12], i: usize| (0..3).map(|j| m[4 * i + j] * origin[j]).sum::<f64>();
        for i in 0..3 {
            matrix[4 * i + 3] = point[i] - send(&matrix, i);
        }
        let landed: [f64; 3] = std::array::from_fn(|i| send(&matrix, i) + matrix[4 * i + 3]);
        let residual = (0..3)
            .map(|i| (landed[i] - point[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let rows: Vec<[f64; 4]> = (0..3)
            .map(|i| std::array::from_fn(|j| matrix[4 * i + j]))
            .chain([[0., 0., 0., 1.]])
            .collect();
        placement["matrix4x4"] = json!(rows);
        placement["transform"] = json!({
            "rotation": (0..3).map(|i| [matrix[4 * i], matrix[4 * i + 1], matrix[4 * i + 2]]).collect::<Vec<_>>(),
            "translation_mm": [matrix[3], matrix[7], matrix[11]],
        });
        placement["origin_residual_mm"] = json!(residual);
    }
    Ok((placement, matrix))
}

/// Python's truthiness of a resolved value: absent, empty or null is false.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

/// A crank arm's full revolution: a disc about the bottom bracket axis as thick as the
/// arm, reaching its farthest corner (Python's `crank_sweep_envelope`).
fn crank_sweep_envelope(arm: &Value) -> Value {
    let dimension = |i: usize| arm["dimensions_mm"][i].as_f64().unwrap_or(0.);
    json!({"kind": "axial_cylinder", "center_mm": [0., arm["center_mm"][1], 0.],
           "thickness_mm": dimension(1), "radius_mm": dimension(0).hypot(dimension(2) / 2.)})
}

fn invalid_placement() -> HostError {
    failed("Invalid placement.")
}

fn target_datum(target: &Value) -> Result<Value, HostError> {
    asset_verify::datum(target).map_err(|_| invalid("target datum"))
}

/// Which clearances a supplied yoke mount checks (Python's keyword options).
#[derive(Clone, Copy, Debug, Default)]
pub struct YokeChecks<'a> {
    pub chainring_id: Option<&'a str>,
    pub rear_tire: bool,
    pub crank_arms: bool,
    pub crank_sweep: bool,
    pub chainstay_crank_sweep: bool,
}

/// Verify a supplied STEP and place it at the declared target datum in a separate
/// study (`project_task_mount_supplied_yoke`). The rear tire, chainring and crank checks
/// need an assembly; the chainring and crank checks also its drivetrain, whose crank
/// arms are bodies of the study.
pub fn project_task_mount_supplied_yoke(
    document: &Value,
    parameters: &Value,
    target: &Value,
    step: &[u8],
    checks: YokeChecks,
    resources: &Resources,
    root: &dyn Root,
) -> Result<Value, HostError> {
    let original = normalize(document, resources)?;
    let target = target_datum(target)?;
    let crank = checks.crank_arms || checks.crank_sweep || checks.chainstay_crank_sweep;
    let mut tasks = Vec::new();
    if checks.chainring_id.is_some() || checks.rear_tire || crank {
        if original.get("assembly_version").is_none() {
            return Err(refused(if checks.chainring_id.is_some() {
                "A chainring envelope requires an assembly."
            } else if checks.rear_tire {
                "A rear tire clearance check requires an assembly."
            } else {
                "A crank arm clearance check requires an assembly."
            }));
        }
        let solved = run(
            "assembly.solve",
            json!({"document": original, "space": "ground"}),
            resources,
        )?;
        if checks.rear_tire {
            let rear = &solved["wheels"]["rear"];
            tasks.push(Check::RearTire(json!({"id": rear["id"], "center_mm": rear["center_mm"], "axis": rear["axis"],
                                              "parameters": rear["parameters"], "profile": rear["profiles"]["tire"]})));
        }
        let drivetrain = &solved["drivetrain"];
        if checks.chainstay_crank_sweep && !truthy(&solved["geometry"]["rear_triangle"]) {
            return Err(refused(
                "A chainstay crank sweep requires an explicit rear triangle.",
            ));
        }
        if crank {
            if !truthy(drivetrain) {
                return Err(refused(
                    "A crank arm clearance check requires an installed drivetrain.",
                ));
            }
            let arm = |side: &str| {
                let id = format!("crank_{side}");
                drivetrain["primitives"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["kind"] == "oriented_box" && p["id"] == id.as_str())
                    .cloned()
            };
            let (Some(left), Some(right)) = (arm("left"), arm("right")) else {
                return Err(refused("The drivetrain has no crank arms."));
            };
            if checks.crank_arms {
                tasks.push(Check::CrankArms(json!({
                    "phase_deg": drivetrain["parameters"]["crank_phase_deg"],
                    "arms": {"left": left, "right": right},
                })));
            }
            let sweeps =
                json!({"left": crank_sweep_envelope(&left), "right": crank_sweep_envelope(&right)});
            if checks.crank_sweep {
                tasks.push(Check::CrankSweep(sweeps.clone()));
            }
            if checks.chainstay_crank_sweep {
                tasks.push(Check::ChainstaySweep(sweeps));
            }
        }
        if let Some(id) = checks.chainring_id {
            let found: Vec<&Value> = drivetrain["sprocket_outer_envelopes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| {
                    e["id"] == id && id.starts_with("chainring_") && e["kind"] == "axial_cylinder"
                })
                .collect();
            let [envelope] = found[..] else {
                return Err(refused(
                    "The requested chainring has no declared outer envelope.",
                ));
            };
            tasks.push(Check::Chainring(envelope.clone()));
        }
    }
    let (solid, provenance) = supplied_solid(parameters, step, "yoke")?;
    let measured = measurement(&solid, parameters, provenance)?;
    if measured["status"] != "passed" {
        return Err(refused(
            "The supplied yoke dimensions exceed the declared tolerance.",
        ));
    }
    let (placement, matrix) =
        place_datums(&parameters["metadata"]["datum"], &target, "yoke", resources)?;
    mount(
        &original,
        solid,
        "Supplied_yoke_reference",
        &matrix,
        &tasks,
        vec![],
        "yoke-reference",
        resources,
        root,
        |study| {
            let mut report = study_report(study, &[("step", "reference.step")],
            "User-supplied reference body; existing stays are retained. Datums and rights are declared, not verified. Physical fit, clearance, mating, welds and strength are not evaluated.");
            report["measurement"] = measured;
            report["placement"] = placement;
            report["target_datum"] = target;
            report["matrix_row_major_3x4"] = json!(matrix);
            report
        },
    )
}

/// A tool or fastener check of one boss (Python's `AccessoryCorridorCheck` and
/// `AccessoryFastenerCheck`): mount id, boss index and the declared sizes.
fn boss_check(value: &Value, sizes: &[(&str, f64, f64, bool)]) -> Result<(String, u64), HostError> {
    let keys: Vec<&str> = ["mount_id", "boss_index"]
        .into_iter()
        .chain(sizes.iter().map(|s| s.0))
        .collect();
    let mount = note(&value["mount_id"]);
    let index = value["boss_index"].as_u64().filter(|i| (1..=3).contains(i));
    match (mount, index) {
        (Some(mount), Some(index))
            if only(value, &keys, &[])
                && sizes
                    .iter()
                    .all(|&(k, lo, hi, open)| number(&value[k], lo, hi, open).is_some()) =>
        {
            Ok((mount, index))
        }
        _ => Err(invalid("boss check")),
    }
}

const TOOL: [(&str, f64, f64, bool); 2] = [
    ("tool_radius_mm", 1., 30., false),
    ("approach_length_mm", 5., 300., false),
];
const FASTENER: [(&str, f64, f64, bool); 6] = [
    ("seated_head_offset_mm", 0., 100., false),
    ("head_diameter_mm", 0., 60., true),
    ("head_height_mm", 0., 60., true),
    ("shank_diameter_mm", 0., 60., true),
    ("shank_length_mm", 0., 150., true),
    ("insertion_travel_mm", 0., 300., true),
];

/// Measure and place a supplied cage or adapter STEP in a separate study, keeping
/// the source bytes (`project_task_mount_supplied_accessory`). Choose at most one
/// of the cylinder or capsule tool checks; a fastener check targets the same boss.
#[allow(clippy::too_many_arguments)]
pub fn project_task_mount_supplied_accessory(
    document: &Value,
    kind: &str,
    parameters: &Value,
    target: &Value,
    step: &[u8],
    corridor_check: Option<&Value>,
    capsule_check: Option<&Value>,
    fastener_check: Option<&Value>,
    resources: &Resources,
    root: &dyn Root,
) -> Result<Value, HostError> {
    if kind != "cage" && kind != "adapter" {
        return Err(refused("An accessory STEP kind must be cage or adapter."));
    }
    if corridor_check.is_some() && capsule_check.is_some() {
        return Err(refused(
            "Choose either the cylindrical or capsule approach check.",
        ));
    }
    let tool = corridor_check
        .or(capsule_check)
        .map(|c| boss_check(c, &TOOL))
        .transpose()?;
    let fastener = fastener_check
        .map(|c| boss_check(c, &FASTENER))
        .transpose()?;
    if let (Some(a), Some(b)) = (&tool, &fastener) {
        if a != b {
            return Err(refused(
                "Tool and fastener checks must target the same boss.",
            ));
        }
    }
    let original = normalize(document, resources)?;
    let target = target_datum(target)?;
    let mut tasks = Vec::new();
    if let Some((mount_id, boss_index)) = tool.as_ref().or(fastener.as_ref()) {
        // A fastener-only request still needs the nominal boss datum.
        let tool_check = corridor_check.or(capsule_check);
        let configuration = json!({
            "tool_radius_mm": tool_check.map_or(json!(1), |c| c["tool_radius_mm"].clone()),
            "approach_length_mm": tool_check.map_or(json!(5), |c| c["approach_length_mm"].clone()),
        });
        let report = run(
            "project.boss_access",
            json!({"document": original, "configuration": configuration}),
            resources,
        )?;
        let rows: Vec<&Value> = report["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["mount_id"] == json!(mount_id) && r["boss_index"] == json!(boss_index))
            .collect();
        let [row] = rows[..] else {
            return Err(refused(
                "The requested boss must exist exactly once in the saved project.",
            ));
        };
        let pose = (
            vector(&row["corridor"]["start_mm"]),
            vector(&row["corridor"]["end_mm"]),
            vector(&row["insertion_direction"]),
        );
        let (Some(start), Some(end), Some(direction)) = pose else {
            return Err(refused(
                "The requested boss has no valid resolved approach pose.",
            ));
        };
        let length = (0..3)
            .map(|i| (end[i] - start[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let axis: [f64; 3] = std::array::from_fn(|i| (end[i] - start[i]) / length);
        if !length.is_finite()
            || length <= 0.
            || (0..3).any(|i| (direction[i] + axis[i]).abs() > 1e-8)
        {
            return Err(refused(
                "The requested boss has no valid resolved approach pose.",
            ));
        }
        let corridor = json!({"mount_id": row["mount_id"], "boss_index": row["boss_index"],
            "insertion_direction": row["insertion_direction"],
            "cylinder": {"start_mm": start, "axis": axis, "length_mm": length, "radius_mm": row["corridor"]["radius_mm"]}});
        if corridor_check.is_some() {
            tasks.push(Check::Corridor(corridor.clone()));
        }
        if capsule_check.is_some() {
            tasks.push(Check::Capsule(corridor.clone()));
        }
        if let Some(check) = fastener_check {
            let d = |k: &str| check[k].as_f64().unwrap_or(0.);
            let offset = d("seated_head_offset_mm");
            let at = |o: f64| -> [f64; 3] { std::array::from_fn(|i| start[i] + o * axis[i]) };
            // Offset runs outward from the boss face to the underside of the seated
            // head; the shank extends the other way from that plane.
            let mut dimensions = check.clone();
            if let Some(d) = dimensions.as_object_mut() {
                d.remove("mount_id");
                d.remove("boss_index");
            }
            tasks.push(Check::Fastener(json!({
                "mount_id": row["mount_id"], "boss_index": row["boss_index"], "boss_face_mm": start,
                "insertion_direction": direction, "dimensions": dimensions,
                "seated_cylinders": {
                    "head": {"start_mm": at(offset), "axis": axis, "length_mm": d("head_height_mm"), "radius_mm": d("head_diameter_mm") / 2.},
                    "shank": {"start_mm": at(offset - d("shank_length_mm")), "axis": axis, "length_mm": d("shank_length_mm"), "radius_mm": d("shank_diameter_mm") / 2.},
                },
            })));
        }
    }
    let (solid, provenance) = supplied_solid(parameters, step, "supplied accessory")?;
    let measured = measurement(&solid, parameters, provenance)?;
    if measured["status"] != "passed" {
        return Err(refused(
            "The supplied accessory dimensions exceed the declared tolerance.",
        ));
    }
    let (placement, matrix) =
        place_datums(&parameters["metadata"]["datum"], &target, kind, resources)?;
    let name = format!("Supplied_{kind}_reference");
    let source = vec![("source.step", step.to_vec())];
    mount(
        &original,
        solid,
        &name,
        &matrix,
        &tasks,
        source,
        &format!("{kind}-reference"),
        resources,
        root,
        |study| {
            let mut report = study_report(study, &[("step", "reference.step"), ("source_step", "source.step")],
            "Static user-supplied reference body in a separate CAD study. Source and target datums and rights are declared. The project and its modeled mounts are unchanged. Physical fit, bolt access, clearance, mating and strength are unevaluated.");
            report["kind"] = json!(kind);
            report["measurement"] = measured;
            report["placement"] = placement;
            report["target_datum"] = target;
            report["matrix_row_major_3x4"] = json!(matrix);
            report
        },
    )
}

// ---------- Catalog reference ----------

/// Reviewed bundled assets (Python `catalog_assets._BUNDLED`): files under the
/// asset store and their SHA-256. Paths are code-owned, never from input.
const BUNDLED: [(&str, &str, &str, &str, &str); 1] = [(
    "openframe-dl0009-v02",
    "openframe-dl0009-v02/DL0009-as-assembled.step",
    "26465fba92b453523d1657ee933abcee0f24c38146b4bde59b65f7f5793b3519",
    "openframe-dl0009-v02/LICENSE.txt",
    "30f68063db64f7ef5b550c9b29c52a74e4680e28945c2e97d7f4853841507a07",
)];

/// The reviewed assets' files, by their path under the asset store
/// (`openframe-dl0009-v02/LICENSE.txt`); None when a file is not there.
pub type Assets<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// The reviewed catalog component, its checked STEP bytes and licence, read
/// through `assets`.
fn bundled_asset(
    component_id: &str,
    catalog: &Value,
    assets: Assets,
) -> Result<(Value, Vec<u8>, Vec<u8>), HostError> {
    let Some(&(_, asset, asset_sha, license, license_sha)) =
        BUNDLED.iter().find(|b| b.0 == component_id)
    else {
        return Err(refused("Unknown bundled asset component ID"));
    };
    let matches: Vec<&Value> = catalog["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["id"] == component_id)
        .collect();
    let [component] = matches[..] else {
        return Err(failed(
            "Bundled asset component is missing or duplicated in the catalog",
        ));
    };
    if component["geometry_quality"] != "exact_asset" || component["asset"]["sha256"] != asset_sha {
        return Err(failed(
            "Bundled asset metadata does not match the reviewed record",
        ));
    }
    let read =
        |file: &str| assets(file).ok_or_else(|| failed("Bundled asset resource is unavailable"));
    let (data, notice) = (read(asset)?, read(license)?);
    asset_verify::verify_asset_bytes(&data, &component["asset"], true)
        .map_err(|e| failed(e.to_string()))?;
    if sha256_hex(&notice) != license_sha {
        return Err(failed(
            "Bundled asset license SHA-256 does not match the reviewed notice",
        ));
    }
    Ok((component.clone(), data, notice))
}

/// The one closed solid of a reviewed asset. The hash pins the bytes, but the reader
/// wraps even an open sewn shell in a solid, so closure is checked here as for a
/// supplied STEP (defence in depth against a later catalog update or reader change).
fn bundled_solid(data: &[u8]) -> Result<Solid, HostError> {
    let mut solids = kernel::read(data).map_err(failed)?;
    match solids.pop() {
        Some(solid) if solids.is_empty() && kernel::is_closed(&solid) => Ok(solid),
        _ => Err(failed("The bundled asset is not one closed solid.")),
    }
}

/// Place a reviewed bundled STEP (`openframe-dl0009-v02`) at the project's left
/// rear axle in a separate study, with its licence next to the outputs
/// (`project_task_mount_catalog_reference`). `catalog` is the bundled catalog and
/// `assets` reads the files of the asset store.
#[allow(clippy::too_many_arguments)]
pub fn project_task_mount_catalog_reference(
    document: &Value,
    component_id: &str,
    target: &str,
    catalog: &Value,
    assets: Assets,
    resources: &Resources,
    root: &dyn Root,
) -> Result<Value, HostError> {
    let (component, data, notice) = bundled_asset(component_id, catalog, assets)?;
    if target != "rear_axle_left"
        || component["kind"] != "dropout"
        || component["interfaces"]["study_reference_target"] != target
    {
        return Err(refused(
            "The reviewed component is unavailable for this reference target.",
        ));
    }
    let original = normalize(document, resources)?;
    let plan = run("project.cad_plan", json!({"document": original}), resources)?;
    let geometry = original.get("frame").unwrap_or(&original);
    let (Some([x, y, z]), Some(old)) = (
        vector(&plan["datums"]["rear_axle"]["origin_mm"]),
        geometry["geometry"]["rear_old"].as_f64(),
    ) else {
        return Err(failed("The project has no rear axle datum."));
    };
    let point = [x, y + old / 2., z];
    // Rows are the source axes; each translation sends the source origin to the point.
    let datum = &component["asset"]["datum"];
    let origin = vector(&datum["origin_mm"]).unwrap_or_default();
    let mut matrix = [0.; 12];
    for (i, key) in ["x_axis", "y_axis", "z_axis"].into_iter().enumerate() {
        let axis = vector(&datum[key]).unwrap_or_default();
        matrix[4 * i..4 * i + 3].copy_from_slice(&axis);
        matrix[4 * i + 3] = point[i] - (0..3).map(|j| axis[j] * origin[j]).sum::<f64>();
    }
    let solid = bundled_solid(&data)?;
    mount(
        &original,
        solid,
        component_id,
        &matrix,
        &[],
        vec![("LICENSE.txt", notice)],
        "reference",
        resources,
        root,
        |study| {
            let mut report = study_report(study, &[("step", "reference.step"), ("license", "LICENSE.txt")],
            "Nominal datum-aligned research reference. Physical fit, clearance and strength are unevaluated.");
            report["component"] = component;
            report["target"] = json!(target);
            report["target_point_mm"] = json!(point);
            report["matrix_row_major_3x4"] = json!(matrix);
            report
        },
    )
}

// ---------- Tube interior sections ----------

fn section_input(message: &str) -> HostError {
    HostError::new("invalid_section", message)
}

fn section_failed(message: impl Into<String>) -> HostError {
    HostError::new("section_failed", message)
}

/// A build folder of [crate::cad_build] whose files all match its manifest and
/// whose engine is this one.
struct Bundle {
    plan: Value,
    validation: Value,
    step: Vec<u8>,
    manifest_sha256: String,
}

/// The artifacts a section check reads, the only ones it accepts in a manifest, and the
/// most all of them may hold together; a manifest cannot make it keep more.
const BUNDLE_ARTIFACTS: [&str; 4] = [
    "document.json",
    "plan.json",
    "frame.step",
    "validation.json",
];
const MAX_BUNDLE_BYTES: u64 = 256 << 20;
const MAX_MANIFEST_BYTES: u64 = 1 << 20;

/// One file of the bundle, opened relative to the authorised folder handle (so a path
/// swapped after the check is never followed), not through a symlink, and read only if
/// the opened file is a regular file within `limit`.
fn read_bundle_file(folder: &Dir, name: &str, limit: u64) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind, Read};
    let refused = || Error::from(ErrorKind::InvalidData);
    let mut options = OpenOptions::new();
    options.read(true);
    // The name as the handle holds it, before opening: a symlink is refused here on every
    // platform, because not every one honours NOFOLLOW through the handle (macOS resolves
    // the last component itself) and Windows has no such flag.
    let named = folder.symlink_metadata(name)?;
    if !named.is_file() {
        return Err(refused());
    }
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        // NONBLOCK: opening a FIFO swapped in for a file must not wait for a writer;
        // the regular-file check below then refuses it.
        let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
        options.custom_flags(flags.bits() as i32);
    }
    let file = folder.open_with(name, &options)?;
    let metadata = file.metadata()?;
    // The file opened is the file named (not one swapped in between the two).
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        if (named.dev(), named.ino()) != (metadata.dev(), metadata.ino()) {
            return Err(refused());
        }
    }
    if !metadata.is_file() || metadata.len() > limit {
        return Err(refused());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(refused());
    }
    Ok(bytes)
}

fn bundle(folder: &Dir) -> Result<Bundle, HostError> {
    bundle_within(folder, MAX_BUNDLE_BYTES)
}

/// The bundle of `folder`, whose artifacts hold at most `budget` bytes together.
fn bundle_within(folder: &Dir, mut budget: u64) -> Result<Bundle, HostError> {
    let invalid =
        |reason: &str| section_failed(format!("Invalid or incompatible CAD bundle: {reason}"));
    let manifest_bytes = read_bundle_file(folder, "manifest.json", MAX_MANIFEST_BYTES)
        .map_err(|_| invalid("no manifest"))?;
    let manifest: Value =
        serde_json::from_slice(&manifest_bytes).map_err(|_| invalid("unreadable manifest"))?;
    let engine = bikecraft_core::engine_metadata();
    if ["contract_version", "engine", "generator_versions"]
        .iter()
        .any(|k| manifest[*k] != engine[*k])
    {
        return Err(invalid("built by another engine"));
    }
    let mut files = std::collections::HashMap::new();
    for (name, entry) in manifest["artifacts"].as_object().into_iter().flatten() {
        if !BUNDLE_ARTIFACTS.contains(&name.as_str()) {
            return Err(invalid("unexpected artifact"));
        }
        let bytes =
            read_bundle_file(folder, name, budget).map_err(|_| invalid("unreadable artifact"))?;
        budget -= bytes.len() as u64;
        if entry["bytes"] != json!(bytes.len()) || entry["sha256"] != sha256_hex(&bytes) {
            return Err(section_failed(format!(
                "Source artifact integrity failed: {name}"
            )));
        }
        files.insert(name.as_str(), bytes);
    }
    let mut take = |name: &str| {
        files
            .remove(name)
            .ok_or_else(|| invalid("missing artifact"))
    };
    let document = take("document.json")?;
    if manifest["document_sha256"] != sha256_hex(&document) {
        return Err(section_failed("Source document integrity failed"));
    }
    let json =
        |bytes: Vec<u8>| serde_json::from_slice(&bytes).map_err(|_| invalid("unreadable report"));
    Ok(Bundle {
        plan: json(take("plan.json")?)?,
        validation: json(take("validation.json")?)?,
        step: take("frame.step")?,
        manifest_sha256: sha256_hex(&manifest_bytes),
    })
}

/// A straight round tube of linear outer taper, as the plan's revolution body
/// describes it: ends, length and the outer and inner radius at an arclength.
struct Tube {
    start: [f64; 3],
    axis: [f64; 3],
    length: f64,
    outer: Vec<[f64; 2]>,
    inner: Vec<[f64; 2]>,
}

impl Tube {
    fn from_plan(plan: &Value, role: &str) -> Result<Self, HostError> {
        let unsupported = || section_input("Requires an uncut straight tapered round custom tube");
        let body = plan["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|b| b["name"] == role)
            .ok_or_else(unsupported)?;
        let profile: Vec<[f64; 2]> =
            serde_json::from_value(body["profile"].clone()).map_err(|_| unsupported())?;
        let (Some(start), Some(end)) = (vector(&body["start"]), vector(&body["end"])) else {
            return Err(unsupported());
        };
        if body["kind"] != "revolution"
            || !only(body, &["name", "kind", "start", "end", "profile"], &[])
            || profile.len() < 4
            || !profile.len().is_multiple_of(2)
        {
            return Err(unsupported());
        }
        let length = (0..3)
            .map(|i| (end[i] - start[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        let (outer, inner) = profile.split_at(profile.len() / 2);
        let mut inner = inner.to_vec();
        inner.reverse();
        let (first, last) = (outer[0][1], outer[outer.len() - 1][1]);
        let linear = outer
            .iter()
            .all(|p| (p[1] - (first + (last - first) * p[0] / length)).abs() <= 1e-8);
        let same_stations = outer
            .iter()
            .zip(&inner)
            .all(|(a, b)| (a[0] - b[0]).abs() <= 1e-9 && b[1] < a[1]);
        if !linear
            || (last - first).abs() <= 1e-8
            || !same_stations
            || outer[0][0].abs() > 1e-9
            || (outer[outer.len() - 1][0] - length).abs() > 1e-6
        {
            return Err(unsupported());
        }
        Ok(Self {
            start,
            axis: std::array::from_fn(|i| (end[i] - start[i]) / length),
            length,
            outer: outer.to_vec(),
            inner,
        })
    }

    fn at(&self, s: f64) -> [f64; 3] {
        std::array::from_fn(|i| self.start[i] + s * self.axis[i])
    }

    /// Outer and inner radius at arclength `s`.
    fn radii(&self, s: f64) -> (f64, f64) {
        let lerp = |points: &[[f64; 2]]| {
            // The far end is computed from the body's ends and can sit a rounding error
            // beyond the last station; it still lies on the last segment.
            let s = s.clamp(points[0][0], points[points.len() - 1][0]);
            let i = points
                .windows(2)
                .position(|w| w[0][0] <= s && s <= w[1][0])
                .unwrap_or(0);
            let (a, b) = (points[i], points[i + 1]);
            a[1] + (b[1] - a[1]) * (s - a[0]) / (b[0] - a[0])
        };
        (lerp(&self.outer), lerp(&self.inner))
    }
}

const SECTION_TOLERANCE_MM: f64 = 0.001;

/// Check the planar annulus of `piece` at arclength `s`, as Python's
/// `verify_round_end_sections` checks each end of a split body.
fn annulus(piece: &Solid, tube: &Tube, s: f64, end: usize) -> Result<Value, HostError> {
    let center = tube.at(s);
    let (outer, inner) = tube.radii(s);
    let tolerance = SECTION_TOLERANCE_MM;
    let expected_area = std::f64::consts::PI * (outer * outer - inner * inner);
    let faces = kernel::section_faces(piece, center, tube.axis, tolerance);
    let [face] = faces[..] else {
        return Err(section_failed(format!(
            "end {end} lacks the expected planar annulus"
        )));
    };
    if (face.inner_radius_mm - inner).abs() > tolerance
        || (face.outer_radius_mm - outer).abs() > tolerance
        || face.off_circle_mm > tolerance
        || face.off_plane_mm > tolerance
        || (face.area_mm2 - expected_area).abs() > 2. * std::f64::consts::PI * outer * tolerance
    {
        return Err(section_failed(format!(
            "end {end} rim is not the expected circle"
        )));
    }
    Ok(
        json!({"end": end, "center_mm": center, "inner_radius_mm": inner, "outer_radius_mm": outer,
              "wall_mm": outer - inner, "analytic_section_area_mm2": expected_area,
              "measured_face_area_mm2": face.area_mm2, "measured_inner_radius_mm": face.inner_radius_mm,
              "measured_outer_radius_mm": face.outer_radius_mm, "tolerance_mm": tolerance, "passed": true}),
    )
}

fn check_fraction(fraction: f64) -> Result<(), HostError> {
    if fraction.is_finite() && (0.05..=0.95).contains(&fraction) {
        Ok(())
    } else {
        Err(section_input(
            "Section fraction must be between 0.05 and 0.95",
        ))
    }
}

fn check_role(role: &str) -> Result<(), HostError> {
    match role {
        "top_tube" | "down_tube" | "seat_tube" => Ok(()),
        _ => Err(section_input("Choose top_tube, down_tube or seat_tube")),
    }
}

/// The tube body of a bundle's STEP, as the validation report places it.
fn tube_solid(source: &Bundle, role: &str) -> Result<Solid, HostError> {
    let bodies = source.validation["bodies"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let index = bodies
        .iter()
        .position(|b| b["name"] == role)
        .ok_or_else(|| section_failed("No unambiguous verified body"))?;
    let mut solids = kernel::read(&source.step).map_err(section_failed)?;
    if solids.len() != bodies.len() {
        return Err(section_failed(
            "The bundle STEP does not match its validation report",
        ));
    }
    let solid = solids.swap_remove(index);
    let expected = bodies[index]["reopened_volume_mm3"]
        .as_f64()
        .unwrap_or(f64::NAN);
    // A missing volume (NaN) fails too.
    let matches = (solid.volume() - expected).abs() <= 1e-9 * expected;
    if !matches {
        return Err(section_failed(
            "The bundle STEP does not match its validation report",
        ));
    }
    Ok(solid)
}

fn witness(
    source: &Bundle,
    tube: &Tube,
    solid: &Solid,
    role: &str,
    fraction: f64,
) -> Result<Value, HostError> {
    let station = tube.length * fraction;
    let center = tube.at(station);
    let [left, right] = kernel::split(solid, center, tube.axis).map_err(section_failed)?;
    // Python requires one closed shell per half.
    let (left, right) = match (&left[..], &right[..]) {
        ([l], [r]) if kernel::is_closed(l) && kernel::is_closed(r) => (l, r),
        _ => {
            return Err(section_failed(
                "The CAD split did not produce exactly two unambiguous closed bodies",
            ))
        }
    };
    if (left.volume() + right.volume() - solid.volume()).abs() > 1e-6 * solid.volume() {
        return Err(section_failed("Split changed the tube volume"));
    }
    // Each half keeps its own tube end; the shared section faces both ways.
    let left_ends = [
        annulus(left, tube, 0., 0)?,
        annulus(left, tube, station, 1)?,
    ];
    let right_ends = [
        annulus(right, tube, station, 0)?,
        annulus(right, tube, tube.length, 1)?,
    ];
    Ok(json!({
        "body": external_body(role), "fraction": fraction, "station_mm": station, "center_mm": center,
        "step": {"left": left_ends[1], "right": right_ends[0], "passed": true},
        "source_manifest_sha256": source.manifest_sha256, "radial_wall_tolerance_mm": 0.002,
        "scope": "Single split section only; not a minimum-wall proof over the tube or a structural qualification.",
    }))
}

/// Split the tube `role` of a verified build folder (`cad_build`) at `fraction`
/// of its length and check the section annulus on both halves (`tube_interior_check`).
/// Nothing is written.
pub fn tube_interior_check(
    bundle_folder: &Dir,
    role: &str,
    fraction: f64,
) -> Result<Value, HostError> {
    check_role(role)?;
    check_fraction(fraction)?;
    let source = bundle(bundle_folder)?;
    let tube = Tube::from_plan(&source.plan, role)?;
    let solid = tube_solid(&source, role)?;
    witness(&source, &tube, &solid, role, fraction)
}

/// Independent section witnesses at 1 to 8 distinct fractions; a failed section
/// is reported as unverified, never as a measurement (`tube_interior_check_stations`).
pub fn tube_interior_check_stations(
    bundle_folder: &Dir,
    role: &str,
    fractions: &[f64],
) -> Result<Value, HostError> {
    if !(1..=8).contains(&fractions.len()) {
        return Err(section_input("Choose between 1 and 8 section fractions"));
    }
    check_role(role)?;
    fractions.iter().try_for_each(|&f| check_fraction(f))?;
    let source = bundle(bundle_folder)?;
    let tube = Tube::from_plan(&source.plan, role)?;
    if fractions
        .iter()
        .enumerate()
        .any(|(i, f)| fractions[..i].contains(f))
    {
        return Err(section_input("Section fractions must be distinct"));
    }
    let solid = tube_solid(&source, role)?;
    let stations: Vec<Value> = fractions
        .iter()
        .map(
            |&fraction| match witness(&source, &tube, &solid, role, fraction) {
                Ok(witness) => {
                    json!({"fraction": fraction, "status": "verified", "witness": witness})
                }
                Err(e) => {
                    json!({"fraction": fraction, "status": "unverified", "reason": e.message})
                }
            },
        )
        .collect();
    Ok(json!({
        "body": external_body(role), "source_manifest_sha256": source.manifest_sha256, "stations": stations,
        "scope": "Independent sampled sections only; unverified stations are not measurements. No global minimum-wall proof or structural qualification.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const YOKE: &[u8] = include_bytes!("../tests/fixtures/cad_tasks/yoke.step");

    #[test]
    fn sections_report_pythons_body_names() {
        // The role input stays `seat_tube`; Python returns the CAD body `seat_tube_CUSTOM`.
        assert_eq!(external_body("seat_tube"), "seat_tube_CUSTOM");
        assert_eq!(external_body("top_tube"), "top_tube");
        assert_eq!(external_body("down_tube"), "down_tube");
    }

    #[test]
    fn a_mount_that_cannot_clean_up_names_the_folder_it_left() {
        use crate::cad_build::{strand_staging, OutputDirectory};
        use cap_std::ambient_authority;
        use std::path::Path;

        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixtures: Value = serde_json::from_slice(
            &std::fs::read(repo.join("crates/bikecraft-host/tests/fixtures/cad_tasks/python.json"))
                .unwrap(),
        )
        .unwrap();
        let inputs = &fixtures["cases"]["yoke_road"]["inputs"];
        let document: Value = serde_json::from_slice(
            &std::fs::read(repo.join(inputs["document"].as_str().unwrap())).unwrap(),
        )
        .unwrap();
        let catalog: Value = serde_json::from_slice(
            &std::fs::read(repo.join("src/bikecraft/data/catalog.json")).unwrap(),
        )
        .unwrap();
        let step = std::fs::read(
            repo.join("crates/bikecraft-host/tests/fixtures/cad_tasks")
                .join(inputs["step"].as_str().unwrap()),
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        let root = || {
            Ok(OutputDirectory {
                dir: Dir::open_ambient_dir(out.path(), ambient_authority()).unwrap(),
                path: out.path().to_owned(),
            })
        };
        strand_staging(true);
        let error = project_task_mount_supplied_yoke(
            &document,
            &inputs["parameters"],
            &inputs["target"],
            &step,
            YokeChecks::default(),
            &Resources::from_catalog(&catalog).unwrap(),
            &root,
        )
        .unwrap_err();
        strand_staging(false);
        let left: Vec<_> = std::fs::read_dir(out.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(left.len(), 1);
        assert_eq!(error.key, "task_failed");
        assert_eq!(
            error.message,
            format!(
                "Could not write the build files, and could not remove the unfinished folder {}.",
                left[0].display()
            )
        );
    }

    #[test]
    fn a_bundle_cannot_hold_more_than_its_byte_budget() {
        use cap_std::ambient_authority;
        let temp = tempfile::tempdir().unwrap();
        let engine = bikecraft_core::engine_metadata();
        let files = [
            ("document.json", "{}"),
            ("plan.json", "{}"),
            ("frame.step", "ISO-10303-21;"),
            ("validation.json", "{}"),
        ];
        let mut artifacts = Map::new();
        for (name, text) in files {
            std::fs::write(temp.path().join(name), text).unwrap();
            artifacts.insert(
                name.to_owned(),
                json!({"bytes": text.len(), "sha256": sha256_hex(text.as_bytes())}),
            );
        }
        let manifest = json!({
            "contract_version": engine["contract_version"], "engine": engine["engine"],
            "generator_versions": engine["generator_versions"], "artifacts": artifacts,
            "document_sha256": sha256_hex(b"{}"),
        });
        std::fs::write(temp.path().join("manifest.json"), manifest.to_string()).unwrap();
        let folder = Dir::open_ambient_dir(temp.path(), ambient_authority()).unwrap();
        let total = files.iter().map(|(_, text)| text.len() as u64).sum::<u64>();
        assert!(bundle_within(&folder, total).is_ok());
        let error = bundle_within(&folder, total - 1).map(|_| ()).unwrap_err();
        assert!(error.message.contains("unreadable artifact"), "{error:?}");
    }

    #[test]
    fn a_bundled_asset_must_be_one_closed_solid() {
        assert!(bundled_solid(YOKE).is_ok());
        // The same file with its closed shell missing a face reads as one solid.
        let text = std::str::from_utf8(YOKE).unwrap();
        let shell = text.find("CLOSED_SHELL(").unwrap();
        let end = shell + text[shell..].find("));").unwrap();
        let last = shell + text[shell..end].rfind(",#").unwrap();
        let open = format!("{}{}", &text[..last], &text[end..]);
        assert_eq!(kernel::read(open.as_bytes()).unwrap().len(), 1);
        let error = bundled_solid(open.as_bytes()).unwrap_err();
        assert_eq!(error.key, "task_failed");
        assert_eq!(error.message, "The bundled asset is not one closed solid.");
        assert!(bundled_solid(b"not a STEP file").is_err());
    }
}
