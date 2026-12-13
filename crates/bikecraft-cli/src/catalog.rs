use std::{collections::BTreeMap, fmt::Write};

use icu_casemap::CaseMapper;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    engine::{Engine, ToolResult},
    registry::Arguments,
};

pub fn call(engine: &Engine, name: &str, operation: &str, args: &Arguments) -> ToolResult {
    let catalog = &engine.catalog;
    match name {
        "catalog_search" => search(catalog, args),
        "catalog_sources" => Ok(json!({
            "sources": catalog["sources"],
            "curation": catalog["curation"],
            "tube_counts_by_source": catalog["tube_counts_by_source"],
            "bent_stay_counts_by_source": catalog["bent_stay_counts_by_source"],
        })),
        "catalog_manifest" => Ok(manifest(catalog)),
        "catalog_coverage" => Ok(coverage(catalog, &engine.run(operation, json!({}))?)),
        _ => unreachable!("catalog route"),
    }
}

fn rows<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map_or(&[], Vec::as_slice)
}

struct Range<'a> {
    name: &'a str,
    unit: &'a str,
    minimum: f64,
    maximum: f64,
}

fn search(catalog: &Value, args: &Arguments) -> ToolResult {
    let string = |key| args.get(key).and_then(Value::as_str).unwrap_or_default();
    let ranges = args
        .get("dimensions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|range| {
            let minimum = range["minimum"].as_f64();
            let maximum = range["maximum"].as_f64();
            let min = minimum.unwrap_or(f64::NEG_INFINITY);
            let max = maximum.unwrap_or(f64::INFINITY);
            if (minimum.is_none() && maximum.is_none()) || min > max {
                return Err(
                    "Supply at least one dimension bound and keep minimum at or below maximum.",
                );
            }
            Ok(Range {
                name: range["name"].as_str().expect("dimension name"),
                unit: range["unit"].as_str().expect("dimension unit"),
                minimum: min,
                maximum: max,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mapper = CaseMapper::new();
    let query = mapper.fold_string(string("query"));
    let interface = mapper.fold_string(string("interface"));
    let empty_interfaces = json!({});
    let exact_filters = [
        ("kind", string("kind")),
        ("geometry_status", string("geometry_status")),
        ("geometry_quality", string("geometry_quality")),
    ];
    let tubes = rows(catalog, "tubes").iter().map(|tube| {
        let mut row = json!({"kind":"tube","id":tube["code"]});
        row.as_object_mut()
            .expect("object")
            .extend(tube.as_object().expect("validated tube").clone());
        row
    });
    let records: Vec<_> = tubes
        .chain(rows(catalog, "components").iter().cloned())
        .filter(|row| {
            exact_filters
                .iter()
                .all(|(key, value)| value.is_empty() || row[*key] == *value)
                && (query.is_empty()
                    || discovery_json(row)
                        .to_ascii_lowercase()
                        .contains(query.as_ref()))
                && (interface.is_empty()
                    || discovery_json(row.get("interfaces").unwrap_or(&empty_interfaces))
                        .to_ascii_lowercase()
                        .contains(interface.as_ref()))
                && ranges.iter().all(|range| {
                    let value = match (range.unit, range.name) {
                        ("mm", "od") if row["kind"] == "tube" => &row["od"],
                        ("mm", "stock_length") if row["kind"] == "tube" => &row["length"],
                        ("mm", _) if row["kind"] == "tube" => &Value::Null,
                        ("mm", _) => &row["dimensions_mm"][range.name],
                        ("deg", _) => &row["angles_deg"][range.name],
                        ("g", "mass") => &row["mass_g"],
                        _ => &Value::Null,
                    };
                    value
                        .as_f64()
                        .is_some_and(|number| (range.minimum..=range.maximum).contains(&number))
                })
        })
        .collect();
    Ok(json!({"records":records, "units":catalog["units"], "compatibility":"not_evaluated"}))
}

pub fn digest(catalog: &Value) -> String {
    format!("{:x}", Sha256::digest(canonical_json(catalog).as_bytes()))
}

fn manifest(catalog: &Value) -> Value {
    let mut sources: Vec<_> = rows(catalog, "sources").iter().collect();
    sources.sort_by_key(|source| source["id"].as_str());
    let sources: Vec<_> = sources
        .into_iter()
        .map(|source| json!({"id":source["id"], "sha256":source["sha256"]}))
        .collect();
    json!({
        "schema_version": 1,
        "catalog_sha256": digest(catalog),
        "sources": sources,
        "source_hashes_verified": false,
    })
}

fn count<'a>(values: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    counts
}

fn declared<'a>(object: &'a Value, field: &str) -> &'a str {
    object[field]
        .as_str()
        .filter(|value| !value.is_empty())
        .unwrap_or("unspecified")
}

fn coverage(catalog: &Value, library: &Value) -> Value {
    let mut families: Vec<_> = rows(library, "families").iter().collect();
    families.sort_by_key(|row| row["family"].as_str());
    let families: Vec<_> = families
        .into_iter()
        .map(|family| {
            let presets: Vec<_> = rows(library, "presets")
                .iter()
                .filter(|preset| preset["family"] == family["family"])
                .collect();
            let levels = count(
                presets
                    .iter()
                    .map(|preset| declared(preset, "geometry_level")),
            );
            let evidence = count(
                presets
                    .iter()
                    .filter_map(|preset| preset["evidence"].as_object())
                    .flat_map(|evidence| evidence.values().map(|entry| declared(entry, "basis"))),
            );
            let mut slots: Vec<_> = rows(family, "slots").iter().collect();
            slots.sort_by_key(|slot| slot.as_str());
            let mut result = json!({
                "family": family["family"], "slots": slots, "preset_count": presets.len(),
                "geometry_levels": levels, "parameter_evidence": evidence,
            });
            for key in ["slot_pattern", "study_slot"] {
                if let Some(value) = family.get(key) {
                    result[key] = value.clone();
                }
            }
            result
        })
        .collect();
    let components = rows(catalog, "components");
    let mut by_kind = BTreeMap::<_, Vec<_>>::new();
    for record in components {
        by_kind
            .entry(declared(record, "kind"))
            .or_default()
            .push(record);
    }
    let kinds: Vec<_> = by_kind.into_iter().map(|(kind, records)| json!({
        "kind": kind, "record_count": records.len(),
        "geometry_quality": count(records.iter().map(|row| declared(row, "geometry_quality"))),
        "records_with_conflicts": records.iter().filter(|row| !rows(row, "conflicts").is_empty()).count(),
    })).collect();
    let tubes = rows(catalog, "tubes");
    let tube_families: Vec<_> = count(tubes.iter().map(|tube| declared(tube, "family")))
        .into_iter()
        .map(|(family, count)| json!({"family":family, "record_count":count}))
        .collect();
    let sources = rows(catalog, "sources");
    let hashed = sources
        .iter()
        .filter(|row| row["sha256"].as_str().is_some_and(|hash| !hash.is_empty()))
        .count();
    json!({
        "schema_version": 1,
        "catalog": {
            "tube_records": tubes.len(), "tube_families": tube_families,
            "component_records": components.len(), "component_kinds": kinds,
            "sources": {"total": sources.len(), "hash_declared": hashed, "hash_missing": sources.len() - hashed},
        },
        "reusable_presets": {"library_version": library["library_version"], "families": families},
        "scope": {
            "source_hashes": "presence only; source bytes were not verified",
            "geometry": "declared levels only; asset bytes, physical fit and compatibility not checked",
            "classification": "catalog kinds and reusable preset families are separate namespaces",
            "evidence_counts": "one count per preset parameter evidence entry, not independent measurements",
        }
    })
}

// The Python catalog searches its default JSON representation, including field
// names, spaces and ASCII escapes. Its manifest instead hashes sorted UTF-8.
fn discovery_json(value: &Value) -> String {
    encode_json(value, true)
}

pub fn canonical_json(value: &Value) -> String {
    encode_json(value, false)
}

fn encode_json(value: &Value, discovery: bool) -> String {
    fn append_string(out: &mut String, text: &str, discovery: bool) {
        let encoded = json!(text).to_string();
        if discovery {
            for character in encoded.chars() {
                if character.is_ascii() && character != '\u{7f}' {
                    out.push(character);
                } else {
                    for unit in character.encode_utf16(&mut [0; 2]) {
                        write!(out, "\\u{unit:04x}").expect("write to string");
                    }
                }
            }
        } else {
            out.push_str(&encoded);
        }
    }

    fn append(out: &mut String, value: &Value, discovery: bool) {
        let comma = if discovery { ", " } else { "," };
        match value {
            Value::String(text) => append_string(out, text, discovery),
            Value::Array(values) => {
                out.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index != 0 {
                        out.push_str(comma);
                    }
                    append(out, value, discovery);
                }
                out.push(']');
            }
            Value::Object(object) => {
                let mut entries: Vec<_> = object.iter().collect();
                if !discovery {
                    entries.sort_by_key(|(key, _)| *key);
                }
                out.push('{');
                for (index, (key, value)) in entries.into_iter().enumerate() {
                    if index != 0 {
                        out.push_str(comma);
                    }
                    append_string(out, key, discovery);
                    out.push_str(if discovery { ": " } else { ":" });
                    append(out, value, discovery);
                }
                out.push('}');
            }
            Value::Number(number) if number.is_f64() => {
                // Both runtimes use a shortest round-trip mantissa. Python
                // writes a sign and two digits for scientific exponents.
                let text = format!("{:?}", number.as_f64().expect("finite JSON float"));
                if let Some((mantissa, exponent)) = text.split_once('e') {
                    let exponent: i32 = exponent.parse().expect("formatted exponent");
                    write!(out, "{mantissa}e{exponent:+03}").expect("write to string");
                } else {
                    out.push_str(&text);
                }
            }
            _ => out.push_str(&value.to_string()),
        }
    }

    let mut output = String::new();
    append(&mut output, value, discovery);
    output
}
