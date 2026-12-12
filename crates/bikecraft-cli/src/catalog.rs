use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
};

use icu_casemap::CaseMapper;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{
    engine::{Engine, ToolResult},
    registry::Arguments,
};

fn nonempty_str(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty())
}

fn json_number_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(xs), Value::Array(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| json_number_eq(x, y))
        }
        _ => a == b,
    }
}

fn validate_counts(
    declared: Option<&Value>,
    actual: BTreeMap<&str, usize>,
    label: &str,
) -> Result<(), String> {
    let Some(declared) = declared.filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let map = declared
        .as_object()
        .ok_or_else(|| format!("{label} must be an object"))?;
    let mut expected = BTreeMap::new();
    for (source_id, count) in map {
        let count = count
            .as_u64()
            .filter(|&c| c > 0)
            .ok_or_else(|| format!("{label} must contain positive integers"))?;
        expected.insert(source_id.as_str(), count as usize);
    }
    if expected != actual {
        return Err(format!("{label} must match the records grouped by source"));
    }
    Ok(())
}

/// Validate catalog IDs and provenance references (mirroring `catalog_schema.py`).
pub fn validate(catalog: &Value) -> Result<(), String> {
    let sources = catalog
        .get("sources")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog requires an array named sources".to_owned())?;
    let tubes = catalog
        .get("tubes")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog requires an array named tubes".to_owned())?;
    let components = catalog
        .get("components")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog requires an array named components".to_owned())?;

    let mut by_source = BTreeMap::<&str, &Value>::new();
    for source in sources {
        let id = nonempty_str(&source["id"])
            .ok_or_else(|| "Catalog source requires a non-empty id".to_owned())?;
        if by_source.insert(id, source).is_some() {
            return Err(format!("Duplicate source or catalog record ID: {id}"));
        }
        if source["official"] == false {
            let ok = nonempty_str(&source["publisher"]).is_some()
                && nonempty_str(&source["url"]).is_some_and(|u| u.starts_with("https://"));
            if !ok {
                return Err(format!(
                    "Unofficial sources require a publisher and HTTPS URL: {id}"
                ));
            }
        }
    }

    let bent_records: &[Value] = match catalog.get("bent_stays").filter(|v| !v.is_null()) {
        None => &[],
        Some(bent) => bent
            .get("records")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .ok_or_else(|| "Catalog bent_stays requires a records array".to_owned())?,
    };

    let mut ids = HashSet::new();
    let mut tube_counts = BTreeMap::<&str, usize>::new();
    for tube in tubes {
        let code = nonempty_str(&tube["code"])
            .ok_or_else(|| "Catalog tube requires a non-empty code".to_owned())?;
        if !ids.insert(code) {
            return Err(format!("Duplicate source or catalog record ID: {code}"));
        }
        let source_id = nonempty_str(&tube["source_id"])
            .ok_or_else(|| format!("Tube requires a source_id: {code}"))?;
        let source = by_source
            .get(source_id)
            .ok_or_else(|| format!("Unknown tube source: {source_id}"))?;
        *tube_counts.entry(source_id).or_insert(0) += 1;
        let supplier = source["tube_supplier"].as_str();
        let has_page = tube.get("source_page").is_some_and(|v| !v.is_null());
        if supplier == Some("generic") {
            if has_page {
                return Err(format!(
                    "Nominal tube values have no manufacturer page: {code}"
                ));
            }
        } else if !has_page {
            return Err(format!("Tube requires a source page: {code}"));
        }
        if let Some(supplier) = supplier.filter(|&s| s != "generic") {
            let complete = nonempty_str(&source["url"]).is_some()
                && source["catalog_year"].as_i64().is_some_and(|y| y >= 1900)
                && nonempty_str(&source["catalog_status"]).is_some();
            if !complete {
                return Err(format!(
                    "Incomplete manufacturer source ({supplier}): {source_id}"
                ));
            }
        }
    }
    validate_counts(
        catalog.get("tube_counts_by_source"),
        tube_counts,
        "Tube counts",
    )?;

    let mut bent_counts = BTreeMap::<&str, usize>::new();
    for record in bent_records {
        let code = nonempty_str(&record["code"])
            .ok_or_else(|| "Bent stay requires a non-empty code".to_owned())?;
        if !ids.insert(code) {
            return Err(format!("Duplicate source or catalog record ID: {code}"));
        }
        let source_id = nonempty_str(&record["source_id"])
            .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
        let mut refs = HashSet::new();
        if !by_source.contains_key(source_id) || !refs.insert(source_id) {
            return Err(format!("Invalid bent stay sources: {code}"));
        }
        *bent_counts.entry(source_id).or_insert(0) += 1;
        if let Some(confirmed) = record.get("confirmed_by").filter(|v| !v.is_null()) {
            let confirmed = confirmed
                .as_array()
                .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
            for item in confirmed {
                let ref_id = nonempty_str(&item["source_id"])
                    .ok_or_else(|| format!("Invalid bent stay sources: {code}"))?;
                if !by_source.contains_key(ref_id) || !refs.insert(ref_id) {
                    return Err(format!("Invalid bent stay sources: {code}"));
                }
            }
        }
    }
    validate_counts(
        catalog.get("bent_stay_counts_by_source"),
        bent_counts,
        "Bent stay counts",
    )?;

    for component in components {
        let id = nonempty_str(&component["id"])
            .ok_or_else(|| "Catalog component requires a non-empty id".to_owned())?;
        if !ids.insert(id) {
            return Err(format!("Duplicate source or catalog record ID: {id}"));
        }
        let source_ids = component
            .get("source_ids")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("Invalid sources for {id}"))?;
        let mut refs = HashSet::new();
        for ref_val in source_ids {
            let ref_id =
                nonempty_str(ref_val).ok_or_else(|| format!("Invalid sources for {id}"))?;
            if !by_source.contains_key(ref_id) || !refs.insert(ref_id) {
                return Err(format!("Invalid sources for {id}"));
            }
        }

        let mut field_sources = BTreeMap::<&str, Vec<&str>>::new();
        if let Some(fs_val) = component.get("field_sources").filter(|v| !v.is_null()) {
            let fs_map = fs_val
                .as_object()
                .ok_or_else(|| format!("Invalid field provenance for {id}"))?;
            for (field, field_refs) in fs_map {
                let arr = field_refs
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or_else(|| format!("Invalid field provenance for {id}: {field}"))?;
                let mut seen = HashSet::new();
                let mut ordered = Vec::with_capacity(arr.len());
                for item in arr {
                    let ref_id = nonempty_str(item)
                        .ok_or_else(|| format!("Invalid field provenance for {id}: {field}"))?;
                    if !refs.contains(ref_id) || !seen.insert(ref_id) {
                        return Err(format!("Invalid field provenance for {id}: {field}"));
                    }
                    ordered.push(ref_id);
                }
                field_sources.insert(field.as_str(), ordered);
            }
        }

        match component["geometry_quality"].as_str() {
            Some("dimensioned") => {
                for key in ["dimensions_mm", "angles_deg"] {
                    if let Some(map) = component.get(key).and_then(Value::as_object) {
                        for name in map.keys() {
                            let qualified = format!("{key}.{name}");
                            if !field_sources.contains_key(qualified.as_str()) {
                                return Err(format!(
                                    "Every declared dimension requires field provenance: {id}: {qualified}"
                                ));
                            }
                        }
                    }
                }
            }
            Some("envelope") if !field_sources.contains_key("envelope_mm") => {
                return Err(format!("Envelope quality requires field provenance: {id}"));
            }
            _ => {}
        }

        if let Some(uv_val) = component.get("unofficial_values").filter(|v| !v.is_null()) {
            let uv_map = uv_val
                .as_object()
                .ok_or_else(|| format!("Invalid unofficial values for {id}"))?;
            for (field, evidence) in uv_map {
                let citations = evidence
                    .get("citations")
                    .and_then(Value::as_array)
                    .filter(|a| !a.is_empty())
                    .ok_or_else(|| format!("Invalid unofficial citations for {id}: {field}"))?;
                let mut seen = HashSet::new();
                let mut citation_ids = Vec::with_capacity(citations.len());
                for citation in citations {
                    let ref_id = nonempty_str(&citation["source_id"])
                        .ok_or_else(|| format!("Invalid unofficial citations for {id}: {field}"))?;
                    if nonempty_str(&citation["printed"]).is_none()
                        || !refs.contains(ref_id)
                        || !seen.insert(ref_id)
                        || by_source[ref_id]["official"] != false
                    {
                        return Err(format!("Invalid unofficial citations for {id}: {field}"));
                    }
                    citation_ids.push(ref_id);
                }
                let Some((group, name)) = field
                    .split_once('.')
                    .filter(|(g, n)| matches!(*g, "drivetrain" | "dimensions_mm") && !n.is_empty())
                else {
                    return Err(format!("Invalid unofficial field for {id}: {field}"));
                };
                let note_only = evidence["note_only"]
                    .as_bool()
                    .ok_or_else(|| format!("Invalid unofficial value for {id}: {field}"))?;
                let active_refs = field_sources
                    .get(field.as_str())
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                if note_only {
                    if citation_ids.iter().any(|c| active_refs.contains(c)) {
                        return Err(format!(
                            "Unofficial note cannot source an active value: {id}: {field}"
                        ));
                    }
                } else {
                    let active = component
                        .get(group)
                        .and_then(|g| g.get(name))
                        .filter(|v| !v.is_null());
                    if !active.is_some_and(|a| json_number_eq(&evidence["value"], a))
                        || citation_ids.as_slice() != active_refs
                    {
                        return Err(format!(
                            "Unofficial value must match the active field and its citations: {id}: {field}"
                        ));
                    }
                }
            }
        }

        if component.get("drivetrain").is_some_and(|v| !v.is_null()) {
            if nonempty_str(&component["model"]).is_none()
                || !field_sources.contains_key("drivetrain")
            {
                return Err(format!(
                    "Drivetrain records require a model and field sources: {id}"
                ));
            }
            for &ref_id in &refs {
                let source = by_source[ref_id];
                if nonempty_str(&source["url"]).is_none()
                    || nonempty_str(&source["page_numbering"]).is_none()
                {
                    return Err(format!(
                        "Drivetrain sources require a URL and page or section: {id}"
                    ));
                }
            }
        }

        if let Some(asset) = component.get("asset").filter(|v| !v.is_null()) {
            let rights = nonempty_str(&asset["rights_source_id"])
                .ok_or_else(|| format!("Asset rights source not declared for {id}"))?;
            if !refs.contains(rights) {
                return Err(format!("Asset rights source not declared for {id}"));
            }
        }

        if let Some(conflicts) = component.get("conflicts").filter(|v| !v.is_null()) {
            let conflicts = conflicts
                .as_array()
                .ok_or_else(|| format!("Conflict source not declared for {id}"))?;
            for conflict in conflicts {
                let values = conflict
                    .get("values")
                    .and_then(Value::as_array)
                    .ok_or_else(|| format!("Conflict source not declared for {id}"))?;
                for value in values {
                    let ref_id = nonempty_str(&value["source_id"])
                        .ok_or_else(|| format!("Conflict source not declared for {id}"))?;
                    if !refs.contains(ref_id) {
                        return Err(format!("Conflict source not declared for {id}"));
                    }
                }
            }
        }
    }

    let mut aliases = HashSet::new();
    for record in bent_records {
        if let Some(list) = record.get("aliases").filter(|v| !v.is_null()) {
            let list = list
                .as_array()
                .ok_or_else(|| "Bent stay aliases must be an array".to_owned())?;
            for alias in list {
                let alias = nonempty_str(alias).ok_or_else(|| {
                    "Bent stay aliases must be unique and differ from record IDs".to_owned()
                })?;
                if !aliases.insert(alias) || ids.contains(alias) {
                    return Err(
                        "Bent stay aliases must be unique and differ from record IDs".to_owned(),
                    );
                }
            }
        }
    }

    Ok(())
}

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

fn manifest(catalog: &Value) -> Value {
    let mut sources: Vec<_> = rows(catalog, "sources").iter().collect();
    sources.sort_by_key(|source| source["id"].as_str());
    let sources: Vec<_> = sources
        .into_iter()
        .map(|source| json!({"id":source["id"], "sha256":source["sha256"]}))
        .collect();
    json!({
        "schema_version": 1,
        "catalog_sha256": format!("{:x}", Sha256::digest(canonical_json(catalog).as_bytes())),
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
