//! Explicit mass evidence and bounded static loads; never infer from CAD proxies.
use crate::{models::coerce_number, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[path = "mass_support.rs"]
mod support;

const IDS: [(&str, &str); 18] = [
    ("frame", "Frame"),
    ("front_wheel", "Front wheel"),
    ("rear_wheel", "Rear wheel"),
    ("fork", "Fork"),
    ("headset", "Headset"),
    ("spacers", "Spacers"),
    ("stem", "Stem"),
    ("handlebar", "Handlebar"),
    ("seatpost", "Seatpost"),
    ("saddle", "Saddle"),
    ("crankset", "Crankset"),
    ("cassette", "Cassette"),
    ("pedal_left", "Left pedal"),
    ("front_brake", "Front brake"),
    ("rear_brake", "Rear brake"),
    ("rear_derailleur", "Rear derailleur"),
    ("front_derailleur", "Front derailleur and mount"),
    ("pedal_right", "Right pedal"),
];
fn one() -> u32 {
    1
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Material {
    name: String,
    density_g_cm3: f64,
    density_uncertainty_g_cm3: Option<f64>,
    source: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    basis: String,
    source: String,
    #[serde(default = "one")]
    quantity: u32,
    variant: Option<String>,
    mass_g: Option<f64>,
    mass_uncertainty_g: Option<f64>,
    volume_mm3: Option<f64>,
    volume_uncertainty_mm3: Option<f64>,
    volume_source: Option<String>,
    volume_basis: Option<String>,
    material: Option<Material>,
    center_mm: Option<[f64; 3]>,
    center_basis: Option<String>,
    center_source: Option<String>,
    center_uncertainty_mm: Option<[f64; 3]>,
    component_snapshot: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Load {
    id: String,
    label: String,
    category: String,
    record: Record,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MassProperties {
    components: BTreeMap<String, Record>,
    loads: Vec<Load>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ground_uncertainty: Option<support::Uncertainty>,
}
fn number(v: &mut Value) -> CoreResult<()> {
    if v.is_boolean() {
        return Err(CoreError::validation("Numeric value cannot be boolean"));
    }
    coerce_number(v);
    Ok(())
}
fn coerce_record(value: &mut Value) -> CoreResult<()> {
    let map = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Mass record must be an object"))?;
    for key in [
        "mass_g",
        "mass_uncertainty_g",
        "volume_mm3",
        "volume_uncertainty_mm3",
    ] {
        if let Some(v) = map.get_mut(key) {
            if !v.is_null() {
                number(v)?;
            }
        }
    }
    for key in ["center_mm", "center_uncertainty_mm"] {
        if let Some(Value::Array(items)) = map.get_mut(key) {
            for v in items {
                number(v)?;
            }
        }
    }
    if let Some(Value::Object(material)) = map.get_mut("material") {
        for key in ["density_g_cm3", "density_uncertainty_g_cm3"] {
            if let Some(v) = material.get_mut(key) {
                if !v.is_null() {
                    number(v)?;
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn coerce_numbers(value: &mut Value) -> CoreResult<()> {
    let map = value
        .as_object_mut()
        .ok_or_else(|| CoreError::validation("Mass properties must be an object or null"))?;
    if let Some(Value::Object(components)) = map.get_mut("components") {
        for record in components.values_mut() {
            coerce_record(record)?;
        }
    }
    if let Some(value) = map.get_mut("ground_uncertainty") {
        support::coerce(value)?;
    }
    if let Some(Value::Array(loads)) = map.get_mut("loads") {
        for load in loads {
            if let Some(record) = load.get_mut("record") {
                coerce_record(record)?;
            }
        }
    }
    Ok(())
}
fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max
}
impl Record {
    fn validate(&self) -> CoreResult<()> {
        let fail = || CoreError::validation("Invalid mass record or provenance");
        if !["measured", "declared", "calculated"].contains(&self.basis.as_str())
            || !valid_text(&self.source, 500)
            || !(1..=1000).contains(&self.quantity)
            || self.variant.as_ref().is_some_and(|v| !valid_text(v, 120))
        {
            return Err(fail());
        }
        let opt = |x: Option<f64>, low: f64, high: f64, strict: bool| {
            x.is_none_or(|v| {
                v.is_finite()
                    && if strict {
                        v > low && v <= high
                    } else {
                        v >= low && v <= high
                    }
            })
        };
        // A measure outside its range, with the box and limits that say so. Masses,
        // volumes and densities are numbers of their own unit, named by the box.
        let outside = |field, low, high| fail().range(field, low, high, true).unit("");
        // An uncertainty may not exceed the value it is about.
        let exceeds = |field, other, value| outside(field, 0., value).against(other);
        for (field, value, low, high) in [
            ("mass_g", self.mass_g, 1e-6, 1e7),
            ("mass_uncertainty_g", self.mass_uncertainty_g, 0., 1e7),
            ("volume_mm3", self.volume_mm3, 1e-6, 1e9),
            ("volume_uncertainty_mm3", self.volume_uncertainty_mm3, 0., 1e9),
        ] {
            if !opt(value, low, high, false) {
                return Err(outside(field, low, high));
            }
        }
        if let Some(u) = self.mass_uncertainty_g {
            match self.mass_g {
                None => return Err(fail()),
                Some(m) if u > m => return Err(exceeds("mass_uncertainty_g", "mass_g", m)),
                Some(_) => {}
            }
        }
        if self.basis == "calculated" {
            if self.mass_g.is_some()
                || self.mass_uncertainty_g.is_some()
                || self.volume_mm3.is_none()
                || self.volume_basis.as_deref() != Some("qualified_physical")
                || self
                    .volume_source
                    .as_ref()
                    .is_none_or(|s| !valid_text(s, 500))
            {
                return Err(fail());
            }
            let mat = self.material.as_ref().ok_or_else(fail)?;
            if !opt(Some(mat.density_g_cm3), 1e-6, 100., false) {
                return Err(outside("density_g_cm3", 1e-6, 100.));
            }
            if !opt(mat.density_uncertainty_g_cm3, 0., 100., false) {
                return Err(outside("density_uncertainty_g_cm3", 0., 100.));
            }
            if !valid_text(&mat.name, 120) || !valid_text(&mat.source, 500) {
                return Err(fail());
            }
            if mat
                .density_uncertainty_g_cm3
                .is_some_and(|v| v > mat.density_g_cm3)
            {
                return Err(exceeds(
                    "density_uncertainty_g_cm3",
                    "density_g_cm3",
                    mat.density_g_cm3,
                ));
            }
            let volume = self.volume_mm3.unwrap();
            if self.volume_uncertainty_mm3.is_some_and(|u| u > volume) {
                return Err(exceeds("volume_uncertainty_mm3", "volume_mm3", volume));
            }
        } else if self.volume_mm3.is_some()
            || self.volume_uncertainty_mm3.is_some()
            || self.volume_source.is_some()
            || self.volume_basis.is_some()
            || self.material.is_some()
        {
            return Err(fail());
        }
        if let Some(c) = self.center_mm {
            for (field, v) in ["center_x", "center_y", "center_z"].into_iter().zip(c) {
                if !v.is_finite() || v.abs() > 1e6 {
                    return Err(fail().range(field, -1e6, 1e6, true));
                }
            }
            if !self
                    .center_basis
                    .as_deref()
                    .is_some_and(|x| ["measured", "declared", "assumed"].contains(&x))
                || self
                    .center_source
                    .as_ref()
                    .is_none_or(|s| !valid_text(s, 500))
            {
                return Err(fail());
            }
        } else if self.center_basis.is_some()
            || self.center_source.is_some()
            || self.center_uncertainty_mm.is_some()
        {
            return Err(fail());
        }
        if let Some(c) = self.center_uncertainty_mm {
            for (field, v) in ["uncertainty_x", "uncertainty_y", "uncertainty_z"].into_iter().zip(c) {
                if !v.is_finite() || !(0. ..=1e6).contains(&v) {
                    return Err(fail().range(field, 0., 1e6, true));
                }
            }
        }
        Ok(())
    }
    fn unit_mass(&self) -> Option<f64> {
        if self.basis == "calculated" {
            Some(self.volume_mm3? * self.material.as_ref()?.density_g_cm3 / 1000.)
        } else {
            self.mass_g
        }
    }
    fn interval(&self) -> Option<[f64; 2]> {
        let q = f64::from(self.quantity);
        if self.basis == "calculated" {
            let v = self.volume_mm3?;
            let u = self.volume_uncertainty_mm3?;
            let mat = self.material.as_ref()?;
            let du = mat.density_uncertainty_g_cm3?;
            Some([
                (v - u) * (mat.density_g_cm3 - du) / 1000. * q,
                (v + u) * (mat.density_g_cm3 + du) / 1000. * q,
            ])
        } else {
            let m = self.mass_g?;
            let u = self.mass_uncertainty_g?;
            Some([(m - u) * q, (m + u) * q])
        }
    }
}
impl MassProperties {
    pub(crate) fn validate(&self) -> CoreResult<()> {
        if let Some(uncertainty) = &self.ground_uncertainty {
            uncertainty.validate()?;
        }
        if self.components.len() > 100 || self.loads.len() > 100 {
            return Err(CoreError::validation("Too many mass records"));
        }
        for (id, r) in &self.components {
            if !valid_text(id, 100) || r.quantity != 1 {
                return Err(CoreError::validation(
                    "Modeled component records require quantity 1 and a valid id",
                ));
            }
            r.validate()?;
        }
        let mut ids = BTreeSet::new();
        for load in &self.loads {
            if !valid_text(&load.id, 100)
                || !valid_text(&load.label, 200)
                || !["rider", "cargo", "extra_component"].contains(&load.category.as_str())
                || load.record.component_snapshot.is_some()
                || !ids.insert(load.id.as_str())
                || self.components.contains_key(&load.id)
                || IDS.iter().any(|(id, _)| *id == load.id)
            {
                return Err(CoreError::validation(
                    "Load ids must be unique and distinct from component ids",
                ));
            }
            load.record.validate()?;
        }
        Ok(())
    }
}
fn parse<T: serde::de::DeserializeOwned>(v: Value) -> CoreResult<T> {
    serde_json::from_value(v).map_err(|e| CoreError::validation(e.to_string()))
}
pub(crate) fn modeled_ids(doc: &Value) -> Vec<String> {
    let mut ids = vec!["frame", "front_wheel", "rear_wheel"];
    if !doc["front_end"].is_null() {
        ids.extend(["fork", "headset"]);
        if doc["front_end"]["spacer_stack_mm"]
            .as_f64()
            .is_some_and(|v| v > 0.)
        {
            ids.push("spacers");
        }
        ids.extend(["stem", "handlebar"]);
    }
    if !doc["seating"].is_null() {
        if doc["seating"]["independent_fit_datum"].is_null() {
            ids.push("seatpost");
        }
        ids.push("saddle");
    }
    if !doc["drivetrain"].is_null() {
        ids.extend(["crankset", "cassette", "pedal_left", "pedal_right"]);
        if !doc["drivetrain"]["rear_derailleur"].is_null() {
            ids.push("rear_derailleur");
        }
        if !doc["drivetrain"]["front_derailleur"].is_null() {
            ids.push("front_derailleur");
        }
    }
    for (side, id) in [("front", "front_brake"), ("rear", "rear_brake")] {
        if !doc["brakes"][side].is_null() {
            ids.push(id);
        }
    }
    if doc["accessories"]
        .as_array()
        .is_some_and(|mounts| !mounts.is_empty())
    {
        ids.push("accessory_mounts");
    }
    if !doc["fenders"]["front"].is_null() || !doc["fenders"]["rear"].is_null() {
        ids.push("fender_set");
    }
    if !doc["pump"].is_null() {
        ids.push("frame_pump");
    }
    if !doc["rack"].is_null() {
        ids.push("rear_rack");
    }
    ids.into_iter()
        .map(String::from)
        .chain(crate::cables::inventory_parts(doc).map(|(id, _)| id))
        .collect()
}
fn component_label(id: &str) -> &str {
    if id == "accessory_mounts" {
        "Accessory mounts and equipment"
    } else if id == "rear_rack" {
        "Rear rack"
    } else if id == "frame_pump" {
        "Frame pump"
    } else if id == "fender_set" {
        "Fenders and stays"
    } else {
        IDS.iter()
            .find(|(key, _)| *key == id)
            .map_or(id, |(_, label)| label)
    }
}
// Browser JSON round trips may serialize an integral float as an integer.
// Compare numeric values exactly while preserving all other structural types.
fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| json_equal(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, a)| y.get(k).is_some_and(|b| json_equal(a, b)))
        }
        _ => a == b,
    }
}
// Pinned tube snapshots may spell out either of these defaults or omit it.
fn omit_tube_defaults(geometry: &mut Value) {
    for slot in ["top_tube", "down_tube"] {
        if let Some(tube) = geometry
            .get_mut(slot)
            .and_then(|assignment| assignment.get_mut("code"))
            .and_then(Value::as_object_mut)
        {
            if tube
                .get("transition_model")
                .is_some_and(|value| value == "linear_assumption")
            {
                tube.remove("transition_model");
            }
            if tube.get("material").is_some_and(Value::is_null) {
                tube.remove("material");
            }
        }
    }
}

fn snapshot_matches(saved: &Value, doc: &Value, id: &str) -> bool {
    let mut current = snapshot(doc, id);
    let mut saved = saved.clone();
    // Recorded before the map was left out of snapshots: ignore it there too.
    if let Some(geometry) = saved.get_mut("geometry").and_then(Value::as_object_mut) {
        geometry.remove("member_materials");
    }
    if json_equal(&saved, &current) {
        return true;
    }
    if let Some(geometry) = saved.get_mut("geometry").filter(|v| v.is_object()) {
        omit_tube_defaults(geometry);
    }
    omit_tube_defaults(&mut current["geometry"]);
    json_equal(&saved, &current)
}

fn snapshot(doc: &Value, id: &str) -> Value {
    let mut geometry = doc["frame"]["geometry"].clone();
    let fields = geometry.as_object_mut().unwrap();
    fields.remove("name");
    // Per-member material estimates never affect recorded weights or balance.
    fields.remove("member_materials");
    // Pinned copies and the revision a slot was set from are provenance. A
    // pinned tube compares by its physical values: its key's digest also
    // covers sources, and correcting a source title changes no mass.
    let pins = fields.remove("parts_used");
    for slot in ["top_tube", "down_tube"] {
        if let Some(assignment) = fields.get_mut(slot).and_then(Value::as_object_mut) {
            assignment.remove("revision");
            let pinned = assignment
                .get("code")
                .and_then(Value::as_str)
                .and_then(|code| pins.as_ref()?.get(code));
            if let Some(record) = pinned.map(|pin| &pin["part"]["record"]) {
                let physical: Map<String, Value> = [
                    "od",
                    "length",
                    "thickness",
                    "lengths",
                    "transition_model",
                    "material",
                ]
                .into_iter()
                .filter_map(|key| Some((key.to_owned(), record.get(key)?.clone())))
                .collect();
                assignment.insert("code".into(), Value::Object(physical));
            }
        }
    }
    let mut result = json!({"geometry":geometry,"wheels":doc["wheels"],"generator_revisions":{"geometry":"0.4.0","wheels":"0.1.0"}});
    if ["fork", "headset", "spacers", "stem", "handlebar"].contains(&id) {
        result["front_end"] = doc["front_end"].clone();
        result["generator_revisions"]["front_end"] = json!("0.2.0");
    }
    if ["seatpost", "saddle"].contains(&id) {
        result["seating"] = doc["seating"].clone();
        result["generator_revisions"]["seating"] = json!("0.3.0");
    }
    if ["crankset", "cassette", "pedal_left", "pedal_right"].contains(&id) {
        result["drivetrain"] = doc["drivetrain"].clone();
        if let Some(parameters) = result["drivetrain"].as_object_mut() {
            parameters.remove("sizing");
            parameters.remove("rear_derailleur");
            parameters.remove("front_derailleur");
            parameters.remove("pedal_fit");
        }
        result["generator_revisions"]["drivetrain"] = json!("0.1.0");
    }
    if id == "front_derailleur" {
        let drive = &doc["drivetrain"];
        result["front_derailleur"] = json!({
            "pose":drive["front_derailleur"], "chain_pitch_mm":drive["chain_pitch_mm"],
            "chainrings":drive["chainrings"], "selected_chainring":drive["selected_chainring"]
        });
        result["generator_revisions"]["front_derailleur"] = json!("0.1.0");
    }
    if id == "rear_derailleur" {
        let drive = &doc["drivetrain"];
        let cog_index = drive["selected_cog"].as_u64().unwrap_or_default() as usize;
        result["rear_derailleur"] = json!({
            "pose":drive["rear_derailleur"], "chain_pitch_mm":drive["chain_pitch_mm"],
            "cog":drive["cassette"][cog_index]
        });
        result["generator_revisions"]["rear_derailleur"] = json!("0.1.0");
    }
    if let Some(side) = id.strip_suffix("_brake") {
        result["brake"] = doc["brakes"][side].clone();
        result["generator_revisions"]["brakes"] = json!("0.2.0");
    }
    if id == "accessory_mounts" {
        result["accessories"] = doc["accessories"].clone();
        if doc["accessories"].as_array().is_some_and(|mounts| {
            mounts.iter().any(|mount| {
                mount["tube"]
                    .as_str()
                    .is_some_and(|tube| tube.starts_with("fork_"))
            })
        }) {
            result["front_end"] = doc["front_end"].clone();
        }
        result["generator_revisions"]["accessories"] = json!("0.1.0");
    }
    if id == "fender_set" {
        result["fenders"] = doc["fenders"].clone();
        result["generator_revisions"]["fenders"] = json!("0.1.0");
    }
    if id == "frame_pump" {
        result["pump"] = doc["pump"].clone();
        result["generator_revisions"]["pump"] = json!("0.1.0");
    }
    if id == "rear_rack" {
        result["rack"] = doc["rack"].clone();
        result["generator_revisions"]["rack"] = json!("0.1.0");
    }
    if let Some(part) = crate::cables::mass_snapshot(doc, id) {
        result["cable"] = part;
        result["generator_revisions"]["cables"] = json!("0.1.0");
    }
    result
}
pub(crate) fn apply_changes(doc: &Value, changes: &Value) -> CoreResult<MassProperties> {
    let map = changes
        .as_object()
        .ok_or_else(|| CoreError::geometry("Invalid mass properties changes"))?;
    if map.keys().any(|k| {
        ![
            "components",
            "loads",
            "reconfirm_components",
            "ground_uncertainty",
        ]
        .contains(&k.as_str())
    }) {
        return Err(CoreError::geometry("Invalid mass properties changes"));
    }
    let mut data: MassProperties = if doc["mass_properties"].is_null() {
        MassProperties::default()
    } else {
        parse(doc["mass_properties"].clone())?
    };
    let valid = modeled_ids(doc);
    let patch = map
        .get("components")
        .map(|v| {
            v.as_object()
                .ok_or_else(|| CoreError::geometry("Components must be an object"))
        })
        .transpose()?;
    if let Some(patch) = patch {
        for (id, value) in patch {
            if !valid.contains(id) {
                return Err(CoreError::geometry(
                    "Only currently modeled components can be edited",
                ));
            }
            if value.is_null() {
                data.components.remove(id);
                continue;
            }
            let mut value = value.clone();
            let fields = value
                .as_object_mut()
                .ok_or_else(|| CoreError::geometry("Mass record must be an object or null"))?;
            fields.remove("component_snapshot");
            coerce_record(&mut value)?;
            let mut parsed: Record = parse(value)?;
            parsed.validate()?;
            let previous = data.components.get(id);
            let editable = |r: &Record| {
                let mut v = json!(r);
                v.as_object_mut().unwrap().remove("component_snapshot");
                v
            };
            parsed.component_snapshot =
                if previous.is_some_and(|r| editable(r) == editable(&parsed)) {
                    previous.and_then(|r| r.component_snapshot.clone())
                } else {
                    Some(snapshot(doc, id))
                };
            data.components.insert(id.clone(), parsed);
        }
    }
    if let Some(loads) = map.get("loads") {
        let mut v = json!({"loads":loads});
        coerce_numbers(&mut v)?;
        data.loads = parse(v["loads"].clone())?;
    }
    if let Some(uncertainty) = map.get("ground_uncertainty") {
        let mut value = uncertainty.clone();
        support::coerce(&mut value)?;
        data.ground_uncertainty = parse(value)?;
    }
    if let Some(reconfirm) = map.get("reconfirm_components") {
        let values = reconfirm
            .as_array()
            .ok_or_else(|| CoreError::geometry("Invalid reconfirm list"))?;
        let mut seen = BTreeSet::new();
        for item in values {
            let id = item
                .as_str()
                .ok_or_else(|| CoreError::geometry("Invalid reconfirm list"))?;
            if !seen.insert(id) || !valid.iter().any(|key| key == id) {
                return Err(CoreError::geometry(
                    "Reconfirm requires an existing modeled component record",
                ));
            }
            let record = data.components.get_mut(id).ok_or_else(|| {
                CoreError::geometry("Reconfirm requires an existing modeled component record")
            })?;
            record.component_snapshot = Some(snapshot(doc, id));
        }
    }
    data.validate()?;
    Ok(data)
}

#[derive(Clone, Serialize)]
struct Row {
    id: String,
    label: String,
    category: String,
    variant: Option<String>,
    quantity: u32,
    status: String,
    record: Option<Record>,
    unit_mass_g: Option<f64>,
    known_mass_g: f64,
    mass_interval_g: Option<[f64; 2]>,
    center_mm: Option<[f64; 3]>,
}
fn row(id: &str, label: &str, category: &str, record: Option<&Record>, status: &str) -> Row {
    let unit = record.and_then(Record::unit_mass);
    let current = status == "current";
    Row {
        id: id.into(),
        label: label.into(),
        category: category.into(),
        variant: record.and_then(|r| r.variant.clone()),
        quantity: record.map_or(1, |r| r.quantity),
        status: status.into(),
        record: record.cloned(),
        unit_mass_g: unit,
        known_mass_g: if current {
            unit.unwrap_or(0.) * f64::from(record.map_or(1, |r| r.quantity))
        } else {
            0.
        },
        mass_interval_g: if current {
            record.and_then(Record::interval)
        } else {
            None
        },
        center_mm: if current {
            record.and_then(|r| r.center_mm)
        } else {
            None
        },
    }
}
fn product(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let v = [a[0] * b[0], a[0] * b[1], a[1] * b[0], a[1] * b[1]];
    [
        v.iter().copied().fold(f64::INFINITY, f64::min),
        v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ]
}
#[derive(Serialize)]
struct Group {
    known_mass_g: f64,
    mass_g: Option<f64>,
    mass_interval_g: Option<[f64; 2]>,
    center_of_mass_mm: Option<[f64; 3]>,
    center_of_mass_interval_mm: Option<[[f64; 2]; 3]>,
    missing_count: usize,
    stale_count: usize,
    basis_subtotals_g: Value,
    missing_center_count: usize,
    assumed_center_count: usize,
    unknown_mass_uncertainty_count: usize,
    unknown_center_uncertainty_count: usize,
}
fn group(rows: &[Row]) -> Group {
    let known: f64 = rows.iter().map(|r| r.known_mass_g).sum();
    let missing = rows
        .iter()
        .filter(|r| r.status != "current" || r.unit_mass_g.is_none())
        .count();
    let stale = rows.iter().filter(|r| r.status == "stale").count();
    let complete = missing == 0;
    let mass = complete.then_some(known);
    let interval = if complete && rows.iter().all(|r| r.mass_interval_g.is_some()) {
        Some([
            rows.iter().map(|r| r.mass_interval_g.unwrap()[0]).sum(),
            rows.iter().map(|r| r.mass_interval_g.unwrap()[1]).sum(),
        ])
    } else {
        None
    };
    let mut center = None;
    let mut bounds = None;
    if complete && known > 0. && rows.iter().all(|r| r.center_mm.is_some()) {
        center = Some(std::array::from_fn(|i| {
            rows.iter()
                .map(|r| r.known_mass_g * r.center_mm.unwrap()[i])
                .sum::<f64>()
                / known
        }));
        if let Some(mass_bounds) = interval.filter(|i| i[0] > 0.) {
            if rows
                .iter()
                .all(|r| r.record.as_ref().unwrap().center_uncertainty_mm.is_some())
            {
                bounds = Some(std::array::from_fn(|i| {
                    let mut numerator = [0., 0.];
                    for r in rows {
                        let c = r.center_mm.unwrap()[i];
                        let u = r.record.as_ref().unwrap().center_uncertainty_mm.unwrap()[i];
                        let term = product(r.mass_interval_g.unwrap(), [c - u, c + u]);
                        numerator[0] += term[0];
                        numerator[1] += term[1];
                    }
                    product(numerator, [1. / mass_bounds[1], 1. / mass_bounds[0]])
                }));
            }
        }
    }
    let eligible: Vec<&Row> = rows
        .iter()
        .filter(|r| r.status == "current" && r.unit_mass_g.is_some())
        .collect();
    let subtotal = |basis: &str| {
        eligible
            .iter()
            .filter(|r| r.record.as_ref().unwrap().basis == basis)
            .map(|r| r.known_mass_g)
            .sum::<f64>()
    };
    Group {
        known_mass_g: known,
        mass_g: mass,
        mass_interval_g: interval,
        center_of_mass_mm: center,
        center_of_mass_interval_mm: bounds,
        missing_count: missing,
        stale_count: stale,
        basis_subtotals_g: json!({"measured":subtotal("measured"),"declared":subtotal("declared"),"calculated":subtotal("calculated")}),
        missing_center_count: eligible.iter().filter(|r| r.center_mm.is_none()).count(),
        assumed_center_count: eligible
            .iter()
            .filter(|r| {
                r.center_mm.is_some()
                    && r.record.as_ref().unwrap().center_basis.as_deref() == Some("assumed")
            })
            .count(),
        unknown_mass_uncertainty_count: eligible
            .iter()
            .filter(|r| r.mass_interval_g.is_none())
            .count(),
        unknown_center_uncertainty_count: eligible
            .iter()
            .filter(|r| {
                r.center_mm.is_some() && r.record.as_ref().unwrap().center_uncertainty_mm.is_none()
            })
            .count(),
    }
}
pub(crate) fn resolve(doc: &Value, geometry: &Value, radii: [f64; 2]) -> CoreResult<Value> {
    let properties: MassProperties = if doc["mass_properties"].is_null() {
        MassProperties::default()
    } else {
        parse(doc["mass_properties"].clone())?
    };
    properties.validate()?;
    let ids = modeled_ids(doc);
    if properties.loads.iter().any(|load| {
        ["accessory_mounts", "fender_set", "frame_pump", "rear_rack"].contains(&load.id.as_str())
            && ids.contains(&load.id)
    }) {
        return Err(CoreError::geometry(
            "Load ids must be unique and distinct from component ids",
        ));
    }
    let mut inventory = Vec::new();
    for id in &ids {
        let record = properties.components.get(id);
        let status = if let Some(r) = record {
            if r.component_snapshot
                .as_ref()
                .is_some_and(|saved| snapshot_matches(saved, doc, id))
            {
                "current"
            } else {
                "stale"
            }
        } else {
            "missing"
        };
        let label = component_label(id);
        inventory.push(row(id, label, "bike", record, status));
    }
    let orphans: Vec<Row> = properties
        .components
        .iter()
        .filter(|(key, _)| !ids.contains(key))
        .map(|(id, r)| row(id, component_label(id), "bike", Some(r), "orphan"))
        .collect();
    let loads: Vec<Row> = properties
        .loads
        .iter()
        .map(|l| row(&l.id, &l.label, &l.category, Some(&l.record), "current"))
        .collect();
    let mut bike = inventory.clone();
    bike.extend(
        loads
            .iter()
            .filter(|r| r.category == "extra_component")
            .cloned(),
    );
    let rider: Vec<Row> = loads
        .iter()
        .filter(|r| r.category == "rider")
        .cloned()
        .collect();
    let cargo: Vec<Row> = loads
        .iter()
        .filter(|r| r.category == "cargo")
        .cloned()
        .collect();
    let bike_group = group(&bike);
    let rider_group = group(&rider);
    let cargo_group = group(&cargo);
    let mut all = bike;
    all.extend(rider);
    all.extend(cargo);
    let total = group(&all);
    let support = properties
        .ground_uncertainty
        .as_ref()
        .map(|u| u.resolve(geometry, radii));
    let mut ground = Value::Null;
    if let (Some(mass), Some(center)) = (total.mass_g, total.center_of_mass_mm) {
        if mass > 0. {
            let pitch = geometry["ground_pitch_deg"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Missing ground pitch"))?
                .to_radians();
            let (sn, cs) = pitch.sin_cos();
            let x = center[0] * cs - center[2] * sn;
            let rear = -geometry["ground_metrics"]["rear_center_ground_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Missing rear contact"))?;
            let front = geometry["ground_metrics"]["front_center_ground_mm"]
                .as_f64()
                .ok_or_else(|| CoreError::geometry("Missing front contact"))?;
            let wheelbase = front - rear;
            if wheelbase > 1e-9 {
                let fraction = (x - rear) / wheelbase;
                let front_g = mass * fraction;
                let rear_g = mass - front_g;
                let mut fi = None;
                let mut ri = None;
                if let (Some(mass_bounds), Some(bounds)) =
                    (total.mass_interval_g, total.center_of_mass_interval_mm)
                {
                    let fractions = match &support {
                        Some(Ok(support)) => Some(support.fraction(bounds)),
                        Some(Err(_)) => None,
                        None => {
                            let xb = product(bounds[0], [cs, cs]);
                            let zb = product(bounds[2], [-sn, -sn]);
                            Some([
                                (xb[0] + zb[0] - rear) / wheelbase,
                                (xb[1] + zb[1] - rear) / wheelbase,
                            ])
                        }
                    };
                    if let Some([lo, hi]) = fractions {
                        fi = Some(product(mass_bounds, [lo, hi]).map(|v| v * 9.80665 / 1000.));
                        ri = Some(
                            product(mass_bounds, [1. - hi, 1. - lo]).map(|v| v * 9.80665 / 1000.),
                        );
                    }
                }
                ground = json!({"front_load_N":front_g*9.80665/1000.,"rear_load_N":rear_g*9.80665/1000.,"front_mass_equivalent_g":front_g,"rear_mass_equivalent_g":rear_g,"front_load_interval_N":fi,"rear_load_interval_N":ri,"outside_support":!(rear<=x&&x<=front)});
            }
        }
    }
    let mut result = json!({"inventory":inventory,"orphan_components":orphans,"loads":loads,"groups":{"bike":bike_group,"rider":rider_group,"cargo":cargo_group,"combined":total},"ground_loads":ground,
        "warnings":["Totals cover only the listed inventory and loads; unlisted parts are not certified complete.","Qualified physical volume is an external assertion; study CAD proxy volumes are not accepted.","Intervals are conservative bounds, not statistical confidence intervals.","Assumed centers are estimates and are not verified measurements."]});
    let support_note = if let Some(support) = support {
        let (status, reason, wheelbase) = match support {
            Ok(bounds) => ("bounded", None, Some(bounds.wheelbase)),
            Err(reason) => ("indeterminate", Some(reason), None),
        };
        result["ground_support"] = json!({"status":status,"reason":reason,"wheelbase_interval_mm":wheelbase,
            "uncertainty":properties.ground_uncertainty});
        "Ground-load intervals include the declared axle and tire-radius bounds. Other geometry is held fixed."
    } else {
        "Frame geometry, wheel radii and ground contacts are held fixed; their uncertainties are not propagated."
    };
    result["warnings"]
        .as_array_mut()
        .unwrap()
        .push(json!(support_note));
    let fitted:Vec<_>=geometry["extra_tubes"].as_array().into_iter().flatten().filter(|t|t["fabrication"].is_object())
        .map(|t|json!({"id":t["id"],"material":t["material"],"estimated_mass_g":t["fabrication"]["estimated_mass_g"],"assumed_density_g_cm3":t["fabrication"]["assumed_density_g_cm3"]})).collect();
    // The measured frame already includes these members. Keep their estimates as a breakdown.
    if !fitted.is_empty() {
        result["frame_tube_estimates"] = json!(fitted);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_revisions_follow_generator_metadata() {
        let doc = json!({"frame":{"geometry":{"name":"project"}},"wheels":{},"front_end":{},"seating":{},"drivetrain":{}});
        let generators = crate::capabilities()["generator_versions"].clone();
        for id in ["frame", "fork", "saddle", "crankset"] {
            let value = snapshot(&doc, id);
            for (family, revision) in value["generator_revisions"].as_object().unwrap() {
                assert_eq!(
                    generators[family].as_str().unwrap().rsplit('-').next(),
                    revision.as_str()
                );
            }
        }
    }
}
