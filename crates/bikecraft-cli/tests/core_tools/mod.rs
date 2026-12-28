use super::*;
use crate::registry::Arguments;

#[test]
fn graph_conversion_discloses_materials_it_cannot_represent() {
    let engine = Engine::load(None).unwrap();
    let registry = Registry::load().unwrap();
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/mcp_parity/inputs/straight-seated-frame.json"
    )).unwrap();
    document["member_materials"] = json!({"head_tube": "titanium"});
    let graph = registry.call(&engine, "frame_to_graph", json!({"document": document})).unwrap();
    assert!(graph["conversion"]["limitations"]
        .as_array().unwrap().iter().any(|message| {
            message.as_str().unwrap_or_default().contains("material selections")
        }));
}

#[test]
fn core_tools_match_goldens_and_refuse_invalid_requests() {
    let engine = Engine::load(None).unwrap();
    let registry = Registry::load().unwrap();
    let mut state = State::Ready;
    let mut call = |name, arguments| {
        let frame = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        });
        handle(frame.to_string().as_bytes(), &mut state, &engine, &registry).unwrap()["result"]
            .take()
    };

    let parse = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let golden = parse(include_str!("golden.json"));
    let frame = parse(include_str!(
        "../../../../examples/longtail-559-406-frame.json"
    ));
    let configuration = parse(include_str!(
        "../../../../examples/longtail-559-406-study.json"
    ));
    let study = parse(include_str!(
        "../../../bikecraft-core/src/kinematics/fixtures/horst_four_bar.json"
    ));
    let assembly = parse(include_str!(
        "../../../../tests/fixtures/core_contract/v1/assembly_flat.json"
    ));
    let legacy_frame = parse(include_str!("../../../../examples/albarda-m.json"));
    let snapshot = json!({
        "catalog_version": 1, "id": "test-stem", "brand": "Fixture",
        "model": "Stem", "variant": "95 mm", "parameters": {"stem_length_mm": 95.0},
        "interfaces": {}
    });

    let apply_kinematics = "project_kinematics_apply";
    let mut results = Arguments::new();
    for (name, arguments) in [
        ("project_special_frame_catalog", json!({})),
        (
            "project_special_frame_apply",
            json!({"family": "longtail", "variant": "diamond"}),
        ),
        (
            "project_longtail_apply",
            json!({"document": frame, "configuration": configuration}),
        ),
        (
            "kinematics_solve",
            json!({"study": study, "sample_count": 3.0}),
        ),
        ("kinematics_pose", json!({"study": study, "fraction": 1})),
        (apply_kinematics, json!({"document": frame, "study": study})),
        (
            "component_catalog_apply",
            json!({"document": legacy_frame, "slot": "stem", "snapshot": snapshot}),
        ),
    ] {
        let result = call(name, arguments);
        assert_eq!(result["isError"], false, "{name}: {result}");
        let output = parse(result["content"][0]["text"].as_str().unwrap());
        for (path, expected) in golden[name].as_object().unwrap() {
            let actual = output
                .pointer(path)
                .unwrap_or_else(|| panic!("{name} missing {path}"));
            if expected.is_f64() {
                let expected = expected.as_f64().unwrap();
                let actual = actual
                    .as_f64()
                    .unwrap_or_else(|| panic!("{name} {path} must be numeric"));
                assert!(
                    (actual - expected).abs() < 1e-8,
                    "{name} {path}: {actual} vs {expected}"
                );
            } else {
                assert_eq!(actual, expected, "{name} {path}");
            }
        }
        results.insert(name.into(), output);
    }
    let poses = results["kinematics_solve"]["poses"].as_array().unwrap();
    assert_eq!(poses.len(), 3);
    assert_eq!(poses[2], results["kinematics_pose"]);
    assert_eq!(results.len(), golden.as_object().unwrap().len());
    let bounded = call(
        "kinematics_solve",
        json!({"study": study, "sample_count": 201}),
    );
    assert_eq!(bounded["isError"], false, "{bounded}");
    let sweep = parse(bounded["content"][0]["text"].as_str().unwrap());
    assert_eq!(sweep["poses"].as_array().unwrap().len(), 201);

    let saved = &results[apply_kinematics]["document"];
    let replayed = call(
        "kinematics_pose",
        json!({"study": saved["suspension_kinematics"], "fraction": 1}),
    );
    assert_eq!(replayed["isError"], false, "{replayed}");
    assert_eq!(
        parse(replayed["content"][0]["text"].as_str().unwrap()),
        results["kinematics_pose"]
    );
    let cleared = call(apply_kinematics, json!({"document": saved, "study": null}));
    assert_eq!(cleared["isError"], false, "{cleared}");
    let cleared = parse(cleared["content"][0]["text"].as_str().unwrap());
    assert!(cleared["document"].get("suspension_kinematics").is_none());

    let source = &results["project_longtail_apply"]["document"];
    let converted = call(
        "project_special_frame_apply",
        json!({
            "family": "ordinary", "variant": "diamond", "change_type": true, "document": source,
        }),
    );
    assert_eq!(converted["isError"], false, "{converted}");
    let converted = parse(converted["content"][0]["text"].as_str().unwrap());
    assert!(converted["document"]["geometry"].get("longtail").is_none());

    let mut bad_study = study.clone();
    bad_study["version"] = json!(2);
    for (slot, entry, expected) in [
        (
            "bad_slot",
            snapshot.clone(),
            "Unknown catalog component slot",
        ),
        (
            "stem",
            json!({}),
            "Catalog component has no published preset fields",
        ),
        (
            "stem",
            json!({"parameters":{"stem_length_mm":95}}),
            "Invalid catalog component identity",
        ),
    ] {
        let result = call(
            "component_catalog_apply",
            json!({"document": legacy_frame, "slot": slot, "snapshot": entry}),
        );
        assert_eq!(result["isError"], true, "{result}");
        assert_eq!(result["content"][0]["text"], expected);
    }
    let mut incompatible = snapshot;
    incompatible["parameters"] = json!({"stem_bar_clamp_diameter_mm": 31.7});
    for (name, arguments) in [
        ("project_special_frame_catalog", json!({"family": "tandem"})),
        ("project_special_frame_apply", json!({"family": "seatless"})),
        (
            "project_longtail_apply",
            json!({"document": frame, "configuration": {"deck_top_from_axle_mm": 270}}),
        ),
        (
            "kinematics_solve",
            json!({"study": study, "sample_count": 1}),
        ),
        (
            "kinematics_solve",
            json!({"study": study, "sample_count": 202}),
        ),
        ("kinematics_pose", json!({"study": study, "fraction": 1.1})),
        (
            apply_kinematics,
            json!({"document": frame, "study": bad_study}),
        ),
        (apply_kinematics, json!({"document": saved})),
        (
            "component_catalog_apply",
            json!({"document": assembly, "slot": "stem", "snapshot": incompatible}),
        ),
    ] {
        let result = call(name, arguments);
        assert_eq!(
            result["isError"], true,
            "{name} accepted an invalid request"
        );
    }
}
