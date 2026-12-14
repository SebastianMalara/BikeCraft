//! The frame dimensions that changed between two revisions: the summary the
//! project archive stores with each revision (`changed_dimensions` in
//! `src/bikecraft/project_archive.py`, `archiveChanges` in `the original Online archive adapter`).
//! Numeric top-level geometry fields are listed by key (at most twelve; `count` has
//! the total); `other` says whether anything else differs, apart from the evidence
//! records that accompany a dimension edit.

use serde_json::{json, Map, Value};

use crate::json::canonical;

pub const MAX_CHANGED_FIELDS: usize = 12;

fn geometry(document: &Value) -> Map<String, Value> {
    let frame = document.get("frame").unwrap_or(document);
    frame
        .get("geometry")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Numbers and null (JavaScript's `undefined` too: a missing key reads as null).
fn scalar(v: Option<&Value>) -> bool {
    v.is_none_or(|v| v.is_null() || v.is_number())
}

/// Same numeric value, as JavaScript's `!==` compares numbers.
fn equal(a: Option<&Value>, b: Option<&Value>) -> bool {
    let a = a.filter(|v| !v.is_null());
    let b = b.filter(|v| !v.is_null());
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.as_f64() == b.as_f64(),
        _ => false,
    }
}

pub fn changed_dimensions(previous_revision: &str, previous: &Value, current: &Value) -> Value {
    let (before, after) = (geometry(previous), geometry(current));
    let mut keys: Vec<&String> = before.keys().chain(after.keys()).collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    keys.dedup();
    let mut fields = Vec::new();
    for key in keys {
        let (old, new) = (before.get(key), after.get(key));
        if scalar(old) && scalar(new) && !equal(old, new) {
            fields.push(json!({"field": key, "before": old.cloned().unwrap_or(Value::Null), "after": new.cloned().unwrap_or(Value::Null)}));
        }
    }
    let changed: Vec<&str> = fields.iter().filter_map(|f| f["field"].as_str()).collect();
    let rest = |document: &Value| {
        let mut copy = document.as_object().cloned().unwrap_or_default();
        copy.remove("evidence");
        let trimmed: Map<String, Value> = geometry(document)
            .into_iter()
            .filter(|(k, _)| !changed.contains(&k.as_str()))
            .collect();
        match copy.get_mut("frame").and_then(Value::as_object_mut) {
            Some(frame) => {
                frame.remove("evidence");
                frame.insert("geometry".into(), Value::Object(trimmed));
            }
            None => {
                copy.insert("geometry".into(), Value::Object(trimmed));
            }
        }
        canonical(&Value::Object(copy))
    };
    let other = rest(previous) != rest(current);
    json!({
        "against": previous_revision,
        "count": fields.len(),
        "fields": fields.into_iter().take(MAX_CHANGED_FIELDS).collect::<Vec<_>>(),
        "other": other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_changed_numbers_and_other_edits() {
        let a = json!({"geometry": {"name": "A", "reach": 380, "stack": 560}, "evidence": {"reach": 1}});
        let b = json!({"geometry": {"name": "A", "reach": 390.0, "stack": 560.0}, "evidence": {"reach": 2}});
        let c = changed_dimensions("r0", &a, &b);
        assert_eq!(c["count"], 1);
        assert_eq!(
            c["fields"][0],
            json!({"field": "reach", "before": 380, "after": 390.0})
        );
        assert_eq!(c["other"], false);
        let d = json!({"geometry": {"name": "B", "reach": 380, "stack": 560}});
        assert_eq!(changed_dimensions("r0", &a, &d)["other"], true);
        let framed = |r: f64| json!({"frame": {"geometry": {"reach": r}, "evidence": {}}, "assembly_version": 1});
        let c = changed_dimensions("r1", &framed(1.0), &framed(2.0));
        assert_eq!(
            (c["count"].as_u64(), c["other"].as_bool()),
            (Some(1), Some(false))
        );
    }
}
