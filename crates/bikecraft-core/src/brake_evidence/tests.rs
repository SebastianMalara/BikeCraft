use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::{brake_mount_check, CHECKS, INVALID_ARGUMENTS};

struct Golden {
    name: String,
    tool: String,
    arguments: Value,
    expected: Value,
    expected_error: Option<String>,
    /// FastMCP rewrote a string argument before the Python tool saw it: the MCP side does that, not core.
    fastmcp_decodes: bool,
}

fn goldens() -> Vec<Golden> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mcp_parity/brake_mount_check");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("fixture folder")
        .map(|e| e.expect("entry").path())
        .collect();
    files.sort();
    files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| {
            let document: Value =
                serde_json::from_str(&fs::read_to_string(&path).expect("fixture")).expect("json");
            Golden {
                name: path
                    .file_stem()
                    .expect("name")
                    .to_string_lossy()
                    .into_owned(),
                tool: document["python_tool"]
                    .as_str()
                    .expect("python_tool")
                    .to_owned(),
                arguments: document["arguments"].clone(),
                expected: document["expected"].clone(),
                expected_error: document["expected_error"].as_str().map(str::to_owned),
                fastmcp_decodes: document["fastmcp_decodes"].as_bool().unwrap_or(false),
            }
        })
        .collect()
}

#[test]
fn every_python_golden_is_reproduced_exactly() {
    // The fixtures FastMCP decodes are run through `bikecraft-core-cli`'s `fastmcp` helper and core together.
    let goldens: Vec<_> = goldens()
        .into_iter()
        .filter(|golden| !golden.fastmcp_decodes)
        .collect();
    let mut failures = Vec::new();
    for golden in &goldens {
        let actual = brake_mount_check(&golden.tool, &golden.arguments);
        let matches = match (&actual, &golden.expected_error) {
            (Ok(value), None) => *value == golden.expected,
            (Err(message), Some(expected)) => message == expected,
            _ => false,
        };
        if !matches {
            let shown = match actual {
                Ok(value) => serde_json::to_string_pretty(&value).expect("pretty"),
                Err(message) => format!("error: {message}"),
            };
            failures.push(format!(
                "{}\n--- rust\n{shown}\n--- python\n{}",
                golden.name, golden.expected
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} fixtures differ:\n{}",
        failures.len(),
        goldens.len(),
        failures.join("\n\n")
    );
}

#[test]
fn core_reads_structured_arguments_only() {
    let reading = json!({"projection_mm": 6.0, "uncertainty_mm": 0.1, "evidence": "caliper"});
    let configuration = "sram_rear_flat_mount_fd0";
    let structured = json!({"configuration": configuration, "bolt_1": reading, "bolt_2": reading});
    assert_eq!(
        brake_mount_check("brake_bolt_projection_check", &structured).unwrap()["status"],
        "within"
    );
    // A model given as JSON text is not an object here: decoding it is the MCP side's job.
    let as_text =
        json!({"configuration": configuration, "bolt_1": reading.to_string(), "bolt_2": reading});
    assert_eq!(
        brake_mount_check("brake_bolt_projection_check", &as_text).unwrap_err(),
        INVALID_ARGUMENTS
    );
    // The text "null" is plain text: it is not a missing argument.
    let spacing = json!({"spacing_mm": 80.0, "uncertainty_mm": 0.5, "evidence": "null"});
    assert_eq!(
        brake_mount_check("brake_boss_spacing_check", &spacing).unwrap()["measurement"]["evidence"],
        "null"
    );
}

/// Every model parameter a check has is refused as a positional array. The parameters are found from the
/// fixtures: each object-valued argument is replaced by the list of its values, which serde alone would
/// read as the model's fields in order. A check whose list of model parameters lost one would accept it.
#[test]
fn every_model_parameter_refuses_a_positional_array() {
    let mut tried = BTreeMap::new();
    for golden in goldens()
        .into_iter()
        .filter(|g| !g.fastmcp_decodes && g.expected_error.is_none())
    {
        // `extra` is an argument no check has, and one fixture sends a `datums` the rear IS check does not have.
        let ignored = golden.name.contains("known_field_named_like");
        for (key, value) in golden.arguments.as_object().into_iter().flatten() {
            let Some(fields) = value.as_object().filter(|_| key != "extra" && !ignored) else {
                continue;
            };
            let mut positional = golden.arguments.clone();
            positional[key] = Value::Array(fields.values().cloned().collect());
            let result = brake_mount_check(&golden.tool, &positional);
            assert_eq!(
                result.unwrap_err(),
                INVALID_ARGUMENTS,
                "{}: `{key}` read as an array",
                golden.name
            );
            tried.insert((golden.tool.clone(), key.clone()), ());
        }
    }
    assert_eq!(tried.len(), 17, "the checks have 17 model parameters");
}

#[test]
fn every_check_has_results_and_refusals_in_every_status() {
    let mut per_check: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut statuses: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for golden in goldens() {
        let entry = per_check.entry(golden.tool.clone()).or_default();
        if golden.expected_error.is_some() {
            entry.1 += 1;
        } else {
            entry.0 += 1;
            if let Some(status) = golden.expected["status"].as_str() {
                statuses
                    .entry(golden.tool)
                    .or_default()
                    .push(status.to_owned());
            }
        }
    }
    for check in CHECKS {
        let (results, refusals) = per_check.get(check).copied().unwrap_or_default();
        assert!(
            results >= 9 && refusals >= 2,
            "{check}: {results} results, {refusals} refusals"
        );
    }
    // Checks that classify a reading must show every outcome they can produce.
    for check in [
        "brake_boss_spacing_check",
        "brake_paul_racer_reach_check",
        "brake_bolt_projection_check",
        "brake_post_mount_thread_check",
        "brake_front_flat_thru_slots",
        "brake_is_rear_mount_report",
        "brake_is_fork_hole_check",
        "brake_is_fork_thickness_check",
        "brake_is_fork_axle_check",
        "brake_zipp_rotor_seat_check",
        "brake_rear_flat_mount_thickness",
    ] {
        for status in ["within", "outside", "unknown"] {
            assert!(
                statuses[check].iter().any(|s| s == status),
                "{check} lacks a '{status}' fixture"
            );
        }
    }
    for status in ["nominal_in_interval", "nominal_outside_interval", "unknown"] {
        assert!(statuses["brake_post_mount_lateral_check"]
            .iter()
            .any(|s| s == status));
    }
    for check in [
        "brake_rear_flat_mount_height",
        "brake_rear_flat_mount_lateral",
        "brake_front_flat_mount_bracket",
    ] {
        for status in ["measured", "unknown"] {
            assert!(
                statuses[check].iter().any(|s| s == status),
                "{check} lacks a '{status}' fixture"
            );
        }
    }
}

#[test]
fn unknown_check_and_bad_shapes_are_refused() {
    assert!(brake_mount_check("brake_nothing", &json!({}))
        .unwrap_err()
        .starts_with("Unknown BikeCraft tool"));
    assert_eq!(
        brake_mount_check("brake_boss_spacing_check", &json!([1])).unwrap_err(),
        INVALID_ARGUMENTS
    );
    assert_eq!(
        brake_mount_check("brake_rear_flat_mount_height", &json!({})).unwrap_err(),
        INVALID_ARGUMENTS
    );
    // The arguments are one object: an array is never read as positional fields.
    for check in CHECKS {
        assert_eq!(
            brake_mount_check(check, &json!([80.0, 0.5, "caliper"])).unwrap_err(),
            INVALID_ARGUMENTS,
            "{check}"
        );
    }
    // No arguments at all is a valid, empty reading.
    assert_eq!(
        brake_mount_check("brake_boss_spacing_check", &Value::Null).unwrap()["status"],
        "unknown"
    );
}
