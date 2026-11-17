//! Portable preset collection, conflict checks and compare-before-write storage.
use crate::{core::Engine, i18n::I18n};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    sync::OnceLock,
};
pub fn collection(presets: &[Value]) -> Value {
    json!({"library_version":1,"presets":presets})
}
pub fn key(preset: &Value) -> String {
    format!("{}:{}", preset["id"].as_str().unwrap_or(""), preset["revision"])
}
pub fn validate(engine: &Engine, presets: &[Value]) -> Result<(), String> {
    engine.run("component.validate_library", json!({"library":collection(presets)})).map(|_| ())
}
pub fn merge(builtins: &[Value], personal: &[Value], additions: &[Value], tr: &I18n) -> Result<Vec<Value>, String> {
    let mut known: BTreeMap<_, _> = builtins.iter().chain(personal).map(|p| (key(p), p.clone())).collect();
    let mut next = personal.to_vec();
    for preset in additions {
        let id = key(preset);
        if let Some(old) = known.get(&id) {
            if old != preset {
                return Err(tr.f(
                    "library.conflict",
                    &[("id", preset["id"].as_str().unwrap_or("")), ("revision", &preset["revision"].to_string())],
                ));
            }
        } else {
            known.insert(id, preset.clone());
            next.push(preset.clone());
        }
    }
    Ok(next)
}
pub fn short_code(name: &str) -> String {
    static MAP: OnceLock<BTreeMap<u32, String>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        serde_json::from_str::<Vec<(u32, String)>>(include_str!("slug_data.json")).unwrap().into_iter().collect()
    });
    let normalized = name
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_ascii_lowercase().to_string()
            } else {
                map.get(&(c as u32)).cloned().unwrap_or("-".into())
            }
        })
        .collect::<String>();
    let mut slug = String::new();
    let mut separator = false;
    for c in normalized.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if separator && !slug.is_empty() {
                slug.push('-');
            }
            slug.push(c);
            separator = false;
        } else {
            separator = true;
        }
    }
    slug.truncate(slug.len().min(64));
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "parte".into()
    } else {
        slug.into()
    }
}
pub struct Storage {
    pub path: Option<PathBuf>,
    pub original: Option<Vec<u8>>,
    pub readable: bool,
}
impl Storage {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self { path, original: None, readable: true }
    }
    pub fn read(&mut self, engine: &Engine, builtins: &[Value], tr: &I18n) -> Result<Vec<Value>, String> {
        let result = (|| {
            let path = self.path.as_ref().ok_or("Missing configuration folder")?;
            self.original = read_optional(path).map_err(|e| e.to_string())?;
            let Some(bytes) = &self.original else {
                return Ok(vec![]);
            };
            let library: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
            let valid = engine.run("component.validate_library", json!({"library":library}))?;
            let next = merge(builtins, &[], valid["library"]["presets"].as_array().ok_or("Missing presets")?, tr)?;
            validate(engine, &[builtins, next.as_slice()].concat())?;
            Ok(next)
        })();
        if result.is_err() {
            self.readable = false;
        }
        result
    }
    /// The OS lock serializes cooperating processes. Bytes are compared under
    /// that lock, and corrupt or externally modified originals are never replaced.
    pub fn write(&mut self, next: &[Value]) -> bool {
        let outcome = (|| -> Result<(), String> {
            if !self.readable {
                return Err("Unreadable original".into());
            }
            let path = self.path.as_ref().ok_or("Missing configuration folder")?;
            fs::create_dir_all(path.parent().ok_or("Missing parent")?).map_err(|e| e.to_string())?;
            let lock = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(path.with_extension("lock"))
                .map_err(|e| e.to_string())?;
            lock.lock().map_err(|e| e.to_string())?;
            if read_optional(path).map_err(|e| e.to_string())? != self.original {
                return Err("Library changed".into());
            }
            let bytes = serde_json::to_vec(&collection(next)).map_err(|e| e.to_string())?;
            let temp = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&temp, &bytes).map_err(|e| e.to_string())?;
            fs::rename(&temp, path).map_err(|e| e.to_string())?;
            self.original = Some(bytes);
            Ok(())
        })();
        outcome.is_ok()
    }
}
fn read_optional(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn slots(catalog: &Value, family: &str, document: &Value, tr: &I18n) -> Vec<(String, String)> {
    let dynamic = match family {
        "cable_guide" => Some(("guides", "guide", "cable_guide:", "library.cableGuide")),
        "cable_port" => Some(("guides", "port", "cable_port:", "library.cablePort")),
        "cable_stop" => Some(("guides", "stop", "cable_stop:", "library.cableStop")),
        "bottle" => Some(("accessories", "bottle", "accessory_mount:", "library.bottle")),
        "bottle_cage" => Some(("accessories", "cage", "accessory_cage:", "library.bottleCage")),
        "accessory_boss" => Some(("accessories", "", "accessory_boss:", "library.accessoryBoss")),
        _ => None,
    };
    if let Some((field, kind, prefix, label)) = dynamic {
        let rows = if field == "guides" { &document["cables"][field] } else { &document[field] };
        let mut slots: Vec<_> = rows
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| kind.is_empty() || row[if field == "guides" { "kind" } else { "equipment" }] == kind)
            .map(|row| {
                let id = row["id"].as_str().unwrap_or("");
                (format!("{prefix}{id}"), format!("{id} · {}", row["tube"].as_str().unwrap_or("").replace('_', " ")))
            })
            .collect();
        slots.insert(
            0,
            (String::new(), tr.t(&format!("{label}.{}", if slots.is_empty() { "noTarget" } else { "choose" }))),
        );
        return slots;
    }
    let definition = catalog["families"].as_array().into_iter().flatten().find(|row| row["family"] == family);
    let mut slots = definition
        .into_iter()
        .flat_map(|row| row["slots"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .map(|slot| (slot.into(), slot_name(slot, tr)))
        .collect::<Vec<_>>();
    if definition.is_some_and(|row| row["study_slot"].is_string()) {
        slots.push((String::new(), tr.t("library.battery.studyTarget")));
    }
    slots
}
pub fn slot_name(slot: &str, tr: &I18n) -> String {
    if let Some((_, id)) = slot.split_once(':') {
        return id.into();
    }
    if slot == "seat_sleeve" {
        return tr.t("library.slot.seatSleeveUpper");
    }
    let key = format!("library.family.{slot}");
    if I18n::has(&key) {
        tr.t(&key)
    } else {
        slot.into()
    }
}
pub fn field_name(field: &str, tr: &I18n) -> String {
    let key = format!("library.field.{field}");
    if I18n::has(&key) {
        tr.t(&key)
    } else {
        field.trim_end_matches("_mm").trim_end_matches("_deg").trim_end_matches("_rpm").replace('_', " ")
    }
}
pub fn describe(path: &str, tr: &I18n) -> String {
    let names: Vec<_> =
        path.split('/').filter(|s| !s.is_empty()).map(|s| s.replace("~1", "/").replace("~0", "~")).collect();
    for (i, name) in names.iter().enumerate().skip(1) {
        if let Ok(index) = name.parse::<usize>() {
            if ["chainrings", "chainring_shapes", "cassette"].contains(&names[i - 1].as_str()) {
                return format!(
                    "{} · {}",
                    tr.f(
                        if names[i - 1] == "cassette" { "library.sprocket" } else { "library.chainring" },
                        &[("index", &(index + 1).to_string())]
                    ),
                    field_name(names.last().unwrap(), tr)
                );
            }
        }
    }
    names
        .iter()
        .filter(|s| s.as_str() != "parameters")
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|s| field_name(s, tr))
        .collect::<Vec<_>>()
        .join(" · ")
}
pub fn show_value(value: &Value, path: &str, tr: &I18n) -> String {
    match value {
        Value::Null => "—".into(),
        Value::Bool(v) => tr.t(if *v { "library.yes" } else { "library.no" }),
        Value::Number(n) => {
            let mut text = format!("{:.3}", n.as_f64().unwrap_or_default());
            text = text.trim_end_matches('0').trim_end_matches('.').into();
            if tr.language() != "en" {
                text = text.replace('.', ",");
            }
            let geometry = path.starts_with("/frame/geometry/");
            let unit = if path.ends_with("_deg") || (geometry && path.ends_with("_angle")) {
                "°"
            } else if path.ends_with("_rpm") {
                " rpm"
            } else if path.ends_with("_mm")
                || geometry
                || ["fork_length", "fork_offset", "lower_headset_stack", "bb_width", "bb_od", "bb_bore"]
                    .iter()
                    .any(|s| path.ends_with(&format!("/{s}")))
            {
                " mm"
            } else {
                ""
            };
            text + unit
        }
        Value::Array(rows) => {
            if rows.iter().all(|r| !r.is_object() || r["teeth"].is_number()) {
                rows.iter()
                    .map(|r| {
                        if r.is_object() {
                            tr.f("library.teeth", &[("count", &r["teeth"].to_string())])
                        } else {
                            show_value(r, path, tr)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                plural("library.items", rows.len(), tr)
            }
        }
        Value::Object(_) => {
            if let Some(name) = value["name"].as_str().filter(|_| value["revision"].is_number()) {
                tr.f("library.itemRevision", &[("name", name), ("revision", &value["revision"].to_string())])
            } else {
                tr.t("library.present")
            }
        }
        Value::String(s) => {
            let prefix = if path.ends_with("/tire_basis") {
                "library.basis"
            } else if path.ends_with("/handlebar_kind") || path.ends_with("/post_kind") {
                "library.kind"
            } else {
                ""
            };
            let key = format!("{prefix}.{s}");
            if !prefix.is_empty() && I18n::has(&key) {
                tr.t(&key)
            } else {
                s.clone()
            }
        }
    }
}
pub fn plural(key: &str, count: usize, tr: &I18n) -> String {
    let suffix = if count == 1 { "one" } else { "other" };
    let qualified = format!("{key}.{suffix}");
    tr.f(if I18n::has(&qualified) { &qualified } else { key }, &[("count", &count.to_string())])
}
pub fn parameters(value: &Value, path: &str) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, v)| parameters(v, &format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))))
            .collect(),
        Value::Array(rows) => {
            rows.iter().enumerate().flat_map(|(i, v)| parameters(v, &format!("{path}/{i}"))).collect()
        }
        _ => vec![(path.into(), value.clone())],
    }
}
