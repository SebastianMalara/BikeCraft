use bikecraft_core::{execute_json, Resources};
use serde_json::{json, Value};

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

#[test]
fn engine_exposes_kinematics_operations() {
    let resources = resources();
    let capabilities = bikecraft_core::capabilities();
    for operation in [
        "kinematics.solve",
        "kinematics.pose",
        "project.kinematics.apply",
    ] {
        assert!(capabilities["operations"]
            .as_array()
            .unwrap()
            .contains(&json!(operation)));
    }
    let study: Value = serde_json::from_str(include_str!(
        "../src/kinematics/fixtures/horst_four_bar.json"
    ))
    .unwrap();
    let execute = |operation, payload| {
        let request = json!({"contract_version":1,"operation":operation,"payload":payload});
        let response: Value = execute_json(&request.to_string(), &resources);
        assert_eq!(response["ok"], true, "{response}");
        response["result"].clone()
    };
    let sweep = execute(
        "kinematics.solve",
        json!({"study": study, "sample_count": 3}),
    );
    let pose = execute("kinematics.pose", json!({"study": study, "fraction": 0.5}));
    assert_eq!(sweep["poses"][1], pose);
    let document = execute("project.new", json!({"preset": "gravel"}));
    let applied = execute(
        "project.kinematics.apply",
        json!({"document": document["document"], "study": study}),
    );
    let saved = execute("document.normalize", applied);
    let reopened = &saved["document"]["suspension_kinematics"];
    assert_eq!(
        execute(
            "kinematics.pose",
            json!({"study": reopened, "fraction": 0.5})
        ),
        pose
    );
}

#[test]
fn engine_executes_cad_plan() {
    let resources = resources();
    let capabilities = bikecraft_core::capabilities();
    assert!(capabilities["operations"]
        .as_array()
        .unwrap()
        .contains(&json!("project.cad_plan")));
    let document: Value =
        serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
    let request = json!({
        "contract_version":1,"operation":"project.cad_plan","request_id":"cad-example",
        "payload":{"document":document}
    });
    let response: Value = execute_json(&request.to_string(), &resources);
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["engine"]["id"], "rust-native");
    assert_eq!(response["request_id"], "cad-example");
    let plan: bikecraft_core::cad::Plan =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(plan.profile, "frame");
    assert_eq!(plan.bodies.len(), 9);
    assert!(plan
        .bodies
        .iter()
        .any(|body| matches!(body.shape, bikecraft_core::cad::Shape::SectionLoft { .. })));
}

#[test]
fn engine_executes_cad_mesh() {
    let resources = resources();
    let capabilities = bikecraft_core::capabilities();
    assert!(capabilities["operations"]
        .as_array()
        .unwrap()
        .contains(&json!("project.cad_mesh")));
    let document: Value =
        serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
    let request = json!({
        "contract_version":1,"operation":"project.cad_mesh","request_id":"cad-example",
        "payload":{"document":document}
    });
    let response: Value = execute_json(&request.to_string(), &resources);
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["engine"]["id"], "rust-native");
    assert_eq!(response["request_id"], "cad-example");
    let mesh: bikecraft_core::cad::PreviewMesh =
        serde_json::from_value(response["result"].clone()).unwrap();
    assert_eq!(mesh.bodies.len(), 9);
    assert!(mesh.bodies.iter().all(|body| !body.indices.is_empty()));
}

#[test]
fn engine_exposes_beam_operations() {
    let resources = resources();
    let capabilities = bikecraft_core::capabilities();
    for operation in ["beam.document.create", "beam.document.load", "beam.compile"] {
        assert!(capabilities["operations"]
            .as_array()
            .unwrap()
            .contains(&json!(operation)));
    }
    let study: Value =
        serde_json::from_str(include_str!("../../../examples/beam-plate-path-study.json")).unwrap();
    let execute = |operation, payload| {
        let request = json!({"contract_version":1,"operation":operation,"payload":payload});
        execute_json(&request.to_string(), &resources)
    };
    let created = execute(
        "beam.document.create",
        json!({"document":study["reference_assembly"],"rear_support":study["rear_support"]}),
    );
    assert_eq!(created["ok"], true, "{created}");
    let mut document = created["result"].clone();
    let loaded = execute("beam.document.load", json!({"study":document}));
    assert_eq!(loaded["ok"], true, "{loaded}");
    let plan = execute("beam.compile", json!({"study":document}));
    assert_eq!(plan["ok"], true, "{plan}");
    assert_eq!(
        plan["result"]["engine_metadata"]["engine"]["id"],
        "rust-native"
    );
    assert_eq!(plan["result"]["beam"], loaded["result"]["beam"]);

    document["rear_support"]["axle_length_mm"] = json!(1);
    let invalid = execute("beam.document.load", json!({"study":document}));
    assert_eq!(invalid["ok"], false);
    assert_eq!(
        invalid["errors"][0]["message"],
        "Beam axle must span both dropout plates"
    );
}
