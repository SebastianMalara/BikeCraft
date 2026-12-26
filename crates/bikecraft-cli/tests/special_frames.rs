use std::{fs, path::Path, process::Command};

use serde_json::{json, Value};

fn run(dir: &Path, operation: &str, payload: Value) -> Value {
    let path = dir.join("request.json");
    let request = json!({"contract_version": 1, "operation": operation, "payload": payload});
    fs::write(&path, request.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bikecraft"))
        .arg("core-run")
        .arg(&path)
        .output()
        .unwrap();
    let response: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(response["ok"], true, "{operation}: {response}");
    response["result"]["document"].clone()
}

#[test]
fn reapplying_a_long_john_from_the_command_line_keeps_hand_edits() {
    let dir = tempfile::tempdir().unwrap();
    let configuration: Value = serde_json::from_str(include_str!(
        "../../../examples/bakfiets-long-john-study.json"
    ))
    .unwrap();
    let request = json!({"family": "long_john", "variant": "diamond"});
    let mut payload = request.clone();
    payload["configuration"] = configuration;
    let mut document = run(dir.path(), "project.special_frame.apply", payload);
    document["geometry"]["head_od"] = json!(56.0);
    let document = run(
        dir.path(),
        "document.normalize",
        json!({"document": document}),
    );
    let mut payload = request;
    payload["document"] = document.clone();
    let next = run(dir.path(), "project.special_frame.apply", payload);
    assert_eq!(next["geometry"], document["geometry"]);
}

#[test]
fn reapplying_without_a_variant_keeps_a_non_default_long_john() {
    let dir = tempfile::tempdir().unwrap();
    let configuration: Value = serde_json::from_str(include_str!(
        "../../../examples/bakfiets-long-john-study.json"
    ))
    .unwrap();
    let mut document = run(
        dir.path(),
        "project.special_frame.apply",
        json!({"family": "long_john", "variant": "mixte", "configuration": configuration}),
    );
    document["geometry"]["head_od"] = json!(56.0);
    let document = run(
        dir.path(),
        "document.normalize",
        json!({"document": document}),
    );
    let next = run(
        dir.path(),
        "project.special_frame.apply",
        json!({"family": "long_john", "document": document}),
    );
    assert_eq!(next["geometry"], document["geometry"]);
    assert_eq!(next["special_frame"]["variant"], "mixte");
}
