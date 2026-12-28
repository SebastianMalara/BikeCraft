//! Reproducible project checks using the same operations as the editor.

use bikecraft_core::Resources;
use serde_json::{json, Value};

use crate::{archive::MAX_DOCUMENT_BYTES, json::canonical, run, HostError};

fn input_error(message: &'static str) -> HostError {
    HostError::new("task_input", message)
}

fn assembly(document: &Value, resources: &Resources) -> Result<Value, HostError> {
    if document.get("assembly_version").is_none() {
        return Err(input_error("This task requires an existing assembly."));
    }
    run("assembly.solve", json!({"document": document}), resources)
}

fn vector(value: &Value) -> Result<[f64; 3], HostError> {
    serde_json::from_value(value.clone())
        .map_err(|_| HostError::new("geometry_error", "Expected an assembly datum."))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length([x, y, z]: [f64; 3]) -> f64 {
    x.hypot(y).hypot(z)
}

fn stem(
    document: &Value,
    parameters: &Value,
    resources: &Resources,
) -> Result<(Value, Value), HostError> {
    if !document["front_end"].is_object() {
        return Err(input_error("Mount a front end before changing the stem."));
    }
    let previous = assembly(document, resources)?;
    let wanted_length = parameters["length_mm"]
        .as_f64()
        .ok_or_else(|| HostError::new("task_invalid", "Expected a stem length."))?;
    let angle = parameters["angle_deg"].as_f64();
    let mut changes = json!({"stem_length_mm": wanted_length});
    if let Some(angle) = angle {
        changes["stem_angle_deg"] = json!(angle);
    }
    let result = run(
        "assembly.front_end",
        json!({"document": document, "changes": changes}),
        resources,
    )?;
    let updated = &result["document"];
    let solved = assembly(updated, resources)?;
    let datums = &solved["front_end"]["datums"];
    let original = &previous["front_end"]["datums"];
    let clamp = vector(&datums["stem_center"])?;
    let bar = vector(&datums["handlebar_center"])?;
    let stem = sub(bar, clamp);
    let [x, y, z] = vector(&solved["geometry"]["steering_axis"])?;
    let measured_length = length(stem);
    let along = stem[0] * x + stem[1] * y + stem[2] * z;
    let forward = stem[0] * z - stem[2] * x;
    let measured_angle = along.atan2(forward).to_degrees();
    let wanted_angle = angle
        .or_else(|| document["front_end"]["stem_angle_deg"].as_f64())
        .ok_or_else(|| HostError::new("geometry_error", "Expected the original stem angle."))?;
    let frame_unchanged = updated["frame"] == document["frame"];
    let clamp_unchanged = length(sub(clamp, vector(&original["stem_center"])?)) <= 1e-8;
    let passed = (measured_length - wanted_length).abs() <= 1e-8
        && (measured_angle - wanted_angle).abs() <= 1e-8
        && frame_unchanged
        && clamp_unchanged;
    Ok((
        updated.clone(),
        json!({
            "status": if passed { "passed" } else { "failed" },
            "expected_length_mm": wanted_length,
            "length_mm": measured_length,
            "expected_angle_deg": wanted_angle,
            "angle_deg": measured_angle,
            "frame_unchanged": frame_unchanged,
            "steerer_clamp_unchanged": clamp_unchanged,
            "handlebar_displacement_mm": sub(bar, vector(&original["handlebar_center"])?),
            "scope": "Stem centerline and handlebar clamp displacement in the nominal assembly.",
        }),
    ))
}

fn cage(
    document: &Value,
    parameters: &Value,
    resources: &Resources,
) -> Result<(Value, Value), HostError> {
    let solved = assembly(document, resources)?;
    let mount = solved["accessories"]["mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|mount| mount["id"] == parameters["mount_id"])
        .ok_or_else(|| input_error("The project does not contain that accessory mount."))?;
    let status = match mount["equipment_status"].as_str() {
        Some("aligned") => "passed",
        Some("incompatible") => "failed",
        Some("bosses_only") => "not_evaluated",
        _ => {
            return Err(HostError::new(
                "geometry_error",
                "Expected a resolved cage status.",
            ))
        }
    };
    let faces: Vec<_> = mount["bosses"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|boss| &boss["face_mm"])
        .collect();
    Ok((
        document.clone(),
        json!({
            "status": status,
            "equipment_status": mount["equipment_status"],
            "mount_id": mount["id"],
            "boss_count": faces.len(),
            "center_error_mm": mount["max_center_error_mm"],
            "axis_error_deg": mount["max_axis_error_deg"],
            "max_center_error_mm": 0.5,
            "max_axis_error_deg": 2,
            "boss_faces_mm": faces,
            "scope": "Nominal boss alignment for the generic cage. Clearance and load capacity are outside this check.",
        }),
    ))
}

/// Produce a report without writing or adopting the proposed document.
/// The MCP registry validates the task's parameters and context first.
pub fn report(
    task: &str,
    document: &Value,
    parameters: &Value,
    context: &Value,
    resources: &Resources,
) -> Result<Value, HostError> {
    let mut notes = serde_json::Map::new();
    for field in ["decisions", "assumptions", "sources"] {
        let list = context[field]
            .as_array()
            .into_iter()
            .flatten()
            .map(bounded_note)
            .collect::<Result<Vec<_>, _>>()?;
        notes.insert(field.to_owned(), json!(list));
    }
    if canonical(document).len() > MAX_DOCUMENT_BYTES {
        return Err(input_error(
            "Il progetto supera il limite di 512 kB dell’archivio.",
        ));
    }
    let original = run(
        "document.normalize",
        json!({"document":document}),
        resources,
    )?["document"]
        .take();
    let mut parameters = parameters.clone();
    let (updated, evidence) = match task {
        "change_stem" => {
            if parameters.get("angle_deg").is_none() {
                parameters["angle_deg"] = Value::Null;
            }
            stem(&original, &parameters, resources)?
        }
        "check_cage" => {
            parameters["mount_id"] = bounded_note(&parameters["mount_id"])?;
            cage(&original, &parameters, resources)?
        }
        _ => return Err(input_error("Unknown project task.")),
    };
    let mut metadata = bikecraft_core::engine_metadata();
    let mut core = metadata["engine"].take();
    core["generator_versions"] = metadata["generator_versions"].take();
    Ok(json!({
        "schema_version": 1,
        "task": task,
        "parameters": parameters,
        "context": notes,
        "core": core,
        "input_document": original,
        "document": updated,
        "document_changed": original != updated,
        "evidence": evidence,
        "step_sha256": null,
    }))
}

fn bounded_note(value: &Value) -> Result<Value, HostError> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty() && text.chars().count() <= 1000)
        .map(|text| json!(text))
        .ok_or_else(|| HostError::new("task_invalid", "Invalid task note."))
}
