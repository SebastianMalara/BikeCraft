//! Real parts in a portable envelope: user parts and Community records
//! (parts library phase 1, #310; design in `docs/planning/parts-library-study.md`).
//!
//! The format, validation codes and project mapping are documented in
//! `docs/specs/parts-format-v1.md`. The public surface is small:
//!
//! - [`validate`] / [`validate_bundle`] with a [`Profile`]: `draft`, `local`
//!   (ready to use in projects) or `contribution`.
//! - [`digest`]: `sha256:<hex>` of the canonical `record` and `sources`.
//! - [`kinds_json`], [`KINDS`], [`reference_snapshots`]: the table of kinds and
//!   the record-to-project mapping shared by Studio, the CLI and MCP.
//! - [`apply`]: mount a ready part on a slot and pin a portable copy in the
//!   project's `parts_used`, so the project reopens without the library.
//! - [`stock`]: the tube an assignment names, pinned copy or catalog.
//!
//! A project stores `parts_used` in its frame geometry (`geometry`, or
//! `frame.geometry` of an assembly), keyed `<reference>@<digest>`, so every
//! host that solves the geometry has the pinned stock without extra steps. A
//! pinned tube's assignment code is that key; a component binding carries
//! `part: {origin, revision, digest}` next to the snapshot fields.
use std::borrow::Cow;
use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::models::{FrameSpec, Tube};
use crate::{assembly, component_catalog, CoreError, CoreResult, Resources};

mod kinds;
#[cfg(test)]
mod tests;
mod validate;

pub use kinds::{
    fork_axial_from_direct, fork_direct_from_axial, kind, kinds_json, reference_snapshots, Field,
    Kind, CATALOG_KINDS, KINDS,
};
pub use validate::{validate, validate_bundle, Issue, Profile, Report};

pub const PART_FORMAT: &str = "bikecraft.part";
pub const BUNDLE_FORMAT: &str = "bikecraft.parts-bundle";
pub const FORMAT_VERSION: u64 = 1;

/// The JSON Schemas of the two file formats (`part` or `parts-bundle`).
/// They describe the structure every profile accepts; readiness and the
/// physical rules are the validator's.
pub fn json_schema(name: &str) -> Option<Value> {
    let text = match name {
        "part" => include_str!("parts/part-v1.schema.json"),
        "parts-bundle" => include_str!("parts/parts-bundle-v1.schema.json"),
        _ => return None,
    };
    Some(serde_json::from_str(text).expect("bundled JSON Schema"))
}

/// `sha256:<hex>` of the canonical JSON of `{record, sources}`. Key order and
/// `395` versus `395.0` do not change it; private notes and the revision do
/// not enter it.
pub fn digest(part: &Value) -> Option<String> {
    let record = part.get("record").filter(|v| v.is_object())?;
    let sources = part.get("sources").filter(|v| v.is_array())?;
    Some(format!(
        "sha256:{}",
        crate::json::revision(&json!({"record":record,"sources":sources}))
    ))
}

/// Where a pinned part came from. User parts are `user:<id>`; Community
/// records share the catalog namespace, `catalog:<id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    User,
    Community,
}

impl Origin {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "user" => Some(Self::User),
            "community" => Some(Self::Community),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Community => "community",
        }
    }
    fn namespace(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Community => "catalog",
        }
    }
}

/// The record id: `code` for a tube, `id` for a component.
pub fn part_id(part: &Value) -> Option<&str> {
    let record = &part["record"];
    if part["type"] == "tube" {
        record["code"].as_str()
    } else {
        record["id"].as_str()
    }
}

/// A `parts_used` key or pinned tube code, `<reference>@sha256:<hex>`, as
/// `(reference, digest)`. The reference is `user:<id>` or `catalog:<id>`.
pub fn split_pin(key: &str) -> Option<(&str, &str)> {
    let (reference, digest) = key.rsplit_once('@')?;
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && matches!(reference.split_once(':'), Some(("user" | "catalog", id)) if !id.is_empty()))
    .then_some((reference, digest))
}

/// The envelope as a project keeps it: private notes and the draft buffer
/// stay in the library.
pub fn portable(part: &Value) -> Value {
    let mut copy = part.clone();
    if let Some(object) = copy.as_object_mut() {
        object.remove("private_notes");
        object.remove("draft_input");
    }
    copy
}

fn frame_of(document: &Value) -> &Value {
    if document.get("assembly_version").is_some() {
        &document["frame"]
    } else {
        document
    }
}

fn frame_of_mut(document: &mut Value) -> &mut Value {
    if document.get("assembly_version").is_some() {
        &mut document["frame"]
    } else {
        document
    }
}

/// The project's pinned parts, if any.
pub fn parts_used(document: &Value) -> Option<&Map<String, Value>> {
    frame_of(document)["geometry"]
        .get("parts_used")
        .and_then(Value::as_object)
}

fn pin_error(key: &str, message: impl Into<String>) -> CoreError {
    CoreError::new(
        "validation_error",
        format!(
            "/geometry/parts_used/{}",
            key.replace('~', "~0").replace('/', "~1")
        ),
        message,
    )
}

/// Check pinned parts whenever a frame geometry is read
/// (`models::frame_spec`): well-formed keys, `{origin, part}` entries and an
/// unchanged digest. A copy edited by hand is refused.
pub(crate) fn check_used(map: &Map<String, Value>) -> CoreResult<()> {
    for (key, entry) in map {
        let (reference, pinned) =
            split_pin(key).ok_or_else(|| pin_error(key, "Expected <reference>@sha256:<hex>"))?;
        let entry = entry
            .as_object()
            .filter(|e| e.keys().all(|k| k == "origin" || k == "part"))
            .ok_or_else(|| pin_error(key, "Expected {origin, part}"))?;
        let origin = entry
            .get("origin")
            .and_then(Value::as_str)
            .and_then(Origin::parse)
            .ok_or_else(|| pin_error(key, "origin is user or community"))?;
        let part = entry.get("part").unwrap_or(&Value::Null);
        if digest(part).as_deref() != Some(pinned) {
            return Err(pin_error(
                key,
                "The pinned part no longer matches its digest",
            ));
        }
        if part_id(part)
            .map(|id| format!("{}:{id}", origin.namespace()))
            .as_deref()
            != Some(reference)
        {
            return Err(pin_error(key, "The key does not name the pinned part"));
        }
    }
    Ok(())
}

fn tube_from(key: &str, part: &Value) -> CoreResult<Tube> {
    let record = &part["record"];
    let numbers = |name: &str| -> Option<Vec<f64>> {
        record[name].as_array()?.iter().map(Value::as_f64).collect()
    };
    let invalid = || pin_error(key, "The pinned tube is incomplete");
    let tube = Tube {
        // Outputs name the stock by its reference; the pin stays in geometry.
        code: split_pin(key)
            .map_or(key, |(reference, _)| reference)
            .into(),
        family: record["family"].as_str().unwrap_or_default().into(),
        od: record["od"].as_f64().ok_or_else(invalid)?,
        length: record["length"].as_f64().ok_or_else(invalid)?,
        thickness: numbers("thickness")
            .and_then(|v| v.try_into().ok())
            .ok_or_else(invalid)?,
        lengths: numbers("lengths")
            .and_then(|v| v.try_into().ok())
            .ok_or_else(invalid)?,
        source_id: record["source_id"].as_str().unwrap_or_default().into(),
        source_page: record["source_page"].as_u64().map(|p| p as u32),
        transition_model: record["transition_model"]
            .as_str()
            .unwrap_or("linear_assumption")
            .into(),
    };
    tube.validate()?;
    Ok(tube)
}

/// The stock a tube assignment names: the project's pinned copy for a pin key
/// (`user:<id>@sha256:<hex>`), otherwise the catalog tube.
pub fn stock<'a>(
    spec: &FrameSpec,
    code: &str,
    resources: &'a Resources,
) -> CoreResult<Cow<'a, Tube>> {
    if split_pin(code).is_none() {
        return resources.tube(code).map(Cow::Borrowed);
    }
    let entry = spec.parts_used.get(code).ok_or_else(|| {
        CoreError::geometry(format!(
            "Pinned tube {code} is not in this project's parts_used"
        ))
    })?;
    tube_from(code, &entry["part"]).map(Cow::Owned)
}

/// Drop pinned copies no tube assignment or binding refers to.
pub fn prune(document: &mut Value) {
    let mut used: Vec<String> = Vec::new();
    let geometry = &frame_of(document)["geometry"];
    for slot in ["top_tube", "down_tube"] {
        if let Some(code) = geometry[slot]["code"].as_str() {
            used.push(code.into());
        }
    }
    for binding in document["component_presets"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
    {
        if let (Some(id), Some(digest)) =
            (binding["id"].as_str(), binding["part"]["digest"].as_str())
        {
            used.push(format!("{id}@{digest}"));
        }
    }
    let Some(geometry) = frame_of_mut(document)
        .get_mut("geometry")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    if let Some(map) = geometry
        .get_mut("parts_used")
        .and_then(Value::as_object_mut)
    {
        map.retain(|key, _| used.contains(key));
        if map.is_empty() {
            geometry.remove("parts_used");
        }
    }
}

/// `document` has passed `frame_spec`, so its geometry and `parts_used` are
/// objects.
fn insert_pin(document: &mut Value, key: &str, pin: Value) {
    frame_of_mut(document)["geometry"]["parts_used"][key] = pin;
}

fn refuse(message: impl Into<String>) -> CoreError {
    CoreError::new("validation_error", "/payload/part", message)
}

/// Mount a ready part on `slot` and pin its portable copy.
///
/// - A tube goes to `top_tube` or `down_tube`. `options` may set
///   `trim_start` and `reverse`; otherwise the slot keeps its current trim
///   and orientation.
/// - A fork goes to `fork` through the same mapping as a catalog fork
///   ([`reference_snapshots`] and `component.catalog_apply`), so equal values
///   give equal geometry.
///
/// Returns `{document, pin}`. Pinned copies that nothing uses any more are
/// dropped; another slot that pins an older revision keeps it.
pub fn apply(
    document: &Value,
    slot: &str,
    part: &Value,
    origin: Origin,
    options: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let report = validate(part, Profile::Local);
    if let Some(first) = report.errors.first() {
        return Err(CoreError::new(
            "validation_error",
            format!("/payload/part{}", first.path),
            format!("{} ({})", first.message, first.code),
        ));
    }
    let kind_name = if part["type"] == "tube" {
        "tube"
    } else {
        part["record"]["kind"].as_str().unwrap_or_default()
    };
    let entry = kind(kind_name).filter(|k| k.authoring).ok_or_else(|| {
        refuse(format!(
            "Parts of kind {kind_name} cannot be used in projects yet"
        ))
    })?;
    if !entry.slots.contains(&slot) {
        return Err(CoreError::new(
            "validation_error",
            "/payload/slot",
            format!("A {kind_name} part fits {}", entry.slots.join(" or ")),
        ));
    }
    // The project must read before it is changed (and before `insert_pin`).
    crate::models::frame_spec(&frame_of(document)["geometry"])
        .map_err(|e| CoreError::new("validation_error", "/payload/document", e.message))?;
    let digest = report.digest.expect("a valid part has a digest");
    let reference = format!(
        "{}:{}",
        origin.namespace(),
        part_id(part).unwrap_or_default()
    );
    let key = format!("{reference}@{digest}");
    let pin = json!({"origin":origin.as_str(),"part":portable(part)});
    let mut next = if entry.record == "tube" {
        let mut doc = document.clone();
        insert_pin(&mut doc, &key, pin);
        let current = &frame_of(&doc)["geometry"][slot];
        let pick = |name: &str, default: Value| -> CoreResult<Value> {
            let value = options
                .get(name)
                .or_else(|| current.get(name))
                .cloned()
                .unwrap_or(default);
            let ok = if name == "reverse" {
                value.is_boolean()
            } else {
                value.as_f64().is_some_and(|v| v.is_finite() && v >= 0.)
            };
            ok.then_some(value).ok_or_else(|| {
                CoreError::new(
                    "validation_error",
                    format!("/payload/{name}"),
                    if name == "reverse" {
                        "Expected boolean"
                    } else {
                        "Expected a trim of 0 mm or more"
                    },
                )
            })
        };
        let assignment = json!({"code":key,"trim_start":pick("trim_start", json!(0.))?,"reverse":pick("reverse", json!(false))?});
        assembly::apply_geometry(&doc, &json!({"changes":{(slot):assignment}}), resources)?
    } else {
        let sources: BTreeMap<&str, &Value> = part["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| Some((s["id"].as_str()?, s)))
            .collect();
        let mut snapshot = reference_snapshots(&part["record"], &sources)
            .into_iter()
            .next()
            .ok_or_else(|| refuse("The part has no value that maps to the project"))?;
        snapshot["id"] = json!(reference);
        snapshot["part"] =
            json!({"origin":origin.as_str(),"revision":part["revision"],"digest":digest});
        let gear_rows = options.get("gear_rows").unwrap_or(&Value::Null);
        let mut result = component_catalog::apply(document, slot, &snapshot, gear_rows, resources)?;
        let mut doc = result["document"].take();
        insert_pin(&mut doc, &key, pin);
        doc
    };
    prune(&mut next);
    Ok(json!({"document":next,"pin":key}))
}

/// The two physical ends of a pinned tube as installed in a slot: which end
/// (A or B) is at the start of the member, its wall and the sources cited for
/// that wall. Reversing swaps the installed position; the evidence stays
/// with the physical end.
pub fn tube_ends(part: &Value, reverse: bool) -> Value {
    let record = &part["record"];
    let end = |name: &str, index: usize| {
        let field = format!("thickness.{index}");
        json!({"end":name,"wall_mm":record["thickness"][index],"sources":validate::tube_citations(record, &field)})
    };
    let (a, b) = (end("A", 0), end("B", 2));
    let (start, finish) = if reverse { (b, a) } else { (a, b) };
    json!({"end_a":record["end_a"],"start":start,"end":finish})
}

/// Convert a fork's axial axle-to-crown reading to the direct span, keeping
/// the reading as the derivation input. The explicit step that the `local`
/// profile asks for with `axial_span`.
pub fn convert_axial_span(part: &Value) -> CoreResult<Value> {
    let record = &part["record"];
    let field = "dimensions_mm.axle_to_crown";
    if record["datums"][field] != "axial" {
        return Err(refuse("Axle-to-crown is not marked as an axial reading"));
    }
    let axial = record["dimensions_mm"]["axle_to_crown"].as_f64();
    let offset = record["dimensions_mm"]["offset"].as_f64();
    let (Some(axial), Some(offset)) = (axial, offset) else {
        return Err(refuse(
            "The conversion needs the axial length and the offset",
        ));
    };
    let mut part = part.clone();
    let record = &mut part["record"];
    record["dimensions_mm"]["axle_to_crown"] = json!(fork_direct_from_axial(axial, offset));
    let datums = record["datums"].as_object_mut().expect("datums object");
    datums.remove(field);
    if datums.is_empty() {
        record.as_object_mut().unwrap().remove("datums");
    }
    if !record["derived"].is_object() {
        record["derived"] = json!({});
    }
    record["derived"][field] =
        json!({"formula":"direct_from_axial","inputs":{"axial_mm":axial,"offset_mm":offset}});
    Ok(part)
}

/// The value a dotted field names in a record: `dimensions_mm.offset`,
/// `thickness.1`, `od`.
pub(crate) fn field_value<'a>(record: &'a Map<String, Value>, field: &str) -> Option<&'a Value> {
    let value = match field.split_once('.') {
        Some((group, name)) => {
            let group = record.get(group)?;
            match name.parse::<usize>() {
                Ok(index) => group.get(index),
                Err(_) => group.get(name),
            }
        }
        None => record.get(field),
    };
    value.filter(|v| !v.is_null())
}

/// A number for messages: `598` rather than `598.0`.
pub(crate) fn trim(value: f64) -> String {
    let text = format!("{:.3}", value);
    text.trim_end_matches('0').trim_end_matches('.').into()
}

/// Read a length as typed or printed: `28.6`, `28,6 mm`, `1 1/8 in`,
/// `1-1/8"`, `1.125"`. Returns millimetres. Ambiguous separators such as
/// `1,234.5` and zero denominators are refused with an example.
pub fn parse_length(text: &str) -> Result<f64, String> {
    let text = text.trim();
    let (number, factor) = if let Some(n) = text.strip_suffix("mm").map(str::trim_end) {
        (n, 1.)
    } else if let Some(n) = text
        .strip_suffix("in")
        .or_else(|| text.strip_suffix('"'))
        .or_else(|| text.strip_suffix('″'))
        .map(str::trim_end)
    {
        (n, 25.4)
    } else {
        (text, 1.)
    };
    let fail = || format!("Cannot read {text:?}. Write it like 28.6, 28,6 mm or 1 1/8 in.");
    let decimal = |s: &str| -> Result<f64, String> {
        if s.contains(',') && s.contains('.') || s.matches(',').count() > 1 {
            return Err(format!(
                "{text:?} mixes separators. Write 1234.5 or 1234,5."
            ));
        }
        let s = s.replace(',', ".");
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err(fail());
        }
        s.parse::<f64>().map_err(|_| fail())
    };
    let fraction = |s: &str| -> Result<f64, String> {
        let (top, bottom) = s.split_once('/').ok_or_else(fail)?;
        let (top, bottom) = (decimal(top)?, decimal(bottom)?);
        if bottom == 0. {
            return Err(format!(
                "{text:?} divides by zero. Write a fraction like 1 1/8 in."
            ));
        }
        Ok(top / bottom)
    };
    let value = match number.split_once([' ', '-']) {
        Some((whole, part)) if part.contains('/') => decimal(whole)? + fraction(part.trim())?,
        None if number.contains('/') => fraction(number)?,
        None => decimal(number)?,
        Some(_) => return Err(fail()),
    };
    Ok(value * factor)
}
