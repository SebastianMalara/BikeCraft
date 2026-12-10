//! Exercise the CAD operation through the same envelope as the native host.
use bikecraft_core::{cad, Resources};
use serde_json::{json, Value};
use std::path::Path;

const PROTOTYPE_CASES: [&str; 11] = [
    "advanced-tubing",
    "albarda-custom-m",
    "bakfiets-bucket-study-document",
    "constant-fillet-frame",
    "custom-profile-frame",
    "mixte-curved-host-study",
    "power-unit-mount-interface-study",
    "pressed-stay-dimple",
    "rear-chain-braced-study",
    "rect-bend",
    "rect-taper-bend",
];

fn resources() -> Resources {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    Resources::from_catalog(&catalog).unwrap()
}

fn parse_file(path: &Path) -> Value {
    let input = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_slice(&input).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn compare(actual: &Value, expected: &Value, path: &str, max_delta: &mut f64) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let delta = (a.as_f64().unwrap() - b.as_f64().unwrap()).abs();
            *max_delta = max_delta.max(delta);
            assert!(delta <= 1e-6, "{path}: {a} differs from {b} by {delta:e}");
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(
                a.len(),
                b.len(),
                "{path}: object fields differ: {:?} vs {:?}",
                a.keys(),
                b.keys()
            );
            for (key, value) in b {
                let child = format!("{path}/{key}");
                compare(
                    a.get(key).unwrap_or_else(|| panic!("{child}: missing")),
                    value,
                    &child,
                    max_delta,
                );
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path}: array length");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}/{i}"), max_delta);
            }
        }
        (a, b) => assert_eq!(a, b, "{path}"),
    }
}

fn compare_cases(cases: &[&str]) -> (usize, f64) {
    let resources = resources();
    let host = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = host.join("tests/fixtures/cad");
    let examples = host.join("../../examples");
    let mut max_delta = 0.;
    let mut count = 0;
    for name in cases {
        let local = fixtures.join(format!("{name}.json"));
        let document = parse_file(&if local.is_file() {
            local
        } else {
            examples.join(format!("{name}.json"))
        });
        let expected = parse_file(&fixtures.join(format!("{name}.plan.json")));
        let result =
            bikecraft_host::run("project.cad_plan", json!({"document":document}), &resources)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        compare(&result, &expected, name, &mut max_delta);
        // The same public representation can also read existing plan files.
        let typed: cad::Plan = serde_json::from_value(expected.clone()).unwrap();
        compare(
            &serde_json::to_value(&typed).unwrap(),
            &expected,
            name,
            &mut max_delta,
        );
        count += typed.bodies.len();
    }
    (count, max_delta)
}

#[test]
fn plans_match_all_cadrum_prototype_fixtures() {
    let (bodies, max_delta) = compare_cases(&PROTOTYPE_CASES);
    assert_eq!(bodies, 107);
    eprintln!(
        "{} Python fixtures, {bodies} bodies, maximum absolute numeric error {max_delta:e}",
        PROTOTYPE_CASES.len()
    );
}

#[test]
fn plans_match_python_for_additional_profiles_and_cuts() {
    let cases = [
        "aero-straight",
        "assembly-flat",
        "bakfiets-tie-interface-steered-study",
        "beam-plate-path-study",
        "fitted-frame",
        "general-graph-coaxial-joint-study",
        "oval-bridges",
        "seat-tube-less-connectivity-study",
        "seat-tube-less-rear-connected-study",
        "tandem-rear-bb-study",
        "tandem-step-through-study-document",
        "tandem-study-document",
    ];
    let (bodies, max_delta) = compare_cases(&cases);
    eprintln!("{} supplemental Python fixtures, {bodies} bodies, maximum absolute numeric error {max_delta:e}", cases.len());
}

#[test]
fn albarda_default_plan_and_mesh_include_the_studio_yoke_envelope() {
    let document: Value =
        serde_json::from_str(include_str!("../../../examples/albarda-m.json")).unwrap();
    let expected: Value = serde_json::from_str(include_str!(
        "../../bikecraft-cad/tests/fixtures/albarda-m.plan.json"
    ))
    .unwrap();
    let resources = resources();
    let payload = json!({"document": document});
    let actual = bikecraft_host::run("project.cad_plan", payload.clone(), &resources).unwrap();
    let mut max_delta = 0.;
    compare(&actual, &expected, "Albarda 3 M", &mut max_delta);
    eprintln!("Albarda 3 M: maximum absolute plan delta {max_delta:e}");

    let mesh = bikecraft_host::run("project.cad_mesh", payload, &resources).unwrap();
    assert_eq!(mesh["limitations"], expected["limitations"]);
    let bodies = mesh["bodies"].as_array().unwrap();
    let expected = expected["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(), expected.len());
    for (mesh, plan) in bodies.iter().zip(expected) {
        assert_eq!(mesh["id"], plan["name"]);
        assert!(!mesh["indices"].as_array().unwrap().is_empty());
    }
}

#[test]
fn operation_resolves_base_and_role_paint_without_editing_the_document() {
    let project =
        serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
    let resources = resources();
    let changed = bikecraft_host::run(
        "project.appearance",
        json!({
            "document":project,
            "appearance":{"base":"#A1B2C3","colors":{
                "top_tube":"#221100","seat_stays":"#335577","chain_stays":"#663300",
                "head_tube":"#111122","bb_shell":"#111133","seat_tube":"#111144"
            }}
        }),
        &resources,
    )
    .unwrap()["document"]
        .clone();
    let before = changed.clone();
    let plan = cad::plan(&changed, cad::Space::Ground, &resources).unwrap();
    let mut unpainted = cad::plan(&project, cad::Space::Ground, &resources).unwrap();
    for (body, reference) in plan.bodies.iter().zip(&mut unpainted.bodies) {
        let expected = match body.name.as_str() {
            "top_tube" => "#221100",
            "seatstay_left" | "seatstay_drive" => "#335577",
            "chainstay_left" | "chainstay_drive" => "#663300",
            "head_tube" => "#111122",
            "bb_shell" => "#111133",
            "seat_tube" => "#111144",
            _ => "#a1b2c3",
        };
        assert_eq!(body.color.as_deref(), Some(expected), "{}", body.name);
        reference.color = body.color.clone();
    }
    assert_eq!(
        serde_json::to_value(plan).unwrap(),
        serde_json::to_value(unpainted).unwrap()
    );
    assert_eq!(changed, before);
}

#[test]
fn preview_operation_matches_typed_buffers_and_preserves_paint() {
    let resources = resources();
    let mut document: Value =
        serde_json::from_str(include_str!("../../../examples/advanced-tubing.json")).unwrap();
    document["appearance"] = json!({"base":"#214a56","colors":{"top_tube":"#e47339"}});
    for (name, space) in [("ground", cad::Space::Ground), ("frame", cad::Space::Frame)] {
        let wire_result = bikecraft_host::run(
            "project.cad_mesh",
            json!({"document":document,"space":name}),
            &resources,
        )
        .unwrap();
        let decoded: cad::PreviewMesh = serde_json::from_value(wire_result).unwrap();
        assert_eq!(
            decoded,
            cad::preview_mesh(&document, space, &resources).unwrap()
        );
        let top = decoded.bodies.iter().find(|b| b.id == "top_tube").unwrap();
        assert_eq!(top.color.as_deref(), Some("#e47339"));
        assert_eq!(top.vertex_bytes().len(), top.vertices.len() * 24);
        assert_eq!(top.index_bytes().len(), top.indices.len() * 4);
    }
    assert!(bikecraft_host::run(
        "project.cad_mesh",
        json!({"document":document,"space":"local"}),
        &resources,
    )
    .is_err());
}

#[test]
fn preview_leaves_out_attached_geometry_while_the_plan_stays_strict() {
    let resources = resources();
    let mut document: Value =
        serde_json::from_str(include_str!("../../../examples/gravel-mass.json")).unwrap();
    document["cargo"] = json!({"frame_bag": {"width_mm": 64, "gap_mm": 12}});
    let refused = cad::plan(&document, cad::Space::Ground, &resources).unwrap_err();
    assert!(
        refused.message.contains("Remove other attached geometry"),
        "{}",
        refused.message
    );

    let mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
    assert_eq!(mesh.omitted, ["seating", "drivetrain", "cargo"]);
    for prefix in ["top_tube", "front_wheel_", "rear_wheel_", "front_end_fork"] {
        assert!(
            mesh.bodies.iter().any(|b| b.id.starts_with(prefix)),
            "{prefix}"
        );
    }
    let mut bare = document.clone();
    for key in &mesh.omitted {
        bare.as_object_mut().unwrap().remove(key);
    }
    let reference = cad::preview_mesh(&bare, cad::Space::Ground, &resources).unwrap();
    assert!(reference.omitted.is_empty());
    assert_eq!(mesh.bodies, reference.bodies);
    let wire = bikecraft_host::run(
        "project.cad_mesh",
        json!({"document": document}),
        &resources,
    )
    .unwrap();
    assert_eq!(wire["omitted"], json!(["seating", "drivetrain", "cargo"]));

    let mut obj = Vec::new();
    cad::write_obj(&mesh, &mut obj).unwrap();
    let obj = String::from_utf8(obj).unwrap();
    assert!(
        obj.lines().nth(1) == Some("# Not included: seating, drivetrain, cargo"),
        "{obj:.200}"
    );
}

#[test]
fn complete_bike_is_below_default_triangle_budget() {
    let resources = resources();
    let document: Value =
        serde_json::from_str(include_str!("fixtures/cad/assembly-flat.json")).unwrap();
    let mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
    for prefix in [
        "front_wheel_",
        "rear_wheel_",
        "front_end_fork",
        "front_end_handlebar",
    ] {
        assert!(mesh.bodies.iter().any(|b| b.id.starts_with(prefix)));
    }
    let count: usize = mesh.bodies.iter().map(|b| b.indices.len() / 3).sum();
    eprintln!(
        "Complete bike: {} bodies and {count} triangles",
        mesh.bodies.len()
    );
    assert!(count < 50_000, "{count} triangles");
}

#[test]
fn preview_covers_supplemental_cad_profiles() {
    let resources = resources();
    let host = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = host.join("tests/fixtures/cad");
    for name in [
        "aero-straight",
        "assembly-flat",
        "fitted-frame",
        "oval-bridges",
        "bakfiets-tie-interface-steered-study",
        "beam-plate-path-study",
        "general-graph-coaxial-joint-study",
        "seat-tube-less-connectivity-study",
        "seat-tube-less-rear-connected-study",
        "tandem-rear-bb-study",
        "tandem-step-through-study-document",
        "tandem-study-document",
    ] {
        let local = fixtures.join(format!("{name}.json"));
        let doc = parse_file(&if local.is_file() {
            local
        } else {
            host.join(format!("../../examples/{name}.json"))
        });
        let plan = cad::plan(&doc, cad::Space::Ground, &resources).unwrap();
        let mesh = cad::preview_mesh(&doc, cad::Space::Ground, &resources)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(mesh.bodies.len(), plan.bodies.len(), "{name}");
        if name == "fitted-frame" {
            assert!(mesh
                .limitations
                .iter()
                .any(|message| message.contains("mating cuts")));
        }
    }
}

#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn native_step_operation_supports_full_and_single_body_exports() {
    let resources = resources();
    let document = parse_file(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/albarda-custom-m.json"),
    );
    let full =
        bikecraft_host::export_step(&document, cad::Space::Ground, None, &resources).unwrap();
    assert_eq!(full.report.solid_count, 9);
    assert!(full.step.starts_with("ISO-10303-21;"));
    assert!(full.step.contains("MANIFOLD_SOLID_BREP('seat_tube',"));

    let single = bikecraft_host::run(
        "project.cad_step",
        json!({"document": document, "body_name": "seat_tube", "space": "ground"}),
        &resources,
    )
    .unwrap();
    assert_eq!(single["report"]["solid_count"], 1);
    assert_eq!(single["report"]["bodies"][0]["name"], "seat_tube");
    assert_eq!(
        single["step"]
            .as_str()
            .unwrap()
            .matches("MANIFOLD_SOLID_BREP(")
            .count(),
        1
    );
    let error = bikecraft_host::run(
        "project.cad_step",
        json!({"document": document, "body_name": "missing"}),
        &resources,
    )
    .unwrap_err();
    assert_eq!(error.key, "validation_error");
}
