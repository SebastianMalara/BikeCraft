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

/// The sections a build that does not model the fenders (the web build's case
/// for every section) leaves out.
const WITHOUT_FENDERS: &[&str] = &["seating", "drivetrain", "brakes", "pump", "rack", "cargo"];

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
    cad::with_modelled_sections(WITHOUT_FENDERS, || {
        let resources = resources();
        let mut document: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-mass.json")).unwrap();
        document["fenders"] = json!({"front": {"inner_width_mm": 60}});
        let refused = cad::plan(&document, cad::Space::Ground, &resources).unwrap_err();
        assert!(
            refused.message.contains("Remove other attached geometry"),
            "{}",
            refused.message
        );

        let mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
        assert_eq!(mesh.omitted, ["fenders"]);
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
        assert_eq!(wire["omitted"], json!(["fenders"]));

        let mut obj = Vec::new();
        cad::write_obj(&mesh, &mut obj).unwrap();
        let obj = String::from_utf8(obj).unwrap();
        assert!(
            obj.lines().nth(1) == Some("# Not included: fenders"),
            "{obj:.200}"
        );
    });
}

#[test]
fn the_plan_builds_the_drivetrain_as_python_names_and_paints_it() {
    let resources = resources();
    let mut document: Value =
        serde_json::from_str(include_str!("../../../examples/gravel-drivetrain.json")).unwrap();
    document.as_object_mut().unwrap().remove("seating");
    // The strict plan takes a drivetrain now: its bodies are `drivetrain_<id>`.
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let drivetrain: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("drivetrain_"))
        .collect();
    for name in [
        "drivetrain_spindle",
        "drivetrain_chainring_0",
        "drivetrain_cog_0",
        "drivetrain_crank_left",
        "drivetrain_pedal_right",
    ] {
        assert!(drivetrain.iter().any(|b| b.name == name), "{name}");
    }
    assert!(drivetrain
        .iter()
        .all(|b| b.color.as_deref() == Some("#63766a")));
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("Chainrings and cogs are hollow")));
    // A section the plan does not model is still refused whole.
    let mut with_fenders = document.clone();
    with_fenders["fenders"] = json!({"front": {"inner_width_mm": 60}});
    cad::with_modelled_sections(WITHOUT_FENDERS, || {
        assert!(cad::plan(&with_fenders, cad::Space::Ground, &resources).is_err());
    });
}

#[test]
fn the_plan_builds_the_brakes_as_python_names_and_paints_them() {
    let resources = resources();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../examples/mixte-mounted-assembly-study.json"
    ))
    .unwrap();
    document.as_object_mut().unwrap().remove("seating");
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let brakes: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("brakes_"))
        .collect();
    assert!(brakes.len() > 2, "{:?}", plan.bodies.iter().map(|b| &b.name).collect::<Vec<_>>());
    assert!(brakes
        .iter()
        .all(|b| b.color.as_deref() == Some("#805d46")));
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("Disc brake") || text.starts_with("Rim brake")));
}

#[test]
fn the_plan_builds_the_rack_as_python_names_and_paints_it() {
    let resources = resources();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/rack.json"
    ))
    .unwrap();
    document.as_object_mut().unwrap().remove("seating");
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let rack: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("rack_"))
        .map(|b| (b.name.as_str(), b.color.as_deref()))
        .collect();
    assert_eq!(rack.len(), 5, "{rack:?}");
    assert!(rack.iter().any(|(name, _)| *name == "rack_deck"));
    assert!(rack.iter().all(|(_, color)| *color == Some("#8e7350")));
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("The rear rack is")));
}

#[test]
fn the_plan_builds_the_fenders_as_python_names_and_paints_them() {
    let resources = resources();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/fenders.json"
    ))
    .unwrap();
    // A stay on the front fender and a long sweep from below the axle on the rear one.
    document["fenders"]["front"]["stay"] = json!({});
    document["fenders"]["rear"]["start_deg"] = json!(-160.);
    document["fenders"]["rear"]["sweep_deg"] = json!(270.);
    document["fenders"]["rear"]["lip_depth_mm"] = json!(0.);
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap_or_else(|e| panic!("{}", e.message));
    assert!(plan.omitted.is_empty());
    let fenders: Vec<_> = plan.bodies.iter().filter(|b| b.name.starts_with("fenders_")).collect();
    let names: Vec<_> = fenders.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["fenders_front_shell", "fenders_front_stay_left", "fenders_front_stay_right", "fenders_rear_shell"]);
    assert!(fenders.iter().all(|b| b.color.as_deref() == Some("#916b4d")));
    let shell = |name: &str| match &fenders.iter().find(|b| b.name == name).unwrap().shape {
        cad::Shape::SweptRevolution { axis, radial, profile, sweep_deg, .. } => (*axis, *radial, profile.len(), *sweep_deg),
        other => panic!("{name}: {other:?}"),
    };
    // The wheel axis is -y, the profile `[-y, radius]` has the lip's eight points or four.
    let (axis, radial, points, sweep) = shell("fenders_front_shell");
    assert_eq!((axis, points, sweep), ([0., -1., 0.], 8, 150.));
    // The start angle is the document's 35 degrees plus the frame's tilt in ground space.
    let start = radial[2].atan2(radial[0]).to_degrees();
    assert!(radial[1] == 0. && (start - 35.).abs() < 1., "{radial:?}");
    let (_, radial, points, sweep) = shell("fenders_rear_shell");
    assert_eq!((points, sweep), (4, 270.));
    assert!((radial[2].atan2(radial[0]).to_degrees() + 160.).abs() < 1.);
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("Fender shells and optional stays")));
    // The same names as Python's plan of the shipped section document.
    let python: Value = serde_json::from_str(include_str!(
        "fixtures/cad_build/assembly_build_fenders.python.json"
    ))
    .unwrap();
    let plain: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/fenders.json"
    ))
    .unwrap();
    let plain = cad::plan(&plain, cad::Space::Ground, &resources).unwrap();
    let mut ours: Vec<_> = plain.bodies.iter().filter(|b| b.name.starts_with("fenders_")).map(|b| b.name.clone()).collect();
    let mut theirs: Vec<_> = python["bodies"].as_object().unwrap().keys().filter(|n| n.starts_with("fenders_")).cloned().collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs);
}

#[test]
fn the_plan_builds_the_seating_as_python_names_and_paints_it() {
    let resources = resources();
    let document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/seating.json"
    ))
    .unwrap();
    let python: Value = serde_json::from_str(include_str!(
        "fixtures/cad_build/assembly_build_seating.python.json"
    ))
    .unwrap();
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let mut ours: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("seating_"))
        .map(|b| b.name.clone())
        .collect();
    let mut theirs: Vec<_> = python["bodies"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|name| name.starts_with("seating_"))
        .cloned()
        .collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs);
    for body in plan.bodies.iter().filter(|b| b.name.starts_with("seating_")) {
        let saddle = body.name == "seating_saddle";
        assert_eq!(body.color.as_deref(), Some(if saddle { "#333b37" } else { "#718b7b" }));
        match &body.shape {
            cad::Shape::SolidLoft { sections } => assert!(saddle && sections.len() == 4 * 48 + 1),
            _ => assert!(!saddle, "the saddle is a solid loft"),
        }
    }
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("Saddle shell is a loft")));
}

#[test]
fn the_plan_builds_the_pump_as_python_names_and_paints_it() {
    let resources = resources();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/pump.json"
    ))
    .unwrap();
    document.as_object_mut().unwrap().remove("seating");
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let pump: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("pump_"))
        .map(|b| (b.name.as_str(), b.color.as_deref()))
        .collect();
    let mut names: Vec<_> = pump.iter().map(|(name, _)| *name).collect();
    names.sort();
    assert_eq!(
        names,
        ["pump_barrel", "pump_handle", "pump_head", "pump_nozzle", "pump_shaft"]
    );
    assert!(pump.iter().all(|(_, color)| *color == Some("#a88961")));
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("The frame pump uses")));
}

#[test]
fn the_plan_builds_the_cargo_as_python_names_and_paints_it() {
    let resources = resources();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/mcp_parity/inputs/assembly-sections/cargo.json"
    ))
    .unwrap();
    document.as_object_mut().unwrap().remove("seating");
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(plan.omitted.is_empty());
    let cargo: Vec<_> = plan
        .bodies
        .iter()
        .filter(|b| b.name.starts_with("cargo_"))
        .map(|b| (b.name.as_str(), b.color.as_deref()))
        .collect();
    assert_eq!(cargo, [("cargo_frame_bag", Some("#b28055"))]);
    assert!(plan
        .limitations
        .iter()
        .any(|text| text.starts_with("Cargo uses rigid study envelopes")));
}

#[test]
fn a_bridge_with_a_brake_hole_is_the_lofted_bridge_less_its_wall_as_python_cuts_it() {
    let resources = resources();
    let cases = [
        (
            include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/bridge-drilled.json"),
            include_str!("fixtures/cad_build/assembly_build_bridge_drilled.python.json"),
            vec!["rear_chain_bridge", "rear_seat_bridge"],
        ),
        (
            include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/brakes-bridge.json"),
            include_str!("fixtures/cad_build/assembly_build_brakes_bridge.python.json"),
            vec!["rear_chain_bridge", "rear_seat_bridge"],
        ),
        // A 25 mm rise and a 10 mm hole: the removed wall is a twentieth of the bridge.
        (
            include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/bridge-bent.json"),
            include_str!("fixtures/cad_build/assembly_build_bridge_bent.python.json"),
            vec!["rear_seat_bridge"],
        ),
    ];
    for (document, python, names) in cases {
        let mut document: Value = serde_json::from_str(document).unwrap();
        let python: Value = serde_json::from_str(python).unwrap();
        document.as_object_mut().unwrap().remove("seating");
        let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
        // The preview draws the bridges whole and says so.
        let mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
        assert_eq!(mesh.omitted, ["bridge_brake_holes"]);
        assert!(mesh.limitations.iter().any(|l| l.contains("without its brake hole")));
        let mut obj = Vec::new();
        bikecraft_cad::mesh::write_obj(&mesh, &mut obj).unwrap();
        assert!(String::from_utf8(obj).unwrap().contains("# Not included: bridge_brake_holes"));
        for name in names {
            let body = plan.bodies.iter().find(|b| b.name == name).unwrap();
            let cad::Shape::Bored { base, removed_volume_mm3, .. } = &body.shape else {
                panic!("{name} is not bored");
            };
            let cad::Shape::SectionLoft { volume_mm3, .. } = base.as_ref() else {
                panic!("{name} is not a loft");
            };
            // Python's measured volume of the cut bridge, from SolidCraft.
            let measured = python["bodies"][name]["volume_mm3"].as_f64().unwrap();
            let ours = volume_mm3 - removed_volume_mm3;
            assert!(
                (ours / measured - 1.).abs() < 1e-4,
                "{name}: {ours} against Python's {measured}"
            );
        }
    }
}

/// Where a bridge's cuts lie, read back from the STEP's own surface: the hole opens both walls,
/// the recess floor and its rim are on the declared face, and nothing is left inside either bore.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn a_drilled_bridge_reopens_with_both_wall_openings_and_the_recess_floor() {
    let resources = resources();
    let fixtures = [
        include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/bridge-drilled.json"),
        include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/brakes-bridge.json"),
        include_str!("../../../tests/fixtures/mcp_parity/inputs/assembly-sections/bridge-bent.json"),
    ];
    let along = |p: [f64; 3], base: [f64; 3], axis: [f64; 3]| {
        let d: [f64; 3] = std::array::from_fn(|k| p[k] - base[k]);
        let t = (0..3).map(|k| d[k] * axis[k]).sum::<f64>();
        let radial = (0..3).map(|k| (d[k] - t * axis[k]).powi(2)).sum::<f64>().sqrt();
        (t, radial)
    };
    let mut checked = 0;
    for text in fixtures {
        let mut document: Value = serde_json::from_str(text).unwrap();
        document.as_object_mut().unwrap().remove("seating");
        let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
        let bridges = document["frame"]["geometry"]["rear_triangle"]["bridges"].clone();
        for body in &plan.bodies {
            let cad::Shape::Bored { bores, .. } = &body.shape else {
                continue;
            };
            let side = bridges[body.name.trim_start_matches("rear_")]["brake_nut_recess"]["side"]
                .as_str()
                .map(str::to_owned);
            let step = bikecraft_cad::step::export(&plan, Some(&body.name)).unwrap().step;
            let points = &bikecraft_cad::step::surface_points(&step).unwrap()[0];
            let hole = &bores[0];
            let (radius, centre) = (hole.diameter_mm / 2., hole.height_mm / 2.);
            let at = |p: &[f64; 3]| along(*p, hole.base_mm, hole.axis);
            let near = |value: f64, target: f64| (value - target).abs() < 2e-3;
            assert!(
                !points.iter().any(|p| at(p).1 < radius - 5e-3 && (0. ..hole.height_mm).contains(&at(p).0)),
                "{}: material inside the hole",
                body.name
            );
            for lower in [true, false] {
                let wall = points
                    .iter()
                    .filter(|p| near(at(p).1, radius) && (at(p).0 < centre) == lower)
                    .count();
                assert!(wall > 8, "{}: no hole wall on the {} side", body.name, if lower { "inner" } else { "outer" });
            }
            if let Some(recess) = bores.get(1) {
                let (depth, rim) = (recess.height_mm - 1., recess.diameter_mm / 2.);
                let there = |p: &[f64; 3]| along(*p, recess.base_mm, recess.axis);
                assert!(
                    points.iter().filter(|p| near(there(p).0, 0.) && (radius - 2e-3..rim + 2e-3).contains(&there(p).1)).count() > 8,
                    "{}: no recess floor (its edges lie on the hole and the rim)",
                    body.name
                );
                assert!(
                    points.iter().filter(|p| near(there(p).1, rim) && (0. ..depth).contains(&there(p).0)).count() > 8,
                    "{}: no recess rim",
                    body.name
                );
                assert!(
                    !points.iter().any(|p| there(p).1 < rim - 5e-3 && (2e-3..depth).contains(&there(p).0)),
                    "{}: material above the recess floor",
                    body.name
                );
                // The floor is on the declared face of the hole's axis.
                let floor = along(recess.base_mm, hole.base_mm, hole.axis).0;
                let declared = side.as_deref().unwrap();
                assert_eq!(floor > centre, declared == "positive", "{}: recess on the wrong face", body.name);
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 5);
}

#[test]
fn a_partial_plan_names_the_sections_it_leaves_out() {
    cad::with_modelled_sections(WITHOUT_FENDERS, || {
        let resources = resources();
        let mut document: Value =
            serde_json::from_str(include_str!("../../../examples/gravel-mass.json")).unwrap();
        document["fenders"] = json!({"front": {"inner_width_mm": 60}});
        let partial = cad::plan_partial(&document, cad::Space::Ground, false, &resources).unwrap();
        assert_eq!(partial.omitted, ["fenders"]);
        assert!(partial
            .limitations
            .iter()
            .any(|text| text.ends_with("left out: fenders.")));
        let mut bare = document.clone();
        for key in &partial.omitted {
            bare.as_object_mut().unwrap().remove(key);
        }
        let reference = cad::plan(&bare, cad::Space::Ground, &resources).unwrap();
        assert_eq!(
            serde_json::to_value(&partial.bodies).unwrap(),
            serde_json::to_value(&reference.bodies).unwrap()
        );
        assert!(reference.omitted.is_empty());
        // An assembly without such sections, and a bare frame, are planned as before.
        let complete = cad::plan_partial(&bare, cad::Space::Ground, false, &resources).unwrap();
        assert!(complete.omitted.is_empty() && complete.limitations == reference.limitations);

        let wire = |extra: Value| {
            let mut payload = json!({"document": document});
            payload.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            bikecraft_host::run("project.cad_plan", payload, &resources)
        };
        assert_eq!(
            wire(json!({"omit_attached_sections": true})).unwrap()["omitted"],
            json!(["fenders"])
        );
        assert!(wire(json!({})).unwrap_err().message.contains("attached geometry"));
        assert!(wire(json!({"omit_attached_sections": "yes"})).is_err());
        let mesh = bikecraft_host::run(
            "project.cad_mesh",
            json!({"document": document, "omit_attached_sections": true}),
            &resources,
        );
        assert!(mesh.is_err(), "the preview scopes every document itself");
    });
}

#[test]
fn a_power_unit_study_without_a_plate_plans_the_frame_and_both_envelopes() {
    let resources = resources();
    let portable: Value =
        serde_json::from_str(include_str!("../../../examples/power-unit-study-document.json"))
            .unwrap();
    let study = bikecraft_host::run(
        "study.document.create",
        json!({"kind": "power_unit", "document": portable["document"], "configuration": portable["configuration"]}),
        &resources,
    )
    .unwrap();
    let plan = cad::plan(&study, cad::Space::Ground, &resources).unwrap();
    let names: Vec<&str> = plan.bodies.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(plan.profile, "power-unit-frame-v1");
    assert!(names.ends_with(&["power_unit_housing", "power_unit_battery"]), "{names:?}");
    assert!(!names.contains(&"bb_shell") && names.contains(&"head_tube"));
    let colours: Vec<_> = plan.bodies.iter().rev().take(2).map(|b| b.color.as_deref()).collect();
    assert_eq!(colours, [Some("#516976"), Some("#8e684c")]);
    assert!(plan.study["power_unit"]["frame_connectivity"]["members"]["housing"] == "power_unit_housing");
    assert!(plan.study["power_unit"].get("frame_geometry").is_none());
    // A study with plate parameters stays the plate study.
    let plate: Value = serde_json::from_str(include_str!(
        "../../../examples/power-unit-mount-interface-study.json"
    ))
    .unwrap();
    let plan = cad::plan(&plate, cad::Space::Ground, &resources).unwrap();
    assert_eq!(plan.profile, "power-unit-mount-plate-v1");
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
            // #265: the preview cuts fitted tubes like STEP.
            assert_cut_like_plan(&plan, &mesh, name);
        }
    }
}

/// Every fitted tube of `plan` is cut in `mesh`: the mesh body fills the cut
/// body's bounds (from the miter samples, the wraps' curves) to within the
/// preview's chords, not the uncut stock's.
fn assert_cut_like_plan(plan: &cad::Plan, mesh: &cad::PreviewMesh, name: &str) -> usize {
    let mut fitted = 0;
    for (body, mesh) in plan.bodies.iter().zip(&mesh.bodies) {
        if let cad::Shape::FittedTube { bbox_mm, .. } = &body.shape {
            for (corner, expected) in mesh.bbox_mm.iter().zip(bbox_mm) {
                for (a, b) in corner.iter().zip(expected) {
                    assert!((a - b).abs() < 0.3, "{name} {}: {a} vs {b}", body.name);
                }
            }
            fitted += 1;
        }
    }
    assert!(fitted > 0, "{name}: no fitted tube");
    fitted
}

/// Compare actual mesh vertices against the workshop wrap at each quarter
/// turn. Check the bore as well as the outside, for both gap and socket cuts.
#[test]
fn coped_mesh_follows_the_wraps_at_the_bb_and_head() {
    let resources = resources();
    let mut doc =
        parse_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/albarda-m.json"));
    for rule in [
        json!({"method":"tig","gap_mm":0.2}),
        json!({"method":"lugged_brazed"}),
    ] {
        doc["joining"] = json!({"default":rule});
        let mesh = cad::preview_mesh_with(&doc, cad::Space::Frame, true, &resources).unwrap();
        for joint in ["top_head", "down_head", "down_bb_seat"] {
            let report = bikecraft_host::run(
                "frame.miter",
                json!({"document":doc,"joint":joint,"space":"frame"}),
                &resources,
            )
            .unwrap();
            let tube = mesh
                .bodies
                .iter()
                .find(|b| report["source"]["role"] == b.id)
                .unwrap();
            for sample in report["samples"].as_array().unwrap().iter().step_by(180) {
                for skin in ["outer", "inner"] {
                    let p: [f64; 3] =
                        serde_json::from_value(sample[skin]["point_mm"].clone()).unwrap();
                    assert!(
                        tube.vertices
                            .iter()
                            .any(|v| (0..3).all(|i| (f64::from(v[i]) - p[i]).abs() < 0.001)),
                        "{rule} {joint} {skin} {p:?}"
                    );
                }
            }
        }
    }
}

/// The BB/seat intersection has a sharp corner between two wrap samples.
/// Its bounds must pass the same STEP validation as every other fitted tube.
#[test]
fn compound_cope_on_reference_frame() {
    let resources = resources();
    let doc =
        parse_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/albarda-m.json"));
    let plan = cad::plan_with(&doc, cad::Space::Ground, true, &resources).unwrap();
    let mesh = cad::preview_mesh_with(&doc, cad::Space::Ground, true, &resources).unwrap();
    assert_eq!(assert_cut_like_plan(&plan, &mesh, "albarda-m"), 2);
    #[cfg(all(feature = "step", not(target_family = "wasm")))]
    cad::export_step_with(
        &doc,
        cad::Space::Ground,
        Some("down_tube"),
        true,
        &resources,
    )
    .unwrap();
}

/// #265: `cope_tube_ends` cuts the top and down tubes at their joints in the
/// plan, the preview and STEP; without it they stay plain stock.
#[test]
fn cope_tube_ends_cuts_top_and_down_tubes() {
    let resources = resources();
    let document = parse_file(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/albarda-custom-m.json"),
    );
    let shape = |plan: &cad::Plan, name: &str| {
        let body = plan.bodies.iter().find(|b| b.name == name).unwrap();
        matches!(body.shape, cad::Shape::FittedTube { .. })
    };
    let plain = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    assert!(!shape(&plain, "top_tube") && !shape(&plain, "down_tube"));
    let coped = bikecraft_host::run(
        "project.cad_plan",
        json!({"document": document, "cope_tube_ends": true}),
        &resources,
    )
    .unwrap();
    let coped: cad::Plan = serde_json::from_value(coped).unwrap();
    assert!(shape(&coped, "top_tube") && shape(&coped, "down_tube"));
    assert!(!shape(&coped, "seat_tube"));
    assert!(coped.limitations.iter().any(|l| l.contains("top_seat")));
    let mesh = bikecraft_host::run(
        "project.cad_mesh",
        json!({"document": document, "cope_tube_ends": true}),
        &resources,
    )
    .unwrap();
    let mesh: cad::PreviewMesh = serde_json::from_value(mesh).unwrap();
    assert_eq!(assert_cut_like_plan(&coped, &mesh, "albarda"), 2);
    let plain_mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
    let top = |mesh: &cad::PreviewMesh| {
        let body = mesh.bodies.iter().find(|b| b.id == "top_tube").unwrap();
        body.bbox_mm
    };
    let span = |b: [[f64; 3]; 2]| b[1][0] - b[0][0];
    assert!(span(top(&mesh)) < span(top(&plain_mesh)) - 1.);
    let error = bikecraft_host::run(
        "project.cad_mesh",
        json!({"document": document, "cope_tube_ends": "yes"}),
        &resources,
    )
    .unwrap_err();
    assert_eq!(error.key, "validation_error");

    #[cfg(all(feature = "step", not(target_family = "wasm")))]
    {
        let measure = |cope: bool, body: &str| {
            let step = bikecraft_host::run(
                "project.cad_step",
                json!({"document": document, "body_name": body, "cope_tube_ends": cope}),
                &resources,
            )
            .unwrap();
            let report = &step["report"]["bodies"][0];
            let volume = report["reopened_volume_mm3"].as_f64().unwrap();
            let faces = step["step"]
                .as_str()
                .unwrap()
                .matches("CYLINDRICAL_SURFACE(")
                .count();
            (volume, faces)
        };
        for body in ["top_tube", "down_tube"] {
            let (plain, plain_faces) = measure(false, body);
            let (coped, coped_faces) = measure(true, body);
            // Each coped end gains a cylindrical mating surface. The seat
            // end of this top tube has no complete wrap.
            let ends = if body == "top_tube" { 1 } else { 2 };
            assert!(
                coped_faces >= plain_faces + ends,
                "{body}: {coped_faces} vs {plain_faces}"
            );
            eprintln!("{body}: reopened {plain:.2} mm³ plain, {coped:.2} mm³ coped");
            assert!(coped < plain - 100., "{body}: {coped} vs {plain}");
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

/// The road frame with frame features (#231): a two-boss cage mount on the
/// down tube, an M5 guide bolt under the BB shell, a 30° port and a vent on
/// the down tube, a drain in the shell, a guide and a stop on the top tube,
/// and one cable route. The Python CAD gate reopens its STEP.
fn feature_frame(_: &Resources) -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/cad_features/feature-frame.json"
    ))
    .unwrap()
}

#[test]
fn frame_features_are_bodies_and_wall_holes_in_the_plan_and_preview() {
    let resources = resources();
    let document = feature_frame(&resources);
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    let names: Vec<&str> = plan.bodies.iter().map(|b| b.name.as_str()).collect();
    for name in [
        "feature_bottle_boss_1",
        "feature_bottle_boss_2",
        "envelope_bottle_rail",
        "envelope_bottle_cage_1",
        "feature_guide-bolt_boss_1",
        "feature_guide_1_sleeve",
        "feature_guide_base",
        "feature_stop_1_stop",
    ] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let holes = |name: &str| match &plan.bodies.iter().find(|b| b.name == name).unwrap().shape {
        cad::Shape::Drilled { holes, .. } => holes.iter().map(|h| h.id.as_str()).collect(),
        _ => Vec::new(),
    };
    assert_eq!(
        holes("down_tube"),
        ["bottle_boss_1", "bottle_boss_2", "port"]
    );
    assert_eq!(holes("top_tube"), ["vent"]);
    assert_eq!(holes("bb_shell"), ["guide-bolt_boss_1", "drain"]);
    let features = &plan.study["features"];
    assert_eq!(features["holes"].as_array().unwrap().len(), 6);
    assert_eq!(
        features["markers"],
        json!([{"id":"rear-brake","reason":"route"}])
    );

    // The preview shows the same bodies, names the route it only marks and
    // no longer drops the features.
    let mesh = cad::preview_mesh(&document, cad::Space::Ground, &resources).unwrap();
    let ids: Vec<&str> = mesh.bodies.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, names);
    assert!(mesh
        .omitted
        .iter()
        .all(|s| s != "accessories" && s != "cables"));
    assert_eq!(mesh.markers.len(), 1);
    assert_eq!(mesh.markers[0].reason, "route");
}

/// STEP keeps one solid per plan body. Each hole is checked while cutting
/// against the wall it crosses: moved off its tube, the cut is refused.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn frame_feature_holes_are_cut_in_step() {
    let resources = resources();
    let document = feature_frame(&resources);
    let mut plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    let export = bikecraft_cad::step::export(&plan, None).unwrap();
    assert_eq!(export.report.solid_count, plan.bodies.len());
    for name in ["down_tube", "top_tube", "bb_shell"] {
        let row = export
            .report
            .bodies
            .iter()
            .find(|b| b.name == name)
            .unwrap();
        let body = plan.bodies.iter().find(|b| b.name == name).unwrap();
        let cad::Shape::Drilled { base, .. } = &body.shape else {
            panic!("{name}")
        };
        let stock = bikecraft_cad::step::export(
            &cad::Plan {
                bodies: vec![cad::Body::new(name, (**base).clone())],
                ..plan.clone()
            },
            None,
        )
        .unwrap();
        // Exact kernel volumes: the holes removed wall, about what they cross.
        let removed = stock.report.bodies[0].volume_mm3 - row.reopened_volume_mm3;
        let expected = stock.report.bodies[0].expected_volume_mm3 - row.expected_volume_mm3;
        assert!(
            (removed / expected - 1.).abs() < 0.4,
            "{name}: {removed} {expected}"
        );
    }
    let shell = plan
        .bodies
        .iter_mut()
        .find(|b| b.name == "bb_shell")
        .unwrap();
    let cad::Shape::Drilled { holes, .. } = &mut shell.shape else {
        panic!()
    };
    holes[1].center_mm[0] += 60.;
    let error = bikecraft_cad::step::export(&plan, Some("bb_shell")).unwrap_err();
    assert!(error.contains("hole drain"), "{error}");
}

/// The side drawing lists every hole to drill (#230) with its type, thread,
/// size and tool angle, beside the port schedule.
#[test]
fn drawing_sheet_lists_the_holes_to_drill() {
    let resources = resources();
    let document = feature_frame(&resources);
    let sheet = bikecraft_presentation::preview(&document, "side", &resources).unwrap();
    let svg = sheet["svg"].as_str().unwrap();
    let table = &svg[svg.find("data-hole-table").expect("hole table")..];
    let table = &table[..table.find("</g>").unwrap()];
    // One column per hole, each under a name of its own.
    for name in [
        "bottle · Boccola 1",
        "bottle · Boccola 2",
        "guide-bolt · Boccola 1",
        "port",
        "vent",
        "drain",
    ] {
        assert_eq!(table.matches(&format!(">{name}<")).count(), 1, "{name}");
    }
    assert!(!table.contains("_boss_"), "{table}");
    for text in [
        "Ø5",
        "M5",
        "10 × 5",
        "30,0°",
        "Da ALTO ·",
        "usa per la dima (°)",
    ] {
        assert!(table.contains(text), "{text}");
    }
    assert!(!table.contains(">stop<") && !table.contains(">guide<"));
}

/// The feature frame with a 30 × 2 mm seat slot, a 5 mm relief hole and
/// the chosen clamp (#243).
fn slotted_frame(resources: &Resources, clamp: &str) -> Value {
    let mut document = feature_frame(resources);
    document["frame"]["geometry"]["seat_slot"] =
        json!({"length_mm":30,"width_mm":2,"relief_diameter_mm":5,"clamp":clamp});
    document
}

/// The seat slot and relief hole are cut into the seat tube under their
/// feature ids, the clamp is a named body, and the side drawing outlines
/// the slot and lists both holes.
#[test]
fn seat_slot_is_cut_drawn_and_listed() {
    let resources = resources();
    let document = slotted_frame(&resources, "collar");
    let plan = cad::plan(&document, cad::Space::Ground, &resources).unwrap();
    let seat = plan.bodies.iter().find(|b| b.name == "seat_tube").unwrap();
    let cad::Shape::Drilled { holes, .. } = &seat.shape else {
        panic!("seat tube is not drilled")
    };
    let ids: Vec<&str> = holes.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["seat_slot_relief", "seat_slot"]);
    // The slot opens at the top and intersects the relief hole.
    bikecraft_cad::mesh::tessellate_body(seat).unwrap();
    assert!(plan.bodies.iter().any(|b| b.name == "feature_seat_collar"));
    let mut wider = slotted_frame(&resources, "binder_bosses");
    wider["frame"]["geometry"]["seat_slot"]["width_mm"] = json!(3.);
    let binders = cad::plan(&wider, cad::Space::Ground, &resources).unwrap();
    bikecraft_cad::mesh::tessellate_body(
        binders
            .bodies
            .iter()
            .find(|b| b.name == "seat_tube")
            .unwrap(),
    )
    .unwrap();
    for name in ["feature_seat_binder_1", "feature_seat_binder_2"] {
        assert!(binders.bodies.iter().any(|b| b.name == name), "{name}");
    }
    let svg = bikecraft_presentation::preview(&document, "side", &resources).unwrap()["svg"]
        .as_str()
        .unwrap()
        .to_owned();
    for text in [
        "data-seat-slot=\"seat_slot\"",
        "data-seat-slot=\"seat_slot_relief\"",
        "data-seat-clamp=\"seat-clamp\"",
        "Taglio del piantone",
        "Foro di scarico tensioni",
    ] {
        assert!(svg.contains(text), "{text}");
    }
}

#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn seat_slot_is_cut_in_step() {
    let resources = resources();
    let plan = cad::plan(
        &slotted_frame(&resources, "binder_bosses"),
        cad::Space::Ground,
        &resources,
    )
    .unwrap();
    let export = bikecraft_cad::step::export(&plan, None).unwrap();
    assert_eq!(export.report.solid_count, plan.bodies.len());
    let seat = export
        .report
        .bodies
        .iter()
        .find(|b| b.name == "seat_tube")
        .unwrap();
    let body = plan.bodies.iter().find(|b| b.name == "seat_tube").unwrap();
    let cad::Shape::Drilled { base, .. } = &body.shape else {
        panic!()
    };
    let stock = bikecraft_cad::step::export(
        &cad::Plan {
            bodies: vec![cad::Body::new("seat_tube", (**base).clone())],
            ..plan.clone()
        },
        None,
    )
    .unwrap();
    // About 30 × 2 mm of wall plus the relief hole beyond the slot.
    let removed = stock.report.bodies[0].volume_mm3 - seat.reopened_volume_mm3;
    let expected = stock.report.bodies[0].expected_volume_mm3 - seat.expected_volume_mm3;
    assert!(
        removed > 0. && (removed / expected - 1.).abs() < 0.4,
        "{removed} {expected}"
    );
}

fn gusseted_frame(resources: &Resources) -> Value {
    let mut document = feature_frame(resources);
    document["frame"]["geometry"]["gussets"] = json!([
        {"id":"head","joint":"top_head","length_mm":60,"height_mm":40,"thickness_mm":1.5},
        {"id":"bb","joint":"down_bb","form":"wrap","length_mm":50,"height_mm":30,"thickness_mm":1}
    ]);
    document
}

/// Each gusset is a named prism body whose plate starts at the resolved
/// corner, half its thickness below the centre plane, and the side drawing
/// shows it under its id.
#[test]
fn gussets_are_bodies_and_drawn() {
    let resources = resources();
    let document = gusseted_frame(&resources);
    let solved = bikecraft_core::execute(
        &json!({"contract_version":1,"operation":"assembly.solve","payload":{"document":document}}),
        &resources,
    );
    assert_eq!(solved["ok"], true, "{}", solved["errors"]);
    let item = &solved["result"]["geometry"]["gussets"]["items"][0];
    let plan = cad::plan(&document, cad::Space::Frame, &resources).unwrap();
    let body = plan
        .bodies
        .iter()
        .find(|b| b.name == "feature_gusset_head")
        .unwrap();
    let cad::Shape::Prism {
        origin_mm, z_axis, ..
    } = &body.shape
    else {
        panic!("the gusset is not a prism")
    };
    for i in 0..3 {
        let corner = item["corner_mm"][i].as_f64().unwrap();
        assert!((origin_mm[i] + z_axis[i] * 0.75 - corner).abs() < 1e-9);
    }
    assert!(plan.bodies.iter().any(|b| b.name == "feature_gusset_bb"));
    let svg = bikecraft_presentation::preview(&document, "side", &resources).unwrap()["svg"]
        .as_str()
        .unwrap()
        .to_owned();
    for id in ["head", "bb"] {
        assert!(svg.contains(&format!("data-gusset=\"{id}\"")), "{id}");
    }
}

/// The STEP solids have the plate's flat area times its thickness, and the
/// wrap's length × developed width × thickness.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn gussets_are_solids_in_step() {
    let resources = resources();
    let plan = cad::plan(&gusseted_frame(&resources), cad::Space::Ground, &resources).unwrap();
    let export = bikecraft_cad::step::export(&plan, None).unwrap();
    assert_eq!(export.report.solid_count, plan.bodies.len());
    let volume = |name: &str| {
        export
            .report
            .bodies
            .iter()
            .find(|b| b.name == name)
            .unwrap()
            .reopened_volume_mm3
    };
    let plan_body = plan
        .bodies
        .iter()
        .find(|b| b.name == "feature_gusset_head")
        .unwrap();
    let cad::Shape::Prism { outline_mm, .. } = &plan_body.shape else {
        panic!()
    };
    let n = outline_mm.len();
    let area = (0..n)
        .map(|i| {
            let (a, b) = (outline_mm[i], outline_mm[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        .abs()
        / 2.;
    assert!((volume("feature_gusset_head") / (area * 1.5) - 1.).abs() < 1e-3);
    assert!((volume("feature_gusset_bb") / (50. * 30. * 1.) - 1.).abs() < 1e-2);
}

/// #234: the Albarda M with TIG by default, a fillet-brazed head junction
/// (8 mm) and no bead at the down tube's head joint (radius 0).
fn filleted_frame(joining: bool) -> Value {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut document = parse_file(&examples.join("albarda-m.json"));
    if joining {
        document["joining"] = json!({"default": {"method": "tig"}, "joints": {
            "top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8},
            "down_head": {"method": "tig", "fillet_radius_mm": 0}}});
    }
    document
}

fn fillet_names(plan: &cad::Plan) -> Vec<&str> {
    plan.bodies
        .iter()
        .filter(|b| matches!(b.shape, cad::Shape::JointFillet { .. }))
        .map(|b| b.name.as_str())
        .collect()
}

/// #234: one fillet body per joint whose method has a radius, placed on its
/// joint in ground space; a zero radius or no joining adds none. The preview
/// meshes each fillet as a closed ring.
#[test]
fn joint_fillets_are_plan_bodies_on_their_joints() {
    let resources = resources();
    let plain = cad::plan(&filleted_frame(false), cad::Space::Ground, &resources).unwrap();
    assert!(fillet_names(&plain).is_empty());
    assert!(plain.study.get("joint_fillets").is_none());
    let plan = cad::plan(&filleted_frame(true), cad::Space::Ground, &resources).unwrap();
    let names = fillet_names(&plan);
    assert!(names.contains(&"fillet_top_head"), "{names:?}");
    assert!(!names.contains(&"fillet_down_head"), "{names:?}");
    assert_eq!(plan.bodies.len(), plain.bodies.len() + names.len());
    let rows = plan.study["joint_fillets"].as_array().unwrap();
    let head = rows.iter().find(|r| r["joint"] == "top_head").unwrap();
    assert_eq!(head["body"], "fillet_top_head");
    assert_eq!(head["status"], "modeled");
    assert!(head.get("volume_mm3").is_none() && head.get("profiles").is_none());
    assert!(rows.iter().all(|r| r["joint"] != "down_head"));
    // Every section's corner lies on the head tube's outside, in ground space.
    let body = |name: &str| plan.bodies.iter().find(|b| b.name == name).unwrap();
    let cad::Shape::Revolution {
        start,
        end: Some(end),
        profile,
        ..
    } = &body("head_tube").shape
    else {
        panic!("head tube")
    };
    let radius = profile.iter().map(|p| p[1]).fold(0., f64::max);
    let axis = std::array::from_fn::<f64, 3, _>(|i| end[i] - start[i]);
    let length = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    let cad::Shape::JointFillet { sections } = &body("fillet_top_head").shape else {
        panic!("fillet")
    };
    assert!(bikecraft_cad::ring_volume(sections).abs() > 100.);
    for section in sections {
        let p = std::array::from_fn::<f64, 3, _>(|i| section[0][i] - start[i]);
        let along = (0..3).map(|i| p[i] * axis[i]).sum::<f64>() / length;
        let off = (p.iter().map(|v| v * v).sum::<f64>() - along * along).sqrt();
        assert!((off - radius).abs() < 0.5, "{off} vs {radius}");
    }
    let mesh = cad::preview_mesh(&filleted_frame(true), cad::Space::Ground, &resources).unwrap();
    assert_eq!(mesh.bodies.len(), plan.bodies.len());
}

/// #234: STEP keeps one solid per body with the fillets, and each smooth
/// fillet reopens within 5% of its faceted ring's volume.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
#[test]
fn joint_fillets_round_trip_through_step() {
    let resources = resources();
    let plan = cad::plan(&filleted_frame(true), cad::Space::Ground, &resources).unwrap();
    let export = bikecraft_cad::step::export(&plan, None).unwrap();
    assert_eq!(export.report.solid_count, plan.bodies.len());
    for name in fillet_names(&plan) {
        assert!(export
            .step
            .contains(&format!("MANIFOLD_SOLID_BREP('{name}',")));
        let row = export
            .report
            .bodies
            .iter()
            .find(|b| b.name == name)
            .unwrap();
        let error = row.reopened_volume_mm3 / row.expected_volume_mm3 - 1.;
        assert!(error.abs() <= 0.05, "{name}: {row:?}");
        eprintln!(
            "{name}: faceted {:.1} mm³, STEP {:.1} mm³",
            row.expected_volume_mm3, row.reopened_volume_mm3
        );
    }
}

#[test]
fn explicit_stays_survive_partial_assemblies_without_layout_proxies() {
    let resources = resources();
    let mut doc: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/assembly_flat.json"
    ))
    .unwrap();
    let rear: Value =
        serde_json::from_str(include_str!("../../../examples/mixte-rear-stay-study.json")).unwrap();
    let g = &mut doc["frame"]["geometry"];
    g["rear_triangle"] = rear["rear_triangle"].clone();
    g["chainstay_layout"] = json!("legacy_yoke");
    let complete = cad::plan(&doc, cad::Space::Ground, &resources).unwrap();
    assert!(complete.omitted.is_empty());
    assert_eq!(
        complete
            .bodies
            .iter()
            .filter(|b| b.name.starts_with("rear_dropout_"))
            .count(),
        2
    );

    let g = &mut doc["frame"]["geometry"];
    g["rear_triangle"]["dropouts"]["mode"] = json!("slider");
    for key in ["seat_sleeve", "seat_sleeve_lower"] {
        g[key] = json!({"length_mm":60,"wall_mm":1.5,"setback_mm":8,"radial_gap_mm":0.2});
    }
    let before = doc.clone();
    let plan = cad::plan(&doc, cad::Space::Ground, &resources).unwrap();
    // The sleeves are bodies of the plan; only the sliding dropouts are left out.
    assert_eq!(plan.omitted, ["sliding_dropouts"]);
    for sleeve in ["seat_sleeve", "seat_sleeve_lower"] {
        assert!(plan.bodies.iter().any(|b| b.name == sleeve), "{sleeve}");
    }
    let mesh = cad::preview_mesh(&doc, cad::Space::Ground, &resources).unwrap();
    assert_eq!(mesh.omitted, plan.omitted);
    let ids: Vec<_> = mesh.bodies.iter().map(|b| b.id.as_str()).collect();
    for id in [
        "rear_chain_drive",
        "rear_chain_left",
        "rear_seat_drive",
        "rear_seat_left",
        "seat_tube",
    ] {
        assert!(ids.contains(&id));
    }
    assert!(ids.iter().any(|id| id.starts_with("rear_wheel_")));
    assert!(!ids
        .iter()
        .any(|id| id.starts_with("rear_dropout_") || id.contains("yoke")));
    // Two dropout plates fewer, two sleeves more.
    assert_eq!(mesh.bodies.len(), complete.bodies.len());
    assert_eq!(doc, before);
    doc["fenders"] = json!({"front": {"inner_width_mm": 60}});
    cad::with_modelled_sections(WITHOUT_FENDERS, || {
        let mesh = cad::preview_mesh(&doc, cad::Space::Ground, &resources).unwrap();
        assert_eq!(mesh.omitted, ["sliding_dropouts", "fenders"]);
        assert!(cad::plan(&doc, cad::Space::Ground, &resources).is_err());
    });
}

#[test]
fn a_plan_reports_its_warnings_and_cut_joints_and_can_use_pythons_body_names() {
    let resources = resources();
    let document: Value =
        serde_json::from_str(include_str!("../../../examples/albarda-custom-assembly.json"))
            .unwrap();
    let plan = |extra: Value| {
        let mut payload = json!({"document": document});
        payload.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        bikecraft_host::run("project.cad_plan", payload, &resources).unwrap()
    };
    let internal = plan(json!({"cope_tube_ends": true}));
    assert!(internal.get("warnings").is_none() && internal.get("miter_joints").is_none());
    let names = |plan: &Value| -> Vec<String> {
        plan["bodies"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap().to_owned()).collect()
    };
    let python = plan(json!({"python_build": true, "cope_tube_ends": true}));
    assert!(python["warnings"].is_array());
    let uncut = plan(json!({"python_build": true}));
    assert!(uncut.get("miter_joints").is_none(), "nothing is cut by default");
    // Only the joints actually cut: this frame has no complete `top_seat` template,
    // where Python refuses the whole selection.
    assert_eq!(python["miter_joints"], json!(["top_head", "down_head", "down_bb_seat"]));
    assert!(python["limitations"].as_array().unwrap().iter().any(|text| {
        text.as_str().unwrap().starts_with("top_seat: no complete miter template")
    }));
    let mapped: Vec<String> = names(&internal)
        .into_iter()
        .map(|name| match name.as_str() {
            "head_tube" => "Head_tube_PROXY".into(),
            "bb_shell" => "BB_shell_PROXY".into(),
            "seat_tube" => "Bent_seat_tube_PROXY".into(),
            "chainstay_left" => "Left_chainstay_PROXY".into(),
            "chainstay_drive" => "Drive_chainstay_PROXY".into(),
            "seatstay_left" => "Left_seatstay_PROXY".into(),
            "seatstay_drive" => "Drive_seatstay_PROXY".into(),
            other => match other.split_once("_wheel_") {
                Some((side, role)) => format!("wheel_{side}_{role}"),
                None => name,
            },
        })
        .collect();
    assert_eq!(names(&python), mapped);
    assert!(bikecraft_host::run(
        "project.cad_plan",
        json!({"document": document, "python_build": "yes"}),
        &resources
    )
    .is_err());
}
