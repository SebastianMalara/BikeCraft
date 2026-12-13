use std::collections::BTreeMap;

use bikecraft_core::{json::revision, parts};
use serde_json::{json, Value};

pub fn review(part: &Value) -> Value {
    let record = &part["record"];
    let tube = part["type"] == "tube";
    let sources: BTreeMap<_, _> = part["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|source| Some((source["id"].as_str()?, source)))
        .collect();
    let mut fields = BTreeMap::new();
    if let Some(kind) = parts::kind(super::kind(part)) {
        for field in kind.fields {
            let value = record.pointer(&format!("/{}", field.path.replace('.', "/")));
            if !field.required && value.is_none() {
                continue;
            }
            if let Some(items) = value.and_then(Value::as_array) {
                for (index, item) in items.iter().enumerate() {
                    fields.insert(
                        format!("{}.{index}", field.path),
                        (item, field.unit, field.maps_to),
                    );
                }
            } else {
                fields.insert(
                    field.path.to_owned(),
                    (value.unwrap_or(&Value::Null), field.unit, field.maps_to),
                );
            }
        }
    }
    for (group, unit) in [("dimensions_mm", "mm"), ("angles_deg", "deg")] {
        if let Some(values) = record[group].as_object() {
            for (name, value) in values {
                fields
                    .entry(format!("{group}.{name}"))
                    .or_insert((value, unit, None));
            }
        }
    }
    if let Some(mass) = record.get("mass_g") {
        fields.entry("mass_g".into()).or_insert((mass, "g", None));
    }

    let mut groups = BTreeMap::<Vec<&str>, Vec<Value>>::new();
    for (path, (value, unit, mapping)) in fields {
        let mut ids = if tube {
            parts::tube_citations(record, &path)
        } else {
            record["field_sources"][&path]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect()
        };
        ids.sort_unstable();
        let printed = record["printed"].get(&path).or_else(|| {
            let (array, _) = path.rsplit_once('.')?;
            tube.then(|| record["printed"].get(array)).flatten()
        });
        let explicit = &record["derived"][&path];
        let parsed = printed
            .and_then(Value::as_str)
            .filter(|_| unit == "mm")
            .and_then(|text| parts::parse_length(text).ok());
        let parse_changes_value = parsed
            .zip(value.as_f64())
            .is_some_and(|(printed, stored)| (printed - stored).abs() > 0.000_001);
        let converted_unit = parsed.is_some()
            && printed.and_then(Value::as_str).is_some_and(|text| {
                let text = text.trim().to_ascii_lowercase();
                text.ends_with("in") || text.ends_with('"')
            });
        let material = tube && path == "material";
        let required = !value.is_null()
            && (mapping.is_some()
                || !explicit.is_null()
                || converted_unit
                || parse_changes_value
                || material);
        let mut row = json!({
            "field":path, "value":value, "unit":unit, "printed":printed,
            "parsed_mm":parsed, "conversion":explicit, "datum":record["datums"][&path],
            "maps_to":mapping, "missing_value":value.is_null(), "missing_source":ids.is_empty(),
            "requires_check":required,
        });
        if material {
            row["material_family"] = json!(parts::tube_material(record));
        }
        if required {
            let evidence: Vec<_> = ids.iter().map(|id| sources.get(id)).collect();
            let offset = "dimensions_mm.offset";
            let conversion_evidence = (explicit["formula"] == "direct_from_axial").then(|| {
                let sources: Vec<_> = record["field_sources"][offset]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|id| sources.get(id))
                    .collect();
                json!({"printed":record["printed"][offset],"sources":sources})
            });
            let tube_page = record["source_id"]
                .as_str()
                .filter(|id| tube && ids.contains(id))
                .map(|_| &record["source_page"]);
            row["check"] = json!(revision(&json!({
                "part":parts::part_id(part), "row":row, "sources":evidence,
                "tube_page":tube_page, "conversion_evidence":conversion_evidence,
            })));
        }
        groups.entry(ids).or_default().push(row);
    }
    let groups: Vec<_> = groups
        .into_iter()
        .map(|(ids, rows)| {
            let evidence: Vec<_> = ids
                .iter()
                .map(|id| {
                    let page = if tube && record["source_id"] == *id {
                        record["source_page"].clone()
                    } else {
                        Value::Null
                    };
                    json!({"id":id,"source":sources.get(id),"page":page})
                })
                .collect();
            let other: Vec<_> = rows
                .iter()
                .filter(|row| row["requires_check"] != true)
                .collect();
            let check = (!other.is_empty()).then(|| {
                revision(&json!({
                    "part":parts::part_id(part), "sources":evidence, "fields":other,
                }))
            });
            json!({"sources":evidence,"fields":rows,"check":check})
        })
        .collect();
    let conflicts: Vec<_> = record["conflicts"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, conflict)| {
            json!({
                "conflict":conflict,
                "check":revision(&json!({"part":parts::part_id(part), "index":index,
                    "conflict":conflict, "record":record, "sources":part["sources"]})),
            })
        })
        .collect();
    json!({"groups":groups,"conflicts":conflicts})
}
