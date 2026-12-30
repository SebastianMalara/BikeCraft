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

use crate::models::Tube;
use crate::{assembly, component_catalog, CoreError, CoreResult, Resources};

mod kinds;
#[cfg(test)]
mod tests;
mod validate;

pub use kinds::{
    fork_axial_from_direct, fork_direct_from_axial, kind, kinds_json, reference_snapshots, Field,
    Kind, CATALOG_KINDS, KINDS,
};
pub use validate::{
    is_slug, tube_citations, validate, validate_bundle, Issue, Profile, Report, SLUG_MAX,
};

/// The searchable slider records live outside the web startup catalog.
#[cfg(not(target_arch = "wasm32"))]
pub fn slider_catalog() -> Value {
    serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/sliding_dropouts.json"
    ))
    .expect("bundled slider catalog")
}

/// Check the saved interface without fetching a catalog at project-open time.
pub(crate) fn validate_slider(binding: &Value) -> CoreResult<()> {
    let ports = &binding["interfaces"];
    let params = &binding["parameters"];
    let dimensions = &binding["dimensions_mm"];
    let half = dimensions["travel"]
        .as_f64()
        .filter(|v| *v > 0. && *v <= 200.)
        .ok_or_else(|| {
            CoreError::geometry("Missing travel — reference only. Choose a verified slider.")
        })?
        / 2.;
    let valid_axle = matches!(
        (
            ports["axle_standard"].as_str(),
            params["axle_diameter_mm"].as_f64()
        ),
        (Some("ta"), Some(12.)) | (Some("qr"), Some(10.))
    );
    let valid_spacing = match ports["spacing"].as_str() {
        Some("fixture") => params["hub_old_mm"].is_null(),
        Some("fixed") => params["hub_old_mm"].as_f64().is_some_and(|n| n > 0.),
        _ => false,
    };
    if binding["family"] != "rear_dropout"
        || binding["catalog_version"] != 1
        || binding["id"].as_str().is_none_or(str::is_empty)
        || ports["motion"] != "horizontal"
        || !ports["revision_status"].is_null()
        || !valid_axle
        || !valid_spacing
        || !matches!(
            ports["brake_mount"].as_str(),
            Some("flat_mount" | "is_mount" | "none")
        )
        || !matches!(ports["derailleur_mount"].as_str(), Some("hanger" | "none"))
        || params["slider_min_mm"].as_f64() != Some(-half)
        || params["slider_max_mm"].as_f64() != Some(half)
        || params["axle_diameter_mm"] != dimensions["axle_diameter"]
        || params["hub_old_mm"] != dimensions["hub_spacing"]
        || params["rotor_diameter_mm"] != dimensions["rotor_diameter"]
        || !binding["field_sources"]["dimensions_mm.travel"].is_array()
    {
        return Err(CoreError::geometry(
            "Invalid sliding dropout pair or limits",
        ));
    }
    Ok(())
}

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

/// The material family of a tube record's free-text `material` (steel,
/// aluminium, titanium or carbon), for joining checks and mass. `None` when
/// the text names none of them: callers report it rather than assume steel.
/// The names are read in the app's languages too ("Acciaio", "Stahl", "Aço").
pub fn tube_material(record: &Value) -> Option<&'static str> {
    let text = record["material"].as_str()?.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    // Steel first: "carbon steel" (and "acciaio al carbonio") is steel.
    if has(&[
        "steel", "crmo", "cr-mo", "chromoly", "4130", "4140", "acciai", "stahl", "acero", "acier",
        "aço",
    ]) {
        Some("steel")
    } else if has(&["titan", "titân", "3al-2.5v", "6al-4v"]) {
        Some("titanium")
    } else if has(&["alumin", "allumin", "alumín", "6061", "7005", "7075"]) {
        Some("aluminium")
    } else if has(&["carbon"]) {
        Some("carbon")
    } else {
        None
    }
}

/// A stock code as people read it: `user:<id>` for a pin key, the code
/// itself otherwise. Matching stock always uses the full code.
pub fn label(code: &str) -> &str {
    split_pin(code).map_or(code, |(reference, _)| reference)
}

/// The shown name of a tube stock: for a pinned part, its `maker`, `family`
/// and `label` (matching My parts); otherwise [`label`].
pub(crate) fn tube_display_name(parts_used: &Map<String, Value>, code: &str) -> String {
    if let Some(record) = parts_used
        .get(code)
        .and_then(|pin| pin["part"]["record"].as_object())
    {
        let words: Vec<&str> = ["maker", "family", "label"]
            .into_iter()
            .filter_map(|k| record.get(k)?.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .collect();
        if !words.is_empty() {
            return words.join(" ");
        }
    }
    label(code).to_owned()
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
/// (`models::frame_spec`): well-formed keys, `{origin, part}` entries, a
/// portable copy that is still a ready part (`local` profile, so also its
/// format and status) and an unchanged digest. A copy edited by hand is
/// refused.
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
        if ["private_notes", "draft_input"]
            .iter()
            .any(|k| part.get(k).is_some())
        {
            return Err(pin_error(
                key,
                "A pinned copy leaves private notes and draft input in the library",
            ));
        }
        let report = validate(part, Profile::Local);
        if let Some(first) = report.errors.first() {
            return Err(pin_error(
                key,
                format!(
                    "The pinned part is not a ready part: {} ({} at {})",
                    first.message, first.code, first.path
                ),
            ));
        }
        if report.digest.as_deref() != Some(pinned) {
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
        // The full key: two revisions of one id are different stock, so cut
        // lists and stock plans match on it. Display through `label`.
        code: key.into(),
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
/// (`user:<id>@sha256:<hex>`), otherwise the catalog tube. `parts_used` is
/// the project's map ([`parts_used`] of a document, or `FrameSpec::parts_used`).
pub fn stock<'a>(
    parts_used: Option<&Map<String, Value>>,
    code: &str,
    resources: &'a Resources,
) -> CoreResult<Cow<'a, Tube>> {
    match tube_pin(parts_used, code)? {
        Some(part) => tube_from(code, part).map(Cow::Owned),
        None => resources.tube(code).map(Cow::Borrowed),
    }
}

/// Resolve reserved tube codes at document load as well as when solving.
pub(crate) fn tube_pin<'a>(
    parts_used: Option<&'a Map<String, Value>>,
    code: &str,
) -> CoreResult<Option<&'a Value>> {
    if !code.contains(':') {
        return Ok(None);
    }
    let entry = parts_used.and_then(|m| m.get(code)).ok_or_else(|| {
        pin_error(
            code,
            format!("Pinned tube {code} is not in this project's parts_used"),
        )
    })?;
    let part = &entry["part"];
    if part["type"] != "tube" {
        return Err(pin_error(
            code,
            "A tube assignment needs a pinned tube part",
        ));
    }
    Ok(Some(part))
}

/// The `parts_used` key a component binding names: `<id>@<digest>`.
fn binding_key(binding: &Value) -> Option<String> {
    Some(format!(
        "{}@{}",
        binding["id"].as_str()?,
        binding["part"]["digest"].as_str()?
    ))
}

/// The binding a pinned component part gives: the shared record-to-project
/// mapping ([`reference_snapshots`]), its reference as `id` and `part` as
/// `{origin, revision, digest}`.
fn binding_from(part: &Value, reference: &str, meta: Value) -> Option<Value> {
    let sources: BTreeMap<&str, &Value> = part["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some((s["id"].as_str()?, s)))
        .collect();
    let mut snapshot = reference_snapshots(&part["record"], &sources)
        .into_iter()
        .next()?;
    snapshot["id"] = json!(reference);
    snapshot["part"] = meta;
    Some(snapshot)
}

/// The binding to restore for a slot that names a pinned part, rebuilt from
/// the project's pinned copy rather than read from the stored preset.
/// `None` when the binding names no pinned part.
pub fn pinned_binding(document: &Value, binding: &Value) -> Option<Value> {
    let pin = parts_used(document)?.get(&binding_key(binding)?)?;
    binding_from(
        &pin["part"],
        binding["id"].as_str()?,
        binding["part"].clone(),
    )
}

/// The pinned copies the component bindings of `document` refer to.
pub(crate) fn binding_pins(document: &Value) -> Map<String, Value> {
    let used = parts_used(document);
    document["component_presets"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(binding_key)
        .filter_map(|key| Some((key.clone(), used?.get(&key)?.clone())))
        .collect()
}

/// Assembly validation: a binding that names a pinned part must match what
/// its pinned copy gives, so a preset edited by hand cannot restore other
/// values. A catalog snapshot whose id holds the reserved `:` names a pinned
/// part, so it needs that link. The current geometry stays free to adjust.
pub(crate) fn check_bindings(
    parts_used: Option<&Map<String, Value>>,
    presets: &BTreeMap<String, Value>,
) -> CoreResult<()> {
    for (slot, binding) in presets {
        let error = |message: &str| {
            CoreError::new(
                "validation_error",
                format!("/component_presets/{slot}"),
                message,
            )
        };
        let Some(meta) = binding.get("part") else {
            // Catalog ids never hold `:` (`catalog::reserved_separator`).
            if binding["catalog_version"] == 1
                && binding["id"].as_str().is_some_and(|id| id.contains(':'))
            {
                return Err(error(
                    "A user: or catalog: preset needs its part link to the pinned copy",
                ));
            }
            continue;
        };
        let well_formed = meta.as_object().is_some_and(|m| {
            m.keys()
                .all(|k| matches!(k.as_str(), "origin" | "revision" | "digest"))
                && m.get("origin")
                    .and_then(Value::as_str)
                    .and_then(Origin::parse)
                    .is_some()
                && m.get("revision")
                    .and_then(Value::as_u64)
                    .is_some_and(|r| r >= 1)
        });
        let key = binding_key(binding)
            .filter(|_| well_formed)
            .ok_or_else(|| {
                error("part is {origin, revision, digest} next to a user: or catalog: id")
            })?;
        let pin = parts_used
            .and_then(|m| m.get(&key))
            .filter(|pin| pin["origin"] == meta["origin"])
            .ok_or_else(|| error("The pinned copy of this part is missing from parts_used"))?;
        let part = &pin["part"];
        // As `apply`: a kind that cannot be authored yet is refused too.
        if !part["record"]["kind"]
            .as_str()
            .and_then(kind)
            .is_some_and(|entry| entry.authoring && entry.slots.contains(&slot.as_str()))
        {
            return Err(error(
                "The pinned part cannot be used in this component slot",
            ));
        }
        let expected = binding_from(
            part,
            binding["id"].as_str().unwrap_or_default(),
            meta.clone(),
        );
        if expected.as_ref().map(crate::json::canonical) != Some(crate::json::canonical(binding)) {
            return Err(error(
                "The preset no longer matches its pinned copy; restore it from the part",
            ));
        }
    }
    Ok(())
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
    used.extend(
        document["component_presets"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .filter_map(binding_key),
    );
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

/// Check that a stock selection can change one of the supported tube slots.
pub fn check_stock_slot(spec: &crate::models::FrameSpec, slot: &str) -> CoreResult<()> {
    let present = match slot {
        "top_tube" => spec.has_top_tube(),
        "down_tube" => spec.has_down_tube(),
        _ => {
            return Err(CoreError::new(
                "validation_error",
                "/payload/slot",
                "A stock tube fits top_tube or down_tube",
            ))
        }
    };
    let message = if !present {
        format!("This frame has no {slot}")
    } else if spec.tube_overrides.contains_key(slot) {
        format!("{slot} has a custom profile; remove it before mounting a stock tube")
    } else {
        return Ok(());
    };
    Err(CoreError::new("validation_error", "/payload/slot", message))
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
    let spec = crate::models::frame_spec(&frame_of(document)["geometry"])
        .map_err(|e| CoreError::new("validation_error", "/payload/document", e.message))?;
    let digest = report.digest.expect("a valid part has a digest");
    let reference = format!(
        "{}:{}",
        origin.namespace(),
        part_id(part).unwrap_or_default()
    );
    let key = format!("{reference}@{digest}");
    // One digest, one copy: another revision with the same values keeps the
    // copy already pinned, and each slot records its own revision.
    let pin = spec
        .parts_used
        .get(&key)
        .cloned()
        .unwrap_or_else(|| json!({"origin":origin.as_str(),"part":portable(part)}));
    let mut next = if entry.record == "tube" {
        check_stock_slot(&spec, slot)?;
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
        let assignment = json!({"code":key,"trim_start":pick("trim_start", json!(0.))?,"reverse":pick("reverse", json!(false))?,"revision":part["revision"]});
        assembly::apply_geometry(&doc, &json!({"changes":{(slot):assignment}}), resources)?
    } else {
        // The binding comes from the pinned copy, as `check_bindings` rebuilds it.
        let meta = json!({"origin":origin.as_str(),"revision":part["revision"],"digest":digest});
        let snapshot = binding_from(&pin["part"], &reference, meta)
            .ok_or_else(|| refuse("The part has no value that maps to the project"))?;
        let gear_rows = options.get("gear_rows").unwrap_or(&Value::Null);
        let mut result = component_catalog::apply(document, slot, &snapshot, gear_rows, resources)?;
        let mut doc = result["document"].take();
        insert_pin(&mut doc, &key, pin);
        doc
    };
    prune(&mut next);
    Ok(json!({"document":next,"pin":key}))
}

/// Describe a proposed project edit with the same JSON paths as component presets.
pub fn project_changes(before: &Value, after: &Value) -> Vec<Value> {
    let mut changes = Vec::new();
    crate::component_library::diff(before, after, "", &mut changes);
    changes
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
    // hypot would turn a negative reading into a plausible positive span.
    if !(axial > 0. && offset >= 0.) {
        return Err(refuse(
            "The axial length must be above zero and the offset zero or more",
        ));
    }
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
