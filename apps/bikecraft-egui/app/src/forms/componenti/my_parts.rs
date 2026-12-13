//! My parts (#311, study §§1–2.6): the user's own straight tubes and forks.
//!
//! The library lives in the app's store under [`KEY`]: `localStorage` Online,
//! one file natively. It holds ready parts and drafts (at most one of each per
//! id), the date of the last export and the changes made since. Projects keep
//! their own pinned copies (`parts_used`), so a part deleted here still opens
//! in every project that uses it.
//!
//! The editor keeps its working copy in the panel's selectors (`mine.edit`):
//! every choice and action first folds the typed text into it ([`fold`]), so
//! rebuilding the form never loses a reading.
//!
//! Online this module is the second WebAssembly module (`deferred.rs`): only
//! that door calls in, and nothing outside it holds this module's types.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::super::{Behaviour, Ctx, Field, Form, Kind, Outcome};
use super::{catalog_rows, snapshot_name, string, table};
use crate::app::BikeCraftApp;
use bikecraft_core::parts::{self, Profile};
use serde_json::{json, Value};

pub const KEY: &str = "bikecraft:parts:v1";
/// What My parts may take of the browser's storage (study §1.1).
pub const CAP: usize = 1_000_000;
/// Unexported changes before the backup reminder.
const REMIND: u64 = 10;
/// The citation of an edited value whose source is not chosen yet.
const NEEDED: &str = "source-needed";

const TUBE_TEXT: &[&str] = &["maker", "family", "label", "end_a", "material"];
const FORK_TEXT: &[&str] = &["brand", "name", "model"];
/// Fork values under More dimensions.
const FORK_MORE: &[&str] = &["hub_spacing", "axle_diameter", "crown_race_seat", "uncut_steerer"];
/// The nominal steerer sizes: chosen explicitly, they store the nominal mm.
const NOMINAL: &[(&str, &str)] = &[("25.4", "1 in"), ("28.6", "1 1/8 in"), ("31.8", "1 1/4 in"), ("38.1", "1 1/2 in")];

fn t(app: &BikeCraftApp, key: &str) -> String {
    app.lang().t(key).to_string()
}

/// Whether a text exists (in English at least): optional hints are left out
/// rather than shown as "?".
fn known(lang: crate::i18n::Lang, key: &str) -> bool {
    lang.has(key) || crate::i18n::Lang::En.has(key)
}

fn num(v: f64) -> String {
    crate::forms::format(crate::settings::Units::Millimetres, crate::forms::Unit::Plain, v)
}

fn today() -> String {
    crate::app::date(crate::app::unix_now())
}

// ----- the library ------------------------------------------------------------------------

/// The saved library: parts (ready and drafts), the last export and the
/// changes made since.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub parts: Vec<Value>,
    pub last_export: Option<String>,
    pub changes: u64,
}

impl Library {
    fn parse(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v["format"] != "bikecraft.my-parts" || v["version"] != 1 {
            return None;
        }
        Some(Self {
            parts: v["parts"].as_array()?.clone(),
            last_export: v["last_export"].as_str().map(str::to_owned),
            changes: v["changes"].as_u64().unwrap_or(0),
        })
    }

    pub fn text(&self) -> String {
        json!({"format":"bikecraft.my-parts","version":1,"parts":self.parts,"last_export":self.last_export,"changes":self.changes})
            .to_string()
    }

    pub fn find(&self, id: &str, status: &str) -> Option<&Value> {
        self.parts.iter().find(|p| id_of(p) == id && p["status"] == status)
    }

    /// Store `part`, replacing the entry of its id and status.
    fn put(&mut self, part: Value) {
        let id = id_of(&part).to_owned();
        let status = part["status"].clone();
        self.parts.retain(|p| id_of(p) != id || p["status"] != status);
        self.parts.push(part);
        self.changes += 1;
    }

    fn remove(&mut self, id: &str, status: &str) {
        self.parts.retain(|p| id_of(p) != id || p["status"] != status);
        self.changes += 1;
    }

    fn ids(&self) -> BTreeSet<String> {
        self.parts.iter().filter_map(parts::part_id).map(str::to_owned).collect()
    }

    /// Ready tubes, for the tube picker.
    pub fn ready_tubes(&self) -> impl Iterator<Item = &Value> {
        self.parts.iter().filter(|p| p["status"] == "ready" && p["type"] == "tube")
    }
}

/// A part's id; an imported part may have none, and is still found by "".
fn id_of(part: &Value) -> &str {
    parts::part_id(part).unwrap_or_default()
}

thread_local! {
    /// The library last read or written and its size in the store, under the
    /// store's stamp then. Panels ask for it every frame; it is read again only
    /// when the stamp changes (another tab or program wrote it), or every time
    /// from a store that has none. Changes never start from it: see [`fresh`].
    static CACHE: RefCell<Option<(String, Rc<Library>, usize)>> = const { RefCell::new(None) };
}

/// The library in the store now and the bytes it takes there. An unreadable
/// one is an error, never an empty library that a save would then overwrite.
fn read(app: &BikeCraftApp) -> Result<(Library, usize), String> {
    match app.store.get(KEY) {
        Ok(None) => Ok((Library::default(), 0)),
        Ok(Some(text)) => Library::parse(&text).map(|l| (l, text.len())).ok_or_else(|| t(app, "mine.unreadable")),
        Err(_) => Err(t(app, "mine.unavailable")),
    }
}

/// The saved library and its size, for showing.
fn load_sized(app: &BikeCraftApp) -> Result<(Rc<Library>, usize), String> {
    let stamp = app.store.stamp(KEY);
    let kept = CACHE.with_borrow(|c| c.as_ref().filter(|(s, ..)| Some(s) == stamp.as_ref()).map(|(_, l, n)| (l.clone(), *n)));
    if let Some(kept) = kept {
        return Ok(kept);
    }
    let (library, size) = read(app)?;
    let library = Rc::new(library);
    CACHE.set(stamp.map(|s| (s, library.clone(), size)));
    Ok((library, size))
}

/// The saved library, for showing.
pub fn load(app: &BikeCraftApp) -> Result<Rc<Library>, String> {
    load_sized(app).map(|(library, _)| library)
}

/// What holds other writers off until a change is written ([`Store::hold`]).
type Held = Option<Box<dyn std::any::Any>>;

/// The library as stored now, for a change: read past the cache, held where
/// the store can until the guard drops after [`write`].
/// shortcut: `localStorage` has no lock; another tab can only write between
/// this read and the write if it runs in another process at that instant.
fn fresh(app: &BikeCraftApp) -> Result<(Held, Library), String> {
    let held = app.store.hold(KEY);
    Ok((held, read(app)?.0))
}

/// Save the library, within [`CAP`]. On failure the store keeps the previous
/// library and the caller keeps its form.
fn write(app: &mut BikeCraftApp, library: &Library) -> Result<(), String> {
    let text = library.text();
    if text.len() > CAP {
        return Err(t(app, "mine.full"));
    }
    app.store.set(KEY, &text).map_err(|_| t(app, "mine.notSaved"))?;
    CACHE.set(app.store.stamp(KEY).map(|s| (s, Rc::new(library.clone()), text.len())));
    // An older copy must not come back over this write.
    for key in ["mine.undo", "mine.undo_after", "mine.undo_label"] {
        set_sel(app, key, None);
    }
    Ok(())
}

/// A short fingerprint of a text: what Undo and the editor compare the stored
/// library and draft against.
fn hash(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Offer Undo of a change from `before` to `after`, as written.
fn offer_undo(app: &mut BikeCraftApp, before: &Library, after: &Library, label: String) {
    set_sel(app, "mine.undo", Some(before.text()));
    set_sel(app, "mine.undo_after", Some(hash(&after.text())));
    set_sel(app, "mine.undo_label", Some(label));
}

/// A ready part of the library by its `user:` reference, for the pickers and
/// inspectors.
#[inline(never)]
pub fn ready(app: &BikeCraftApp, id: &str) -> Option<Value> {
    load(app).ok()?.find(id, "ready").cloned()
}

// ----- names and new parts -----------------------------------------------------------------

/// The name people read: maker and series of a tube, brand and name of a fork.
pub fn name(part: &Value) -> String {
    let r = &part["record"];
    let words: Vec<&str> = if part["type"] == "tube" {
        ["maker", "family", "label"].iter().filter_map(|k| r[*k].as_str()).collect()
    } else {
        ["brand", "name", "model"].iter().filter_map(|k| r[*k].as_str()).collect()
    };
    let words: Vec<&str> = words.into_iter().filter(|w| !w.trim().is_empty()).collect();
    if words.is_empty() {
        parts::part_id(part).unwrap_or("—").to_owned()
    } else {
        words.join(" ")
    }
}

/// The tube picker's My tubes: the library's ready tubes as `(mine:<id>, label)`.
#[inline(never)]
pub fn my_tubes(c: &Ctx) -> Vec<(String, String)> {
    let Ok(library) = load(c.app) else { return Vec::new() };
    library
        .ready_tubes()
        .filter_map(|p| {
            let id = parts::part_id(p)?;
            let rev = p["revision"].to_string();
            Some((format!("mine:{id}"), format!("{} · {} · {}", name(p), tube_summary(p), c.lang.f("parts.rev", &[("revision", &rev)]))))
        })
        .collect()
}

/// The tube line of the pickers: OD × walls and stock length.
pub fn tube_summary(part: &Value) -> String {
    let r = &part["record"];
    let walls: Vec<String> = r["thickness"].as_array().into_iter().flatten().map(|w| w.as_f64().map_or("?".into(), num)).collect();
    let mut walls = walls;
    walls.dedup();
    format!("Ø{} × {} · {} mm", r["od"].as_f64().map_or("?".into(), num), walls.join("/"), r["length"].as_f64().map_or("?".into(), num))
}

fn slug(words: &str) -> String {
    let mut s: String = words.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    let s = s.trim_matches('-');
    s.chars().take(70).collect::<String>().trim_end_matches('-').to_owned()
}

/// A new id: the name's slug and a four-character suffix that neither the
/// library nor the catalog uses (study §1.4), within the 75 bytes of an id.
fn new_id(app: &BikeCraftApp, part: &Value, used: &BTreeSet<String>) -> String {
    let r = &part["record"];
    let words = if part["type"] == "tube" {
        let walls: Vec<String> = r["thickness"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(num).collect();
        format!("{} {} {} {}", string(r, "maker"), string(r, "family"), r["od"].as_f64().map_or(String::new(), num), walls.join(" "))
    } else {
        format!("{} {}", string(r, "brand"), string(r, "name"))
    };
    let base = match slug(&words) {
        s if s.is_empty() => {
            if part["type"] == "tube" {
                "tube".into()
            } else {
                "fork".into()
            }
        }
        s => s,
    };
    let catalog: BTreeSet<&str> = app
        .engine
        .tubes()
        .iter()
        .map(|t| t.code.as_str())
        .chain(crate::engine::catalog_records().components.iter().filter_map(|c| c["id"].as_str()))
        .collect();
    let mut seed = crate::app::unix_now_ms() ^ (used.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    loop {
        let suffix: String = (0..4)
            .map(|_| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                b"abcdefghijkmnpqrstuvwxyz23456789"[(seed >> 59) as usize] as char
            })
            .collect();
        let id = format!("{base}-{suffix}");
        if !used.contains(&id) && !catalog.contains(id.as_str()) {
            return id;
        }
    }
}

fn blank(kind: &str) -> Value {
    let record = if kind == "tube" {
        // Butted until the user says the wall is one: a single reading is never
        // copied to the other end and the centre unasked.
        json!({"transition_model":"linear_assumption","thickness":[null,null,null],"lengths":[null,null,null,null,null]})
    } else {
        json!({"kind":"fork","geometry_status":"published_dimensions_only","geometry_quality":"dimensioned","dimensions_mm":{}})
    };
    json!({"format":parts::PART_FORMAT,"format_version":1,"type":if kind == "tube" {"tube"} else {"component"},
        "status":"draft","revision":1,"updated_on":today(),"licence":"private","record":record,"sources":[]})
}

fn add_source(part: &mut Value, kind: &str, title: String) -> String {
    let list = part["sources"].as_array().map_or(0, Vec::len);
    let prefix = match kind {
        "measurement" => "m",
        "design" => "design",
        _ => "doc",
    };
    let id = (list + 1..)
        .map(|n| format!("{prefix}-{n}"))
        .find(|id| !part["sources"].as_array().into_iter().flatten().any(|s| s["id"] == *id))
        .unwrap();
    let mut source = json!({"id":id,"kind":kind,"title":title,"reviewed_on":today()});
    if kind == "measurement" {
        source["official"] = json!(false);
        source["measurement"] = json!({"instrument":"","method":""});
    }
    if !part["sources"].is_array() {
        part["sources"] = json!([]);
    }
    part["sources"].as_array_mut().unwrap().push(source);
    id
}

/// The catalog record of a copy as the start of a part: the same facts and
/// their citations, a new id and `derived_from` (study §1.4, rule 3).
fn copy_of(app: &BikeCraftApp, kind: &str, choice: &str) -> Option<Value> {
    let catalog = crate::engine::catalog_records();
    // Catalog sources are documents; the copy keeps them as they are.
    let source = |id: &str| {
        let mut s = catalog.sources.iter().find(|s| s["id"] == id)?.clone();
        if s["kind"].is_null() {
            s["kind"] = json!("document");
        }
        Some(s)
    };
    let mut part = blank(kind);
    if kind == "tube" {
        let tube = parts::stock(None, choice, app.engine.resources()).ok()?;
        let mut record = serde_json::to_value(tube.as_ref()).ok()?;
        let digest = parts::digest(&json!({"record":record,"sources":[]}));
        let supplier = app.engine.tubes().iter().find(|t| t.code == choice).map(|t| t.supplier.clone()).unwrap_or_default();
        record["code"] = json!("");
        record["maker"] = json!(supplier);
        part["record"] = record;
        part["sources"] = json!([source(&tube.source_id)?]);
        part["derived_from"] = json!({"catalog_id":choice,"catalog_digest":digest});
    } else {
        let row = catalog.components.iter().find(|c| c["id"] == choice)?;
        let digest = parts::digest(&json!({"record":row,"sources":[]}));
        let mut record = row.clone();
        record["id"] = json!("");
        part["record"] = record;
        let ids: Vec<&str> = row["source_ids"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        part["sources"] = Value::Array(ids.iter().filter_map(|id| source(id)).collect());
        part["derived_from"] = json!({"catalog_id":choice,"catalog_digest":digest});
    }
    Some(part)
}

/// The fork the project mounts as the start of a part: its values are the
/// user's design (study §2.1), cited to one design source.
fn from_project(app: &BikeCraftApp) -> Value {
    let mut part = blank("fork");
    let source = add_source(&mut part, "design", t(app, "mine.src.project"));
    let doc = &app.doc().document;
    let geometry = crate::engine::geometry(doc);
    let front = &doc["front_end"];
    for (path, value) in [
        ("axle_to_crown", &geometry["fork_length"]),
        ("offset", &geometry["fork_offset"]),
        ("steerer_upper", &front["steerer_diameter_mm"]),
        ("hub_spacing", &front["fork_hub_old_mm"]),
        ("axle_diameter", &front["fork_axle_diameter_mm"]),
    ] {
        if let Some(v) = value.as_f64() {
            part["record"]["dimensions_mm"][path] = json!(v);
            part["record"]["field_sources"][format!("dimensions_mm.{path}")] = json!([source]);
        }
    }
    part
}

// ----- the working copy ----------------------------------------------------------------------

fn edit_state(sel: &BTreeMap<String, String>) -> Option<Value> {
    serde_json::from_str(sel.get("mine.edit")?).ok()
}

fn set_sel(app: &mut BikeCraftApp, key: &str, value: Option<String>) {
    if let Some(p) = app.panel_mut() {
        match value {
            Some(v) => p.sel.insert(key.into(), v),
            None => p.sel.remove(key),
        };
    }
}

/// Open the editor on `part`. `base` is the ready revision it starts from; a
/// draft also keeps the fingerprint of the stored copy, so a save never
/// replaces a draft that another window changed meanwhile.
fn open_editor(app: &mut BikeCraftApp, part: Value, base: Option<u64>, orig: Option<Value>) {
    // A copy's sources are its maker's: a new value names its own.
    let copy = orig.is_some() || part["derived_from"].is_object();
    let source = part["sources"][0]["id"].as_str().filter(|_| !copy).map(str::to_owned);
    let draft = (part["status"] == "draft").then(|| hash(&part.to_string()));
    let edit = json!({"part":part,"base":base,"draft":draft,"orig":orig,"dirty":false});
    set_sel(app, "mine.edit", Some(edit.to_string()));
    set_sel(app, "mine.source", source);
    // The choices of the previous part do not carry over; the slot does, when
    // it takes this kind of part (see [`slot_for`]).
    for key in ["mine.preview", "mine.failed", "mine.import", "mine.profile", "mine.trim", "mine.reverse"] {
        set_sel(app, key, None);
    }
}

/// The value at a dotted path of a record (`dimensions_mm.offset`, `thickness.1`).
fn at<'a>(record: &'a Value, path: &str) -> &'a Value {
    match path.split_once('.') {
        Some((group, name)) => match name.parse::<usize>() {
            Ok(i) => &record[group][i],
            Err(_) => &record[group][name],
        },
        None => &record[path],
    }
}

fn put(record: &mut Value, path: &str, value: Value) {
    match path.split_once('.') {
        Some((group, name)) => match name.parse::<usize>() {
            Ok(i) => {
                let len = if group == "thickness" { 3 } else { 5 };
                if !record[group].as_array().is_some_and(|a| a.len() == len) {
                    record[group] = Value::Array(vec![Value::Null; len]);
                }
                record[group][i] = value;
            }
            Err(_) if value.is_null() => {
                if let Some(map) = record.get_mut(group).and_then(Value::as_object_mut) {
                    map.remove(name);
                }
            }
            Err(_) => record[group][name] = value,
        },
        None if value.is_null() => {
            if let Some(map) = record.as_object_mut() {
                map.remove(path);
            }
        }
        None => record[path] = value,
    }
}

/// Set or clear `map[key]`, dropping the map when it empties.
fn keyed(owner: &mut Value, map: &str, key: &str, value: Option<Value>) {
    match value {
        Some(v) => owner[map][key] = v,
        // `get_mut`: indexing would add the map as null.
        None => {
            if let Some(m) = owner.get_mut(map).and_then(Value::as_object_mut) {
                m.remove(key);
                if m.is_empty() {
                    owner.as_object_mut().unwrap().remove(map);
                }
            }
        }
    }
}

/// No butts or tapers: every zone but the centre is 0 mm.
fn zero_zones(part: &Value) -> bool {
    let l = &part["record"]["lengths"];
    [0, 1, 3, 4].iter().all(|&i| l[i].as_f64() == Some(0.))
}

fn plain(part: &Value) -> bool {
    let walls = part["record"]["thickness"].as_array().map_or(&[][..], Vec::as_slice);
    part["type"] == "tube" && zero_zones(part) && walls.windows(2).all(|w| w[0] == w[1])
}

/// Fold the typed text of the editor into its working copy.
pub fn fold(app: &mut BikeCraftApp) {
    let Some(p) = app.panel().filter(|p| p.cmd == "from_catalog") else { return };
    let Some(mut edit) = edit_state(&p.sel) else { return };
    let source = p.sel.get("mine.source").cloned().unwrap_or_default();
    let draft = p.draft.clone();
    let Some(form) = app.form() else { return };
    if form.fields.len() != draft.len() {
        return;
    }
    let mut changed = false;
    let mut trim = None;
    for (f, text) in form.fields.iter().zip(&draft) {
        let text = text.trim();
        if text == f.value.trim() {
            continue;
        }
        if let Some(path) = f.key.strip_prefix("rec.") {
            record_text(&mut edit, path, text, &source);
        } else if let Some(key) = f.key.strip_prefix("src.") {
            source_text(&mut edit["part"], &source, key, text);
        } else if f.key == "env.private_notes" {
            match text {
                "" => edit["part"].as_object_mut().map(|m| m.remove("private_notes")),
                _ => edit["part"].as_object_mut().map(|m| m.insert("private_notes".into(), json!(text))),
            };
        } else {
            // The trim is an option of the preview, not part of the part.
            if f.key == "mine.trim" {
                trim = Some(text.to_owned());
            }
            continue;
        }
        changed = true;
    }
    if let Some(trim) = trim {
        set_sel(app, "mine.trim", Some(trim));
    }
    if changed {
        edit["dirty"] = json!(true);
        set_sel(app, "mine.edit", Some(edit.to_string()));
    }
}

/// One typed record value: numbers keep their printed text and their
/// citation; an edited copied value takes the chosen source, or Source
/// needed, and Revert restores the copy's citation.
fn record_text(edit: &mut Value, path: &str, text: &str, source: &str) {
    let orig = edit["orig"].clone();
    let part = &mut edit["part"];
    let record = &mut part["record"];
    if TUBE_TEXT.contains(&path) || FORK_TEXT.contains(&path) {
        put(record, path, if text.is_empty() { Value::Null } else { json!(text) });
        return;
    }
    let parsed = if text.is_empty() {
        Ok(None)
    } else if path == "mass_g" {
        text.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(Some).ok_or(())
    } else {
        parts::parse_length(text).map(|v| Some((v * 1e6).round() / 1e6)).map_err(drop)
    };
    // The stored field: the plain wall is the three walls.
    let field = if path == "wall" { "thickness" } else { path };
    let value = match parsed {
        Ok(v) => {
            keyed(part, "draft_input", path, None);
            v
        }
        Err(()) => {
            part["draft_input"][path] = json!(text);
            None
        }
    };
    let record = &mut part["record"];
    let json_value = value.map_or(Value::Null, |v| json!(v));
    if path == "wall" {
        record["thickness"] = json!([json_value, json_value, json_value]);
    } else {
        put(record, path, json_value.clone());
    }
    // A plain tube's centre is its whole length.
    if path == "length" && zero_zones(part) && (plain(part) || part["record"]["lengths"][2].is_null()) {
        part["record"]["lengths"] = json!([0, 0, json_value, 0, 0]);
    }
    // A unit or a fraction is kept as typed (`1 1/8 in`); a decimal comma is not.
    let printed = value.filter(|_| text.replace(',', ".").parse::<f64>().is_err()).map(|_| json!(text));
    keyed(&mut part["record"], "printed", field, printed);
    let citation = match value {
        None => None,
        Some(v) if at(&orig, field).as_f64() == Some(v) || field == "thickness" && orig["thickness"][0].as_f64() == Some(v) => {
            orig["field_sources"].get(field).cloned()
        }
        Some(_) => Some(json!([if source.is_empty() { NEEDED } else { source }])),
    };
    keyed(&mut part["record"], "field_sources", field, citation);
}

fn source_text(part: &mut Value, source: &str, key: &str, text: &str) {
    let Some(s) = part["sources"].as_array_mut().into_iter().flatten().find(|s| s["id"] == source) else { return };
    let value = if text.is_empty() {
        None
    } else if matches!(key, "resolution_mm" | "uncertainty_mm") {
        Some(text.replace(',', ".").parse::<f64>().map_or(json!(text), |v| json!(v)))
    } else {
        Some(json!(text))
    };
    if matches!(key, "instrument" | "method" | "resolution_mm" | "uncertainty_mm" | "datum") {
        keyed(s, "measurement", key, value);
        if !s["measurement"].is_object() {
            s["measurement"] = json!({});
        }
    } else {
        match value {
            Some(v) => s[key] = v,
            None => {
                s.as_object_mut().unwrap().remove(key);
            }
        }
    }
}

/// The part as saved: ids, the main source and the source list follow the
/// citations; the draft buffer stays only while values are unfinished.
fn finished(part: &Value) -> Value {
    let mut part = part.clone();
    let cited: BTreeSet<String> = part["record"]["field_sources"]
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, ids)| ids.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned))
        .collect();
    if part["type"] == "tube" {
        if part["record"]["source_id"].as_str().is_none_or(str::is_empty) {
            if let Some(first) = part["sources"][0]["id"].as_str().map(str::to_owned) {
                part["record"]["source_id"] = json!(first);
            }
        }
    } else {
        let listed: Vec<String> =
            part["sources"].as_array().into_iter().flatten().filter_map(|s| s["id"].as_str()).map(str::to_owned).collect();
        part["record"]["source_ids"] = json!(listed.iter().filter(|id| cited.contains(*id)).collect::<Vec<_>>());
    }
    part
}

// ----- the form ----------------------------------------------------------------------------

fn button(c: &Ctx, form: &mut Form, key: &str, label: &str) {
    form.push(Field::new(key, c.t(label), Kind::Button, ""));
}

fn instant(field: Field) -> Field {
    field.behaviour(Behaviour::Instant)
}

/// The My parts view of the Parts window.
#[inline(never)]
pub fn build(c: &Ctx, form: &mut Form) {
    let (library, size) = match load_sized(c.app) {
        Ok(loaded) => loaded,
        Err(e) => {
            // Nothing is written over a library that cannot be read.
            form.notes.push(e);
            return;
        }
    };
    // A store that forgets on reload (a named account on a self-hosted
    // server): say so, so the backup is not a surprise.
    if !c.app.store.persistent(KEY) {
        form.notes.push(c.t("mine.sessionOnly"));
    }
    if let Some(edit) = edit_state(c.sel) {
        editor(c, form, &edit, &library);
    } else {
        list(c, form, &library, size);
    }
}

fn status_text(c: &Ctx, part: &Value) -> String {
    let rev = part["revision"].to_string();
    if part["status"] == "ready" {
        c.lang.f("mine.readyRev", &[("revision", &rev)])
    } else {
        c.t("mine.draft")
    }
}

fn kind_text(c: &Ctx, part: &Value) -> String {
    c.t(if part["type"] == "tube" { "mine.kind.tube" } else { "mine.kind.fork" })
}

fn list(c: &Ctx, form: &mut Form, library: &Library, used: usize) {
    // Where the parts live, and the backup that keeps them (study §2.6).
    form.notes.push(c.t(if cfg!(target_family = "wasm") { "mine.whereOnline" } else { "mine.whereNative" }));
    form.info(
        "mine.used",
        &c.t("mine.used"),
        c.lang.f("mine.usedValue", &[("kb", &(used / 1000).to_string()), ("cap", &(CAP / 1000).to_string())]),
    );
    form.info("mine.lastExport", &c.t("mine.lastExport"), library.last_export.clone().unwrap_or_else(|| c.t("mine.never")));
    if library.changes >= REMIND && c.sel("mine.later", "") != "1" {
        form.notes.push(c.lang.f("mine.remind", &[("count", &library.changes.to_string())]));
        form.push(Field::new("mine.backup_now", c.t("mine.backup"), Kind::Button, "").hint(c.t("mine.backupHint")));
        button(c, form, "mine.later", "mine.later");
    }
    if c.sel.contains_key("mine.import") {
        import_preview(c, form);
        return;
    }
    let filter = c.sel("mine.filter", "all");
    let options = [("all", "mine.all"), ("tube", "mine.kind.tube"), ("fork", "mine.kind.fork")];
    form.push(
        Field::new("mine.filter", c.t("mine.show"), Kind::Chips(options.iter().map(|(v, k)| ((*v).into(), c.t(k))).collect()), &filter)
            .behaviour(Behaviour::Selector),
    );
    let shown: Vec<&Value> = library.parts.iter().filter(|p| filter == "all" || (filter == "tube") == (p["type"] == "tube")).collect();
    let rows = shown.iter().map(|p| vec![name(p), kind_text(c, p), status_text(c, p), string(p, "updated_on").into()]).collect();
    table(c, form, "mine.parts", "mine.title", &["mine.name", "mine.kind", "mine.status", "mine.updated"], rows);
    if shown.is_empty() {
        form.notes.push(c.t("mine.empty"));
    } else {
        let mut options = vec![(String::new(), c.t("catalogPreset.choose"))];
        options.extend(shown.iter().map(|p| {
            let id = parts::part_id(p).unwrap_or_default();
            (format!("{id}|{}", string(p, "status")), format!("{} · {}", name(p), status_text(c, p)))
        }));
        let pick = c.sel("mine.pick", "");
        let pick = if options.iter().any(|(k, _)| *k == pick) { pick } else { String::new() };
        form.push(Field::new("mine.pick", c.t("mine.part"), Kind::Choice(options), &pick).behaviour(Behaviour::Selector));
        if !pick.is_empty() {
            button(c, form, "mine.open", "mine.edit");
            if pick.ends_with("|ready") {
                button(c, form, "mine.use", "mine.reviewUse");
            }
            button(c, form, "mine.card", "mine.card");
            form.push(Field::new("mine.delete", c.t("mine.delete"), Kind::Button, "").hint(c.t("mine.deleteHint")));
        }
    }
    if let Some(undo) = c.sel.get("mine.undo_label") {
        form.push(Field::new("mine.undo", c.lang.f("mine.undo", &[("what", undo)]), Kind::Button, ""));
    }
    form.heading(&c.t("mine.new"));
    let kind = c.sel("mine.new_kind", "tube");
    let kinds = vec![("tube".into(), c.t("mine.kind.tube")), ("fork".into(), c.t("mine.kind.fork"))];
    form.push(Field::new("mine.new_kind", c.t("mine.kind"), Kind::Choice(kinds), &kind).behaviour(Behaviour::Selector));
    let routes = [
        ("blank", "mine.route.blank"),
        ("measured", "mine.route.measured"),
        ("copy", "mine.route.copy"),
        ("mounted", "mine.route.mounted"),
    ];
    let route = c.sel("mine.route", "measured");
    form.push(
        Field::new("mine.route", c.t("mine.route"), Kind::Choice(routes.iter().map(|(v, k)| ((*v).into(), c.t(k))).collect()), &route)
            .behaviour(Behaviour::Selector),
    );
    if route == "copy" || route == "mounted" && kind == "tube" {
        let options: Vec<(String, String)> = if kind == "tube" {
            c.app.engine.tubes().iter().map(|t| (t.code.clone(), format!("{} · {} · Ø{}", t.code, t.family, num(t.od)))).collect()
        } else {
            catalog_rows(c.app).iter().filter(|r| r["family"] == "fork").map(|r| (string(r, "id").into(), snapshot_name(r))).collect()
        };
        let current = if route == "mounted" { c.sel("mine.member", "top_tube") } else { c.sel("mine.copy", "") };
        if route == "mounted" {
            let members = vec![
                ("top_tube".into(), crate::workspace::part_label(c.lang, "top_tube")),
                ("down_tube".into(), crate::workspace::part_label(c.lang, "down_tube")),
            ];
            form.push(Field::new("mine.member", c.t("mine.member"), Kind::Choice(members), &current).behaviour(Behaviour::Selector));
        } else {
            form.push(Field::new("mine.copy", c.t("mine.copyOf"), Kind::Choice(options), &current).behaviour(Behaviour::Selector));
        }
    }
    button(c, form, "mine.start", "mine.start");
    button(c, form, "mine.blank_card", "mine.blankCard");
    // Each file says what it holds, beside its button (study §2.6).
    form.heading(&c.t("mine.transfer"));
    form.push(Field::new("mine.backup", c.t("mine.backup"), Kind::Button, "").hint(c.t("mine.backupHint")));
    form.push(Field::new("mine.share", c.t("mine.share"), Kind::Button, "").hint(c.t("mine.shareHint")));
    button(c, form, "mine.import", "mine.import");
}

/// The import preview: what each part of the file does to the library.
fn import_preview(c: &Ctx, form: &mut Form) {
    let Ok(preview) = serde_json::from_str::<Value>(&c.sel("mine.import", "")) else { return };
    form.heading(&c.lang.f("mine.importFrom", &[("file", string(&preview, "file"))]));
    let rows = preview["rows"].as_array().map_or(&[][..], Vec::as_slice);
    let mut valid = 0;
    let mut lines = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let state = string(row, "state");
        if state != "invalid" {
            valid += 1;
        }
        lines.push(vec![string(row, "name").into(), c.t(&format!("mine.import.{state}")), string(row, "detail").into()]);
        if state == "conflict" {
            let options = ["keep_mine", "use_imported", "keep_both"].iter().map(|v| ((*v).into(), c.t(&format!("mine.{v}")))).collect();
            let chosen = c.sel(&format!("mine.conflict.{i}"), "keep_mine");
            form.push(
                instant(Field::new(format!("mine.conflict.{i}"), string(row, "name"), Kind::Choice(options), chosen))
                    .hint(c.lang.f("mine.revisions", &[("mine", &row["mine_rev"].to_string()), ("theirs", &row["their_rev"].to_string())])),
            );
        }
    }
    table(c, form, "mine.importRows", "mine.import", &["mine.name", "mine.status", "mine.detail"], lines);
    form.push(
        Field::new("mine.import_apply", c.lang.f("mine.importN", &[("count", &valid.to_string())]), Kind::Button, "").enabled(valid > 0),
    );
    button(c, form, "mine.import_cancel", "cancel");
}

/// The text a value was written as, unless a conversion replaced the value.
fn printed<'a>(record: &'a Value, field: &str) -> Option<&'a str> {
    record["printed"][field].as_str().filter(|_| !record["derived"][field].is_object())
}

/// A field's shown text: unfinished input, the printed text, or the number.
fn shown(part: &Value, path: &str) -> String {
    let record = &part["record"];
    if let Some(raw) = part["draft_input"][path].as_str() {
        return raw.into();
    }
    let field = if path == "wall" { "thickness" } else { path };
    if let Some(printed) = printed(record, field) {
        return printed.into();
    }
    let value = if path == "wall" { &record["thickness"][0] } else { at(record, path) };
    value.as_f64().map(num).or_else(|| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn editor(c: &Ctx, form: &mut Form, edit: &Value, library: &Library) {
    let part = &edit["part"];
    let tube = part["type"] == "tube";
    let id = parts::part_id(part).filter(|id| !id.is_empty());
    let title = match (id, &edit["base"]) {
        (Some(_), Value::Number(rev)) => c.lang.f("mine.editing", &[("name", &name(part)), ("revision", &rev.to_string())]),
        _ => c.t(if tube { "mine.newTube" } else { "mine.newFork" }),
    };
    form.heading(&title);
    // A refused write can be tried again; a conflict cannot, but the work
    // still leaves as a file.
    match c.sel("mine.failed", "").as_str() {
        "" => {}
        "conflict" => {
            form.notes.push(c.t("mine.changedElsewhere"));
            button(c, form, "mine.download_draft", "mine.downloadDraft");
        }
        _ => {
            form.notes.push(c.t("mine.notSaved"));
            button(c, form, "mine.download_draft", "mine.downloadDraft");
            button(c, form, "mine.retry", "mine.retry");
        }
    }
    // Validation of the part as it would be used, without the draft status.
    let mut checked = finished(part);
    checked["status"] = json!("ready");
    let report = parts::validate(&checked, Profile::Local);
    let plain_profile = tube && plain(part) || c.sel("mine.profile", "") == "plain";
    sources_block(c, form, part);
    let source_index = part["sources"].as_array().and_then(|l| l.iter().position(|s| s["id"].as_str() == Some(&c.sel("mine.source", ""))));
    if tube {
        tube_fields(c, form, part, plain_profile);
    } else {
        fork_fields(c, form, part);
    }
    form.push(
        Field::new("env.private_notes", c.t("mine.privateNotes"), Kind::Text, string(part, "private_notes")).hint(c.t("mine.privateHint")),
    );
    // Problems beside their fields; the rest in the summary (study §2.3, 5).
    let mut problems = 0;
    let mut first = None;
    let mut loose = Vec::new();
    for issue in &report.errors {
        let message = issue_text(c, issue);
        let key = field_of(&issue.path, plain_profile, source_index);
        match key.as_deref().and_then(|k| form.fields.iter().position(|f| f.key == k)) {
            Some(i) => {
                if form.fields[i].error.is_none() {
                    form.fields[i].error = Some(message);
                    problems += 1;
                    first = first.or(Some(i));
                }
            }
            None => {
                problems += 1;
                loose.push(message);
            }
        }
    }
    for f in &mut form.fields {
        if let Some(raw) = f.key.strip_prefix("rec.").and_then(|path| part["draft_input"][path].as_str()) {
            f.error = Some(c.lang.f("mine.cannotRead", &[("text", raw)]));
        }
    }
    let summary = if problems == 0 { c.t("mine.noProblems") } else { c.lang.f("mine.problems", &[("count", &problems.to_string())]) };
    form.info("mine.summary", &c.t("mine.check"), summary);
    form.notes.extend(loose);
    for warning in report.warnings.iter().filter(|w| w.code != "uncertainty_missing" || !tube) {
        form.notes.push(issue_text(c, warning));
    }
    if first.is_some() {
        button(c, form, "mine.first", "mine.firstProblem");
    }
    button(c, form, "mine.save", "mine.saveDraft");
    button(c, form, "mine.ready", "mine.markReady");
    review_block(c, form, edit, library);
    button(c, form, "mine.card", "mine.card");
    button(c, form, "mine.close", "mine.back");
    if edit["dirty"] == true {
        button(c, form, "mine.discard", "mine.discard");
    }
}

fn sources_block(c: &Ctx, form: &mut Form, part: &Value) {
    form.heading(&c.t("mine.sources"));
    let current = c.sel("mine.source", "");
    let mut options = vec![(String::new(), c.t("mine.noSource"))];
    for s in part["sources"].as_array().into_iter().flatten() {
        let kind = c.t(&format!("mine.src.kind.{}", s["kind"].as_str().unwrap_or("document")));
        options.push((string(s, "id").into(), format!("{} · {kind}", string(s, "title"))));
    }
    for kind in ["document", "measurement", "design"] {
        options.push((format!("+{kind}"), c.t(&format!("mine.src.add.{kind}"))));
    }
    form.push(instant(Field::new("mine.source", c.t("mine.source"), Kind::Choice(options), &current)).hint(c.t("mine.sourceHint")));
    let Some(s) = part["sources"].as_array().into_iter().flatten().find(|s| s["id"] == current.as_str()) else { return };
    let text = |key: &str, label: &str, value: &Value| {
        Field::new(
            format!("src.{key}"),
            c.t(label),
            Kind::Text,
            value.as_f64().map(num).or(value.as_str().map(str::to_owned)).unwrap_or_default(),
        )
    };
    form.push(text("title", "mine.src.title", &s["title"]));
    match s["kind"].as_str() {
        Some("measurement") => {
            let m = &s["measurement"];
            form.push(text("instrument", "mine.src.instrument", &m["instrument"]));
            form.push(text("method", "mine.src.method", &m["method"]));
            form.push(text("resolution_mm", "mine.src.resolution", &m["resolution_mm"]));
            form.push(text("uncertainty_mm", "mine.src.uncertainty", &m["uncertainty_mm"]).hint(c.t("mine.src.uncertaintyHint")));
        }
        Some("design") => {}
        _ => {
            form.push(text("url", "mine.src.url", &s["url"]));
            form.push(text("page_numbering", "mine.src.page", &s["page_numbering"]));
        }
    }
}

/// A record value with its letter, datum on focus, conversion and provenance.
fn value_field(c: &Ctx, part: &Value, path: &str, letter: Option<char>) -> Field {
    let record = &part["record"];
    let label_path = path.rsplit('.').next().unwrap_or(path);
    let key = format!("mine.field.{}", if path.starts_with("thickness") || path.starts_with("lengths") { path } else { label_path });
    let mut f = Field::new(format!("rec.{path}"), c.t(&key), Kind::Text, shown(part, path));
    if let Some(l) = letter {
        f = f.letter(l);
    }
    let field = if path == "wall" { "thickness" } else { path };
    let value = if path == "wall" { &record["thickness"][0] } else { at(record, path) };
    let mut hint = Vec::new();
    if let Some(v) = value.as_f64() {
        if printed(record, field).is_some() {
            hint.push(format!("= {} mm", num(v)));
        }
        let cited = parts_cited(record, field);
        hint.push(cited.iter().map(|id| provenance(c, part, id)).collect::<Vec<_>>().join(" · "));
    } else if !TUBE_TEXT.contains(&path) && !FORK_TEXT.contains(&path) && path != "mass_g" {
        hint.push(c.t("mine.unknown"));
    }
    let datum = format!("mine.datum.{label_path}");
    if known(c.lang, &datum) {
        hint.push(c.t(&datum));
    }
    let hint: Vec<String> = hint.into_iter().filter(|h| !h.is_empty()).collect();
    if !hint.is_empty() {
        f = f.hint(hint.join(" · "));
    }
    f
}

/// The sources a value cites: its own, else (tubes) the array's, else the main source.
fn parts_cited(record: &Value, field: &str) -> Vec<String> {
    let array = field.split_once('.').map_or(field, |(a, _)| a);
    let list = record["field_sources"].get(field).or_else(|| record["field_sources"].get(array));
    match list.and_then(Value::as_array) {
        Some(ids) => ids.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => record["source_id"].as_str().map(str::to_owned).into_iter().collect(),
    }
}

/// "Measured · Digital calipers", "Document · Acme catalogue", "Source needed".
fn provenance(c: &Ctx, part: &Value, id: &str) -> String {
    if id == NEEDED {
        return c.t("mine.sourceNeeded");
    }
    let Some(s) = part["sources"].as_array().into_iter().flatten().find(|s| s["id"] == id) else { return c.t("mine.sourceNeeded") };
    let (badge, detail) = match s["kind"].as_str() {
        Some("measurement") => ("mine.badge.measured", s["measurement"]["instrument"].as_str().unwrap_or_default()),
        Some("design") => ("mine.badge.design", ""),
        _ => ("mine.badge.document", s["title"].as_str().unwrap_or_default()),
    };
    if detail.is_empty() {
        c.t(badge)
    } else {
        format!("{} · {detail}", c.t(badge))
    }
}

fn tube_fields(c: &Ctx, form: &mut Form, part: &Value, plain_profile: bool) {
    form.heading(&c.t("mine.identity"));
    for path in TUBE_TEXT {
        form.push(value_field(c, part, path, None));
    }
    form.heading(&c.t("mine.dimensions"));
    let marks = if plain_profile {
        vec![('A', [0.08, 0.32]), ('B', [0.5, 0.86]), ('C', [0.5, 0.18])]
    } else {
        vec![
            ('A', [0.04, 0.32]),
            ('B', [0.5, 0.92]),
            ('C', [0.08, 0.12]),
            ('D', [0.5, 0.12]),
            ('E', [0.92, 0.12]),
            ('F', [0.08, 0.72]),
            ('G', [0.2, 0.72]),
            ('H', [0.5, 0.72]),
            ('I', [0.8, 0.72]),
            ('J', [0.92, 0.72]),
        ]
    };
    form.push(Field::new("mine.diagram", "", Kind::Diagram { svg: tube_svg(plain_profile, true), height: 150., marks }, ""));
    let profile = if plain_profile { "plain" } else { "butted" };
    let options = vec![("plain".into(), c.t("mine.plain")), ("butted".into(), c.t("mine.butted"))];
    form.push(instant(Field::new("mine.profile", c.t("mine.profile"), Kind::Choice(options), profile)));
    form.push(value_field(c, part, "od", Some('A')));
    form.push(value_field(c, part, "length", Some('B')));
    if plain_profile {
        form.push(value_field(c, part, "wall", Some('C')));
    } else {
        for (i, l) in ['C', 'D', 'E'].into_iter().enumerate() {
            form.push(value_field(c, part, &format!("thickness.{i}"), Some(l)));
        }
        for (i, l) in ['F', 'G', 'H', 'I', 'J'].into_iter().enumerate() {
            form.push(value_field(c, part, &format!("lengths.{i}"), Some(l)));
        }
        let r = &part["record"];
        let sum: Option<f64> = (0..5).map(|i| r["lengths"][i].as_f64()).sum();
        if let (Some(sum), Some(length)) = (sum, r["length"].as_f64()) {
            if (sum - length).abs() > 1e-6 {
                form.notes.push(c.lang.f("mine.unaccounted", &[("sum", &num(sum)), ("length", &num(length)), ("gap", &num(length - sum))]));
            }
        }
    }
    form.push(value_field(c, part, "mass_g", None));
}

fn fork_fields(c: &Ctx, form: &mut Form, part: &Value) {
    form.heading(&c.t("mine.identity"));
    for path in FORK_TEXT {
        form.push(value_field(c, part, path, None));
    }
    form.heading(&c.t("mine.dimensions"));
    let marks = vec![('A', [0.42, 0.52]), ('B', [0.74, 0.8]), ('C', [0.3, 0.08])];
    form.push(Field::new("mine.diagram", "", Kind::Diagram { svg: fork_svg(true), height: 170., marks }, ""));
    let record = &part["record"];
    let axial = record["datums"]["dimensions_mm.axle_to_crown"] == "axial";
    let options = vec![("direct".into(), c.t("mine.datum.direct")), ("axial".into(), c.t("mine.datum.axial"))];
    form.push(instant(Field::new("mine.datum", c.t("mine.spanDatum"), Kind::Choice(options), if axial { "axial" } else { "direct" })));
    form.push(value_field(c, part, "dimensions_mm.axle_to_crown", Some('A')));
    form.push(value_field(c, part, "dimensions_mm.offset", Some('B')));
    // Both spans side by side (study §2.6, 4): the conversion is explicit.
    let span = record["dimensions_mm"]["axle_to_crown"].as_f64();
    let offset = record["dimensions_mm"]["offset"].as_f64();
    if let (Some(span), Some(offset)) = (span, offset.filter(|o| *o >= 0.)) {
        if axial {
            let direct = parts::fork_direct_from_axial(span, offset);
            form.info("mine.direct", &c.t("mine.directSpan"), format!("{} mm", num((direct * 100.).round() / 100.)));
            button(c, form, "mine.convert", "mine.convert");
        } else if offset < span {
            let axial = parts::fork_axial_from_direct(span, offset);
            form.info("mine.axial", &c.t("mine.axialSpan"), format!("{} mm", num((axial * 100.).round() / 100.)));
        }
    }
    form.push(value_field(c, part, "dimensions_mm.steerer_upper", Some('C')));
    let chips = NOMINAL.iter().map(|(mm, inch)| ((*mm).into(), c.lang.f("mine.nominal", &[("size", inch), ("mm", mm)]))).collect();
    form.push(Field::new("mine.nominal", "", Kind::Chips(chips), "").behaviour(Behaviour::Selector).hint(c.t("mine.nominalHint")));
    form.heading(&c.t("mine.more"));
    for path in FORK_MORE {
        form.push(value_field(c, part, &format!("dimensions_mm.{path}"), None));
    }
    form.push(value_field(c, part, "mass_g", None));
}

/// The form field of an issue path, if the form shows it.
fn field_of(path: &str, plain_profile: bool, source: Option<usize>) -> Option<String> {
    if let Some(rest) = path.strip_prefix("/record/") {
        let rest = rest.strip_prefix("field_sources/").or_else(|| rest.strip_prefix("printed/")).unwrap_or(rest);
        let dotted = rest.replace('/', ".");
        let dotted = match dotted.split('.').next() {
            Some("thickness") if plain_profile => "wall".into(),
            Some("lengths") if plain_profile => "length".into(),
            Some("lengths") if !dotted.contains('.') => "lengths.2".into(),
            Some("thickness") if !dotted.contains('.') => "thickness.1".into(),
            Some("source_id" | "source_ids") => return Some("mine.source".into()),
            _ => dotted,
        };
        return Some(format!("rec.{dotted}"));
    }
    let rest = path.strip_prefix("/sources/")?;
    let (index, tail) = rest.split_once('/').unwrap_or((rest, ""));
    (index.parse::<usize>().ok() == source).then(|| format!("src.{}", tail.rsplit('/').next().unwrap_or("title")))
}

fn issue_text(c: &Ctx, issue: &parts::Issue) -> String {
    if issue.code == "unknown_source" && issue.message.contains(NEEDED) {
        return c.t("mine.sourceNeeded");
    }
    let key = format!("mine.issue.{}", issue.code);
    if known(c.lang, &key) {
        c.t(&key)
    } else {
        issue.message.clone()
    }
}

fn review_block(c: &Ctx, form: &mut Form, edit: &Value, library: &Library) {
    let part = &edit["part"];
    let tube = part["type"] == "tube";
    form.heading(&c.t("mine.reviewUse"));
    let slots = slots_for(part);
    let slot = slot_for(part, c.sel);
    let options = slots.iter().map(|s| ((*s).into(), crate::workspace::part_label(c.lang, s))).collect();
    form.push(instant(Field::new("mine.slot", c.t("mine.slot"), Kind::Choice(options), &slot)));
    if tube {
        let geometry = c.geometry();
        let reverse = c.sel("mine.reverse", geometry[&slot]["reverse"].as_bool().unwrap_or(false).to_string().as_str());
        form.push(instant(c.check("mine.reverse", "mine.reverse", reverse == "true")).hint(c.t("mine.reverseHint")));
        let trim = c.sel("mine.trim", &geometry[&slot]["trim_start"].as_f64().map_or("0".into(), num));
        form.push(Field::new("mine.trim", c.t("mine.trim"), Kind::Text, trim).hint(c.t("mine.trimHint")));
    }
    let ready = parts::part_id(part).and_then(|id| library.find(id, "ready"));
    if ready.is_none() {
        form.notes.push(c.t("mine.readyFirst"));
    }
    button(c, form, "mine.review", "mine.review");
    let Ok(preview) = serde_json::from_str::<Value>(&c.sel("mine.preview", "")) else { return };
    if preview["fingerprint"] != fingerprint(c.app, &slot, &edit["part"], c.sel) {
        return;
    }
    for note in preview["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        form.notes.push(note.into());
    }
    let rows: Vec<Vec<String>> = preview["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| r.as_array().into_iter().flatten().map(|v| v.as_str().unwrap_or_default().to_owned()).collect())
        .collect();
    table(c, form, "mine.changes", "library.preview", &["componenti.dimension", "componenti.before", "componenti.after"], rows);
    if preview["ok"] == true {
        let label = c.lang.f("mine.applyTo", &[("slot", &crate::workspace::part_label(c.lang, &slot))]);
        form.push(Field::new("mine.apply", label, Kind::Button, ""));
    }
}

fn slots_for(part: &Value) -> &'static [&'static str] {
    if part["type"] == "tube" {
        &["top_tube", "down_tube"]
    } else {
        &["fork"]
    }
}

/// The slot the working copy goes to: the one chosen (or asked for by a
/// picker) when it takes this kind of part, else the first that does. The
/// form, the preview and Apply all use this one.
fn slot_for(part: &Value, sel: &BTreeMap<String, String>) -> String {
    let slots = slots_for(part);
    sel.get("mine.slot").filter(|s| slots.contains(&s.as_str())).cloned().unwrap_or_else(|| slots[0].into())
}

/// What a preview was made for: project revision, slot, part and options.
fn fingerprint(app: &BikeCraftApp, slot: &str, part: &Value, sel: &BTreeMap<String, String>) -> Value {
    json!([app.doc().history.revision(), slot, parts::digest(part), sel.get("mine.reverse"), sel.get("mine.trim")])
}

// ----- choices and actions ---------------------------------------------------------------------

/// An instant choice of the My parts view (`mine.*`): fold the typed text
/// first, then apply the choice to the working copy or the view.
#[inline(never)]
pub fn instant_choice(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    fold(app);
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let mut edit = edit_state(&sel);
    match (key, edit.as_mut()) {
        ("mine.source", Some(edit)) if value.starts_with('+') => {
            let kind = &value[1..];
            let id = add_source(&mut edit["part"], kind, t(app, &format!("mine.src.default.{kind}")));
            edit["dirty"] = json!(true);
            set_sel(app, "mine.edit", Some(edit.to_string()));
            set_sel(app, "mine.source", Some(id));
        }
        ("mine.profile", Some(edit)) => {
            let record = &mut edit["part"]["record"];
            if value == "plain" {
                let wall = record["thickness"][0].clone();
                record["thickness"] = json!([wall, wall, wall]);
                record["lengths"] = json!([0, 0, record["length"], 0, 0]);
            } else if plain(&edit["part"]) {
                // Butted: the centre and the zones stay unknown until read.
                let r = &mut edit["part"]["record"];
                // `put` makes the three walls first: an imported draft may have none.
                put(r, "thickness.1", Value::Null);
                r["lengths"] = json!([null, null, null, null, null]);
            }
            edit["dirty"] = json!(true);
            set_sel(app, "mine.profile", Some(value.into()));
            set_sel(app, "mine.edit", Some(edit.to_string()));
        }
        ("mine.datum", Some(edit)) => {
            let record = &mut edit["part"]["record"];
            if value == "axial" {
                record["datums"]["dimensions_mm.axle_to_crown"] = json!("axial");
            } else if let Some(d) = record["datums"].as_object_mut() {
                d.remove("dimensions_mm.axle_to_crown");
                if d.is_empty() {
                    record.as_object_mut().unwrap().remove("datums");
                }
            }
            edit["dirty"] = json!(true);
            set_sel(app, "mine.edit", Some(edit.to_string()));
        }
        ("mine.nominal", Some(edit)) => {
            // An explicit nominal size stores the nominal mm (study §2.3).
            let source = sel.get("mine.source").cloned().unwrap_or_default();
            let part = &mut edit["part"];
            let path = "dimensions_mm.steerer_upper";
            part["record"]["dimensions_mm"]["steerer_upper"] = json!(value.parse::<f64>().unwrap_or_default());
            keyed(&mut part["record"], "printed", path, None);
            keyed(part, "draft_input", path, None);
            part["record"]["field_sources"][path] = json!([if source.is_empty() { NEEDED } else { &source }]);
            edit["dirty"] = json!(true);
            set_sel(app, "mine.edit", Some(edit.to_string()));
        }
        _ => set_sel(app, key, Some(value.into())),
    }
    app.reset_draft();
    Ok(None)
}

#[inline(never)]
pub fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    fold(app);
    let result = run(app, key);
    app.reset_draft();
    result
}

fn run(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    match key {
        "mine.later" => set_sel(app, "mine.later", Some("1".into())),
        "mine.start" => start(app, &sel)?,
        "mine.open" | "mine.use" => {
            let pick = sel.get("mine.pick").cloned().unwrap_or_default();
            let (id, status) = pick.split_once('|').ok_or_else(|| t(app, "catalogPreset.chooseVariant"))?;
            // Edit resumes a draft where it stopped; Review and use takes the
            // ready revision, the one the project would get.
            open_part(app, id, if key == "mine.use" { "ready" } else { "draft" }, status)?;
            if key == "mine.use" {
                return run(app, "mine.review");
            }
        }
        "mine.delete" => {
            let pick = sel.get("mine.pick").cloned().unwrap_or_default();
            let (id, status) = pick.split_once('|').ok_or_else(|| t(app, "catalogPreset.chooseVariant"))?;
            let (_held, mut library) = fresh(app)?;
            let before = library.clone();
            let label = library.find(id, status).map(name).ok_or_else(|| t(app, "parts.gone"))?;
            library.remove(id, status);
            write(app, &library)?;
            offer_undo(app, &before, &library, label);
            set_sel(app, "mine.pick", None);
        }
        "mine.undo" => {
            let before = sel.get("mine.undo").and_then(|text| Library::parse(text)).ok_or_else(|| t(app, "parts.gone"))?;
            let (_held, now) = fresh(app)?;
            // Another tab or window wrote since: going back would wipe that too.
            if sel.get("mine.undo_after") != Some(&hash(&now.text())) {
                for key in ["mine.undo", "mine.undo_after", "mine.undo_label"] {
                    set_sel(app, key, None);
                }
                return Err(t(app, "mine.undoStale"));
            }
            write(app, &before)?;
        }
        "mine.backup" | "mine.backup_now" | "mine.share" => {
            // A share copy leaves notes and unfinished values out: only a full
            // backup counts for the reminder.
            let backup = key != "mine.share";
            let (_, library) = fresh(app)?;
            let (name, bytes) = bundle(&library, backup)?;
            if !crate::io::save_file(&name, &bytes)? || !backup {
                return Ok(None);
            }
            let (_held, mut now) = fresh(app)?;
            now.last_export = Some(today());
            now.changes = now.changes.saturating_sub(library.changes);
            write(app, &now)?;
        }
        "mine.import" => {
            let Some((file, bytes)) = app.take_panel_file() else {
                app.pick_panel_file("mine.import");
                return Ok(None);
            };
            let preview = import_rows(app, &file, &bytes)?;
            set_sel(app, "mine.import", Some(preview.to_string()));
        }
        "mine.import_cancel" => clear_import(app),
        "mine.import_apply" => {
            import_apply(app, &sel)?;
            clear_import(app);
            app.toast(t(app, "mine.imported"), false);
        }
        "mine.card" | "mine.blank_card" => {
            let part = match key {
                "mine.card" => edit_state(&sel).map(|e| e["part"].clone()).or_else(|| {
                    let (id, status) = sel.get("mine.pick")?.split_once('|')?;
                    load(app).ok()?.find(id, status).cloned()
                }),
                _ => None,
            };
            let kind =
                part.as_ref().map_or_else(|| sel.get("mine.new_kind").cloned().unwrap_or_else(|| "tube".into()), |p| kind_of(p).into());
            let (name, svg) = card(app.lang(), &kind, part.as_ref());
            crate::io::export_file(&name, svg.as_bytes())?;
        }
        // The editor.
        "mine.close" if edit_state(&sel).is_some_and(|e| e["dirty"] == true) => return Err(t(app, "mine.saveOrDiscard")),
        "mine.close" | "mine.discard" => {
            set_sel(app, "mine.edit", None);
            set_sel(app, "mine.preview", None);
            set_sel(app, "mine.failed", None);
        }
        "mine.first" => {
            if let Some(i) = app.form().and_then(|f| f.fields.iter().position(|f| f.error.is_some())) {
                if let Some(p) = app.panel_mut() {
                    p.focus = Some(i);
                }
            }
        }
        crate::form_ui::WINDOW_APPLY | "mine.save" => save(app, false)?,
        // Retry repeats what failed: Mark ready stays Mark ready.
        "mine.retry" => save(app, sel.get("mine.failed").is_some_and(|f| f == "ready"))?,
        "mine.ready" => save(app, true)?,
        "mine.download_draft" => {
            let (name, bytes) = draft_file(app).ok_or_else(|| t(app, "parts.gone"))?;
            crate::io::export_file(&name, &bytes)?;
        }
        "mine.convert" => {
            let mut edit = edit_state(&sel).ok_or_else(|| t(app, "parts.gone"))?;
            edit["part"] = parts::convert_axial_span(&edit["part"]).map_err(|e| e.message)?;
            edit["dirty"] = json!(true);
            set_sel(app, "mine.edit", Some(edit.to_string()));
        }
        "mine.review" => {
            let edit = edit_state(&app.panel().unwrap().sel).ok_or_else(|| t(app, "parts.gone"))?;
            // What the form shows is saved as the ready revision before the
            // project sees it (§2.3).
            let id = parts::part_id(&edit["part"]).unwrap_or_default();
            let saved = ready(app, id).and_then(|p| parts::digest(&p));
            if edit["dirty"] == true || saved.is_none() || saved != parts::digest(&edit["part"]) {
                save(app, true)?;
            }
            preview(app)?;
        }
        "mine.apply" => return apply(app),
        _ => {}
    }
    Ok(None)
}

/// Open the editor on the stored part `id`: its `wanted` copy, else `status`.
fn open_part(app: &mut BikeCraftApp, id: &str, wanted: &str, status: &str) -> Result<(), String> {
    let (_, library) = fresh(app)?;
    let part = library.find(id, wanted).or_else(|| library.find(id, status)).cloned().ok_or_else(|| t(app, "parts.gone"))?;
    let base = library.find(id, "ready").map(|p| p["revision"].as_u64().unwrap_or(1));
    let orig = part["derived_from"]["catalog_id"].as_str().and_then(|c| copy_of(app, kind_of(&part), c)).map(|p| p["record"].clone());
    open_editor(app, part, base, orig);
    Ok(())
}

fn kind_of(part: &Value) -> &'static str {
    if part["type"] == "tube" {
        "tube"
    } else {
        "fork"
    }
}

fn clear_import(app: &mut BikeCraftApp) {
    let keys: Vec<String> =
        app.panel().map(|p| p.sel.keys().filter(|k| k.starts_with("mine.conflict.")).cloned().collect()).unwrap_or_default();
    for key in keys.iter().map(String::as_str).chain(["mine.import"]) {
        set_sel(app, key, None);
    }
}

fn start(app: &mut BikeCraftApp, sel: &BTreeMap<String, String>) -> Result<(), String> {
    let kind = sel.get("mine.new_kind").map_or("tube", String::as_str);
    let route = sel.get("mine.route").map_or("measured", String::as_str);
    let (part, orig) = match (route, kind) {
        ("copy", _) => {
            let choice = sel.get("mine.copy").filter(|c| !c.is_empty()).ok_or_else(|| t(app, "mine.chooseCopy"))?;
            let part = copy_of(app, kind, choice).ok_or_else(|| t(app, "mine.chooseCopy"))?;
            let orig = part["record"].clone();
            (part, Some(orig))
        }
        ("mounted", "fork") => (from_project(app), None),
        ("mounted", _) => {
            // The stock the member uses now: a catalog tube or a pinned part.
            let member = sel.get("mine.member").map_or("top_tube", String::as_str);
            let doc = &app.doc().document;
            let code = crate::engine::geometry(doc)[member]["code"].as_str().unwrap_or_default().to_owned();
            match parts::parts_used(doc).and_then(|m| m.get(&code)) {
                Some(pin) => {
                    let mut part = pin["part"].clone();
                    part["status"] = json!("draft");
                    part["revision"] = json!(1);
                    part["record"]["code"] = json!("");
                    let orig = part["record"].clone();
                    (part, Some(orig))
                }
                None => {
                    let part = copy_of(app, "tube", &code).ok_or_else(|| t(app, "mine.chooseCopy"))?;
                    let orig = part["record"].clone();
                    (part, Some(orig))
                }
            }
        }
        _ => {
            let mut part = blank(kind);
            if route == "measured" {
                add_source(&mut part, "measurement", t(app, "mine.src.default.measurement"));
            }
            (part, None)
        }
    };
    open_editor(app, part, None, orig);
    Ok(())
}

/// Save the working copy: as a draft, or (`ready`) checked and as the next
/// ready revision. The previous ready revision stays until a new one passes.
fn save(app: &mut BikeCraftApp, ready: bool) -> Result<(), String> {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let mut edit = edit_state(&sel).ok_or_else(|| t(app, "parts.gone"))?;
    let (_held, mut library) = fresh(app)?;
    let mut part = finished(&edit["part"]);
    if id_of(&part).is_empty() {
        let id = new_id(app, &part, &library.ids());
        let key = if part["type"] == "tube" { "code" } else { "id" };
        part["record"][key] = json!(id);
    }
    let id = id_of(&part).to_owned();
    // The id stays with the working copy, saved or not.
    let id_key = if part["type"] == "tube" { "code" } else { "id" };
    edit["part"]["record"][id_key] = json!(id);
    let saved_ready = library.find(&id, "ready").map(|p| p["revision"].as_u64().unwrap_or(1));
    // A draft stored now that is not the one this copy started from or saved
    // last: another window wrote it, unfinished text and notes included.
    let other_draft = library.find(&id, "draft").is_some_and(|d| Some(hash(&d.to_string()).as_str()) != edit["draft"].as_str());
    // Another tab may have saved a revision or the draft since this one
    // opened (§1.1): nothing is replaced, and the work can still be downloaded.
    if saved_ready != edit["base"].as_u64() || !ready && other_draft {
        set_sel(app, "mine.edit", Some(edit.to_string()));
        set_sel(app, "mine.failed", Some("conflict".into()));
        return Err(t(app, "mine.changedElsewhere"));
    }
    part["updated_on"] = json!(today());
    part["revision"] = json!(saved_ready.unwrap_or(0) + 1);
    if ready {
        part["status"] = json!("ready");
        // Unread text is a value still to fix, never dropped.
        let unread = part.get("draft_input").and_then(Value::as_object).map_or(0, |m| m.len());
        let report = parts::validate(&part, Profile::Local);
        if unread > 0 || !report.valid {
            set_sel(app, "mine.edit", Some(edit.to_string()));
            return Err(app.lang().f("mine.problems", &[("count", &(report.errors.len() + unread).to_string())]));
        }
        // Only the draft this copy came from becomes the revision; another
        // window's draft stays.
        if !other_draft {
            library.remove(&id, "draft");
        }
    } else {
        part["status"] = json!("draft");
        let report = parts::validate(&part, Profile::Draft);
        if let Some(first) = report.errors.first() {
            return Err(first.message.clone());
        }
    }
    library.put(part.clone());
    edit["part"] = part.clone();
    match write(app, &library) {
        Ok(()) => {
            edit["dirty"] = json!(false);
            if ready {
                edit["base"] = part["revision"].clone();
                edit["part"]["status"] = json!("draft");
                if !other_draft {
                    edit["draft"] = Value::Null;
                }
            } else {
                edit["draft"] = json!(hash(&part.to_string()));
            }
            set_sel(app, "mine.failed", None);
            set_sel(app, "mine.edit", Some(edit.to_string()));
            app.toast(t(app, if ready { "mine.savedReady" } else { "mine.savedDraft" }), false);
            Ok(())
        }
        Err(e) => {
            // The form keeps the work; Download draft saves it as a file and
            // Retry repeats this save.
            edit["part"]["record"] = part["record"].clone();
            set_sel(app, "mine.edit", Some(edit.to_string()));
            set_sel(app, "mine.failed", Some(if ready { "ready" } else { "draft" }.into()));
            Err(e)
        }
    }
}

/// The working copy as a `.bcpart.json` draft file, for a failed save.
pub fn draft_file(app: &BikeCraftApp) -> Option<(String, Vec<u8>)> {
    let edit = edit_state(&app.panel()?.sel)?;
    let mut part = finished(&edit["part"]);
    // Unchecked work: a failed Mark ready is still a draft.
    part["status"] = json!("draft");
    let id = parts::part_id(&part).filter(|id| !id.is_empty()).unwrap_or(kind_of(&part)).to_owned();
    Some((format!("{id}.draft.bcpart.json"), serde_json::to_vec_pretty(&part).ok()?))
}

/// My parts as a `.bcparts.json` bundle. Without `private`, a share copy:
/// no private notes or unfinished input (study §1.1, §2.6).
pub fn export(app: &BikeCraftApp, private: bool) -> Result<(String, Vec<u8>), String> {
    bundle(&*load(app)?, private)
}

fn bundle(library: &Library, private: bool) -> Result<(String, Vec<u8>), String> {
    let parts: Vec<Value> = library.parts.iter().map(|p| if private { p.clone() } else { parts::portable(p) }).collect();
    let bundle = json!({"format":parts::BUNDLE_FORMAT,"format_version":1,"purpose":if private {"backup"} else {"share"},"parts":parts});
    let name = if private { "my-parts-backup.bcparts.json" } else { "my-parts.bcparts.json" };
    Ok((name.into(), serde_json::to_vec_pretty(&bundle).map_err(|e| e.to_string())?))
}

/// What importing a file would do, part by part (study §1.4, rule 7).
fn import_rows(app: &BikeCraftApp, file: &str, bytes: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| t(app, "mine.notParts"))?;
    if value["format_version"].as_u64().is_some_and(|v| v > parts::FORMAT_VERSION) {
        return Err(t(app, "mine.newer"));
    }
    let incoming: Vec<Value> = match value["format"].as_str() {
        Some(parts::BUNDLE_FORMAT) => value["parts"].as_array().cloned().ok_or_else(|| t(app, "mine.notParts"))?,
        Some(parts::PART_FORMAT) => vec![value],
        _ => return Err(t(app, "mine.notParts")),
    };
    let (_, library) = fresh(app)?;
    Ok(json!({"file":file,"rows":classify(app, incoming, &library)}))
}

/// Each part of a file against the library: new, the same, a conflict or
/// invalid. A row keeps the fingerprint of the stored copy it was compared
/// with, so Import sees when another window changed it since.
fn classify(app: &BikeCraftApp, incoming: Vec<Value>, library: &Library) -> Vec<Value> {
    let mut taken = library.ids();
    taken.extend(incoming.iter().map(|p| id_of(p).to_owned()));
    let mut seen = BTreeSet::new();
    incoming
        .into_iter()
        .map(|mut part| {
            // A draft without an id gets one now: the preview and the library
            // then name the same part.
            if part["status"] == "draft" && id_of(&part).is_empty() && part["record"].is_object() {
                let id = new_id(app, &part, &taken);
                let key = if part["type"] == "tube" { "code" } else { "id" };
                part["record"][key] = json!(id);
                taken.insert(id);
            }
            let profile = if part["status"] == "ready" { Profile::Local } else { Profile::Draft };
            let report = parts::validate(&part, profile);
            let id = id_of(&part).to_owned();
            let status = string(&part, "status").to_owned();
            let mut row = json!({"name":name(&part),"part":part,"detail":""});
            if !report.valid {
                row["state"] = json!("invalid");
                row["detail"] = json!(report.errors.first().map(|e| e.message.clone()).unwrap_or_default());
                return row;
            }
            // One copy of a part per file: a second would silently replace the first.
            if !seen.insert((id.clone(), status.clone())) {
                row["state"] = json!("invalid");
                row["detail"] = json!(t(app, "mine.twiceInFile"));
                return row;
            }
            let mine = library.find(&id, &status);
            row["mine"] = json!(mine.map(|m| hash(&m.to_string())));
            match mine {
                None => row["state"] = json!("new"),
                Some(mine) if parts::digest(mine) == report.digest => {
                    row["state"] = json!("same");
                    if mine["private_notes"] != row["part"]["private_notes"] && !row["part"]["private_notes"].is_null() {
                        row["detail"] = json!(t(app, "mine.notesDiffer"));
                    }
                }
                Some(mine) => {
                    row["state"] = json!("conflict");
                    row["mine_rev"] = mine["revision"].clone();
                    row["their_rev"] = row["part"]["revision"].clone();
                }
            }
            row
        })
        .collect()
}

fn import_apply(app: &mut BikeCraftApp, sel: &BTreeMap<String, String>) -> Result<(), String> {
    let mut preview: Value =
        serde_json::from_str(sel.get("mine.import").ok_or_else(|| t(app, "parts.gone"))?).map_err(|e| e.to_string())?;
    let (_held, mut library) = fresh(app)?;
    let rows = preview["rows"].as_array().cloned().unwrap_or_default();
    // A part the preview showed has changed in the library since: show the
    // file against the library as it is now, conflicts asked again.
    let moved = rows.iter().filter(|r| r["state"] != "invalid").any(|r| {
        let part = &r["part"];
        r["mine"] != json!(library.find(id_of(part), string(part, "status")).map(|m| hash(&m.to_string())))
    });
    if moved {
        preview["rows"] = json!(classify(app, rows.iter().map(|r| r["part"].clone()).collect(), &library));
        clear_import(app);
        set_sel(app, "mine.import", Some(preview.to_string()));
        return Err(t(app, "mine.importChanged"));
    }
    let before = library.clone();
    for (i, row) in rows.iter().enumerate() {
        let mut part = row["part"].clone();
        match (string(row, "state"), sel.get(&format!("mine.conflict.{i}")).map_or("keep_mine", String::as_str)) {
            ("new", _) | ("conflict", "use_imported") => library.put(part),
            ("conflict", "keep_both") => {
                // The imported revision under a new id, linked to the original.
                let original = parts::part_id(&part).unwrap_or_default().to_owned();
                let digest = parts::digest(&part);
                let key = if part["type"] == "tube" { "code" } else { "id" };
                part["record"][key] = json!(new_id(app, &part, &library.ids()));
                part["derived_from"] = json!({"catalog_id":format!("user:{original}"),"catalog_digest":digest});
                library.put(part);
            }
            _ => {}
        }
    }
    write(app, &library)?;
    offer_undo(app, &before, &library, t(app, "mine.import"));
    Ok(())
}

/// Preview the working copy's ready revision in the chosen slot: values,
/// sources, suspension removed, trim and orientation, and butting at the
/// joints (study §2.6). Nothing changes in the project.
fn preview(app: &mut BikeCraftApp) -> Result<(), String> {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let edit = edit_state(&sel).ok_or_else(|| t(app, "parts.gone"))?;
    let id = id_of(&edit["part"]).to_owned();
    let (_, library) = fresh(app)?;
    let part = library.find(&id, "ready").cloned().ok_or_else(|| t(app, "mine.readyFirst"))?;
    let tube = part["type"] == "tube";
    let slot = slot_for(&edit["part"], &sel);
    let payload = apply_payload(app, &part, &slot, &sel)?;
    let lang = app.lang();
    let mut notes = Vec::new();
    let mut rows = Vec::new();
    let doc = app.doc().document.clone();
    let mut ok = true;
    match app.engine.query("part.apply", payload) {
        Err(e) => {
            ok = false;
            let geometry = crate::engine::geometry(&doc);
            notes.push(if tube && geometry["tube_overrides"][&slot].is_object() { lang.t("mine.override").to_owned() } else { e });
        }
        Ok(result) => {
            let after = &result["document"];
            let mm = |v: &Value| v.as_f64().map_or("—".into(), |v| format!("{} mm", num(v)));
            if tube {
                let res = app.engine.resources();
                let stock = |d: &Value| {
                    let code = crate::engine::geometry(d)[&slot]["code"].as_str().unwrap_or_default().to_owned();
                    let tube = parts::stock(parts::parts_used(d), &code, res).ok();
                    (parts::label(&code).to_owned(), tube.map(|t| t.into_owned()))
                };
                let ((before_code, before), (after_code, after_tube)) = (stock(&doc), stock(after));
                rows.push(vec![lang.t("mine.stock").into(), before_code, after_code]);
                let section = |t: &Option<bikecraft_core::models::Tube>| {
                    t.as_ref().map_or("—".into(), |t| {
                        format!("Ø{} × {}/{}/{} mm", num(t.od), num(t.thickness[0]), num(t.thickness[1]), num(t.thickness[2]))
                    })
                };
                rows.push(vec![lang.t("mine.section").into(), section(&before), section(&after_tube)]);
                let length =
                    |t: &Option<bikecraft_core::models::Tube>| t.as_ref().map_or("—".into(), |t| format!("{} mm", num(t.length)));
                rows.push(vec![lang.t("mine.field.length").into(), length(&before), length(&after_tube)]);
                let g = |d: &Value, k: &str| crate::engine::geometry(d)[&slot][k].clone();
                rows.push(vec![lang.t("mine.trim").into(), mm(&g(&doc, "trim_start")), mm(&g(after, "trim_start"))]);
                let end = |d: &Value| lang.t(if g(d, "reverse") == true { "mine.endBFirst" } else { "mine.endAFirst" }).to_owned();
                rows.push(vec![lang.t("mine.orientation").into(), end(&doc), end(after)]);
                // Butting at the joints of the member, as the cut list shows it.
                if let Ok(report) = app.engine.query("frame.workshop", json!({"document":after})) {
                    let shorts = report["cutlist"]["diagnostics"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|d| d["code"] == "butt_short" && d["member"] == slot.as_str());
                    for d in shorts {
                        notes.push(crate::forms::officina::cut_diagnostic(lang, d));
                    }
                }
                let ends = parts::tube_ends(&part, g(after, "reverse") == true);
                notes.push(lang.f(
                    "mine.ends",
                    &[("start", string(&ends["start"], "end")), ("end", string(&ends["end"], "end")), ("mark", string(&ends, "end_a"))],
                ));
            } else {
                let geometry = |d: &Value, k: &str| crate::engine::geometry(d)[k].clone();
                for key in ["fork_length", "fork_offset"] {
                    rows.push(vec![lang.t(&format!("geometry.field.{key}")).into(), mm(&geometry(&doc, key)), mm(&geometry(after, key))]);
                }
                for (key, label) in [
                    ("steerer_diameter_mm", "front.steerer_diameter_mm"),
                    ("fork_hub_old_mm", "front.fork_hub_old_mm"),
                    ("fork_axle_diameter_mm", "front.axleDiameter"),
                ] {
                    let (b, a) = (&doc["front_end"][key], &after["front_end"][key]);
                    if b != a {
                        rows.push(vec![lang.t(label).into(), mm(b), mm(a)]);
                    }
                }
                let suspension = &doc["front_end"]["suspension"];
                if suspension.is_object() && !after["front_end"]["suspension"].is_object() {
                    notes.push(lang.f(
                        "mine.suspensionRemoved",
                        &[("travel", &mm(&suspension["travel_mm"])), ("compression", &mm(&suspension["compression_mm"]))],
                    ));
                }
            }
            let sources: Vec<String> = part["sources"].as_array().into_iter().flatten().map(|s| string(s, "title").to_owned()).collect();
            notes.push(lang.f("mine.citing", &[("sources", &sources.join(" · "))]));
        }
    }
    // The revision shown: Apply mounts this one or asks for a new preview.
    let shown = json!([part["revision"], parts::digest(&part)]);
    let report = json!({"fingerprint":fingerprint(app, &slot, &edit["part"], &sel),"shown":shown,"rows":rows,"notes":notes,"ok":ok});
    set_sel(app, "mine.preview", Some(report.to_string()));
    Ok(())
}

fn apply_payload(app: &BikeCraftApp, part: &Value, slot: &str, sel: &BTreeMap<String, String>) -> Result<Value, String> {
    let mut payload = json!({"document":app.doc().document,"slot":slot,"part":part,"origin":"user"});
    if part["type"] == "tube" {
        if let Some(reverse) = sel.get("mine.reverse") {
            payload["reverse"] = json!(reverse == "true");
        }
        if let Some(trim) = sel.get("mine.trim").filter(|t| !t.is_empty()) {
            let mm = parts::parse_length(trim).map_err(|_| app.lang().f("mine.cannotRead", &[("text", trim)]))?;
            payload["trim_start"] = json!(mm);
        }
    }
    Ok(payload)
}

/// Apply the previewed part: one undo step. A refusal leaves the project as
/// it was; the part stays saved in My parts.
fn apply(app: &mut BikeCraftApp) -> Outcome {
    let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
    let edit = edit_state(&sel).ok_or_else(|| t(app, "parts.gone"))?;
    let preview: Value = serde_json::from_str(sel.get("mine.preview").map_or("", String::as_str)).unwrap_or_default();
    let slot = slot_for(&edit["part"], &sel);
    if preview["fingerprint"] != fingerprint(app, &slot, &edit["part"], &sel) || preview["ok"] != true {
        return Err(t(app, "mine.reviewAgain"));
    }
    let (_, library) = fresh(app)?;
    let part = library.find(id_of(&edit["part"]), "ready").cloned().ok_or_else(|| t(app, "mine.readyFirst"))?;
    // Another window saved a newer revision after the preview: never mount
    // values nobody saw.
    if preview["shown"] != json!([part["revision"], parts::digest(&part)]) {
        set_sel(app, "mine.preview", None);
        return Err(t(app, "mine.reviewAgain"));
    }
    let payload = apply_payload(app, &part, &slot, &sel)?;
    let next = app.engine.operation("part.apply", payload).map_err(|e| app.lang().f("mine.unchanged", &[("error", &e)]))?;
    set_sel(app, "mine.preview", None);
    Ok(Some(next))
}

/// The pinned part of `slot`, as an inspector shows it: the revision the
/// project uses and, against My parts, Update and Keep for a newer revision
/// or Add for a part the library does not hold (study §2.6, 3).
/// `reference` is `user:<id>`; `pin` the `parts_used` key.
#[inline(never)]
pub fn pinned_block(c: &Ctx, form: &mut Form, slot: &str, reference: &str, revision: Option<u64>, pin: &str) {
    let Some(id) = reference.strip_prefix("user:") else { return };
    let rev = revision.unwrap_or(1);
    form.info(
        &format!("mine.pinned.{slot}"),
        &c.t("mine.inProject"),
        c.lang.f("mine.pinnedRev", &[("part", id), ("revision", &rev.to_string())]),
    );
    let Ok(library) = load(c.app) else { return };
    match library.find(id, "ready") {
        None => {
            form.notes.push(c.t("mine.notInLibrary"));
            form.push(Field::new(format!("mine.addcopy.{slot}|{rev}|{pin}"), c.t("mine.addCopy"), Kind::Button, ""));
        }
        Some(part) => {
            let newer = part["revision"].as_u64().unwrap_or(1);
            if newer > rev && c.sel(&format!("mine.keep.{slot}"), "") != newer.to_string() {
                form.notes.push(c.lang.f("mine.newerRev", &[("from", &rev.to_string()), ("to", &newer.to_string())]));
                form.push(Field::new(
                    format!("mine.update.{slot}|{id}"),
                    c.lang.f("mine.update", &[("revision", &newer.to_string())]),
                    Kind::Button,
                    "",
                ));
                form.push(Field::new(
                    format!("mine.keep.{slot}|{newer}"),
                    c.lang.f("mine.keep", &[("revision", &rev.to_string())]),
                    Kind::Button,
                    "",
                ));
            }
        }
    }
}

/// The buttons of [`pinned_block`], in any panel; `None` for other keys.
#[inline(never)]
pub fn pinned_action(app: &mut BikeCraftApp, key: &str) -> Option<Outcome> {
    let (head, arg) = key.split_once('|')?;
    let (verb, slot) = head.strip_prefix("mine.")?.split_once('.')?;
    Some(match verb {
        "update" => review_update(app, slot, arg).map(|()| {
            app.reset_draft();
            None
        }),
        "keep" => {
            set_sel(app, &format!("mine.keep.{slot}"), Some(arg.into()));
            app.reset_draft();
            Ok(None)
        }
        "addcopy" => {
            let (revision, pin) = arg.split_once('|')?;
            add_copy(app, pin, revision.parse().ok()?).map(|()| {
                app.reset_draft();
                None
            })
        }
        _ => return None,
    })
}

/// Update goes through the preview, as Review and use does: the project
/// changes on its Apply only, one undo step, with what the part takes away
/// (a suspension's travel) shown first.
fn review_update(app: &mut BikeCraftApp, slot: &str, id: &str) -> Result<(), String> {
    if super::deferred::dirty(app) {
        return Err(t(app, "mine.saveOrDiscard"));
    }
    app.open_command("from_catalog");
    // Another question is open (unapplied edits): nothing changes yet.
    let Some(p) = app.panel_mut().filter(|p| p.cmd == "from_catalog") else { return Ok(()) };
    p.sel.insert("view".into(), "mine".into());
    p.sel.insert("mine.slot".into(), slot.into());
    open_part(app, id, "ready", "ready")?;
    run(app, "mine.review").map(drop)
}

/// Add the project's copy to My parts, as the revision the project names:
/// revisions with the same values share one pinned copy.
fn add_copy(app: &mut BikeCraftApp, pin: &str, revision: u64) -> Result<(), String> {
    let entry = parts::parts_used(&app.doc().document).and_then(|m| m.get(pin)).cloned().ok_or_else(|| t(app, "parts.gone"))?;
    let mut part = entry["part"].clone();
    part["revision"] = json!(revision);
    let (_held, mut library) = fresh(app)?;
    // Another window may have added it meanwhile: that copy stays.
    if library.find(id_of(&part), "ready").is_none() {
        library.put(part);
        write(app, &library)?;
    }
    app.toast(t(app, "mine.added"), false);
    Ok(())
}

// ----- drawings ------------------------------------------------------------------------------

/// A straight tube with ends A and B, its walls and zones (not to scale).
fn tube_svg(plain_profile: bool, light: bool) -> String {
    let ink = if light { "#1f2933" } else { "#111" };
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 150' font-family='sans-serif' font-size='11' fill='none' stroke='{ink}'>\
         <rect x='20' y='35' width='360' height='40' stroke-width='1.5'/>\
         <text x='8' y='60' fill='{ink}' stroke='none' font-weight='bold'>A</text><text x='386' y='60' fill='{ink}' stroke='none' font-weight='bold'>B</text>\
         <line x1='20' y1='118' x2='380' y2='118' stroke-dasharray='3 3'/>"
    );
    if plain_profile {
        s.push_str("<rect x='20' y='35' width='360' height='6' fill='#c9d2dc'/>");
    } else {
        for (x0, x1, h) in [(20., 60., 8.), (60., 90., 6.), (90., 310., 4.), (310., 340., 6.), (340., 380., 8.)] {
            s.push_str(&format!("<rect x='{x0}' y='35' width='{}' height='{h}' fill='#c9d2dc'/>", x1 - x0));
            s.push_str(&format!("<line x1='{x0}' y1='80' x2='{x0}' y2='112' stroke-width='0.6'/>"));
        }
    }
    s.push_str("</svg>");
    s
}

/// A rigid fork from the side: A axle to crown race seat, B offset, C steerer.
fn fork_svg(light: bool) -> String {
    let ink = if light { "#1f2933" } else { "#111" };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 300 170' font-family='sans-serif' font-size='11' fill='none' stroke='{ink}'>\
         <line x1='90' y1='10' x2='120' y2='70' stroke-width='6'/>\
         <line x1='120' y1='70' x2='210' y2='150' stroke-width='3'/>\
         <circle cx='210' cy='150' r='4'/>\
         <line x1='120' y1='70' x2='210' y2='150' stroke-dasharray='4 3' stroke='#2563eb'/>\
         <line x1='60' y1='-50' x2='200' y2='230' stroke-dasharray='6 4' stroke-width='0.6'/>\
         <line x1='210' y1='150' x2='158' y2='176' stroke='#2563eb'/>\
         </svg>"
    )
}

/// The printable measurement card (study §2.6, 5): A4, not to scale, with the
/// A/B marks, units and room to write. Filled when a part is given.
pub fn card(lang: crate::i18n::Lang, kind: &str, part: Option<&Value>) -> (String, String) {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let title = lang.t(if kind == "tube" { "mine.cardTube" } else { "mine.cardFork" });
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='210mm' height='297mm' viewBox='0 0 210 297' font-family='sans-serif'>\
         <rect width='210' height='297' fill='white'/>\
         <text x='15' y='20' font-size='7' font-weight='bold'>{}</text>\
         <text x='195' y='20' font-size='5' text-anchor='end' font-weight='bold'>{}</text>\
         <text x='15' y='28' font-size='3.5'>{}</text>",
        esc(title),
        esc(lang.t("mine.notToScale")),
        esc(&part.map_or_else(|| lang.t("mine.cardBlank").to_owned(), name))
    );
    let drawing = if kind == "tube" { tube_svg(false, false) } else { fork_svg(false) };
    let inner = drawing.split_once('>').map_or("", |(_, rest)| rest).trim_end_matches("</svg>");
    svg.push_str(&format!("<g transform='translate(15 34) scale(0.45)'>{inner}</g>"));
    let rows: Vec<(char, &str)> = if kind == "tube" {
        vec![
            ('A', "od"),
            ('B', "length"),
            ('C', "thickness.0"),
            ('D', "thickness.1"),
            ('E', "thickness.2"),
            ('F', "lengths.0"),
            ('G', "lengths.1"),
            ('H', "lengths.2"),
            ('I', "lengths.3"),
            ('J', "lengths.4"),
        ]
    } else {
        vec![('A', "dimensions_mm.axle_to_crown"), ('B', "dimensions_mm.offset"), ('C', "dimensions_mm.steerer_upper")]
    };
    let mut y = 118.;
    for (head, x) in [(lang.t("mine.cardValue"), 60.), (lang.t("mine.cardUnit"), 120.), (lang.t("mine.cardSource"), 140.)] {
        svg.push_str(&format!("<text x='{x}' y='{}' font-size='3.2' font-weight='bold'>{}</text>", y - 6., esc(head)));
    }
    for (letter, path) in rows {
        let key = format!(
            "mine.field.{}",
            if path.starts_with("thickness") || path.starts_with("lengths") { path } else { path.rsplit('.').next().unwrap_or(path) }
        );
        // The unit column says mm: the number in mm, not the text as written
        // ("1 1/8 in" prints 28.575).
        let value = part.and_then(|p| at(&p["record"], path).as_f64()).map(num).unwrap_or_default();
        let source = part.map(|p| {
            parts_cited(&p["record"], path)
                .iter()
                .filter_map(|id| p["sources"].as_array()?.iter().find(|s| s["id"] == id.as_str()))
                .map(|s| string(s, "title").to_owned())
                .collect::<Vec<_>>()
                .join(", ")
        });
        svg.push_str(&format!(
            "<text x='15' y='{y}' font-size='3.6' font-weight='bold'>{letter}</text><text x='22' y='{y}' font-size='3.2'>{}</text>\
             <text x='60' y='{y}' font-size='3.6'>{}</text><line x1='58' y1='{l}' x2='115' y2='{l}' stroke='#888' stroke-width='0.2'/>\
             <text x='120' y='{y}' font-size='3.2'>mm</text><text x='140' y='{y}' font-size='2.8'>{}</text>\
             <line x1='138' y1='{l}' x2='195' y2='{l}' stroke='#888' stroke-width='0.2'/>",
            esc(lang.t(&key)),
            esc(&value),
            esc(&source.unwrap_or_default()),
            l = y + 1.5
        ));
        y += 11.;
    }
    svg.push_str(&format!(
        "<text x='15' y='{}' font-size='3'>{}</text><text x='15' y='{}' font-size='3'>{}</text></svg>",
        y + 6.,
        esc(lang.t("mine.cardInstrument")),
        y + 16.,
        esc(lang.t("mine.cardNotes"))
    ));
    let id = part.and_then(parts::part_id).filter(|id| !id.is_empty()).unwrap_or(kind);
    (format!("measurement-card-{id}.svg"), svg)
}
