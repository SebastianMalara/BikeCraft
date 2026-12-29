use super::*;

const PROVIDER_SPEC: &str = include_str!("tools.json");

fn fixture_call(name: &str, arguments: Value) -> Result<Value, String> {
    assert_eq!(name, "fixture_echo");
    Ok(arguments)
}

#[test]
fn provider_spec_rejects_bad_schema_and_prefix() {
    let mut spec: Value = serde_json::from_str(PROVIDER_SPEC).unwrap();
    spec["tools"][0]["input_schema"]["properties"]["label"] = json!({"type": "bad"});
    let error = Registry::with_providers(&[("fixture", &spec.to_string(), fixture_call)])
        .err()
        .unwrap();
    assert!(
        error.contains("Invalid provider spec for fixture"),
        "{error}"
    );

    let wrong_prefix = PROVIDER_SPEC.replace("fixture_echo", "other_echo");
    let error = Registry::with_providers(&[("fixture", &wrong_prefix, fixture_call)])
        .err()
        .unwrap();
    assert!(error.contains("must start with fixture_"), "{error}");
}

#[test]
fn provider_spec_rejects_duplicate_tool_names() {
    let error = Registry::with_providers(&[
        ("fixture", PROVIDER_SPEC, fixture_call),
        ("fixture", PROVIDER_SPEC, fixture_call),
    ])
    .err()
    .unwrap();
    assert!(
        error.contains("Duplicate tool name fixture_echo"),
        "{error}"
    );

    let built_in_collision = PROVIDER_SPEC
        .replace("fixture_echo", "frame_solve")
        .replace(r#""provider": "fixture""#, r#""provider": "frame""#);
    let error = Registry::with_providers(&[("frame", &built_in_collision, fixture_call)])
        .err()
        .unwrap();
    assert!(error.contains("Duplicate tool name frame_solve"), "{error}");
}

#[test]
fn provider_spec_rejects_inline_defs_when_importing_definitions() {
    for (schema, direction) in [("input_schema", "Input"), ("output_schema", "Output")] {
        let mut spec: Value = serde_json::from_str(PROVIDER_SPEC).unwrap();
        spec["tools"][0][schema]["$defs"] = json!({"Label": {"type": "integer"}});
        let Err(error) = Registry::with_providers(&[("fixture", &spec.to_string(), fixture_call)])
        else {
            panic!("{direction} schema definitions were overwritten");
        };
        assert_eq!(
            error,
            format!("{direction} schema for fixture_echo already declares $defs")
        );
    }
}

#[test]
fn provider_tools_are_listed_validated_and_routed() {
    let engine = Engine::load(None).unwrap();
    let registry = Registry::with_providers(&[("fixture", PROVIDER_SPEC, fixture_call)]).unwrap();
    let mut state = State::Ready;
    let mut request = |method, params| {
        let frame = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        handle(frame.to_string().as_bytes(), &mut state, &engine, &registry).unwrap()["result"]
            .take()
    };

    let listed = request("tools/list", json!({}));
    let tool = listed["tools"].as_array().unwrap().last().unwrap();
    assert_eq!(tool["name"], "fixture_echo");
    for schema in ["inputSchema", "outputSchema"] {
        assert_eq!(tool[schema]["$defs"]["Label"]["minLength"], 1);
    }

    for (arguments, expected) in [
        (
            json!({"label": "hello", "note": null}),
            json!({"label": "hello", "note": null}),
        ),
        (
            json!({"label": "hello"}),
            json!({"label": "hello", "note": "default note"}),
        ),
    ] {
        let result = request(
            "tools/call",
            json!({"name": "fixture_echo", "arguments": arguments}),
        );
        assert_eq!(result["isError"], false);
        assert_eq!(result["structuredContent"], expected);
        assert_eq!(result["content"][0]["text"], expected.to_string());
    }
    let rejected = request(
        "tools/call",
        json!({"name": "fixture_echo", "arguments": {"label": ""}}),
    );
    assert_eq!(rejected["isError"], true);
    assert!(rejected.get("structuredContent").is_none());
}

#[test]
fn provider_result_must_match_declared_output_schema() {
    let engine = Engine::load(None).unwrap();
    let registry =
        Registry::with_providers(&[("fixture", PROVIDER_SPEC, |_, _| Ok(json!({})))]).unwrap();
    let error = registry
        .call(&engine, "fixture_echo", json!({"label": "hello"}))
        .unwrap_err();
    assert_eq!(error, "BikeCraft tool returned an invalid result.");
}
