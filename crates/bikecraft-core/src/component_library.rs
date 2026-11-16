//! Portable study-component presets; placement remains owned by the project.
use crate::{
    assembly, drivetrain::Drivetrain, frontend::FrontEnd, models, seating::Seating, CoreError,
    CoreResult, Resources,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

fn error<T>(message: &str) -> CoreResult<T> {
    Err(CoreError::geometry(message))
}
pub fn library() -> Value {
    serde_json::from_str(include_str!(
        "../../../src/bikecraft/data/component_library.json"
    ))
    .expect("valid component registry")
}
fn family<'a>(registry: &'a Value, name: &str) -> Option<&'a Value> {
    registry["families"]
        .as_array()?
        .iter()
        .find(|v| v["family"] == name)
}
fn family_for_slot<'a>(registry: &'a Value, slot: &str) -> Option<&'a Value> {
    if let Some(id) = slot.strip_prefix("cable_stop:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "cable_stop");
        }
        return None;
    }
    if let Some(id) = slot.strip_prefix("cable_port:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "cable_port");
        }
        return None;
    }
    if let Some(id) = slot.strip_prefix("cable_guide:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "cable_guide");
        }
        return None;
    }
    if let Some(id) = slot.strip_prefix("accessory_boss:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "accessory_boss");
        }
        return None;
    }
    if let Some(id) = slot.strip_prefix("accessory_cage:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "bottle_cage");
        }
        return None;
    }
    if let Some(id) = slot.strip_prefix("accessory_mount:") {
        let mut chars = id.bytes();
        if id.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return family(registry, "bottle");
        }
        return None;
    }
    registry["families"].as_array()?.iter().find(|v| {
        v["slots"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == slot))
    })
}
fn overlapping_wheel_slots(slot: &str) -> &'static [&'static str] {
    match slot {
        "brake_front" => &["rotor_front"],
        "rotor_front" => &["brake_front"],
        "brake_rear" => &["rotor_rear"],
        "rotor_rear" => &["brake_rear"],
        "crank_arms" | "chainring_set" => &["crankset"],
        "crankset" => &["crank_arms", "chainring_set"],
        "tire_front" | "rim_front" | "hub_front" => &["wheel_front"],
        "tire_rear" | "rim_rear" | "hub_rear" => &["wheel_rear"],
        "wheel_front" => &["tire_front", "rim_front", "hub_front"],
        "wheel_rear" => &["tire_rear", "rim_rear", "hub_rear"],
        _ => &[],
    }
}

fn object<'a>(v: &'a Value, message: &str) -> CoreResult<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| CoreError::geometry(message))
}
fn fields(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|m| m.len() == keys.len() && keys.iter().all(|k| m.contains_key(*k)))
}
fn leaves(value: &Value, path: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(m) => {
            for (k, v) in m {
                leaves(
                    v,
                    &format!("{}/{}", path, k.replace('~', "~0").replace('/', "~1")),
                    out,
                )
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                leaves(v, &format!("{path}/{i}"), out)
            }
        }
        _ => out.push(path.into()),
    }
}
fn parse<T: DeserializeOwned>(value: Value) -> CoreResult<T> {
    serde_json::from_value(value).map_err(|e| CoreError::validation(e.to_string()))
}
fn model_error<T>(result: CoreResult<T>) -> CoreResult<T> {
    result
}
fn combined(base: Value, params: &Value, exclude_frame: bool) -> Value {
    let mut result = base;
    for (k, v) in params.as_object().unwrap() {
        if !exclude_frame || !FRAME_FIELDS.contains(&k.as_str()) {
            result[k] = v.clone();
        }
    }
    result
}
const FRAME_FIELDS: &[&str] = &[
    "fork_length",
    "fork_offset",
    "lower_headset_stack",
    "bb_width",
    "bb_od",
    "bb_bore",
];
fn group(family: &str) -> Option<&'static str> {
    match family {
        "fork" | "suspension_fork" | "headset" | "stem" | "handlebar" => Some("front_end"),
        "seatpost" | "saddle" => Some("seating"),
        "crankset" | "crank_arms" | "cassette" | "pedals" | "rear_derailleur"
        | "front_derailleur" => Some("drivetrain"),
        _ => None,
    }
}
fn parameter_types(value: &Value, template: &Value, key: &str) -> bool {
    match template {
        Value::Null => {
            value.is_null()
                || if key == "measurement_reference" {
                    value.is_string()
                } else {
                    value.is_number()
                }
        }
        Value::Object(m) => value.as_object().is_some_and(|o| {
            o.len() == m.len()
                && m.iter()
                    .all(|(k, v)| o.get(k).is_some_and(|x| parameter_types(x, v, k)))
        }),
        Value::Array(a) => value
            .as_array()
            .is_some_and(|v| v.iter().all(|x| parameter_types(x, &a[0], key))),
        Value::Bool(_) => value.is_boolean(),
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                value.is_i64() || value.is_u64()
            } else {
                value.is_number()
            }
        }
        Value::String(_) => value.is_string(),
    }
}

pub fn validate(value: &Value, allow_unsupported: bool) -> CoreResult<Value> {
    if !fields(
        value,
        &[
            "library_version",
            "id",
            "revision",
            "name",
            "family",
            "generator_version",
            "geometry_level",
            "parameters",
            "evidence",
        ],
    ) {
        return error("Invalid component preset fields");
    }
    if value["library_version"].as_u64() != Some(1)
        || !value["revision"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= 1_000_000)
    {
        return error("Invalid component version");
    }
    for key in ["id", "name"] {
        if !value[key]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.chars().count() <= 200)
        {
            return error("Invalid component identity");
        }
    }
    let reg = library();
    let name = value["family"]
        .as_str()
        .ok_or_else(|| CoreError::geometry("Unsupported component family or geometry level"))?;
    let row = family(&reg, name)
        .ok_or_else(|| CoreError::geometry("Unsupported component family or geometry level"))?;
    if value["geometry_level"] != "envelope" {
        return error("Unsupported component family or geometry level");
    }
    let version = value["generator_version"]
        .as_str()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| CoreError::geometry("Invalid generator version"))?;
    if version != row["generator_version"] && !allow_unsupported {
        return error("Unsupported component generator version");
    }
    let params = object(&value["parameters"], "Invalid component parameter fields")?;
    let keys = row["parameter_fields"].as_array().unwrap();
    if params.len() != keys.len()
        || keys
            .iter()
            .any(|v| !params.contains_key(v.as_str().unwrap()))
    {
        return error("Invalid component parameter fields");
    }
    let template = reg["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["family"] == name)
        .unwrap();
    if !parameter_types(&value["parameters"], &template["parameters"], "") {
        return error("Invalid component parameter types");
    }
    let mut paths = vec![];
    leaves(&value["parameters"], "/parameters", &mut paths);
    let evidence = object(
        &value["evidence"],
        "Every component parameter requires evidence",
    )?;
    if evidence.len() != paths.len() || paths.iter().any(|p| !evidence.contains_key(p)) {
        return error("Every component parameter requires evidence");
    }
    let mut out = value.clone();
    for path in &paths {
        let entry = object(&evidence[path], "Invalid component evidence")?;
        if entry
            .keys()
            .any(|k| !["basis", "reference", "note"].contains(&k.as_str()))
            || !entry
                .get("basis")
                .and_then(Value::as_str)
                .is_some_and(|b| ["assumed", "declared", "measured", "imported"].contains(&b))
        {
            return error("Invalid component evidence");
        }
        let reference = entry.get("reference").unwrap_or(&Value::Null);
        let note = entry.get("note").cloned().unwrap_or(json!(""));
        if !(reference.is_null() || reference.is_string()) || !note.is_string() {
            return error("Invalid component evidence");
        }
        if ["measured", "imported"].contains(&entry["basis"].as_str().unwrap())
            && reference.as_str().unwrap_or("").trim().is_empty()
        {
            return error("Measured or imported evidence requires a reference");
        }
        out["evidence"][path]["reference"] = reference.clone();
        out["evidence"][path]["note"] = note;
    }
    if matches!(name, "wheel" | "tire") && value["parameters"]["tire_basis"] == "measured" {
        let reference = value["parameters"]["measurement_reference"]
            .as_str()
            .filter(|s| !s.trim().is_empty());
        if reference.is_none()
            || ["tire_bsd_mm", "tire_height_mm", "tire_width_mm"]
                .iter()
                .any(|field| {
                    let e = &out["evidence"][format!("/parameters/{field}")];
                    e["basis"] != "measured" || e["reference"].as_str() != reference
                })
        {
            return error(
                "Measured tire dimensions require matching measured evidence and reference",
            );
        }
    }
    if version != row["generator_version"] {
        return Ok(out);
    }
    match name {
        "wheel" => {
            let wheel: assembly::Wheel = parse(value["parameters"].clone())?;
            model_error(wheel.validate())?;
        }
        "hub" => {
            let diameter = params["hub_diameter_mm"].as_f64().unwrap();
            if diameter >= 900. {
                return error("Hub diameter exceeds the supported wheel range");
            }
            let bsd = ((diameter + 900.) / 2.).max(101.);
            let wheel =
                assembly::Wheel::assumed(bsd, 30., 35., params["hub_old_mm"].as_f64().unwrap());
            let mut sample = combined(json!(wheel), &value["parameters"], false);
            sample["rim_depth_mm"] = json!(((bsd - diameter) / 4.).min(10.));
            let wheel: assembly::Wheel = parse(sample)?;
            model_error(wheel.validate())?;
        }
        "rim" => {
            let bsd = params["rim_bsd_mm"].as_f64().unwrap();
            let width = ((params["rim_internal_width_mm"].as_f64().unwrap() + 150.) / 2.).max(11.);
            let radial = (bsd - 2. * params["rim_depth_mm"].as_f64().unwrap()).max(0.);
            let wheel = assembly::Wheel::assumed(bsd, 30., width, 100.);
            let mut sample = combined(json!(wheel), &value["parameters"], false);
            sample["axle_diameter_mm"] = json!(radial / 4.);
            sample["hub_diameter_mm"] = json!(radial / 2.);
            let wheel: assembly::Wheel = parse(sample)?;
            model_error(wheel.validate())?;
        }
        "tire" => {
            let wheel = assembly::Wheel::assumed(
                params["tire_bsd_mm"].as_f64().unwrap(),
                params["tire_height_mm"].as_f64().unwrap(),
                params["tire_width_mm"].as_f64().unwrap(),
                100.,
            );
            let wheel: assembly::Wheel =
                parse(combined(json!(wheel), &value["parameters"], false))?;
            model_error(wheel.validate())?;
        }
        "fork" | "suspension_fork" | "headset" | "stem" | "handlebar" => {
            let mut front = combined(json!(FrontEnd::default()), &value["parameters"], true);
            if name == "suspension_fork" {
                front
                    .as_object_mut()
                    .unwrap()
                    .remove("suspension_travel_mm");
                front["suspension"] =
                    json!({"travel_mm":params["suspension_travel_mm"], "compression_mm":0});
            }
            if name == "fork" || name == "suspension_fork" {
                front["stem_steerer_clamp_diameter_mm"] = front["steerer_diameter_mm"].clone();
            }
            if name == "stem" {
                front["steerer_diameter_mm"] = front["stem_steerer_clamp_diameter_mm"].clone();
                front["handlebar_clamp_diameter_mm"] = front["stem_bar_clamp_diameter_mm"].clone();
            }
            if name == "handlebar" {
                front["stem_bar_clamp_diameter_mm"] = front["handlebar_clamp_diameter_mm"].clone();
            }
            let item: FrontEnd = parse(front)?;
            model_error(item.validate())?;
            let mut frame = Map::new();
            for key in FRAME_FIELDS {
                if let Some(v) = params.get(*key) {
                    frame.insert((*key).into(), v.clone());
                }
            }
            let spec = model_error(models::frame_spec(&Value::Object(frame)))?;
            if let Some(suspension) = &item.suspension {
                suspension.mounted_length(&spec)?;
            }
        }
        "chainring_set" => {
            let shapes = params["chainring_shapes"]
                .as_array()
                .filter(|v| (1..=3).contains(&v.len()))
                .ok_or_else(|| {
                    CoreError::geometry("A chainring set requires one to three rings.")
                })?;
            let mut drive = json!(Drivetrain::default());
            drive["chainrings"] = Value::Array(
                shapes
                    .iter()
                    .enumerate()
                    .map(|(i, shape)| {
                        let mut ring = shape.clone();
                        ring["chainline_mm"] = json!(20 + 30 * i);
                        ring
                    })
                    .collect(),
            );
            drive["selected_chainring"] = json!(0);
            let drive: Drivetrain = parse(drive)?;
            model_error(drive.validate())?;
        }
        "front_derailleur" => {
            let mut drive = json!(Drivetrain::default());
            drive["front_derailleur"] = value["parameters"].clone();
            let drive: Drivetrain = parse(drive)?;
            model_error(drive.validate())?;
        }
        "rear_derailleur" => {
            let mut drive = json!(Drivetrain::default());
            drive["rear_derailleur"] = value["parameters"].clone();
            let drive: Drivetrain = parse(drive)?;
            model_error(drive.validate())?;
        }
        "power_housing" => {
            for (key, lo, hi) in [
                ("housing_length_mm", 60., 500.),
                ("housing_width_mm", 40., 250.),
                ("housing_height_mm", 50., 320.),
            ] {
                if !params[key]
                    .as_f64()
                    .is_some_and(|value| (lo..=hi).contains(&value))
                {
                    return error(
                        "Power-unit housing envelope dimensions are outside the study limits",
                    );
                }
            }
        }
        "bb_shell" => {
            model_error(models::frame_spec(&value["parameters"]))?;
        }
        "battery" => {
            for (key, lo, hi) in crate::power_unit::BATTERY_DIMENSIONS {
                if !params[key]
                    .as_f64()
                    .is_some_and(|value| (lo..=hi).contains(&value))
                {
                    return error("Battery envelope dimensions are outside the study limits");
                }
            }
        }
        "cable_guide" | "cable_port" | "cable_stop" => {
            let mut guide = value["parameters"].clone();
            guide["id"] = json!("preset");
            if name == "cable_port" {
                guide["kind"] = json!("port");
            }
            if name == "cable_stop" {
                guide["kind"] = json!("stop");
            }
            let item: crate::cables::CableLayout = parse(json!({"guides":[guide]}))?;
            item.validate()?;
        }
        "bottle" | "bottle_cage" | "accessory_boss" => {
            let mut mount = value["parameters"].clone();
            mount["id"] = json!("preset");
            let item: crate::accessories::Mount = parse(mount)?;
            crate::accessories::validate(&[item])?;
        }
        "seat_sleeve" => {
            let item: crate::seat_sleeve::SeatSleeve = parse(value["parameters"].clone())?;
            model_error(item.validate())?;
        }
        "stay_bridge" => {
            let mut component = value["parameters"].clone();
            component["from_dropout_mm"] = json!(100.);
            let item: crate::rear_triangle::Bridge = parse(component)?;
            model_error(item.validate())?;
        }
        "rear_dropout" => {
            let item: crate::rear_triangle::Dropouts = parse(value["parameters"].clone())?;
            model_error(item.validate())?;
        }
        "frame_bag" => {
            let cargo: crate::cargo::Cargo = parse(json!({"frame_bag":value["parameters"]}))?;
            model_error(cargo.validate())?;
        }
        "rack_load" => {
            let cargo: crate::cargo::Cargo = parse(json!({"rack_load":value["parameters"]}))?;
            cargo.validate()?;
        }
        "pannier" => {
            let cargo: crate::cargo::Cargo = parse(json!({"pannier_left":value["parameters"]}))?;
            model_error(cargo.validate())?;
        }
        "rear_rack" => {
            let rack: crate::rack::RearRack = parse(value["parameters"].clone())?;
            model_error(rack.validate())?;
        }
        "fender" => {
            let fenders: crate::fenders::Fenders = parse(json!({"front":value["parameters"]}))?;
            model_error(fenders.validate())?;
        }
        "frame_pump" => {
            let mut pump = value["parameters"].clone();
            pump["compression_mm"] = json!(0.);
            let item: crate::pump::FramePump = parse(pump)?;
            model_error(item.validate())?;
        }
        "rim_brake_pad" => {
            let mut pad = value["parameters"].clone();
            pad["kind"] = json!("rim");
            let brakes: crate::brakes::Brakes = parse(json!({"front": pad}))?;
            model_error(brakes.validate())?;
        }
        "disc_brake" | "disc_caliper" | "disc_rotor" => {
            let brakes: crate::brakes::Brakes =
                parse(json!({"front":value["parameters"], "rear":null}))?;
            model_error(brakes.validate())?;
        }
        "seatpost" | "saddle" => {
            let mut seat = combined(json!(Seating::default()), &value["parameters"], false);
            if name == "seatpost" {
                let insertion = seat["minimum_insertion_mm"]
                    .as_f64()
                    .ok_or_else(|| CoreError::geometry("Invalid insertion"))?
                    .max(120.);
                let exposed = (seat["dropper_travel_mm"]
                    .as_f64()
                    .ok_or_else(|| CoreError::geometry("Invalid travel"))?
                    + 10.)
                    .max(220.);
                seat["insertion_mm"] = json!(insertion);
                seat["exposed_length_mm"] = json!(exposed);
            }
            let item: Seating = parse(seat)?;
            model_error(item.validate())?;
        }
        _ => {
            let mut drive = combined(json!(Drivetrain::default()), &value["parameters"], false);
            drive["selected_chainring"] = json!(0);
            drive["selected_cog"] = json!(0);
            let item: Drivetrain = parse(drive)?;
            model_error(item.validate())?;
        }
    }
    Ok(out)
}

pub fn validate_library(value: &Value) -> CoreResult<Value> {
    if !fields(value, &["library_version", "presets"])
        || value["library_version"].as_u64() != Some(1)
    {
        return error("Invalid component library");
    }
    let p = value["presets"]
        .as_array()
        .filter(|v| v.len() <= 1000)
        .ok_or_else(|| CoreError::geometry("Invalid component library"))?;
    let mut ids = BTreeSet::new();
    let mut families = std::collections::BTreeMap::new();
    let mut presets = vec![];
    for item in p {
        let item = validate(item, false)?;
        let key = (
            item["id"].as_str().unwrap().to_owned(),
            item["revision"].as_u64().unwrap(),
        );
        if !ids.insert(key) {
            return error("Duplicate component id and revision");
        }
        let id = item["id"].as_str().unwrap();
        let family = item["family"].as_str().unwrap();
        if families
            .insert(id.to_owned(), family.to_owned())
            .is_some_and(|old| old != family)
        {
            return error("Component id cannot change family across revisions");
        }
        presets.push(item);
    }
    Ok(json!({"library_version":1,"presets":presets}))
}

fn normalized_document(document: &Value) -> CoreResult<Value> {
    if document.get("assembly_version").is_some() {
        assembly::normalize(document)
    } else {
        crate::documents::load_document(document)
    }
}
fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|v2| equal(v, v2)))
        }
        _ => a == b,
    }
}
fn parameters(document: &Value, slot: &str) -> CoreResult<Value> {
    let reg = library();
    let row =
        family_for_slot(&reg, slot).ok_or_else(|| CoreError::geometry("Unknown component slot"))?;
    if document.get("assembly_version").is_none() {
        return error("Component slot is not present");
    }
    let name = row["family"].as_str().unwrap();
    let data = if name == "cable_stop" {
        let id = slot.strip_prefix("cable_stop:").unwrap();
        document["cables"]["guides"]
            .as_array()
            .and_then(|guides| guides.iter().find(|g| g["id"] == id && g["kind"] == "stop"))
            .ok_or_else(|| {
                CoreError::geometry("Configure the selected cable stop before applying a preset.")
            })?
    } else if name == "cable_port" {
        let id = slot.strip_prefix("cable_port:").unwrap();
        document["cables"]["guides"]
            .as_array()
            .and_then(|guides| guides.iter().find(|g| g["id"] == id && g["kind"] == "port"))
            .ok_or_else(|| {
                CoreError::geometry("Configure the selected cable port before applying a preset.")
            })?
    } else if name == "cable_guide" {
        let id = slot.strip_prefix("cable_guide:").unwrap();
        document["cables"]["guides"]
            .as_array()
            .and_then(|guides| {
                guides
                    .iter()
                    .find(|g| g["id"] == id && g["kind"] == "guide")
            })
            .ok_or_else(|| {
                CoreError::geometry("Configure the selected cable guide before applying a preset.")
            })?
    } else if name == "accessory_boss" {
        let id = slot.strip_prefix("accessory_boss:").unwrap();
        document["accessories"]
            .as_array()
            .and_then(|mounts| mounts.iter().find(|m| m["id"] == id))
            .ok_or_else(|| {
                CoreError::geometry(
                    "Configure the selected accessory mount before applying a boss preset.",
                )
            })?
    } else if name == "bottle_cage" {
        let id = slot.strip_prefix("accessory_cage:").unwrap();
        document["accessories"]
            .as_array()
            .and_then(|mounts| {
                mounts
                    .iter()
                    .find(|m| m["id"] == id && m["equipment"] == "cage")
            })
            .ok_or_else(|| {
                CoreError::geometry("Configure the selected accessory mount as a cage.")
            })?
    } else if name == "bottle" {
        let id = slot.strip_prefix("accessory_mount:").unwrap();
        document["accessories"]
            .as_array()
            .and_then(|mounts| {
                mounts
                    .iter()
                    .find(|m| m["id"] == id && m["equipment"] == "bottle")
            })
            .ok_or_else(|| {
                CoreError::geometry("Configure the selected accessory mount as a bottle.")
            })?
    } else if matches!(name, "wheel" | "tire" | "rim" | "hub") {
        &document["wheels"][slot.split_once('_').unwrap().1]
    } else if name == "chainring_set" {
        let rings = document["drivetrain"]["chainrings"]
            .as_array()
            .ok_or_else(|| {
                CoreError::geometry("Configure a drivetrain before applying a chainring set.")
            })?;
        return Ok(
            json!({"chainring_shapes":rings.iter().map(|ring| json!({"teeth":ring["teeth"],"thickness_mm":ring["thickness_mm"]})).collect::<Vec<_>>()}),
        );
    } else if name == "front_derailleur" {
        &document["drivetrain"]["front_derailleur"]
    } else if name == "rear_derailleur" {
        &document["drivetrain"]["rear_derailleur"]
    } else if name == "bb_shell" {
        &document["frame"]["geometry"]
    } else if name == "seat_sleeve" {
        &document["frame"]["geometry"][slot]
    } else if name == "stay_bridge" {
        &document["frame"]["geometry"]["rear_triangle"]["bridges"][slot]
    } else if name == "rear_dropout" {
        &document["frame"]["geometry"]["rear_triangle"]["dropouts"]
    } else if name == "frame_bag" || name == "pannier" || name == "rack_load" {
        &document["cargo"][slot]
    } else if name == "rear_rack" {
        &document["rack"]
    } else if name == "fender" {
        &document["fenders"][slot.strip_prefix("fender_").unwrap()]
    } else if name == "frame_pump" {
        &document["pump"]
    } else if name == "rim_brake_pad" {
        let side = slot.strip_prefix("rim_pad_").unwrap();
        let brake = &document["brakes"][side];
        if brake.is_null() || brake["kind"] != "rim" {
            return error("Component slot is not a rim brake");
        }
        brake
    } else if matches!(name, "disc_brake" | "disc_caliper" | "disc_rotor") {
        let side = slot.split_once('_').unwrap().1;
        let brake = &document["brakes"][side];
        if brake.is_null() || brake["kind"] == "rim" {
            return error("Component slot is not a disc brake");
        }
        brake
    } else {
        &document[group(name).unwrap()]
    };
    if data.is_null() {
        return error("Component slot is not present");
    }
    if name == "suspension_fork" && data["suspension"].is_null() {
        return error("Component slot is not a suspension fork");
    }
    let mut result = Map::new();
    for v in row["parameter_fields"].as_array().unwrap() {
        let key = v.as_str().unwrap();
        let value = if key == "suspension_travel_mm" {
            &data["suspension"]["travel_mm"]
        } else if FRAME_FIELDS.contains(&key) {
            &document["frame"]["geometry"][key]
        } else {
            &data[key]
        };
        if name == "disc_caliper" && key == "caliper_envelope" && value.is_null() {
            result.insert(
                key.into(),
                json!({"radial_length_mm":16.,"cheek_thickness_mm":6.,"tangential_width_mm":34.}),
            );
        } else {
            result.insert(key.into(), value.clone());
        }
    }
    Ok(Value::Object(result))
}
fn param_leaf<'a>(params: &'a Value, path: &str) -> Option<&'a Value> {
    params.pointer(path.strip_prefix("/parameters")?)
}
pub fn extract(
    document: &Value,
    slot: &str,
    id: &str,
    name: &str,
    revision: u64,
) -> CoreResult<Value> {
    let reg = library();
    let row =
        family_for_slot(&reg, slot).ok_or_else(|| CoreError::geometry("Unknown component slot"))?;
    let doc = normalized_document(document)?;
    let params = parameters(&doc, slot)?;
    let previous: Vec<Value> = std::iter::once(slot)
        .chain(overlapping_wheel_slots(slot).iter().copied())
        .filter_map(|candidate| {
            let family = family_for_slot(&reg, candidate)?;
            let preset = validate(doc["component_presets"].get(candidate)?, false).ok()?;
            (preset["family"] == family["family"]).then_some(preset)
        })
        .collect();
    let mut paths = vec![];
    leaves(&params, "/parameters", &mut paths);
    let mut evidence = Map::new();
    for path in paths {
        let mut entry = json!({"basis":"assumed","reference":null,"note":"Extracted from project; not independently verified."});
        let mut retained = false;
        for old in &previous {
            if let (Some(before), Some(after), Some(e)) = (
                param_leaf(&old["parameters"], &path),
                param_leaf(&params, &path),
                old["evidence"].get(&path),
            ) {
                let parts: Vec<&str> = path.split('/').collect();
                let mut same_item =
                    if parts.len() > 3 && ["chainrings", "cassette"].contains(&parts[2]) {
                        let old_items = old["parameters"][parts[2]].as_array();
                        let new_items = params[parts[2]].as_array();
                        match (old_items, new_items, parts[3].parse::<usize>()) {
                            (Some(a), Some(b), Ok(i)) if a.len() == b.len() => {
                                a.get(i).zip(b.get(i)).is_some_and(|(x, y)| equal(x, y))
                            }
                            _ => false,
                        }
                    } else {
                        true
                    };
                if matches!(row["family"].as_str(), Some("wheel" | "tire"))
                    && [
                        "/parameters/tire_bsd_mm",
                        "/parameters/tire_height_mm",
                        "/parameters/tire_width_mm",
                    ]
                    .contains(&path.as_str())
                {
                    same_item = same_item
                        && ["tire_basis", "measurement_reference"]
                            .iter()
                            .all(|key| equal(&old["parameters"][*key], &params[*key]));
                }
                if same_item && equal(before, after) {
                    entry = e.clone();
                    retained = true;
                    break;
                }
            }
        }
        if !retained {
            let key = path.strip_prefix("/parameters/").unwrap();
            if FRAME_FIELDS.contains(&key) {
                let e = &doc["frame"]["evidence"][key];
                if ["measured", "imported"].contains(&e["basis"].as_str().unwrap_or(""))
                    && e["reference"]
                        .as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                {
                    entry = json!({"basis":e["basis"],"reference":e["reference"],"note":e["note"]});
                }
            } else if matches!(row["family"].as_str(), Some("wheel" | "tire"))
                && ["tire_bsd_mm", "tire_height_mm", "tire_width_mm"].contains(&key)
                && params["tire_basis"] == "measured"
                && params["measurement_reference"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
            {
                entry = json!({"basis":"measured","reference":params["measurement_reference"],"note":"Tire measurement recorded in project."});
            }
        }
        evidence.insert(path, entry);
    }
    validate(
        &json!({"library_version":1,"id":id,"revision":revision,"name":name,"family":row["family"],"generator_version":row["generator_version"],"geometry_level":"envelope","parameters":params,"evidence":evidence}),
        false,
    )
}
pub fn inspect(document: &Value) -> CoreResult<Value> {
    let doc = normalized_document(document)?;
    let reg = library();
    let mut rows = vec![];
    if let Some(bindings) = doc["component_presets"].as_object() {
        for (slot, preset) in bindings {
            let status = if let Ok(p) = validate(preset, true) {
                if let Some(row) = family_for_slot(&reg, slot) {
                    if p["family"] != row["family"]
                        || p["generator_version"] != row["generator_version"]
                    {
                        "unsupported_generator"
                    } else if (slot.starts_with("accessory_mount:")
                        || slot.starts_with("accessory_cage:")
                        || slot.starts_with("accessory_boss:")
                        || slot.starts_with("cable_guide:")
                        || slot.starts_with("cable_port:")
                        || slot.starts_with("cable_stop:"))
                        && parameters(&doc, slot).is_err()
                    {
                        "missing_target"
                    } else if parameters(&doc, slot).is_ok_and(|v| equal(&v, &p["parameters"])) {
                        "matching"
                    } else {
                        "modified"
                    }
                } else {
                    "unsupported_generator"
                }
            } else {
                "unsupported_generator"
            };
            rows.push(json!({"slot":slot,"preset":preset,"status":status}));
        }
    }
    Ok(json!({"bindings":rows}))
}
fn diff(a: &Value, b: &Value, path: &str, out: &mut Vec<Value>) {
    if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
        for key in keys {
            let next = format!("{}/{}", path, key.replace('~', "~0").replace('/', "~1"));
            diff(
                a.get(key).unwrap_or(&Value::Null),
                b.get(key).unwrap_or(&Value::Null),
                &next,
                out,
            );
        }
    } else if !equal(a, b) {
        out.push(json!({"path":path,"before":a,"after":b}));
    }
}
pub fn apply(
    document: &Value,
    slot: &str,
    preset: &Value,
    resources: &Resources,
) -> CoreResult<Value> {
    let preset = validate(preset, false)?;
    let reg = library();
    let row = family_for_slot(&reg, slot)
        .ok_or_else(|| CoreError::geometry("Component family does not match slot"))?;
    if row["family"] != preset["family"] {
        return error("Component family does not match slot");
    }
    let original = normalized_document(document)?;
    if let Some(bindings) = original["component_presets"].as_object() {
        for old in bindings.values() {
            if old["id"] == preset["id"] && old["family"] != preset["family"] {
                return error("Component id cannot change family across revisions");
            }
            if old["id"] == preset["id"] && old["revision"] == preset["revision"] {
                let existing = validate(old, true).map_err(|_| {
                    CoreError::geometry("Existing component revision conflicts with this preset")
                })?;
                if !equal(&existing, &preset) {
                    return error("Existing component revision conflicts with this preset");
                }
            }
        }
    }
    let mut warnings = vec![];
    let mut doc = assembly::promote_document(&original)?;
    if (slot == "fork"
        && original["component_presets"]
            .get("suspension_fork")
            .is_some())
        || (slot == "suspension_fork" && original["component_presets"].get("fork").is_some())
    {
        warnings.push("The existing fork preset binding will be replaced.");
    }
    let overlap = overlapping_wheel_slots(slot);
    if overlap
        .iter()
        .any(|other| original["component_presets"].get(*other).is_some())
    {
        warnings.push(
            if slot.starts_with("brake_") || slot.starts_with("rotor_") {
                "The previous rotor preset binding will be replaced."
            } else if slot == "crank_arms" || slot == "crankset" || slot == "chainring_set" {
                "The existing overlapping drivetrain preset bindings will be replaced."
            } else if slot.starts_with("hub_")
                || overlap.iter().any(|other| {
                    other.starts_with("hub_") && original["component_presets"].get(*other).is_some()
                })
            {
                "The overlapping wheel or component preset bindings will be replaced."
            } else if slot.starts_with("rim_")
                || overlap.iter().any(|other| {
                    other.starts_with("rim_") && original["component_presets"].get(*other).is_some()
                })
            {
                "The overlapping wheel, tire or rim preset bindings will be replaced."
            } else {
                "The overlapping wheel or tire preset binding will be replaced."
            },
        );
    }
    if original.get("assembly_version").is_none() {
        warnings.push("Promoted frame to assembly with generic wheel assumptions.");
    }
    let family = preset["family"].as_str().unwrap();
    let g = group(family);
    if family == "bb_shell" {
        warnings.push("Generic bottom bracket shell envelope only; thread, interface and compatibility are not verified.");
    }
    if family == "front_derailleur" && doc["drivetrain"]["front_derailleur"].is_null() {
        warnings.push(
            "Added generic front derailleur pose assumptions; mounting dimensions require review.",
        );
    }
    if family == "rear_derailleur" && doc["drivetrain"]["rear_derailleur"].is_null() {
        warnings.push(
            "Added generic rear derailleur pose assumptions; mounting dimensions require review.",
        );
    }
    if family == "chainring_set" {
        parameters(&doc, slot)?;
        if doc["drivetrain"]["chainrings"].as_array().unwrap().len()
            != preset["parameters"]["chainring_shapes"]
                .as_array()
                .unwrap()
                .len()
        {
            return error("The chainring count must match the installed drivetrain.");
        }
    }
    if family == "crank_arms" {
        if doc["drivetrain"].is_null() {
            return error("Configure a drivetrain before applying crank arms.");
        }
        parameters(&doc, slot)?;
    }
    if family == "cable_guide" || family == "cable_port" || family == "cable_stop" {
        parameters(&doc, slot)?;
    }
    if family == "bottle" || family == "bottle_cage" || family == "accessory_boss" {
        parameters(&doc, slot)?;
    }
    if slot == "hub_rear" {
        if let Some(hole) =
            doc["frame"]["geometry"]["rear_triangle"]["dropouts"]["axle_diameter_mm"].as_f64()
        {
            let axle = preset["parameters"]["axle_diameter_mm"].as_f64().unwrap();
            if axle > hole + 1e-6 {
                return error("Rear hub axle diameter exceeds the declared dropout hole.");
            }
        }
    }
    if family == "seat_sleeve" && doc["frame"]["geometry"][slot].is_null() {
        return error("Configure the selected seat sleeve before applying a preset.");
    }
    if family == "stay_bridge"
        && doc["frame"]["geometry"]["rear_triangle"]["bridges"][slot].is_null()
    {
        return error("Configure the selected stay bridge before applying a preset.");
    }
    if family == "rear_dropout" && doc["frame"]["geometry"]["rear_triangle"].is_null() {
        return error("Configure the rear triangle before applying a dropout plate preset.");
    }
    if (family == "pannier" || family == "rack_load") && doc["rack"].is_null() {
        return error("Rack cargo requires a configured rear rack.");
    }
    if family == "rack_load" && doc["cargo"][slot].is_null() {
        warnings.push("Added generic rack load position assumptions; review the load placement.");
    }
    if family == "pannier" && doc["cargo"][slot].is_null() {
        warnings.push(
            "Added generic pannier installation assumptions; mounting dimensions require review.",
        );
    }
    if family == "rear_rack" && doc["rack"].is_null() {
        warnings.push(
            "Added generic rack installation assumptions; mounting dimensions require review.",
        );
    }
    if family == "fender" && doc["fenders"][slot.strip_prefix("fender_").unwrap()].is_null() {
        warnings.push(
            "Added generic fender installation assumptions; mounting dimensions require review.",
        );
    }
    if family == "frame_pump" && doc["pump"].is_null() {
        warnings.push(
            "Added generic pump installation assumptions; mounting dimensions require review.",
        );
    }
    if family == "rim_brake_pad" {
        let side = slot.strip_prefix("rim_pad_").unwrap();
        if !doc["brakes"][side].is_null() && doc["brakes"][side]["kind"] != "rim" {
            return error("Remove the existing disc brake before applying a rim brake pad preset.");
        }
        if doc["brakes"][side].is_null() {
            warnings.push("Added generic rim brake installation assumptions; mounting dimensions require review.");
        }
    }
    if matches!(family, "disc_caliper" | "disc_rotor") {
        parameters(&doc, slot)?;
    }
    if family == "disc_brake" {
        let side = slot.strip_prefix("brake_").unwrap();
        if doc["brakes"][side]["kind"] == "rim" {
            return error("Remove the existing rim brake before applying a disc brake preset.");
        }
        if doc["brakes"][side].is_null() {
            warnings.push(
                "Added generic brake installation assumptions; mounting dimensions require review.",
            );
        }
    }
    if (family == "crankset" || family == "cassette")
        && !doc["drivetrain"].is_null()
        && !equal(
            &doc["drivetrain"]["chain_pitch_mm"],
            &preset["parameters"]["chain_pitch_mm"],
        )
    {
        return error("Component chain pitch differs from the existing drivetrain.");
    }
    if let Some(g) = g {
        if doc[g].is_null() {
            doc = match g {
                "front_end" => assembly::add_front_end(&doc, &json!({}), resources)?,
                "seating" => assembly::add_seating(&doc, &json!({}), resources)?,
                _ => assembly::add_drivetrain(&doc, &json!({}), resources)?,
            };
            warnings.push(match g {
                "front_end" => "Added generic front_end assumptions.",
                "seating" => "Added generic seating assumptions.",
                _ => "Added generic drivetrain assumptions.",
            });
        }
    }
    let mut geometry = Map::new();
    let mut component = Map::new();
    for (k, v) in preset["parameters"].as_object().unwrap() {
        if FRAME_FIELDS.contains(&k.as_str()) {
            geometry.insert(k.clone(), v.clone());
        } else {
            component.insert(k.clone(), v.clone());
        }
    }
    if family == "suspension_fork" {
        let travel = component.remove("suspension_travel_mm").unwrap();
        let compression = doc["front_end"]["suspension"]["compression_mm"]
            .as_f64()
            .unwrap_or(0.);
        component.insert(
            "suspension".into(),
            json!({"travel_mm":travel, "compression_mm":compression}),
        );
    }
    let mut edits = json!({"changes":geometry});
    if family == "seat_sleeve" {
        let mut sleeve = doc["frame"]["geometry"][slot].clone();
        sleeve.as_object_mut().unwrap().extend(component.clone());
        edits["changes"][slot] = sleeve;
    } else if family == "stay_bridge" {
        let mut triangle = doc["frame"]["geometry"]["rear_triangle"].clone();
        triangle["bridges"][slot]
            .as_object_mut()
            .unwrap()
            .extend(component.clone());
        edits["changes"]["rear_triangle"] = triangle;
    } else if family == "rear_dropout" {
        let mut triangle = doc["frame"]["geometry"]["rear_triangle"].clone();
        triangle["dropouts"]
            .as_object_mut()
            .unwrap()
            .extend(component.clone());
        edits["changes"]["rear_triangle"] = triangle;
    } else if matches!(family, "wheel" | "tire" | "rim" | "hub") {
        let side = slot.split_once('_').unwrap().1;
        edits["wheel_changes"] = json!({});
        edits["wheel_changes"][side] = Value::Object(component.clone());
    } else if matches!(family, "disc_brake" | "disc_caliper" | "disc_rotor") {
        let side = slot.split_once('_').unwrap().1;
        edits["brake_changes"] = json!({(side): component.clone()});
    } else if family == "chainring_set" {
        let mut rings = doc["drivetrain"]["chainrings"].as_array().unwrap().clone();
        for (ring, shape) in rings
            .iter_mut()
            .zip(component["chainring_shapes"].as_array().unwrap())
        {
            ring.as_object_mut()
                .unwrap()
                .extend(shape.as_object().unwrap().clone());
        }
        edits["drivetrain_changes"] = json!({"chainrings":rings});
    } else if family == "front_derailleur" {
        let mut pose = doc["drivetrain"]["front_derailleur"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        pose.extend(component.clone());
        edits["drivetrain_changes"] = json!({"front_derailleur":pose});
    } else if family == "rear_derailleur" {
        let pitch = doc["drivetrain"]["chain_pitch_mm"].as_f64().unwrap();
        let radius = |key: &str| {
            pitch / (2. * (std::f64::consts::PI / component[key].as_f64().unwrap()).sin())
        };
        if component["cage_length_mm"].as_f64().unwrap()
            <= radius("guide_teeth") + radius("tension_teeth") + 1e-8
        {
            return error("Rear derailleur pulley pitch circles overlap or touch at the installed chain pitch.");
        }
        let mut pose = doc["drivetrain"]["rear_derailleur"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        pose.extend(component.clone());
        edits["drivetrain_changes"] = json!({"rear_derailleur":pose});
    } else if family == "rim_brake_pad" {
        let side = slot.strip_prefix("rim_pad_").unwrap();
        component.insert("kind".into(), json!("rim"));
        edits["brake_changes"] = json!({(side): component.clone()});
    } else if family != "bb_shell"
        && family != "cable_guide"
        && family != "cable_port"
        && family != "cable_stop"
        && family != "bottle"
        && family != "bottle_cage"
        && family != "accessory_boss"
        && family != "frame_bag"
        && family != "frame_pump"
        && family != "fender"
        && family != "rear_rack"
        && family != "pannier"
        && family != "rack_load"
    {
        edits[format!("{}_changes", g.unwrap())] = Value::Object(component.clone());
    }
    doc = if family == "cable_guide" || family == "cable_port" || family == "cable_stop" {
        let id = slot
            .strip_prefix(if family == "cable_stop" {
                "cable_stop:"
            } else if family == "cable_port" {
                "cable_port:"
            } else {
                "cable_guide:"
            })
            .unwrap();
        let mut guides = doc["cables"]["guides"].as_array().unwrap().clone();
        let guide = guides.iter_mut().find(|g| g["id"] == id).unwrap();
        guide.as_object_mut().unwrap().extend(component.clone());
        assembly::set_cables(&doc, &json!({"guides":guides}), resources)?
    } else if family == "bottle" || family == "bottle_cage" || family == "accessory_boss" {
        let id = slot
            .strip_prefix(if family == "accessory_boss" {
                "accessory_boss:"
            } else if family == "bottle_cage" {
                "accessory_cage:"
            } else {
                "accessory_mount:"
            })
            .unwrap();
        let mut mounts = doc["accessories"].as_array().unwrap().clone();
        let mount = mounts.iter_mut().find(|m| m["id"] == id).unwrap();
        mount.as_object_mut().unwrap().extend(component.clone());
        assembly::set_accessories(&doc, &mounts, resources)?
    } else if family == "frame_bag" || family == "pannier" || family == "rack_load" {
        assembly::set_cargo(&doc, &json!({(slot): component.clone()}), resources)?
    } else if family == "rear_rack" {
        assembly::set_rack(&doc, &Value::Object(component.clone()), resources)?
    } else if family == "fender" {
        assembly::set_fenders(
            &doc,
            &json!({(slot.strip_prefix("fender_").unwrap()): component.clone()}),
            resources,
        )?
    } else if family == "frame_pump" {
        assembly::set_pump(&doc, &Value::Object(component.clone()), resources)?
    } else {
        assembly::apply_geometry(&doc, &edits, resources)?
    };
    if family == "rack_load"
        && assembly::solve(&doc, resources)?["cargo"]["rack_load"]["support"] != "contained"
    {
        return error(
            "Rack load must remain within the rack deck. Adjust the load position or dimensions.",
        );
    }
    if family == "bottle_cage" || family == "accessory_boss" {
        let id = slot
            .strip_prefix(if family == "bottle_cage" {
                "accessory_cage:"
            } else {
                "accessory_boss:"
            })
            .unwrap();
        let bosses_only = family == "accessory_boss"
            && doc["accessories"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["id"] == id))
                .is_some_and(|row| row["equipment"] == "bosses");
        if !bosses_only {
            let solved = assembly::solve(&doc, resources)?;
            let aligned = solved["accessories"]["mounts"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["id"] == id))
                .is_some_and(|row| row["equipment_status"] == "aligned");
            if !aligned {
                return error("Configure aligned cage bosses before applying the preset.");
            }
        }
    }
    if matches!(family, "wheel" | "tire") {
        // Manual wheel edits clear stale measurements. The validated preset
        // owns the replacement tire measurements and restores them here.
        doc["wheels"][slot.split_once('_').unwrap().1]
            .as_object_mut()
            .unwrap()
            .extend(component);
    }
    if doc.get("component_presets").is_none() {
        doc["component_presets"] = json!({});
    }
    if family == "fork" || family == "suspension_fork" {
        let other = if family == "fork" {
            "suspension_fork"
        } else {
            "fork"
        };
        doc["component_presets"]
            .as_object_mut()
            .unwrap()
            .remove(other);
    }
    for other in overlap {
        doc["component_presets"]
            .as_object_mut()
            .unwrap()
            .remove(*other);
    }
    if family == "bottle" || family == "bottle_cage" {
        let (prefix, other) = if family == "bottle_cage" {
            ("accessory_cage:", "accessory_mount:")
        } else {
            ("accessory_mount:", "accessory_cage:")
        };
        let id = slot.strip_prefix(prefix).unwrap();
        let old = format!("{other}{id}");
        if doc["component_presets"]
            .as_object_mut()
            .unwrap()
            .remove(&old)
            .is_some()
        {
            warnings.push("The previous bottle or cage preset binding will be replaced.");
        }
    }
    doc["component_presets"][slot] = preset.clone();
    doc = assembly::normalize(&doc)?;
    let spec = models::frame_spec(&assembly::effective_geometry(&doc)?)?;
    crate::geometry::solve(&spec, resources)?;
    if slot == "fork" || slot == "suspension_fork" || slot == "wheel_front" || slot == "hub_front" {
        if doc["front_end"].is_null() {
            warnings.push("Front hub fit is not evaluated without a fork.");
        } else if doc["front_end"]["fork_axle_diameter_mm"].is_null() {
            warnings.push("Front hub fit checks OLD only; fork axle diameter is unknown.");
        }
    }
    if slot == "wheel_rear" {
        warnings
            .push("Rear hub fit checks OLD only; dropout and axle standards are not evaluated.");
    }
    if slot == "hub_rear" {
        warnings.push("Rear dropout axle hole is checked only when declared; axle standards and endcaps are not certified.");
    }
    if family == "hub" {
        warnings.push("Generic hub envelope only; axle interface, endcaps and compatibility are not certified.");
    }
    if family == "rim" {
        warnings.push("Generic rim envelope only; tire and hub compatibility are not certified.");
    }
    if family == "tire" {
        warnings.push(
            "Nominal tire envelope only; installed fit and clearance require separate checks.",
        );
    }
    if family == "suspension_fork" {
        warnings.push("Generic suspension fork envelope only; mounting, damping and compatibility are not verified.");
    }
    if family == "front_derailleur" {
        warnings.push("Generic front derailleur cage envelope only; shifting, mounting and compatibility are not verified.");
        if doc["drivetrain"]["front_derailleur"]["show_cage"] == false {
            warnings.push("The front derailleur cage remains hidden in this project.");
        } else if doc["drivetrain"]["chainrings"]
            .as_array()
            .is_some_and(|rings| rings.len() < 2)
        {
            warnings.push("The front derailleur cage requires multiple chainrings to appear.");
        }
    }
    if family == "rear_derailleur" {
        warnings.push("Generic rear derailleur envelope only; shifting, mounting and compatibility are not verified.");
    }
    if family == "disc_caliper" {
        warnings.push(
            "Generic caliper envelope only; shape, mounting and compatibility are not verified.",
        );
    }
    if matches!(family, "disc_brake" | "disc_rotor") {
        warnings.push("Generic rotor envelope only; rotor mounting, caliper and frame compatibility are not verified.");
    }
    if family == "rim_brake_pad" {
        warnings.push(
            "Generic rim brake pad envelopes only; mounting and compatibility are not verified.",
        );
    }
    if family == "cable_stop" {
        warnings.push(
            "Generic cable housing stop envelope; mounting and compatibility are not verified.",
        );
    }
    if family == "cable_port" {
        warnings.push("Generic cable port envelope; mounting and compatibility are not verified.");
    }
    if family == "cable_guide" {
        warnings.push(
            "Generic cable guide envelope only; mounting and compatibility are not verified.",
        );
    }
    if family == "accessory_boss" {
        warnings.push("Generic boss envelope with nominal 5 mm bore; thread, mounting and compatibility are not verified.");
    }
    if family == "bottle_cage" {
        warnings.push("Generic cage based on nominal bottle dimensions; shape, mounting and compatibility are not verified.");
    }
    if family == "bottle" {
        warnings.push("Generic bottle envelope only; mounting and compatibility are not verified.");
    }
    if family == "seat_sleeve" {
        warnings.push(
            "Generic seat sleeve only; assembly, manufacturing and compatibility are not verified.",
        );
    }
    if family == "stay_bridge" {
        warnings.push("Generic stay bridge section only; mounting, manufacturing and compatibility are not verified.");
    }
    if family == "rear_dropout" {
        warnings.push("Generic paired dropout plate envelopes only; axle interface, mounting and compatibility are not verified.");
    }
    if family == "frame_bag" {
        warnings
            .push("Generic frame bag envelope only; mounting and compatibility are not verified.");
    }
    if family == "frame_pump" {
        warnings.push("Generic pump envelope only; mounting and compatibility are not verified.");
    }
    if family == "fender" {
        warnings.push("Generic fender shell only; mounting and compatibility are not verified.");
    }
    if family == "rack_load" {
        warnings.push("Generic rack load envelope only; restraint, capacity and compatibility are not verified.");
    }
    if family == "pannier" {
        warnings.push("Generic pannier envelope only; mounting, load capacity and compatibility are not verified.");
    }
    if family == "rear_rack" {
        warnings.push("Generic rack envelope only; mounting, load capacity and compatibility are not verified.");
    }
    if family == "chainring_set" {
        warnings.push("Generic chainring study dimensions; mounting, bolt pattern and compatibility are not verified.");
    }
    if family == "crank_arms" {
        warnings.push("Generic crank envelope only; spindle interface, mounting and compatibility are not verified.");
    }
    if family == "crankset" || family == "cassette" {
        warnings.push("Chain pitch is shared by chainrings and cassette; chain compatibility is not verified.");
    }
    let mut changes = vec![];
    diff(&original, &doc, "", &mut changes);
    Ok(json!({"document":doc,"changes":changes,"warnings":warnings}))
}
