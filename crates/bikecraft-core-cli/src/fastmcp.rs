//! FastMCP's compatibility pass for tool arguments that arrive as JSON strings.

use serde_json::Value;

/// Decode top-level JSON object, array and null strings. Numbers, booleans,
/// quoted strings and nested values stay as written.
pub fn decode_json_strings(arguments: &Value) -> Value {
    let mut decoded = arguments.clone();
    decode_json_strings_except(&mut decoded, |_| false);
    decoded
}

/// Apply the same pass in place, skipping unknown and plain-string parameters
/// as specified by the caller's tool schema.
pub fn decode_json_strings_except(arguments: &mut Value, skip: impl Fn(&str) -> bool) {
    let Value::Object(map) = arguments else {
        return;
    };
    for (name, value) in map {
        if skip(name) {
            continue;
        }
        if let Value::String(text) = value {
            if let Ok(parsed @ (Value::Object(_) | Value::Array(_) | Value::Null)) =
                serde_json::from_str(text)
            {
                *value = parsed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bikecraft_core::brake_evidence::brake_mount_check;
    use serde_json::{json, Value};
    use std::fs;
    use std::path::PathBuf;

    use super::decode_json_strings;

    #[test]
    fn decodes_objects_arrays_and_null_only() {
        let decoded = decode_json_strings(&json!({
            "object": "{\"a\": [1]}", "array": " [1, 2] ", "null": "null", "number": "80.5", "flag": "true",
            "quoted": "\"x\"", "text": "caliper", "padded": "  {\"a\": 1}", "broken": "{\"a\": ",
            "structured": {"inner": "{\"a\": 1}"}, "count": 3,
        }));
        assert_eq!(
            decoded,
            json!({
                "object": {"a": [1]}, "array": [1, 2], "null": null, "number": "80.5", "flag": "true",
                "quoted": "\"x\"", "text": "caliper", "padded": {"a": 1}, "broken": "{\"a\": ",
                "structured": {"inner": "{\"a\": 1}"}, "count": 3,
            })
        );
        assert_eq!(decode_json_strings(&Value::Null), Value::Null);
        assert_eq!(decode_json_strings(&json!([1])), json!([1]));
    }

    /// Every Python golden through the path the MCP server takes: decode the strings, then run core.
    #[test]
    fn every_brake_golden_is_reproduced_through_the_decoder() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mcp_parity/brake_mount_check");
        let mut paths: Vec<_> = fs::read_dir(dir)
            .expect("fixture folder")
            .map(|e| e.expect("entry").path())
            .collect();
        paths.sort();
        let (mut checked, mut decoded_fixtures, mut failures) = (0, 0, Vec::new());
        for path in paths
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
        {
            let name = path
                .file_stem()
                .expect("name")
                .to_string_lossy()
                .into_owned();
            let doc: Value =
                serde_json::from_str(&fs::read_to_string(path).expect("fixture")).expect("json");
            let arguments = &doc["arguments"];
            let decoded = decode_json_strings(arguments);
            let flagged = doc["fastmcp_decodes"].as_bool().unwrap_or(false);
            // FastMCP leaves an argument the tool does not have alone; this helper does not know the
            // parameters, so it also decodes those, which core then ignores.
            let mut known = arguments.clone();
            let mut known_decoded = decoded.clone();
            for key in ["colour", "extra"] {
                for object in [&mut known, &mut known_decoded] {
                    object.as_object_mut().map(|map| map.remove(key));
                }
            }
            if (known_decoded != known) != flagged {
                failures.push(format!(
                    "{name}: FastMCP decoding is {flagged} in Python, {} here",
                    known_decoded != known
                ));
            }
            decoded_fixtures += usize::from(flagged);
            let actual = brake_mount_check(doc["python_tool"].as_str().expect("tool"), &decoded);
            let ok = match (&actual, doc["expected_error"].as_str()) {
                (Ok(value), None) => *value == doc["expected"],
                (Err(message), Some(expected)) => message == expected,
                _ => false,
            };
            if !ok {
                failures.push(format!(
                    "{name}: {actual:?} differs from {}",
                    doc["expected"]
                ));
            }
            checked += 1;
        }
        assert!(
            failures.is_empty(),
            "{} of {checked} fixtures differ:\n{}",
            failures.len(),
            failures.join("\n")
        );
        assert!(
            checked > 300 && decoded_fixtures >= 8,
            "{checked} fixtures, {decoded_fixtures} decoded"
        );
    }
}
