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
use crate::store::Hold;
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
const FORK_MORE: &[(char, &str)] = &[
    ('D', "dimensions_mm.hub_spacing"),
    ('E', "dimensions_mm.axle_diameter"),
    ('F', "dimensions_mm.crown_race_seat"),
    ('G', "dimensions_mm.uncut_steerer"),
];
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
    crate::forms::format(crate::i18n::Lang::En, crate::settings::Units::Millimetres, crate::forms::Unit::Plain, v)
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

/// The error of a change whose lock is not granted yet: the door
/// (`deferred.rs`) keeps the button and presses it again on a later frame.
pub const WAIT: &str = "\u{1}mine.wait";

/// The library as stored now, for a change: read past the cache under the
/// store's lock (a lock file, a Web Lock), held until the guard drops after
/// [`write`]. A lock that cannot be taken stops the change: never written
/// unheld. Reads that change nothing use [`read`].
fn fresh(app: &BikeCraftApp) -> Result<(Held, Library), String> {
    let held = match app.store.hold(KEY) {
        Ok(Hold::Held(guard)) => guard,
        Ok(Hold::Wait) => return Err(WAIT.into()),
        Err(_) => return Err(t(app, "mine.unavailable")),
    };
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
            let r = &p["record"];
            let local_num = |v: f64| crate::forms::format(c.lang, crate::settings::Units::Millimetres, crate::forms::Unit::Plain, v);
            let mut walls: Vec<String> = r["thickness"].as_array().into_iter().flatten().map(|w| w.as_f64().map_or("?".into(), local_num)).collect();
            walls.dedup();
            let dims = format!("Ø{} mm · {} mm", r["od"].as_f64().map_or("?".into(), local_num), walls.join("/"));
            let length = r["length"].as_f64().filter(|v| v.is_finite() && *v > 0.0).map(|v| c.mm(Some(v))).unwrap_or_else(|| "? mm".into());
            Some((
                format!("mine:{id}"),
                format!("{} · {dims} · {length} · {}", name(p), c.lang.f("parts.rev", &[("revision", &rev)])),
            ))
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

/// Open the editor on `part`. `ready` is the stored ready revision it starts
/// from: its number (`base`) and fingerprint are kept, and so is the stored
/// draft's, so a save never replaces a copy another window changed meanwhile
/// (a save, or an import of the same revision number).
fn open_editor(app: &mut BikeCraftApp, part: Value, ready: Option<&Value>, orig: Option<Value>) {
    // A copy's sources are its maker's: a new value names its own.
    let copy = orig.is_some() || part["derived_from"].is_object();
    let source = part["sources"][0]["id"].as_str().filter(|_| !copy).map(str::to_owned);
    let draft = (part["status"] == "draft").then(|| hash(&part.to_string()));
    let base = ready.map(|p| p["revision"].as_u64().unwrap_or(1));
    let ready = ready.map(|p| hash(&p.to_string()));
    let edit = json!({"part":part,"base":base,"ready":ready,"draft":draft,"orig":orig,"dirty":false});
    set_sel(app, "mine.edit", Some(edit.to_string()));
    set_sel(app, "mine.source", source);
    // The choices of the previous part do not carry over; the slot does, when
    // it takes this kind of part (see [`slot_for`]).
    for key in ["mine.preview", "mine.failed", "mine.import", "mine.profile", "mine.trim", "mine.reverse", "mine.checked"] {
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
            // Nothing is written over a library that cannot be read; work
            // in the editor stays, to download or save once it reads again.
            form.notes.push(e);
            if edit_state(c.sel).is_none() {
                return;
            }
            (Rc::new(Library::default()), 0)
        }
    };
    // A store that forgets on restart (no folder to write to): say so, so the
    // backup is not a surprise.
    if !c.app.store.persistent(KEY) {
        form.notes.push(c.t("mine.sessionOnly"));
    }
    // My parts saves with its own buttons; the window only closes.
    form.read_only = true;
    form.bench = true;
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
    let keys: Vec<String> = shown.iter().map(|p| format!("{}|{}", id_of(p), string(p, "status"))).collect();
    let pick = c.sel("mine.pick", "");
    let picked = keys.iter().position(|k| *k == pick);
    if shown.is_empty() {
        // Where the list would be, not under the whole form.
        form.fields.last_mut().unwrap().hint = Some(c.t("mine.empty"));
    } else {
        // A row of the table picks the part, like the list under it.
        let rows = shown.iter().map(|p| vec![name(p), kind_text(c, p), status_text(c, p), string(p, "updated_on").into()]).collect();
        let columns = ["mine.name", "mine.kind", "mine.status", "mine.updated"].iter().map(|k| c.t(k)).collect();
        let value = picked.map_or(String::new(), |i| i.to_string());
        form.push(instant(Field::new("mine.row", c.t("mine.title"), Kind::Table { columns, rows }, value)));
        let mut options = vec![(String::new(), c.t("catalogPreset.choose"))];
        options.extend(keys.iter().zip(&shown).map(|(k, p)| (k.clone(), format!("{} · {}", name(p), status_text(c, p)))));
        let pick = if picked.is_some() { pick } else { String::new() };
        form.push(Field::new("mine.pick", c.t("mine.part"), Kind::Choice(options), &pick).behaviour(Behaviour::Selector));
        if let Some(part) = picked.map(|i| shown[i]) {
            button(c, form, "mine.open", "mine.edit");
            if pick.ends_with("|ready") {
                button(c, form, "mine.use", "mine.reviewUse");
            }
            button(c, form, "mine.card", "mine.card");
            // Deleting names the part and asks once more; Undo stays.
            let title = name(part);
            let named = [("name", title.as_str())];
            if c.sel("mine.confirm", "").split_once(':').is_some_and(|(_, asked)| asked == pick) {
                let sure = c.lang.f("mine.deleteSure", &named);
                form.push(Field::new("mine.delete_yes", sure, Kind::Button, "").hint(c.t("mine.deleteHint")));
                button(c, form, "mine.delete_no", "mine.deleteNo");
            } else {
                form.push(Field::new("mine.delete", c.lang.f("mine.deleteNamed", &named), Kind::Button, ""));
            }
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
            let local_num = |v: f64| crate::forms::format(c.lang, crate::settings::Units::Millimetres, crate::forms::Unit::Plain, v);
            c.app.engine.tubes().iter().map(|t| (t.code.clone(), format!("{} · {} · Ø{} mm", t.code, t.family, local_num(t.od)))).collect()
        } else {
            catalog_rows(c.app).iter().filter(|r| r["family"] == "fork").map(|r| (string(r, "id").into(), snapshot_name(r))).collect()
        };
        let current = if route == "mounted" { c.sel("mine.member", "top_tube") } else { c.sel("mine.copy", "") };
        if route == "mounted" {
            let members = vec![
                ("top_tube".into(), crate::workspace::part_label(c.lang, &c.app.tubes(), "top_tube")),
                ("down_tube".into(), crate::workspace::part_label(c.lang, &c.app.tubes(), "down_tube")),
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
    // What Import would change: new parts, and conflicts not kept as mine.
    let mut changes = 0;
    let mut lines = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let state = string(row, "state");
        lines.push(vec![string(row, "name").into(), c.t(&format!("mine.import.{state}")), string(row, "detail").into()]);
        let chosen = c.sel(&format!("mine.conflict.{i}"), "keep_mine");
        if state == "new" || state == "conflict" && chosen != "keep_mine" {
            changes += 1;
        }
        if state == "conflict" {
            let options = ["keep_mine", "use_imported", "keep_both"].iter().map(|v| ((*v).into(), c.t(&format!("mine.{v}")))).collect();
            // Both revisions and the values they disagree on, side by side.
            let mut hint =
                vec![c.lang.f("mine.revisions", &[("mine", &row["mine_rev"].to_string()), ("theirs", &row["their_rev"].to_string())])];
            let diff: Vec<String> = row["diff"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
            hint.push(if diff.is_empty() { c.t("mine.sameValues") } else { diff.join("\n") });
            form.push(
                instant(Field::new(format!("mine.conflict.{i}"), string(row, "name"), Kind::Choice(options), chosen)).hint(hint.join("\n")),
            );
        }
    }
    table(c, form, "mine.importRows", "mine.import", &["mine.name", "mine.status", "mine.detail"], lines);
    let label = match changes {
        0 => c.t("mine.nothingToImport"),
        1 => c.t("mine.importOne"),
        n => c.lang.f("mine.importN", &[("count", &n.to_string())]),
    };
    form.push(Field::new("mine.import_apply", label, Kind::Button, "").enabled(changes > 0));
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
    let notes = Field::new("env.private_notes", c.t("mine.privateNotes"), Kind::Text, string(part, "private_notes"));
    form.push(instant(notes).hint(c.t("mine.privateHint")));
    // Problems beside their fields; the rest in the summary (study §2.3, 5).
    // A value not given yet is marked once Mark ready (or Go to the first
    // problem) asks for it: a new part does not open full of errors.
    let checked = c.sel("mine.checked", "") == "1";
    let mut flagged = BTreeSet::new();
    let mut loose = Vec::new();
    let at_field = |form: &Form, path: &str| {
        let key = field_of(path, plain_profile, source_index);
        key.and_then(|k| form.fields.iter().position(|f| f.key == k))
    };
    for issue in &report.errors {
        let message = issue_text(c, part, issue);
        match at_field(form, &issue.path) {
            Some(i) if flagged.insert(i) && (checked || !form.fields[i].value.trim().is_empty()) => form.fields[i].error = Some(message),
            Some(_) => {}
            None => loose.push(message),
        }
    }
    for (i, f) in form.fields.iter_mut().enumerate() {
        if let Some(raw) = f.key.strip_prefix("rec.").and_then(|path| part["draft_input"][path].as_str()) {
            f.error = Some(c.lang.f("mine.cannotRead", &[("text", raw)]));
            flagged.insert(i);
        }
    }
    // Text the form no longer shows still stops Mark ready: say so here.
    for (path, raw) in part["draft_input"].as_object().into_iter().flatten() {
        if form.field(&format!("rec.{path}")).is_none() {
            loose.push(c.lang.f("mine.cannotRead", &[("text", raw.as_str().unwrap_or_default())]));
        }
    }
    // A warning sits on its value's line; Mark ready still works.
    for warning in report.warnings.iter().filter(|w| w.code != "uncertainty_missing" || !tube) {
        let text = issue_text(c, part, warning);
        match at_field(form, &warning.path) {
            Some(i) => form.fields[i].hint = Some(form.fields[i].hint.take().map_or(text.clone(), |h| format!("{text} · {h}"))),
            None => form.notes.push(text),
        }
    }
    let problems = flagged.len() + loose.len();
    let summary = match problems {
        0 => c.t("mine.noProblems"),
        1 => c.t("mine.oneProblem"),
        n => c.lang.f("mine.problems", &[("count", &n.to_string())]),
    };
    form.info("mine.summary", &c.t("mine.check"), summary);
    if checked && !loose.is_empty() {
        form.fields.last_mut().unwrap().error = Some(loose.join("\n"));
    }
    if problems > 0 {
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
        instant(Field::new(
            format!("src.{key}"),
            c.t(label),
            Kind::Text,
            value.as_f64().map(num).or(value.as_str().map(str::to_owned)).unwrap_or_default(),
        ))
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
    // Read when the typing is done: its conversion and check show at once.
    let mut f = instant(Field::new(format!("rec.{path}"), c.t(&key), Kind::Text, shown(part, path)));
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
    // Read axially, the span is taken along the steerer axis.
    let axial = path == "dimensions_mm.axle_to_crown" && record["datums"][path] == "axial";
    let datum = format!("mine.datum.{label_path}{}", if axial { "_axial" } else { "" });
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
    let ends = ["A", "B"].map(|end| c.lang.f("mine.end", &[("end", end)]));
    let svg = tube_svg(plain_profile, true, [&ends[0], &ends[1]]);
    form.push(Field::new("mine.diagram", "", Kind::Diagram { svg, height: 150., marks: tube_marks(plain_profile) }, ""));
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
    }
    form.push(value_field(c, part, "mass_g", None));
}

fn fork_fields(c: &Ctx, form: &mut Form, part: &Value) {
    form.heading(&c.t("mine.identity"));
    for path in FORK_TEXT {
        form.push(value_field(c, part, path, None));
    }
    form.heading(&c.t("mine.dimensions"));
    let record = &part["record"];
    let axial = record["datums"]["dimensions_mm.axle_to_crown"] == "axial";
    form.diagram = Some(if axial { "own_fork_axial" } else { "own_fork" });
    let options = vec![("direct".into(), c.t("mine.datum.direct")), ("axial".into(), c.t("mine.datum.axial"))];
    form.push(instant(Field::new("mine.datum", c.t("mine.spanDatum"), Kind::Choice(options), if axial { "axial" } else { "direct" })));
    form.push(value_field(c, part, "dimensions_mm.axle_to_crown", Some('A')));
    form.push(value_field(c, part, "dimensions_mm.offset", Some('B')));
    // Both spans side by side (study §2.6, 4): the conversion is explicit.
    form.push(value_field(c, part, "dimensions_mm.steerer_upper", Some('C')));
    let chips = NOMINAL.iter().map(|(mm, inch)| ((*mm).into(), c.lang.f("mine.nominal", &[("size", inch), ("mm", mm)]))).collect();
    form.push(Field::new("mine.nominal", "", Kind::Chips(chips), "").behaviour(Behaviour::Selector).hint(c.t("mine.nominalHint")));
    form.heading(&c.t("mine.more"));
    for &(letter, path) in FORK_MORE {
        form.push(value_field(c, part, path, Some(letter)));
    }
    let span = record["dimensions_mm"]["axle_to_crown"].as_f64();
    let offset = record["dimensions_mm"]["offset"].as_f64();
    if let (Some(span), Some(offset)) = (span, offset.filter(|o| *o >= 0.)) {
        if axial {
            let direct = parts::fork_direct_from_axial(span, offset);
            form.push(
                Field::new("mine.direct", c.t("mine.directSpan"), Kind::Info, format!("{} mm", num((direct * 100.).round() / 100.)))
                    .letter('H'),
            );
            button(c, form, "mine.convert", "mine.convert");
        } else if offset < span {
            let axial = parts::fork_axial_from_direct(span, offset);
            form.push(
                Field::new("mine.axial", c.t("mine.axialSpan"), Kind::Info, format!("{} mm", num((axial * 100.).round() / 100.)))
                    .letter('H'),
            );
        }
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
    if path == "/sources" {
        return Some("mine.source".into());
    }
    let rest = path.strip_prefix("/sources/")?;
    let (index, tail) = rest.split_once('/').unwrap_or((rest, ""));
    // The measurement as a whole (no instrument, no method) is its instrument's line.
    let tail = if tail == "measurement" { "instrument" } else { tail.rsplit('/').next().unwrap_or("title") };
    (index.parse::<usize>().ok() == source).then(|| format!("src.{tail}"))
}

fn issue_text(c: &Ctx, part: &Value, issue: &parts::Issue) -> String {
    if issue.code == "unknown_source" && issue.message.contains(NEEDED) {
        return c.t("mine.sourceNeeded");
    }
    if issue.code == "zones_sum" {
        let r = &part["record"];
        let sum: f64 = (0..5).filter_map(|i| r["lengths"][i].as_f64()).sum();
        let length = r["length"].as_f64().unwrap_or_default();
        return c.lang.f("mine.unaccounted", &[("sum", &num(sum)), ("length", &num(length)), ("gap", &num(length - sum))]);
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
    let options = slots.iter().map(|s| ((*s).into(), slot_label(c.lang, s))).collect();
    form.push(instant(Field::new("mine.slot", c.t("mine.slot"), Kind::Choice(options), &slot)));
    if tube {
        let geometry = c.geometry();
        let reverse = c.sel("mine.reverse", geometry[&slot]["reverse"].as_bool().unwrap_or(false).to_string().as_str());
        form.push(instant(c.check("mine.reverse", "mine.reverse", reverse == "true")).hint(c.t("mine.reverseHint")));
        let trim = c.sel("mine.trim", &geometry[&slot]["trim_start"].as_f64().map_or("0".into(), num));
        let ends = ["A", "B"].map(|end| c.lang.f("mine.end", &[("end", end)]));
        form.push(trim_diagram([&ends[0], &ends[1]], reverse == "true", &c.t("mine.notToScale")));
        form.push(Field::new("mine.trim", c.t("mine.trim"), Kind::Text, trim).letter('K').hint(c.t("mine.trimHint")));
    }
    let ready = parts::part_id(part).and_then(|id| library.find(id, "ready"));
    let review = Field::new("mine.review", c.t("mine.review"), Kind::Button, "");
    form.push(if ready.is_none() { review.hint(c.t("mine.readyFirst")) } else { review });
    let Ok(preview) = serde_json::from_str::<Value>(&c.sel("mine.preview", "")) else { return };
    if preview["fingerprint"] != fingerprint(c.app, &slot, &edit["part"], c.sel) {
        return;
    }
    let rows: Vec<Vec<String>> = preview["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| r.as_array().into_iter().flatten().map(|v| v.as_str().unwrap_or_default().to_owned()).collect())
        .collect();
    let columns = ["componenti.dimension", "componenti.before", "componenti.after"].iter().map(|k| c.t(k)).collect();
    // What needs care in red under the table, the rest beside it.
    let lines = |key: &str| preview[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
    let mut changes = Field::new("mine.changes", c.t("library.preview"), Kind::Table { columns, rows }, "");
    changes.error = Some(lines("warnings")).filter(|w| !w.is_empty());
    changes.hint = Some(lines("notes")).filter(|n| !n.is_empty());
    form.push(changes);
    if preview["ok"] == true {
        let label = c.lang.f("mine.applyTo", &[("slot", &slot_label(c.lang, &slot))]);
        form.push(Field::new("mine.apply", label, Kind::Button, ""));
    }
}

/// A slot as the project names it; the fork is the part itself.
fn slot_label(lang: crate::i18n::Lang, slot: &str) -> String {
    if slot == "fork" {
        lang.t("mine.kind.fork").into()
    } else {
        crate::workspace::part_label(lang, &Default::default(), slot)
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
                // The plain profile sets the other walls and the zones: text
                // typed there and not read goes with their values.
                let gone: Vec<String> =
                    edit["part"]["draft_input"].as_object().into_iter().flatten().map(|(path, _)| path.clone()).collect();
                for path in gone.iter().filter(|p| *p == "thickness.1" || *p == "thickness.2" || p.starts_with("lengths.")) {
                    keyed(&mut edit["part"], "draft_input", path, None);
                }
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
        // Typed text: the fold above took it.
        (k, _) if k.starts_with("rec.") || k.starts_with("src.") || k.starts_with("env.") => {}
        // A row of the list picks its part.
        ("mine.row", _) => {
            let library = load(app)?;
            let filter = sel.get("mine.filter").map_or("all", String::as_str);
            let mut shown = library.parts.iter().filter(|p| filter == "all" || (filter == "tube") == (p["type"] == "tube"));
            let pick = shown.nth(value.parse().unwrap_or(usize::MAX)).map(|p| format!("{}|{}", id_of(p), string(p, "status")));
            set_sel(app, "mine.pick", pick);
            set_sel(app, "mine.confirm", None);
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
            let (id, status) = pick.rsplit_once('|').ok_or_else(|| t(app, "catalogPreset.chooseVariant"))?;
            // Edit resumes a draft where it stopped; Review and use takes the
            // ready revision, the one the project would get.
            open_part(app, id, if key == "mine.use" { "ready" } else { "draft" }, status)?;
            if key == "mine.use" {
                return run(app, "mine.review");
            }
        }
        // The question keeps the fingerprint of the copy it named: "<hash>:<pick>".
        "mine.delete" => {
            let pick = sel.get("mine.pick").cloned().unwrap_or_default();
            let (id, status) = pick.rsplit_once('|').ok_or_else(|| t(app, "catalogPreset.chooseVariant"))?;
            let shown = load(app)?.find(id, status).map(|p| hash(&p.to_string())).ok_or_else(|| t(app, "parts.gone"))?;
            set_sel(app, "mine.confirm", Some(format!("{shown}:{pick}")));
        }
        "mine.delete_no" => set_sel(app, "mine.confirm", None),
        "mine.delete_yes" => {
            let pick = sel.get("mine.pick").cloned().unwrap_or_default();
            let (id, status) = pick.rsplit_once('|').ok_or_else(|| t(app, "catalogPreset.chooseVariant"))?;
            let (_held, mut library) = fresh(app)?;
            let before = library.clone();
            let part = library.find(id, status).ok_or_else(|| t(app, "parts.gone"))?;
            let now = hash(&part.to_string());
            // Another window saved this part since the question: ask again about what it holds now.
            if sel.get("mine.confirm").and_then(|c| c.split_once(':')).map(|(asked, _)| asked) != Some(now.as_str()) {
                set_sel(app, "mine.confirm", Some(format!("{now}:{pick}")));
                return Err(t(app, "mine.deleteChanged"));
            }
            let label = name(part);
            set_sel(app, "mine.confirm", None);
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
            if !backup {
                let (name, bytes) = bundle(&read(app)?.0, false)?;
                crate::io::save_file(&name, &bytes)?;
                return Ok(None);
            }
            // One lock from the read to the reminder's write: what the file
            // holds is what the reminder counts.
            let (_held, mut library) = fresh(app)?;
            let (name, bytes) = bundle(&library, true)?;
            if !crate::io::save_file(&name, &bytes)? {
                return Ok(None);
            }
            library.last_export = Some(today());
            library.changes = 0;
            write(app, &library)?;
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
                    let (id, status) = sel.get("mine.pick")?.rsplit_once('|')?;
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
        "mine.first" => show_problems(app),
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
            // The preview is at the end of the form: bring it into view.
            let at = app.form().and_then(|f| f.fields.iter().position(|f| f.key == "mine.changes"));
            if let Some(p) = app.panel_mut() {
                p.focus = at;
            }
        }
        "mine.apply" => return apply(app),
        _ => {}
    }
    Ok(None)
}

/// Mark every problem, values not given yet too, and bring the first into view.
fn show_problems(app: &mut BikeCraftApp) {
    set_sel(app, "mine.checked", Some("1".into()));
    let first = app.form().and_then(|f| f.fields.iter().position(|f| f.error.is_some()));
    if let Some(p) = app.panel_mut() {
        p.focus = first;
    }
}

/// Open the editor on the stored part `id`: its `wanted` copy, else `status`.
fn open_part(app: &mut BikeCraftApp, id: &str, wanted: &str, status: &str) -> Result<(), String> {
    let (library, _) = read(app)?;
    let part = library.find(id, wanted).or_else(|| library.find(id, status)).cloned().ok_or_else(|| t(app, "parts.gone"))?;
    let orig = part["derived_from"]["catalog_id"].as_str().and_then(|c| copy_of(app, kind_of(&part), c)).map(|p| p["record"].clone());
    open_editor(app, part, library.find(id, "ready"), orig);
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
    let (_held, mut library) = match fresh(app) {
        Ok(fresh) => fresh,
        // Unreadable or unlocked: nothing is written; the work stays, to
        // download or retry, as after a refused write.
        Err(e) if e != WAIT => {
            set_sel(app, "mine.failed", Some(if ready { "ready" } else { "draft" }.into()));
            return Err(e);
        }
        Err(e) => return Err(e),
    };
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
    let stored_ready = library.find(&id, "ready");
    let stored_draft = library.find(&id, "draft");
    // A draft stored now that is not the one this copy started from or saved
    // last: another window wrote it, unfinished text and notes included.
    let other_draft = stored_draft.is_some_and(|d| Some(hash(&d.to_string()).as_str()) != edit["draft"].as_str());
    // Another tab may have saved a revision or the draft, or imported other
    // values under the same revision, since this one opened (§1.1): nothing
    // is replaced, and the work can still be downloaded.
    if stored_ready.map(|p| hash(&p.to_string())).as_deref() != edit["ready"].as_str() || !ready && other_draft {
        set_sel(app, "mine.edit", Some(edit.to_string()));
        set_sel(app, "mine.failed", Some("conflict".into()));
        return Err(t(app, "mine.changedElsewhere"));
    }
    part["updated_on"] = json!(today());
    // One up on every save (study §1.2), past the draft's number too.
    let number = |p: Option<&Value>| p.map(|p| p["revision"].as_u64().unwrap_or(1));
    // An imported revision may already be the largest number: the work stays.
    let next = number(stored_ready).max(number(stored_draft)).unwrap_or(0).checked_add(1);
    part["revision"] = json!(next.ok_or_else(|| t(app, "mine.revisionMax"))?);
    if ready {
        part["status"] = json!("ready");
        // Unread text is a value still to fix, never dropped.
        let unread = part.get("draft_input").and_then(Value::as_object).map_or(0, |m| m.len());
        let report = parts::validate(&part, Profile::Local);
        if unread > 0 || !report.valid {
            set_sel(app, "mine.edit", Some(edit.to_string()));
            // The count is the form's summary; the problems show on their values.
            show_problems(app);
            return Err(t(app, "mine.notReady"));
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
                edit["ready"] = json!(hash(&part.to_string()));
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
pub fn bundle(library: &Library, private: bool) -> Result<(String, Vec<u8>), String> {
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
    let (library, _) = read(app)?;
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
            // A draft without an id, or with one that is not a part id ("a|b"),
            // gets one now: the preview and the library then name the same part.
            let bad_id = || parts::validate(&part, Profile::Draft).warnings.iter().any(|w| w.code == "invalid_id");
            if part["status"] == "draft" && part["record"].is_object() && (id_of(&part).is_empty() || bad_id()) {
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
                    row["diff"] = json!(differences(app.lang(), &mine["record"], &row["part"]["record"]));
                }
            }
            row
        })
        .collect()
}

/// The values two records disagree on, as "Outside diameter: 28.6 → 31.8".
/// Citations and printed text are not values: they are left out.
fn differences(lang: crate::i18n::Lang, mine: &Value, theirs: &Value) -> Vec<String> {
    fn leaves(path: String, v: &Value, out: &mut BTreeMap<String, String>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, v)| leaves(if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, v, out)),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| leaves(format!("{path}.{i}"), v, out)),
            Value::Null => {}
            Value::Number(n) => drop(out.insert(path, n.as_f64().map_or_else(|| n.to_string(), num))),
            Value::String(text) => drop(out.insert(path, text.clone())),
            Value::Bool(b) => drop(out.insert(path, b.to_string())),
        }
    }
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    leaves(String::new(), mine, &mut a);
    leaves(String::new(), theirs, &mut b);
    let skip = ["field_sources", "printed", "derived", "datums", "source_id", "source_ids"];
    let paths: BTreeSet<&String> = a.keys().chain(b.keys()).filter(|p| !skip.contains(&p.split('.').next().unwrap_or(p))).collect();
    let none = "—".to_owned();
    paths
        .into_iter()
        .filter(|p| a.get(*p) != b.get(*p))
        .map(|p| {
            let key = format!(
                "mine.field.{}",
                if p.starts_with("thickness") || p.starts_with("lengths") { p } else { p.rsplit('.').next().unwrap_or(p) }
            );
            let label = if known(lang, &key) { lang.t(&key).to_owned() } else { p.clone() };
            format!("{label}: {} → {}", a.get(p).unwrap_or(&none), b.get(p).unwrap_or(&none))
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
    let (library, _) = read(app)?;
    let part = library.find(&id, "ready").cloned().ok_or_else(|| t(app, "mine.readyFirst"))?;
    let tube = part["type"] == "tube";
    let slot = slot_for(&edit["part"], &sel);
    let payload = apply_payload(app, &part, &slot, &sel)?;
    let lang = app.lang();
    // Warnings need care before Apply; notes only inform.
    let (mut warnings, mut notes) = (Vec::new(), Vec::new());
    let mut rows = Vec::new();
    let doc = app.doc().document.clone();
    let mut ok = true;
    match app.engine.query("part.apply", payload) {
        Err(e) => {
            ok = false;
            let geometry = crate::engine::geometry(&doc);
            warnings.push(if tube && geometry["tube_overrides"][&slot].is_object() { lang.t("mine.override").to_owned() } else { e });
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
                        warnings.push(crate::forms::officina::cut_diagnostic(lang, &app.tubes(), d));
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
                    warnings.push(lang.f(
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
    let report = json!({"fingerprint":fingerprint(app, &slot, &edit["part"], &sel),"shown":shown,"rows":rows,
        "warnings":warnings,"notes":notes,"ok":ok});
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
    let (library, _) = read(app)?;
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

/// Against My parts, the pinned part of `slot` (its line is `deferred.rs`'s):
/// Update and Keep for a newer revision or Add for a part the library does
/// not hold (study §2.6, 3). `id` is the part's, `rev` the project's
/// revision, `pin` the `parts_used` key.
#[inline(never)]
pub fn pinned_block(c: &Ctx, form: &mut Form, slot: &str, id: &str, rev: u64, pin: &str) {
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
    // Keep and Add leave this panel open: values typed in it stay.
    Some(match verb {
        "update" => review_update(app, key, slot, arg).map(|()| None),
        "keep" => {
            set_sel(app, &format!("mine.keep.{slot}"), Some(arg.into()));
            app.refresh_draft();
            Ok(None)
        }
        "addcopy" => {
            let (revision, pin) = arg.split_once('|')?;
            add_copy(app, pin, revision.parse().ok()?).map(|()| {
                app.refresh_draft();
                None
            })
        }
        _ => return None,
    })
}

/// Update goes through the preview, as Review and use does: the project
/// changes on its Apply only, one undo step, with what the part takes away
/// (a suspension's travel) shown first.
fn review_update(app: &mut BikeCraftApp, key: &str, slot: &str, id: &str) -> Result<(), String> {
    if super::deferred::dirty(app) {
        return Err(t(app, "mine.saveOrDiscard"));
    }
    let asking = app.panel().map(|p| p.cmd);
    app.open_command("from_catalog");
    if app.panel().is_some_and(|p| p.cmd == "from_catalog") {
        app.form_select("view", "mine".into());
    }
    let Some(p) = app.panel_mut().filter(|p| p.cmd == "from_catalog") else {
        // The panel asks about its typed values first: they stay, and Apply
        // or Discard goes on with this Update.
        if let (Some(cmd), true) = (asking, app.pending_cmd.is_some()) {
            app.pending_action = Some((cmd, key.into()));
        }
        return Ok(());
    };
    p.sel.insert("view".into(), "mine".into());
    p.sel.insert("mine.slot".into(), slot.into());
    open_part(app, id, "ready", "ready")?;
    run(app, "mine.review")?;
    app.reset_draft();
    Ok(())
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

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The badges of the tube drawing, as fractions of its width and height:
/// A the outside diameter, B the length, then the walls and the zones.
fn tube_marks(plain_profile: bool) -> Vec<(char, [f32; 2])> {
    if plain_profile {
        return vec![('A', [0.035, 0.37]), ('B', [0.5, 0.92]), ('C', [0.5, 0.12])];
    }
    vec![
        ('A', [0.035, 0.37]),
        ('B', [0.5, 0.92]),
        ('C', [0.14, 0.12]),
        ('D', [0.5, 0.12]),
        ('E', [0.86, 0.12]),
        ('F', [0.1325, 0.72]),
        ('G', [0.215, 0.72]),
        ('H', [0.5, 0.72]),
        ('I', [0.785, 0.72]),
        ('J', [0.8675, 0.72]),
    ]
}

/// Cut from the active stock end. Keep the physical A and B ends fixed and mirror the cut when flipped.
fn trim_diagram(ends: [&str; 2], reverse: bool, caption: &str) -> Field {
    let (transform, badge_x) = if reverse { ("translate(400 0) scale(-1 1)", 0.815) } else { ("", 0.185) };
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 112' fill='none' stroke='#1f2933' stroke-width='2'>\
         <rect x='34' y='16' width='332' height='38'/>\
         <g transform='{transform}'>\
           <path d='M34 16h40v38H34z' fill='#c9d2dc' fill-opacity='.6' stroke='none'/>\
           <path d='M34 12v78M74 12v78' stroke-dasharray='4 3'/>\
           <path d='M34 78h40m-33-4-7 4 7 4m26-8 7 4-7 4'/>\
         </g>\
         <g fill='#1f2933' stroke='none' font-family='sans-serif' font-size='14'>\
           <text x='90' y='40'>{}</text><text x='310' y='40' text-anchor='end'>{}</text>\
         </g></svg>",
        xml(ends[0]),
        xml(ends[1])
    );
    Field::new("mine.trim_diagram", caption, Kind::Diagram { svg, height: 112., marks: vec![('K', [badge_x, 0.90])] }, "")
}

/// A straight tube, its ends named in words so they are not read as the
/// lettered measures, with its walls and zones (not to scale).
fn tube_svg(plain_profile: bool, light: bool, ends: [&str; 2]) -> String {
    let ink = if light { "#1f2933" } else { "#111" };
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 400 150' font-family='sans-serif' font-size='11' fill='none' stroke='{ink}'>\
         <rect x='34' y='35' width='332' height='40' stroke-width='1.5'/>\
         <text x='40' y='62' fill='{ink}' stroke='none'>{}</text><text x='360' y='62' text-anchor='end' fill='{ink}' stroke='none'>{}</text>\
         <line x1='34' y1='118' x2='366' y2='118' stroke-dasharray='3 3'/>",
        xml(ends[0]),
        xml(ends[1])
    );
    if plain_profile {
        s.push_str("<rect x='34' y='35' width='332' height='6' fill='#c9d2dc'/>");
    } else {
        for (x0, x1, h) in [(34., 72., 8.), (72., 100., 6.), (100., 300., 4.), (300., 328., 6.), (328., 366., 8.)] {
            s.push_str(&format!("<rect x='{x0}' y='35' width='{}' height='{h}' fill='#c9d2dc'/>", x1 - x0));
            s.push_str(&format!("<line x1='{x0}' y1='80' x2='{x0}' y2='112' stroke-width='0.6'/>"));
        }
        s.push_str("<line x1='366' y1='80' x2='366' y2='112' stroke-width='0.6'/>");
    }
    s.push_str("</svg>");
    s
}

/// The printable measurement card (study §2.6, 5): A4, not to scale, the
/// drawing with its letters, units and room to write. Filled when a part is given.
pub fn card(lang: crate::i18n::Lang, kind: &str, part: Option<&Value>) -> (String, String) {
    let title = lang.t(if kind == "tube" { "mine.cardTube" } else { "mine.cardFork" });
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='210mm' height='297mm' viewBox='0 0 210 297' font-family='sans-serif'>\
         <rect width='210' height='297' fill='white'/>\
         <text x='15' y='20' font-size='7' font-weight='bold'>{}</text>\
         <text x='195' y='20' font-size='5' text-anchor='end' font-weight='bold'>{}</text>\
         <text x='15' y='28' font-size='3.5'>{}</text>",
        xml(title),
        xml(lang.t("mine.notToScale")),
        xml(&part.map_or_else(|| lang.t("mine.cardBlank").to_owned(), name))
    );
    // The drawing keeps its own strokes and view: a nested svg, clipped to
    // its box, with the letters of the table on it.
    let axial = part.is_some_and(|p| p["record"]["datums"]["dimensions_mm.axle_to_crown"] == "axial");
    let ends = ["A", "B"].map(|end| lang.f("mine.end", &[("end", end)]));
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
        [('A', "dimensions_mm.axle_to_crown"), ('B', "dimensions_mm.offset"), ('C', "dimensions_mm.steerer_upper")]
            .into_iter()
            .chain(FORK_MORE.iter().copied())
            .collect()
    };
    let (drawing, marks, [w, h]) = if kind == "tube" {
        (tube_svg(false, false, [&ends[0], &ends[1]]), tube_marks(false), [400., 150.])
    } else {
        use crate::forms::{
            diagram::field_key,
            panel_diagram::{fork_art, fork_mark},
        };
        let id = if axial { "own_fork_axial" } else { "own_fork" };
        let keys: Vec<_> = rows.iter().map(|&(_, path)| field_key(id, path)).collect();
        let marks = rows.iter().zip(&keys).filter_map(|(&(letter, _), key)| Some((letter, fork_mark(lang, key)?))).collect();
        (fork_art(lang, &keys), marks, [400., 420.])
    };
    let mut drawing = drawing.replacen("<svg ", "<svg x='15' y='34' width='180' height='70' ", 1);
    let letters: String = marks
        .iter()
        .map(|(letter, [x, y])| {
            let (x, y) = (x * w, y * h);
            format!(
                "<circle cx='{x}' cy='{y}' r='9' fill='#2563eb' stroke='none'/>\
                 <text x='{x}' y='{}' text-anchor='middle' font-size='12' font-weight='bold' fill='white' stroke='none'>{letter}</text>",
                y + 4.
            )
        })
        .collect();
    drawing.insert_str(drawing.len() - "</svg>".len(), &letters);
    svg.push_str(&drawing);
    let mut y = 118.;
    for (head, x) in [(lang.t("mine.cardValue"), 60.), (lang.t("mine.cardUnit"), 120.), (lang.t("mine.cardSource"), 140.)] {
        svg.push_str(&format!("<text x='{x}' y='{}' font-size='3.2' font-weight='bold'>{}</text>", y - 6., xml(head)));
    }
    let mut measured: Vec<&Value> = Vec::new();
    for (letter, path) in rows {
        let key = format!(
            "mine.field.{}",
            if path.starts_with("thickness") || path.starts_with("lengths") { path } else { path.rsplit('.').next().unwrap_or(path) }
        );
        // The unit column says mm: the number in mm, not the text as written
        // ("1 1/8 in" prints 28.575).
        let value = part.and_then(|p| at(&p["record"], path).as_f64()).map(num).unwrap_or_default();
        let sources: Vec<&Value> = part
            .map(|p| {
                parts_cited(&p["record"], path)
                    .iter()
                    .filter_map(|id| p["sources"].as_array()?.iter().find(|s| s["id"] == id.as_str()))
                    .collect()
            })
            .unwrap_or_default();
        for s in sources.iter().copied().filter(|s| s["kind"] == "measurement") {
            if !measured.iter().any(|m| m["id"] == s["id"]) {
                measured.push(s);
            }
        }
        let source = sources.iter().map(|s| string(s, "title")).collect::<Vec<_>>().join(", ");
        svg.push_str(&format!(
            "<text x='15' y='{y}' font-size='3.6' font-weight='bold'>{letter}</text><text x='22' y='{y}' font-size='3.2'>{}</text>\
             <text x='60' y='{y}' font-size='3.6'>{}</text><line x1='58' y1='{l}' x2='115' y2='{l}' stroke='#888' stroke-width='0.2'/>\
             <text x='120' y='{y}' font-size='3.2'>mm</text><text x='140' y='{y}' font-size='2.8'>{}</text>\
             <line x1='138' y1='{l}' x2='195' y2='{l}' stroke='#888' stroke-width='0.2'/>",
            xml(lang.t(&key)),
            xml(&value),
            xml(&source),
            l = y + 1.5
        ));
        y += 11.;
    }
    // Every measurement the values cite: instruments, resolutions and days,
    // each written once ("Digital calipers / Steel rule").
    let joined = |each: &dyn Fn(&Value) -> Option<String>, line: &str| {
        let mut all: Vec<String> = Vec::new();
        for text in measured.iter().filter_map(|s| each(s)).filter(|t| !t.is_empty()) {
            if !all.contains(&text) {
                all.push(text);
            }
        }
        if all.is_empty() {
            line.to_owned()
        } else {
            all.join(" / ")
        }
    };
    let instrument = joined(&|s| s["measurement"]["instrument"].as_str().map(str::to_owned), "______________");
    let resolution = joined(&|s| s["measurement"]["resolution_mm"].as_f64().map(|r| format!("{} mm", num(r))), "________");
    let date = joined(&|s| s["reviewed_on"].as_str().map(str::to_owned), "__________");
    let line = lang.f("mine.cardInstrument", &[("instrument", &instrument), ("resolution", &resolution), ("date", &date)]);
    svg.push_str(&format!(
        "<text x='15' y='{}' font-size='3'>{}</text><text x='15' y='{}' font-size='3'>{}</text></svg>",
        y + 6.,
        xml(&line),
        y + 16.,
        xml(lang.t("mine.cardNotes"))
    ));
    let id = part.and_then(parts::part_id).filter(|id| !id.is_empty()).unwrap_or(kind);
    (format!("measurement-card-{id}.svg"), svg)
}
