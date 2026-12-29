mod commands;
mod store;

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bikecraft_core::parts::{self, Profile, FORMAT_VERSION, PART_FORMAT};
use bikecraft_host::parts::{self as library, Conflict};
use serde_json::{json, Value};

use crate::engine::Engine;

pub use commands::{run, Command};
pub use store::Store;

type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct Error {
    pub status: i32,
    pub message: String,
}

impl Error {
    fn new(status: i32, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self::new(2, message)
    }

    fn conflict(message: impl Into<String>) -> Self {
        Self::new(3, message)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::usage(format!(
            "Cannot access the configured parts storage or output file ({})",
            error.kind()
        ))
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::usage("Cannot read or write the parts JSON.")
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::usage(message)
    }
}

pub struct Parts<'a>(pub &'a Engine);

fn user_id(reference: &str) -> Result<&str> {
    reference
        .strip_prefix("user:")
        .filter(|id| parts::is_slug(id))
        .ok_or_else(|| Error::usage("A user reference is user:<lowercase-id>."))
}

fn since_epoch() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn date() -> String {
    bikecraft_host::utc_date(since_epoch().as_secs())
}

fn missing() -> Error {
    Error::usage("The referenced part does not exist in this library or catalog.")
}

fn draft_id(part: &Value) -> Result<&str> {
    parts::part_id(part)
        .filter(|id| parts::is_slug(id))
        .ok_or_else(|| Error::new(1, "The part needs a valid lowercase record id."))
}

impl Parts<'_> {
    fn access<T>(
        &self,
        write: bool,
        action: impl FnOnce(store::Library<'_>) -> Result<T>,
    ) -> Result<T> {
        self.0
            .parts_store
            .access_with_paths(self.0.write_paths.as_ref(), write, action)
    }

    fn get(&self, reference: &str) -> Result<Value> {
        if reference.starts_with("user:") {
            let id = user_id(reference)?;
            self.access(false, |library| Ok(library.get(id)?.clone()))
        } else {
            Ok(self.catalog_part(reference)?.0)
        }
    }

    fn catalog_part(&self, reference: &str) -> Result<(Value, bool)> {
        let id = reference.strip_prefix("catalog:").unwrap_or(reference);
        let catalog = &self.0.catalog;
        let find = |group: &str, key: &str| {
            catalog[group]
                .as_array()
                .into_iter()
                .flatten()
                .find(|row| row[key] == id)
        };
        let (record, tube) = match find("tubes", "code") {
            Some(row) => (row, true),
            None => (find("components", "id").ok_or_else(missing)?, false),
        };
        let sources: Vec<_> = catalog["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|source| {
                if tube {
                    record["source_id"] == source["id"]
                } else {
                    record["source_ids"]
                        .as_array()
                        .is_some_and(|ids| ids.contains(&source["id"]))
                }
            })
            .collect();
        let updated = sources
            .iter()
            .filter_map(|s| s["reviewed_on"].as_str())
            .max()
            .unwrap_or("1970-01-01");
        Ok((
            json!({
                "format":PART_FORMAT, "format_version":FORMAT_VERSION,
                "type":if tube {"tube"} else {"component"}, "status":"ready",
                "revision":1,"updated_on":updated,"licence":"private","record":record,"sources":sources,
            }),
            tube,
        ))
    }

    fn list(&self, kind: Option<&str>, status: Option<&str>, query: Option<&str>) -> Result<Value> {
        if kind.is_some_and(|kind| kind != "tube" && !parts::CATALOG_KINDS.contains(&kind)) {
            return Err(Error::usage("Unknown part kind."));
        }
        let query = query.map(str::to_lowercase);
        self.access(false, |library| {
            Ok(Value::Array(
                library
                    .records
                    .iter()
                    .filter(|(_, part)| {
                        kind.is_none_or(|kind| library::kind(part) == kind)
                            && status.is_none_or(|status| part["status"] == status)
                    })
                    .map(|(id, part)| library::summary(id, part))
                    .filter(|row| {
                        query.as_ref().is_none_or(|query| {
                            ["ref", "brand", "name"]
                                .iter()
                                .filter_map(|key| row[*key].as_str())
                                .any(|value| value.to_lowercase().contains(query))
                        })
                    })
                    .collect(),
            ))
        })
    }

    fn save_draft(&self, part: Value, expected: Option<(&str, u64)>) -> Result<Value> {
        let part = library::draft(part);
        let id = draft_id(&part)?.to_owned();
        if let Some((reference, _)) = expected {
            if user_id(reference)? != id {
                return Err(Error::usage("An update must keep the original part id."));
            }
        }
        self.access(true, |library| {
            library.ensure_readable(&id)?;
            match (expected, library.records.get(&id)) {
                (Some((_, revision)), Some(current)) if current["status"] == "draft"
                    && current["revision"].as_u64() == Some(revision) => {}
                (None, None) => {}
                _ => return Err(Error::conflict("The draft revision, status or id has changed. Read the current record before retrying.")),
            }
            let mut part = part;
            let revision = library.next_revision(&id)?;
            library::stamp(&mut part, revision, &date());
            let validation = parts::validate(&part, Profile::Draft);
            if !validation.valid {
                return Err(Error::new(1, json!(validation).to_string()));
            }
            library.save(&id, &part)?;
            Ok(json!({"ref":format!("user:{id}"),"status":"draft","revision":revision,"validation":validation}))
        })
    }

    fn transfer(
        &self,
        input: &Value,
        conflict: Option<Conflict>,
        preview: bool,
        drafts_only: bool,
        skip_invalid: bool,
    ) -> Result<Value> {
        self.access(!preview, |library| {
            let mut plan =
                library::plan_import(input, &library.records, conflict, drafts_only, skip_invalid);
            for id in plan.writes.keys() {
                library.ensure_readable(id)?;
            }
            if !preview {
                let date = date();
                for (id, part) in &mut plan.writes {
                    library::stamp(part, library.next_revision(id)?, &date);
                }
                for entry in plan.preview["entries"].as_array_mut().expect("import rows") {
                    let reference = entry.get("target").unwrap_or(&entry["ref"]);
                    let Some(id) = reference.as_str().and_then(|r| r.strip_prefix("user:")) else {
                        continue;
                    };
                    if matches!(entry["action"].as_str(), Some("add" | "replace" | "copy")) {
                        if let Some(part) = plan.writes.get(id) {
                            entry["saved"] = library::summary(id, part);
                        }
                    }
                }
                library.import(plan.writes)?;
            }
            Ok(plan.preview)
        })
    }

    fn export(&self, refs: &[String], all: bool, purpose: &str) -> Result<Value> {
        let ids = refs
            .iter()
            .map(|reference| user_id(reference))
            .collect::<Result<BTreeSet<_>>>()?;
        let mut records = self.access(false, |library| {
            if all {
                return Ok(library.records.into_values().collect::<Vec<_>>());
            }
            ids.iter().map(|id| library.get(id).cloned()).collect()
        })?;
        for part in &mut records {
            if purpose != "backup" {
                *part = parts::portable(part);
                part.as_object_mut()
                    .expect("stored envelope")
                    .remove("declaration");
            }
            if purpose == "contribution" {
                // Local timestamps do not belong in the contribution.
                part["updated_on"] = json!(date());
            }
        }
        let digest = crate::catalog::digest(&self.0.catalog);
        Ok(library::bundle(
            records,
            purpose,
            env!("CARGO_PKG_VERSION"),
            &digest,
        ))
    }

    fn apply(&self, reference: &str, input: &Value) -> Result<Value> {
        let document = &input["document"];
        let slot = input["slot"]
            .as_str()
            .ok_or_else(|| Error::usage("A project slot is required."))?;
        let mut warnings = Vec::new();
        let mut result = if reference.starts_with("user:") {
            let part = self.get(reference)?;
            if part["status"] != "ready" {
                return Err(Error::new(
                    1,
                    "Only a confirmed, ready part can be used in a project.",
                ));
            }
            let validation = parts::validate(&part, Profile::Local);
            warnings.extend(validation.warnings.into_iter().map(|issue| issue.message));
            let mut payload = input.clone();
            let fields = payload.as_object_mut().expect("validated proposal object");
            fields.remove("ref");
            fields.remove("variant");
            fields.insert("part".into(), part);
            self.run_core("part.apply", payload)?
        } else {
            let (part, tube) = self.catalog_part(reference)?;
            let record = &part["record"];
            if tube {
                if !matches!(slot, "top_tube" | "down_tube") {
                    return Err(Error::usage(
                        "Catalog tubes fit the top_tube or down_tube slot.",
                    ));
                }
                let frame = document.get("frame").unwrap_or(document);
                let spec = bikecraft_core::models::frame_spec(&frame["geometry"])
                    .map_err(|_| Error::new(1, "The project frame geometry could not be read."))?;
                parts::check_stock_slot(&spec, slot)
                    .map_err(|error| Error::new(1, error.message))?;
                let current = &frame["geometry"][slot];
                let assignment = json!({
                    "code":record["code"],
                    "trim_start":input.get("trim_start").or_else(|| current.get("trim_start")).cloned().unwrap_or(json!(0)),
                    "reverse":input.get("reverse").or_else(|| current.get("reverse")).cloned().unwrap_or(json!(false)),
                });
                self.run_core(
                    "project.geometry",
                    json!({"document":document,"changes":{(slot):assignment}}),
                )?
            } else {
                let sources: BTreeMap<_, _> = part["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| Some((s["id"].as_str()?, s)))
                    .collect();
                if record["kind"] == "dropout" && record["interfaces"]["motion"] == "horizontal" {
                    if record["dimensions_mm"]["travel"].is_null() {
                        return Err(Error::usage(format!(
                            "{}: Missing travel — reference only. Choose a pair with verified dimensions_mm.travel or configure a generic slider.",
                            record["id"]
                        )));
                    }
                    if record["interfaces"]["revision_status"] == "conflict" {
                        return Err(Error::usage("Conflicting insert revisions — reference only. Choose a verified slider pair."));
                    }
                }
                let candidates = parts::reference_snapshots(record, &sources);
                let selected = match input["variant"].as_str() {
                    Some(variant) => candidates.iter().find(|p| p["variant"] == variant),
                    None if candidates.len() == 1 => candidates.first(),
                    _ => None,
                }
                .ok_or_else(|| {
                    Error::usage(if candidates.len() > 1 {
                        format!(
                            "Choose a catalog variant from {}.",
                            json!(candidates
                                .iter()
                                .map(|row| &row["variant"])
                                .collect::<Vec<_>>())
                        )
                    } else {
                        "This catalog record has no matching project variant.".into()
                    })
                })?;
                if !parts::kind(library::kind(&part)).is_some_and(|kind| kind.slots.contains(&slot))
                {
                    return Err(Error::usage(
                        "The catalog part kind does not match the project slot.",
                    ));
                }
                let mut payload = json!({"document":document,"slot":slot,"snapshot":selected});
                if let Some(gear_rows) = input.get("gear_rows") {
                    payload["gear_rows"] = gear_rows.clone();
                }
                self.run_core("component.catalog_apply", payload)?
            }
        };
        if document["front_end"]["suspension"].is_object()
            && result["document"]["front_end"]["suspension"].is_null()
        {
            warnings.push("The proposal removes the previous suspension settings.".into());
        }
        if result.get("pin").is_none() {
            parts::prune(&mut result["document"]);
        }
        result["changes"] = json!(parts::project_changes(document, &result["document"]));
        warnings.extend(
            result["warnings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned),
        );
        result["warnings"] = json!(warnings);
        Ok(result)
    }

    fn run_core(&self, operation: &str, payload: Value) -> Result<Value> {
        let mut response = self.0.execute(&json!({
            "contract_version":1, "operation":operation, "payload":payload,
        }));
        if response["ok"] == true {
            return Ok(response["result"].take());
        }
        // Slot errors in part.apply use known kinds and slot names. Keep
        // diagnostics from arbitrary project contents out of the tool error.
        let error = &response["errors"][0];
        let correction = error["message"].as_str().unwrap_or_default();
        let slider_correction = operation == "component.catalog_apply"
            && [
                "Plate length must exceed ",
                "Review fixed ",
                "Configure the rear triangle before choosing ",
                "Unlock the frame before replacing ",
                "Choose a rear wheel with ",
                "Choose a slider with a hanger",
                "Change the rear brake or sliding dropout ",
            ]
            .iter()
            .any(|prefix| correction.starts_with(prefix));
        let message = if slider_correction {
            correction
        } else if operation == "part.apply" && error["path"] == "/payload/slot" {
            error["message"]
                .as_str()
                .unwrap_or("The part cannot be used in that slot.")
        } else {
            crate::engine::core_rejection(&response)
        };
        Err(Error::new(1, message))
    }
}

pub fn mcp_call(engine: &Engine, name: &str, input: Value) -> std::result::Result<Value, String> {
    let parts = Parts(engine);
    let run = || -> Result<Value> {
        let reference = || {
            input["ref"]
                .as_str()
                .ok_or_else(|| Error::usage("A part reference is required."))
        };
        match name {
            "parts_kinds" => parts::kinds_json(input["kind"].as_str())
                .map_err(|error| Error::usage(error.message)),
            "parts_list" => parts.list(
                input["kind"].as_str(),
                input["status"].as_str(),
                input["query"].as_str(),
            ),
            "parts_get" => parts.get(reference()?),
            "parts_validate" => {
                let profile = input["profile"]
                    .as_str()
                    .and_then(Profile::parse)
                    .unwrap_or(Profile::Local);
                if let Some(part) = input.get("part").or_else(|| input.get("bundle")) {
                    Ok(library::validation(part, profile))
                } else {
                    Ok(library::validation(&parts.get(reference()?)?, profile))
                }
            }
            "parts_draft_create" => parts.save_draft(input["part"].clone(), None),
            "parts_draft_update" => {
                let revision = input["revision"]
                    .as_u64()
                    .ok_or_else(|| Error::usage("Expected a whole revision number."))?;
                parts.save_draft(input["part"].clone(), Some((reference()?, revision)))
            }
            "parts_export" => {
                let purpose = input["purpose"].as_str().unwrap_or("share");
                let refs: Vec<String> = serde_json::from_value(input["refs"].clone())?;
                let bundle = parts.export(&refs, false, purpose)?;
                let filename = if purpose == "contribution" {
                    "contribution-preview.bcparts.json"
                } else {
                    "my-parts.bcparts.json"
                };
                Ok(json!({"bundle":bundle,"filename":filename,
                    "validation": if purpose == "contribution" {
                        parts::validate_bundle(&bundle, Profile::Contribution)
                    } else { Value::Null },
                }))
            }
            "parts_import_preview" | "parts_import" => {
                let preview = name == "parts_import_preview";
                let conflict = match input["on_conflict"].as_str() {
                    Some("keep") => Some(Conflict::Keep),
                    Some("replace") => Some(Conflict::Replace),
                    Some("both") => Some(Conflict::Both),
                    _ => None,
                };
                let report = parts.transfer(&input["bundle"], conflict, preview, true, false)?;
                if !preview && commands::transfer_status(&report) != 0 {
                    return Err(Error::usage(report.to_string()));
                }
                Ok(report)
            }
            "part_apply" => parts.apply(reference()?, &input),
            _ => Err(Error::usage("Unknown parts tool.")),
        }
    };
    run().map_err(|error| error.message)
}
