//! Parts-library policy for hosts that exchange v1 part files and bundles.
//! Hosts supply the records and clock. Persistence is handled by the host.
mod review;

use std::collections::{BTreeMap, BTreeSet};

use bikecraft_core::parts::{self, Profile, BUNDLE_FORMAT, FORMAT_VERSION, PART_FORMAT};
use serde_json::{json, Value};

pub use review::review;

/// Native catalog consumers share the same ordered merge as the web picker.
/// Validate the full result to reject duplicate ids and dangling citations.
#[cfg(not(target_arch = "wasm32"))]
pub fn append_slider_catalog(catalog: &mut Value) -> Result<(), String> {
    let mut sliders = parts::slider_catalog();
    for key in ["sources", "components"] {
        catalog
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .ok_or_else(|| format!("Catalog requires an array named {key}"))?
            .append(sliders[key].as_array_mut().expect("bundled slider rows"));
    }
    bikecraft_core::catalog::validate(catalog)
}

pub type Records = BTreeMap<String, Value>;

pub fn kind(part: &Value) -> &str {
    if part["type"] == "tube" {
        "tube"
    } else {
        part["record"]["kind"].as_str().unwrap_or_default()
    }
}

pub fn summary(id: &str, part: &Value) -> Value {
    let record = &part["record"];
    json!({
        "ref": format!("user:{id}"), "kind": kind(part),
        "brand": record.get("brand").or_else(|| record.get("maker")),
        "name": record.get("name").or_else(|| record.get("label")).or_else(|| record.get("family")),
        "status": part["status"], "revision": part["revision"], "digest": parts::digest(part),
        "licence": part["licence"].as_str().unwrap_or("private"),
    })
}

pub fn bundle(parts: Vec<Value>, purpose: &str, version: &str, catalog_digest: &str) -> Value {
    json!({
        "format": BUNDLE_FORMAT, "format_version": FORMAT_VERSION, "purpose": purpose,
        "bikecraft_version": version, "catalog_digest": catalog_digest, "parts": parts,
    })
}

pub fn draft(mut part: Value) -> Value {
    if let Some(fields) = part.as_object_mut() {
        fields.insert("status".into(), json!("draft"));
        fields.remove("declaration");
    }
    part
}

pub fn stamp(part: &mut Value, revision: u64, date: &str) {
    part["revision"] = json!(revision);
    part["updated_on"] = json!(date);
}

pub fn validation(part: &Value, profile: Profile) -> Value {
    if part["format"] == BUNDLE_FORMAT {
        parts::validate_bundle(part, profile)
    } else {
        json!(parts::validate(part, profile))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Keep,
    Replace,
    Both,
}

pub struct ImportPlan {
    pub preview: Value,
    pub writes: Records,
}

/// Plan a single part or an entire bundle before touching storage. Agents can
/// add drafts and replace drafts. Ready entries are protected even on import.
pub fn plan_import(
    input: &Value,
    records: &Records,
    conflict: Option<Conflict>,
    drafts_only: bool,
    skip_invalid: bool,
) -> ImportPlan {
    let mut plan = ImportPlan {
        preview: json!({"valid":false,"conflict":false,"entries":[]}),
        writes: Records::new(),
    };
    let incoming = if input["format"] == PART_FORMAT {
        std::slice::from_ref(input)
    } else {
        let report = parts::validate_bundle(input, Profile::Draft);
        if report["errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty())
        {
            plan.preview["validation"] = report;
            return plan;
        }
        input["parts"].as_array().expect("checked bundle")
    };
    let contribution = input["purpose"] == "contribution";
    let mut reserved: BTreeSet<_> = records.keys().cloned().collect();
    reserved.extend(
        incoming
            .iter()
            .filter_map(parts::part_id)
            .map(str::to_owned),
    );
    let mut seen = BTreeSet::new();
    let mut invalid = false;
    let mut blocked = false;
    let mut entries = Vec::new();
    for (index, part) in incoming.iter().enumerate() {
        let profile = if contribution {
            Profile::Contribution
        } else if part["status"] == "ready" && !drafts_only {
            Profile::Local
        } else {
            Profile::Draft
        };
        let report = parts::validate(part, profile);
        let id = parts::part_id(part).filter(|id| parts::is_slug(id));
        if !report.valid || id.is_none() {
            invalid = true;
            entries.push(json!({"index":index,"action":"invalid","validation":report,
                "reason": if id.is_none() { Some("A library part needs a valid id.") } else { None }}));
            continue;
        }
        let id = id.expect("checked id");
        let digest = &report.digest;
        let mut row = json!({"index":index,"ref":format!("user:{id}"),"incoming":summary(id,part)});
        // The core already rejects different records with one ID, regardless
        // of kind. Ignore repeated identical entries in the validated bundle.
        if !seen.insert(id) {
            row["action"] = json!("unchanged");
            entries.push(row);
            continue;
        }
        let mut target = id.to_owned();
        let mut imported = if drafts_only {
            draft(part.clone())
        } else {
            part.clone()
        };
        let action = match records.get(id) {
            None => "add",
            Some(local) => {
                row["local"] = summary(id, local);
                row["private_metadata_differs"] = json!(
                    local["private_notes"] != part["private_notes"]
                        || local["draft_input"] != part["draft_input"]
                );
                if parts::digest(local) == *digest {
                    "unchanged"
                } else {
                    row["local_part"] = parts::portable(local);
                    row["incoming_part"] = parts::portable(part);
                    match conflict {
                        None => {
                            blocked = true;
                            "conflict"
                        }
                        Some(Conflict::Keep) => "keep",
                        Some(Conflict::Replace) if drafts_only && local["status"] == "ready" => {
                            blocked = true;
                            row["reason"] =
                                json!("MCP cannot replace a ready part. Keep it or import a copy.");
                            "conflict"
                        }
                        Some(Conflict::Replace) => "replace",
                        Some(Conflict::Both) => {
                            target = (2..)
                                .map(|n| {
                                    let suffix = format!("-{n}");
                                    let prefix =
                                        &id[..id.len().min(parts::SLUG_MAX - suffix.len())];
                                    format!("{}{suffix}", prefix.trim_end_matches('-'))
                                })
                                .find(|id| reserved.insert(id.clone()))
                                .expect("available id");
                            let key = if part["type"] == "tube" { "code" } else { "id" };
                            imported["record"][key] = json!(target);
                            if imported["derived_from"].is_null() {
                                imported["derived_from"] = json!({
                                    "catalog_id":format!("user:{id}"), "catalog_digest":digest
                                });
                            }
                            row["target"] = json!(format!("user:{target}"));
                            "copy"
                        }
                    }
                }
            }
        };
        row["action"] = json!(action);
        if matches!(action, "add" | "replace" | "copy") {
            row["target_status"] = imported["status"].clone();
            plan.writes.insert(target, imported);
        }
        entries.push(row);
    }
    let valid = !invalid || (skip_invalid && !seen.is_empty());
    if !valid || blocked {
        plan.writes.clear();
    }
    plan.preview = json!({"valid":valid,"conflict":blocked,"entries":entries});
    plan
}
