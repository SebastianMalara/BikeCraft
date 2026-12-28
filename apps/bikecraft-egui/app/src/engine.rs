//! Engine adapter: BikeCraft core -> plain vector primitives and editable values.
//!
//! Taken from the Phase 0 prototype adapter (`prototypes/gpui/adapter`) and extended
//! with geometry parameters, warnings and starters. Files and imports live in
//! `bikecraft-host`.
//!
//! The side drawing comes from `bikecraft-presentation` exactly as Studio gets
//! it (an SVG string plus structured data). `usvg` resolves it into absolute
//! paths with fills and strokes; text becomes filled outlines with the same
//! bundled DejaVu Sans the PDF export uses, so the result is identical on
//! macOS, Linux, Windows and the web. The UI layer only has to paint paths.

use std::sync::Arc;

use bikecraft_core::{appearance, Resources};
use serde_json::{json, Value};
use usvg::roxmltree::{Document, Node as XmlNode};
use usvg::tiny_skia_path::{PathSegment, Transform};

/// DejaVu Sans: the drawing's text face, also the UI's fallback for symbols. A subset
/// (`tools/subset-dejavu.sh`, 244 KB instead of 757 KB) of the PDF exporter's copy;
/// a test checks it still covers every character the app's texts use.
#[cfg(any(test, not(target_family = "wasm")))]
pub const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-subset.ttf");

/// The page loads the same subset alongside the catalogue before the first frame.
#[cfg(target_family = "wasm")]
pub static DRAWING_FONT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

pub fn drawing_font() -> &'static [u8] {
    #[cfg(target_family = "wasm")]
    return DRAWING_FONT.get().expect("drawing font loaded before startup");
    #[cfg(not(target_family = "wasm"))]
    FONT
}

/// The core's own dimensions group; the first one is the BB drop.
const LEGACY_GROUP: &str = "<g data-view-part=\"dimensions\">";
const LEGACY_ID: &str = "bikecraft-legacy-dimensions";
/// The rider's group in the side SVG (presentation's `draw_rider`). usvg drops
/// `data-*` attributes, so each rider group gets an id that marks its paths.
const RIDER_GROUP: &str = "<g data-rider=";
const RIDER_ID: &str = "bikecraft-rider";
/// The component catalogue. Native builds embed it. The web build leaves it out
/// of the startup module (about 84 KB brotli): index.html fetches `catalog.json`
/// beside the module while the module downloads, and `main.rs` hands the text to
/// [`set_catalog`] before the app starts.
#[cfg(any(test, not(target_family = "wasm")))]
const CATALOG: &str = include_str!("../../../../src/bikecraft/data/catalog.json");
#[cfg(target_family = "wasm")]
static CATALOG_TEXT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The fetched catalogue text for the next [`Engine::new`] (web build).
#[cfg(target_family = "wasm")]
pub fn set_catalog(text: String) {
    if let Ok(mut slot) = CATALOG_TEXT.lock() {
        *slot = Some(text);
    }
}

/// The catalogue's component references and sources, which the drivetrain and
/// component forms read. The first [`Engine::new`] parses the catalogue once and
/// keeps only these.
pub struct CatalogRecords {
    pub components: Vec<Value>,
    pub sources: Vec<Value>,
}

static RECORDS: std::sync::OnceLock<CatalogRecords> = std::sync::OnceLock::new();

/// The catalogue records kept by [`Engine::new`] (which every app creates first).
pub fn catalog_records() -> &'static CatalogRecords {
    RECORDS.get().expect("Engine::new reads the catalogue first")
}
/// Reference frame used by every prototype.
pub const SAMPLE_DOCUMENT: &str = include_str!("../../../../examples/albarda-m.json");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Debug)]
pub struct Stroke {
    pub color: Rgba,
    pub width: f32,
    pub cap: Cap,
    pub round_join: bool,
    pub dash: Vec<f32>,
}

/// One painted path in drawing units (millimetres, SVG y-down).
#[derive(Clone, Debug)]
pub struct Prim {
    pub segs: Vec<Seg>,
    pub fill: Option<Rgba>,
    pub even_odd: bool,
    pub stroke: Option<Stroke>,
    /// Part of the core's own BB-drop dimension, which the standard readings
    /// replace while they are shown (Studio's `data-standard-replaced`).
    pub legacy: bool,
    /// Part of the rider outline (`data-rider`), hidden while Show rider is off.
    pub rider: bool,
}

/// A draggable node of the drawing (`drawing_nodes`): position in drawing units
/// and the dimensions that drive it.
#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub xy: [f32; 2],
    pub drivers: Vec<String>,
    /// The component a component node belongs to (`fork`, `headset`, `front_wheel`…);
    /// `None` for frame nodes.
    pub component: Option<String>,
}

/// An editable part with a side axis (`editable_parts`): the tube's end points in
/// drawing units and its outside diameter in mm (0 when unknown).
#[derive(Clone, Debug)]
pub struct Part {
    pub id: String,
    pub points: Vec<[f32; 2]>,
    pub diameter: f32,
    pub length: Option<f64>,
}

/// A side dimension the user can scrub, placed in drawing units.
#[derive(Clone, Debug)]
pub struct Dimension {
    pub member: String,
    pub key: String,
    pub value: f64,
    pub anchor: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Drawing {
    /// x, y, width, height of the SVG view box.
    pub view_box: [f32; 4],
    pub prims: Vec<Prim>,
    pub dimension: Option<Dimension>,
    pub reach: f64,
    /// Read-only figures shown next to the drawing: (key, value in mm or deg).
    pub metrics: Vec<(&'static str, f64)>,
    pub name: String,
    /// Geometry inputs as the engine normalised them (key -> value).
    pub geometry: Value,
    /// Findings of the project review (count shown in the bottom bar).
    pub warnings: Vec<String>,
    /// The drag handles the core draws (head tube top, rear axle): centre and radius
    /// in drawing units. Overlays such as the dimension pill keep clear of them.
    pub handles: Vec<([f32; 2], f32)>,
    /// Frame nodes the user can drag.
    pub nodes: Vec<Node>,
    /// Component nodes (fork, headset, wheels…) as the core lists them; U3 P6
    /// draws and drags them.
    pub component_nodes: Vec<Node>,
    /// Frame tubes with a side axis, for selection and to keep readings off them.
    pub parts: Vec<Part>,
    /// The solved preview without its SVG: ground readings, controls,
    /// constraints and points, as Studio's `lastResult`.
    pub scene: Value,
    pub solve_micros: u128,
    pub convert_micros: u128,
}

/// One catalogue tube, for the top- and down-tube pickers.
#[derive(Clone, Debug)]
pub struct CatalogTube {
    pub code: String,
    pub family: String,
    pub od: f64,
    pub supplier: String,
}

/// Studio's `referenceFields`: the readings the frame/ground reference switches.
pub const REFERENCE_FIELDS: &[&str] =
    &["reach", "stack", "head_angle", "seat_angle", "bb_drop", "effective_top_tube", "top_tube_angle", "front_center", "rear_horizontal"];

/// Why an operation did not happen: its sentence and, for one the engine
/// refused, the rule's data where the rule gives any.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fail {
    pub text: String,
    /// `Some` for an engine message.
    pub core: Option<Option<Box<bikecraft_core::Refusal>>>,
    /// The form refused one box it names: an edit elsewhere cannot answer it.
    pub boxed: bool,
    /// The core's sentence while its words are on their way: `text` is then a
    /// general one, written again when they arrive.
    pub raw: Option<String>,
}

pub struct Engine {
    /// The last refused call, until the panel takes it: one, never a list.
    last: std::sync::Mutex<Option<Fail>>,
    resources: Resources,
    tubes: Vec<CatalogTube>,
    options: usvg::Options<'static>,
}

/// A starter as described by the core project catalogue.
#[derive(Debug, serde::Deserialize)]
pub(crate) struct Starter {
    pub id: String,
    pub label: String,
    pub description: String,
    pub archetype: Option<String>,
    pub size: Option<String>,
}

impl Engine {
    pub fn new() -> Result<Self, String> {
        #[cfg(target_family = "wasm")]
        bikecraft_core::name_families_with(crate::forms::telaio::family_tube_name);
        #[cfg(not(target_family = "wasm"))]
        let text = CATALOG;
        // The text is parsed once and dropped: the engine keeps what it needs.
        #[cfg(target_family = "wasm")]
        let owned = CATALOG_TEXT.lock().ok().and_then(|mut slot| slot.take()).ok_or("catalog.json was not loaded")?;
        #[cfg(target_family = "wasm")]
        let text = owned.as_str();
        let mut catalog: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        #[cfg(not(target_family = "wasm"))]
        bikecraft_host::parts::append_slider_catalog(&mut catalog)?;
        let resources = Resources::from_catalog(&catalog).map_err(|e| e.to_string())?;
        let supplier = |id: &Value| -> String {
            catalog["sources"]
                .as_array()
                .and_then(|s| s.iter().find(|x| x["id"] == *id))
                .and_then(|x| x["tube_supplier"].as_str())
                .unwrap_or("")
                .to_string()
        };
        let tubes = catalog["tubes"]
            .as_array()
            .map(|t| {
                t.iter()
                    .filter_map(|x| {
                        Some(CatalogTube {
                            code: x["code"].as_str()?.to_string(),
                            family: x["family"].as_str().unwrap_or("").to_string(),
                            od: x["od"].as_f64().unwrap_or(0.0),
                            supplier: supplier(&x["source_id"]),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut take = |key: &str| match catalog[key].take() {
            Value::Array(records) => records,
            _ => Vec::new(),
        };
        RECORDS.get_or_init(|| CatalogRecords { components: take("components"), sources: take("sources") });
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(drawing_font().to_vec());
        db.set_sans_serif_family("DejaVu Sans");
        let options = usvg::Options { font_family: "DejaVu Sans".into(), fontdb: Arc::new(db), ..Default::default() };
        Ok(Self { last: Default::default(), resources, tubes, options })
    }

    pub fn sample_document() -> Value {
        serde_json::from_str(SAMPLE_DOCUMENT).expect("bundled sample document")
    }

    /// Solve and draw the side view in `language` ("it", "en", ...).
    pub fn side(&self, document: &Value, language: &str) -> Result<Drawing, String> {
        let t = now();
        let mut technical;
        let document = if frame(document).get("appearance").is_some() {
            technical = document.clone();
            let frame = if technical.get("frame").is_some_and(Value::is_object) { &mut technical["frame"] } else { &mut technical };
            if let Some(fields) = frame.as_object_mut() {
                fields.remove("appearance");
            }
            &technical
        } else {
            document
        };
        let preview = bikecraft_presentation::preview_in_language(document, "side", &self.resources, Some(&json!(language)), None)
            .map_err(|e| self.refused(e))?;
        let solve_micros = elapsed_micros(t);
        let t = now();
        let svg = preview["svg"].as_str().ok_or("preview without svg")?;
        // Studio hides the first dimensions group (the BB drop) under its readings.
        let legacy = svg.replacen(LEGACY_GROUP, &format!("<g id=\"{LEGACY_ID}\" {}", &LEGACY_GROUP[3..]), 1);
        // One id per rider group (a tandem draws two riders), so ids stay unique.
        let mut marked = String::with_capacity(legacy.len() + 64);
        for (i, part) in legacy.split(RIDER_GROUP).enumerate() {
            if i > 0 {
                marked.push_str(&format!("<g id=\"{RIDER_ID}-{i}\" data-rider="));
            }
            marked.push_str(part);
        }
        let tree = usvg::Tree::from_str(&marked, &self.options).map_err(|e| e.to_string())?;
        let mut prims = Vec::new();
        collect(tree.root(), None, false, false, &mut prims);
        let view_box = view_box(svg).ok_or("svg without viewBox")?;
        // usvg maps the view box to (0, 0); move paths back to drawing units so
        // they share coordinates with the engine's structured data.
        let shift = |p: &mut [f32; 2]| {
            p[0] += view_box[0];
            p[1] += view_box[1];
        };
        for prim in &mut prims {
            for seg in &mut prim.segs {
                match seg {
                    Seg::Move(p) | Seg::Line(p) => shift(p),
                    Seg::Quad(c, p) => {
                        shift(c);
                        shift(p)
                    }
                    Seg::Cubic(c1, c2, p) => {
                        shift(c1);
                        shift(c2);
                        shift(p)
                    }
                    Seg::Close => {}
                }
            }
        }
        let convert_micros = elapsed_micros(t);
        Ok(Drawing {
            view_box,
            prims,
            dimension: top_tube_dimension(&preview),
            reach: preview["effective_geometry"]["reach"].as_f64().unwrap_or(f64::NAN),
            metrics: [
                "wheelbase_mm",
                "trail_mm",
                "bb_height_mm",
                "stack_mm",
                "reach_mm",
                "standover_mm",
                "effective_head_angle_deg",
                "effective_seat_angle_deg",
            ]
            .into_iter()
            .filter_map(|k| Some((k, preview["metrics"][k].as_f64()?)))
            .collect(),
            name: preview["effective_geometry"]["name"].as_str().unwrap_or("").to_string(),
            geometry: geometry(&preview["document"]).clone(),
            warnings: preview["project_review"]["findings"]
                .as_array()
                .map(|f| f.iter().map(|x| x["message"].as_str().unwrap_or("").to_string()).collect())
                .unwrap_or_default(),
            handles: handles(svg),
            nodes: nodes(&preview, false),
            component_nodes: nodes(&preview, true),
            parts: parts(&preview),
            scene: scene(&preview),
            solve_micros,
            convert_micros,
        })
    }

    /// The Studio dimension scrub: set one side dimension of one member and
    /// return the solved document (same engine call as `studio.side_dimension`).
    pub fn set_dimension(&self, document: &Value, dim: &Dimension, value: f64) -> Result<Value, String> {
        let input = json!({"document": document, "view": "side", "member": dim.member,
                           "dimension": dim.key, "value": value});
        let next = bikecraft_presentation::side_dimensions::change(&input, &self.resources).map_err(|e| self.refused(e))?;
        Ok(next["document"].clone())
    }

    /// Change geometry inputs (`key`, value) together and validate by solving once.
    /// The values go where the document keeps its geometry (a `geometry` object, a
    /// `frame.geometry` object, or flat at the top level).
    pub fn set_geometry(&self, document: &Value, changes: &[(&str, f64)]) -> Result<Value, String> {
        let mut next = document.clone();
        let target = if next.get("frame").is_some_and(Value::is_object) { &mut next["frame"] } else { &mut next };
        for (key, value) in changes {
            if !value.is_finite() {
                return Err(format!("{key}: not a number"));
            }
            if target.get("geometry").is_some_and(Value::is_object) {
                target["geometry"][*key] = json!(value);
            } else {
                target[*key] = json!(value);
            }
        }
        bikecraft_presentation::preview(&next, "side", &self.resources).map_err(|e| self.refused(e))?;
        Ok(next)
    }

    /// The value a reading or field shows: the posed (ground) reading when the
    /// solver has one, as Studio's default "Ground" reference, else the frame value.
    pub fn shown_value(drawing: &Drawing, key: &str) -> Option<f64> {
        Self::field_value(drawing, key, false)
    }

    /// A geometry field as Studio's panel shows it (`geometryBasis`,
    /// `geometryReading`): with `frame` set, the [`REFERENCE_FIELDS`] read on the
    /// frame axes; other posed readings stay on the ground; the rest are the
    /// solver's controls or the solved geometry.
    pub fn field_value(drawing: &Drawing, key: &str, frame: bool) -> Option<f64> {
        let s = &drawing.scene;
        let ground = s["ground_controls"][key].as_f64().filter(|v| v.is_finite());
        if ground.is_some() && !(frame && REFERENCE_FIELDS.contains(&key)) {
            return ground;
        }
        s["controls"][key]
            .as_f64()
            .or_else(|| s["effective_geometry"][key].as_f64())
            .or_else(|| drawing.geometry[key].as_f64())
            .filter(|v| v.is_finite())
    }

    /// Set geometry values as Studio's geometry panel does (`project.geometry`),
    /// in the ground basis (see [`Engine::set_fields`]).
    pub fn set_values(&self, document: &Value, scene: &Value, changes: &[(&str, f64)]) -> Result<Value, String> {
        let changes: Vec<(&str, Value)> = changes.iter().map(|(k, v)| (*k, json!(v))).collect();
        self.set_fields(document, scene, &changes, false)
    }

    /// Set geometry fields as Studio's `previewPayload` does. A number with a
    /// posed reading becomes a ground target solved through the frame's drivers
    /// (unless `frame` is set and it is a [`REFERENCE_FIELDS`] key); an active
    /// control is passed as a solver value; anything else (numbers, codes,
    /// objects such as a topology or a sleeve, `null` to remove) is a change.
    pub fn set_fields(&self, document: &Value, scene: &Value, changes: &[(&str, Value)], frame: bool) -> Result<Value, String> {
        self.geometry_edit(document, scene, changes, frame, serde_json::Map::new())
    }

    /// [`Engine::set_fields`] plus Studio's other `previewPayload` keys in `extra`
    /// (`wheel_changes`, `front_end_changes`, `seating_changes`,
    /// `drivetrain_changes`, `brake_changes`, `mass_properties_changes`, …), all in
    /// one `project.geometry` edit, as Studio sends them. `ground_targets` in
    /// `extra` add to the targets the geometry changes make.
    pub fn geometry_edit(
        &self,
        document: &Value,
        scene: &Value,
        changes: &[(&str, Value)],
        frame: bool,
        mut extra: serde_json::Map<String, Value>,
    ) -> Result<Value, String> {
        let current = geometry(document);
        let active = active_controls(scene);
        let mut values = active_values(scene);
        let mut edits = serde_json::Map::new();
        let mut targets = serde_json::Map::new();
        for (key, value) in changes {
            let key = *key;
            let Some(number) = value.as_f64() else {
                edits.insert(key.to_owned(), value.clone());
                continue;
            };
            if !number.is_finite() {
                return Err(format!("{key}: not a number"));
            }
            let posed = scene["ground_controls"][key].is_number() && !(frame && REFERENCE_FIELDS.contains(&key));
            if posed {
                targets.insert(key.to_owned(), json!(number));
                if !active.contains(&key) {
                    edits.insert(key.to_owned(), current[key].clone());
                }
            } else if active.contains(&key) {
                values[key] = json!(number);
            } else {
                edits.insert(key.to_owned(), json!(number));
            }
        }
        let mut payload = json!({"changes": edits});
        if let Some(Value::Object(more)) = extra.remove("ground_targets") {
            targets.extend(more);
        }
        for (k, v) in extra {
            payload[k] = v;
        }
        // A material-only edit sends no geometry control; the core decides which it is.
        if !(targets.is_empty() && bikecraft_core::projects::is_map_only_edit(&payload)) {
            if scene["constraints"]["frame_locked"] != true {
                for (key, value) in [("mode", scene["constraints"]["mode"].clone()), ("values", values)] {
                    if payload.get(key).is_none() {
                        payload[key] = value;
                    }
                }
            }
            let locked = scene["constraints"]["locked_fields"].as_array().is_some_and(|l| !l.is_empty());
            if !targets.is_empty() || locked {
                payload["ground_targets"] = Value::Object(targets);
            }
        }
        let next = bikecraft_core::assembly::apply_geometry(document, &payload, &self.resources).map_err(|e| self.refused(e))?;
        self.settle(&next)
    }

    /// Change the solver constraints (`mode`, `rear_mode`, `bb_mode`,
    /// `frame_locked`, `locked_fields`), as Studio's `editConstraints`.
    pub fn set_constraints(&self, document: &Value, constraints: Value) -> Result<Value, String> {
        let next = bikecraft_core::assembly::apply_geometry(document, &json!({"constraints": constraints}), &self.resources)
            .map_err(|e| self.refused(e))?;
        self.settle(&next)
    }

    /// Run a core operation through the versioned contract and return the
    /// document of its result (the modules behind some operations are private).
    pub fn operation(&self, operation: &str, payload: Value) -> Result<Value, String> {
        let request = json!({"contract_version": 1, "operation": operation, "payload": payload});
        let result = bikecraft_core::execute_typed(&request, &self.resources).map_err(|e| self.refused(e))?;
        self.settle(&result["document"])
    }

    /// The engine's message for a refusal, remembering its data for the panel.
    pub(crate) fn refused(&self, e: bikecraft_core::CoreError) -> String {
        self.remember(e.message.clone(), e.refusal);
        e.message
    }

    fn remember(&self, text: String, refusal: Option<Box<bikecraft_core::Refusal>>) {
        if let Ok(mut last) = self.last.lock() {
            *last = Some(Fail { text, core: Some(refusal), ..Fail::default() });
        }
    }

    /// The failure whose sentence is `text`, with the data of the call that
    /// gave it. Take it where the call returns: the next refusal replaces it.
    pub fn failure(&self, text: String) -> Fail {
        let kept = self.last.lock().ok().and_then(|last| last.as_ref().filter(|f| f.text == text).cloned());
        kept.unwrap_or(Fail { text, ..Fail::default() })
    }

    /// Says that `text` refuses one box by name ([`Fail::boxed`]).
    pub(crate) fn boxed(&self, text: &str) {
        self.restore(Fail { boxed: true, ..self.failure(text.to_owned()) });
    }

    /// The whole failure of a call that just gave `result`: a cache keeps it
    /// beside the result and [`put_back`](Self::put_back) gives it on each hit.
    pub(crate) fn taken<T>(&self, result: &Result<T, String>) -> Option<Fail> {
        result.as_ref().err().map(|text| self.failure(text.clone()))
    }

    pub(crate) fn put_back(&self, fail: &Option<Fail>) {
        if let Some(fail) = fail {
            self.restore(fail.clone());
        }
    }

    /// What the last refused call left, for a test that proves a check leaves it alone.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> String {
        format!("{:?}", self.last.lock().ok().and_then(|last| last.clone()))
    }

    /// `ask` calls made only to find out something: what the last refused call left
    /// is as it was afterwards.
    pub(crate) fn aside<T>(&self, ask: impl FnOnce() -> T) -> T {
        let before = self.last.lock().ok().and_then(|last| last.clone());
        let answer = ask();
        if let Ok(mut last) = self.last.lock() {
            *last = before;
        }
        answer
    }

    /// Put a taken failure back, after calls made only to ask about it.
    pub(crate) fn restore(&self, fail: Fail) {
        if let Ok(mut last) = self.last.lock() {
            *last = Some(fail);
        }
    }

    /// Run a core operation and return its whole `result` (reports, tables,
    /// templates, exports), not only a document: for the U4 outputs (`frame.workshop`,
    /// `frame.miter`, `frame.miter_cnc`, `project.frame_bag_template`, …). Errors carry
    /// the core's message, or its code when it has none.
    pub fn query(&self, operation: &str, payload: Value) -> Result<Value, String> {
        let request = json!({"contract_version": 1, "operation": operation, "payload": payload});
        bikecraft_core::execute_typed(&request, &self.resources).map_err(|e| self.refused(e))
    }

    /// A stay edit through Studio's drawing card (`studio.tube_bend`): `edit`
    /// holds one of `set_section`, `set_per_side`, … for `member`.
    pub fn stay_edit(&self, document: &Value, scene: &Value, member: &str, edit: Value) -> Result<Value, String> {
        let mut input = json!({"document": document, "view": "side", "member": member, "values": active_values(scene)});
        for (k, v) in edit.as_object().into_iter().flatten() {
            input[k] = v.clone();
        }
        let next = bikecraft_presentation::tube_bend::change(&input, &self.resources).map_err(|e| self.refused(e))?;
        Ok(next["document"].clone())
    }

    /// The document as the solver normalises it (what Studio keeps after an edit).
    pub(crate) fn settle(&self, document: &Value) -> Result<Value, String> {
        let solved = bikecraft_presentation::preview(document, "side", &self.resources).map_err(|e| self.refused(e))?;
        Ok(solved["document"].clone())
    }

    /// The catalogue's tubes: (code, family, outside diameter, supplier).
    pub fn tubes(&self) -> &[CatalogTube] {
        &self.tubes
    }

    /// Set one standard reading to `value` (mm or degrees), the way the drawing
    /// edits it: a member's own length through the side-dimension edit, any other
    /// reading through [`Engine::set_values`]. Wheelbase and trail are results.
    pub fn set_reading(&self, document: &Value, scene: &Value, id: &str, value: f64) -> Result<Value, String> {
        if matches!(id, "wheelbase" | "trail") {
            return Err(format!("{id}: result"));
        }
        if let Some((member, key)) = member_edit(id) {
            let dim = Dimension { member: member.into(), key: key.into(), value, anchor: [0.0; 2] };
            return self.set_dimension(document, &dim, value);
        }
        self.set_values(document, scene, &[(id, value)])
    }

    /// Whether the drawing can edit reading `id` in this state.
    pub fn editable(scene: &Value, document: &Value, id: &str) -> bool {
        if matches!(id, "wheelbase" | "trail") || scene["constraints"]["frame_locked"] == true {
            return false;
        }
        member_edit(id).is_some() || active_controls(scene).contains(&id) || geometry(document)[id].is_number()
    }

    /// Drag node `id` to `target` (drawing units), as Studio's drawing handles do
    /// (`direct_edit.preview` with the active controls).
    pub fn move_node(&self, document: &Value, scene: &Value, id: &str, target: [f64; 2]) -> Result<Value, String> {
        let input = json!({"document": document, "view": "side", "node": id, "target": target, "snap": false,
                           "values": active_values(scene)});
        let next = bikecraft_presentation::direct_edit::preview(&input, &self.resources).map_err(|e| self.refused(e))?;
        Ok(next["document"].clone())
    }

    /// Edit one component dimension through the same validated transaction as
    /// dragging its drawing handle (`component_edit::change`).
    pub fn change_component(&self, document: &Value, scene: &Value, part: &str, field: &str, value: f64) -> Result<Value, String> {
        let input = json!({"document": document, "view": "side", "part": part, "field": field, "value": value,
                           "values": active_values(scene)});
        let next = bikecraft_presentation::component_edit::change(&input, &self.resources).map_err(|e| self.refused(e))?;
        Ok(next["document"].clone())
    }

    pub(crate) const ZERO_PLAN_OFFSET: &str = "A zero lateral offset leaves no plan bend handle";

    /// Edit only the signed Y offset of a stay bend in the plan projection.
    pub(crate) fn move_plan_bend(&self, document: &Value, scene: &Value, id: &str, offset: f64) -> Result<Value, String> {
        if offset.abs() < 1e-9 {
            return Err(Self::ZERO_PLAN_OFFSET.into());
        }
        let view = if id.starts_with("bend:seatstay_") { "seat_plan" } else { "top" };
        let input = json!({"document": document, "view": view, "node": id, "target": [0.0, 0.0],
                           "lateral_offset_mm": offset, "values": active_values(scene)});
        let next = bikecraft_presentation::direct_edit::preview(&input, &self.resources).map_err(|e| self.refused(e))?;
        Ok(next["document"].clone())
    }

    /// Starter projects with catalogue metadata for the Start cards.
    pub(crate) fn starters(&self) -> Vec<Starter> {
        bikecraft_core::projects::presets(&self.resources).ok().and_then(|value| serde_json::from_value(value).ok()).unwrap_or_default()
    }

    /// A new project from a starter, titled in `language`.
    pub fn new_project(&self, preset: &str, language: &str) -> Result<Value, String> {
        bikecraft_core::projects::new_in(preset, None, language, &self.resources).map_err(|e| self.refused(e))
    }

    /// Check that `document` solves (used when opening a file).
    pub fn validate(&self, document: &Value) -> Result<(), String> {
        bikecraft_presentation::preview(document, "side", &self.resources).map(|_| ()).map_err(|e| self.refused(e))
    }

    /// The SVG options with the app's drawing font, for previews ([`crate::preview`]).
    pub fn svg_options(&self) -> &usvg::Options<'static> {
        &self.options
    }

    /// The core's resources (catalog), for `bikecraft-host` calls.
    pub fn resources(&self) -> &Resources {
        &self.resources
    }

    /// The document as Studio holds it after opening or creating a project.
    pub fn normalize(&self, document: &Value) -> Result<Value, bikecraft_host::HostError> {
        bikecraft_host::project::normalize(document, &self.resources).inspect_err(|e| self.remember(e.message.clone(), e.refusal.clone()))
    }
}

fn top_tube_dimension(preview: &Value) -> Option<Dimension> {
    let part = &preview["editable_parts"]["top_tube"];
    let side = &part["side"];
    let value = side["length"].as_f64()?;
    let points = side["points"].as_array()?;
    let p = |i: usize| -> Option<[f32; 2]> {
        let a = points.get(i)?.as_array()?;
        Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
    };
    let (a, b) = (p(0)?, p(points.len() - 1)?);
    Some(Dimension {
        member: "top_tube".into(),
        key: "length".into(),
        value,
        // Just above the tube, at its midpoint.
        anchor: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0 - 70.0],
    })
}

/// The frame of a document: `frame` of an assembly, the document itself otherwise.
pub fn frame(document: &Value) -> &Value {
    document.get("frame").filter(|f| f.is_object()).unwrap_or(document)
}

/// Where a document keeps its frame geometry: a `geometry` object, or the frame
/// itself for the flat early files.
pub fn geometry(document: &Value) -> &Value {
    let f = frame(document);
    f.get("geometry").filter(|g| g.is_object()).unwrap_or(f)
}

fn xy(v: &Value) -> Option<[f32; 2]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
}

/// The drawing nodes: the frame's (`components` false) or the components'.
fn nodes(preview: &Value, components: bool) -> Vec<Node> {
    let Some(all) = preview["drawing_nodes"].as_object() else { return Vec::new() };
    all.iter()
        .filter(|(_, n)| n.get("component").is_some() == components)
        .filter_map(|(id, n)| {
            Some(Node {
                id: id.clone(),
                xy: xy(&n["xy"])?,
                drivers: n["drivers"].as_array().into_iter().flatten().filter_map(|d| d.as_str().map(str::to_owned)).collect(),
                component: n["component"].as_str().map(str::to_owned),
            })
        })
        .collect()
}

fn parts(preview: &Value) -> Vec<Part> {
    let Some(all) = preview["editable_parts"].as_object() else { return Vec::new() };
    all.iter()
        .filter(|(_, p)| p.get("component").is_none())
        .filter_map(|(id, p)| {
            let points: Vec<[f32; 2]> = p["side"]["points"].as_array()?.iter().filter_map(xy).collect();
            (points.len() >= 2).then(|| Part {
                id: id.clone(),
                points,
                diameter: preview["tube_details"][id]["diameters"][0].as_f64().unwrap_or(0.0) as f32,
                length: p["side"]["length"].as_f64(),
            })
        })
        .collect()
}

/// What the interface keeps of a preview besides the drawing: everything but the
/// SVG, the document (kept by the app) and the node table (parsed into
/// [`Drawing::nodes`]), so U3 panels read components, drivetrain, rider, mass and
/// review results here without touching this file.
fn scene(preview: &Value) -> Value {
    let Some(all) = preview.as_object() else { return Value::Null };
    let skip = ["svg", "document", "drawing_nodes"];
    Value::Object(all.iter().filter(|(k, _)| !skip.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Studio's `modeOptions` + rear + BB mode (`activeControls`): the values the
/// solver holds while the rest of the frame follows.
pub fn active_controls(scene: &Value) -> Vec<&'static str> {
    let c = &scene["constraints"];
    let mut keys: Vec<&'static str> = match c["mode"].as_str().unwrap_or("reach_stack") {
        "effective_top_tube_stack" => vec!["effective_top_tube", "stack"],
        "effective_top_tube_angle" => vec!["effective_top_tube", "top_tube_angle"],
        "front_center_head_length" => vec!["front_center", "head_length"],
        "handlebar_xy" => vec!["handlebar_x", "handlebar_z"],
        "handlebar_distances" => vec!["bb_to_handlebar", "saddle_to_handlebar"],
        "hand_polar" => vec!["bb_to_hands", "bb_to_hands_angle"],
        _ => vec!["reach", "stack"],
    };
    match c["rear_mode"].as_str().unwrap_or("chainstay") {
        "rear_axle_seat_direct" => keys.extend(["chainstay", "rear_axle_to_seat_tube"]),
        "rear_axle_seat_horizontal" => keys.extend(["rear_horizontal", "rear_axle_to_seat_tube"]),
        "rear_horizontal" => keys.push("rear_horizontal"),
        _ => keys.push("chainstay"),
    }
    keys.push(if c["bb_mode"] == "bb_height" { "bb_height" } else { "bb_drop" });
    keys
}

fn active_values(scene: &Value) -> Value {
    let mut values = serde_json::Map::new();
    for key in active_controls(scene) {
        if let Some(v) = scene["controls"][key].as_f64() {
            values.insert(key.to_owned(), json!(v));
        }
    }
    Value::Object(values)
}

/// The side member and dimension Studio's drawing edits for a reading
/// (`memberEdits`), when the reading is a member's own length.
fn member_edit(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "top_tube" => Some(("top_tube", "length")),
        "seat_length" => Some(("seat_tube", "length")),
        "head_length" => Some(("head_tube", "length")),
        _ => None,
    }
}

/// Circles marked `data-drag` in the core's SVG (`<circle cx cy r … data-drag="head"/>`).
fn handles(svg: &str) -> Vec<([f32; 2], f32)> {
    let attr = |tag: &str, name: &str| -> Option<f32> {
        let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        tag[start..].split('"').next()?.parse().ok()
    };
    svg.match_indices("data-drag=\"")
        .filter_map(|(at, _)| {
            let open = svg[..at].rfind('<')?;
            let tag = &svg[open..at];
            tag.starts_with("<circle").then_some(())?;
            Some(([attr(tag, "cx")?, attr(tag, "cy")?], attr(tag, "r")?))
        })
        .collect()
}

fn view_box(svg: &str) -> Option<[f32; 4]> {
    let start = svg.find("viewBox=\"")? + 9;
    let end = start + svg[start..].find('"')?;
    let v: Vec<f32> = svg[start..end].split_whitespace().filter_map(|s| s.parse().ok()).collect();
    (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// Mark the paint attribute actually supplied by the project for the Aspetto
/// preview. The SVG already identifies groups that contain decals.
pub(crate) fn mark_appearance(svg: &mut String, look: &appearance::Appearance) -> Result<(), String> {
    let xml = Document::parse(svg).map_err(|e| e.to_string())?;
    let attrs: Vec<_> = xml
        .descendants()
        .filter_map(|node| {
            let attr = painted_attribute(node, look)?;
            Some((node.range().start + 1 + node.tag_name().name().len(), attr))
        })
        .collect();
    for (at, attr) in attrs.into_iter().rev() {
        svg.insert_str(at, &format!(" data-authored-paint=\"{attr}\""));
    }
    Ok(())
}

fn painted_attribute(node: XmlNode<'_, '_>, look: &appearance::Appearance) -> Option<&'static str> {
    if !matches!(node.tag_name().name(), "path" | "polyline" | "polygon" | "circle") || node.has_attribute("data-tube-centerline") {
        return None;
    }
    let parent = node.parent_element()?;
    if parent.has_attribute("data-seat-sleeve") {
        return None;
    }
    let part = if let Some(role) = parent.attribute("data-rear-part") {
        if role.starts_with("seat_") {
            "seat_stays"
        } else {
            "chain_stays"
        }
    } else if parent.has_attribute("data-extra-tube") {
        "extra_tubes"
    } else if parent.has_attribute("data-proxy-stay") {
        parent.parent_element().and_then(|group| group.attribute("data-view-part")).unwrap_or_default()
    } else {
        parent
            .attribute("data-tube")
            .or_else(|| parent.attribute("data-view-part"))
            .or_else(|| parent.attribute("data-component").filter(|part| *part == "fork"))
            .unwrap_or_default()
    };
    let attr = match part {
        "bb_shell" => "stroke",
        "top_tube" | "down_tube" | "seat_tube" | "head_tube" | "seat_stays" | "chain_stays" | "fork" | "extra_tubes" => {
            if node.attribute("fill").is_some_and(|value| value != "none") {
                "fill"
            } else {
                "stroke"
            }
        }
        // A custom tube is painted by the base color through tube_projection.
        _ if parent.has_attribute("data-tube") => {
            if node.attribute("fill").is_some_and(|value| value != "none") {
                "fill"
            } else {
                "stroke"
            }
        }
        _ => return None,
    };
    node.attribute(attr).filter(|paint| !paint.is_empty() && *paint == look.color(part, "")).map(|_| attr)
}

fn color(c: usvg::Color, opacity: f32) -> Rgba {
    Rgba { r: c.red as f32 / 255.0, g: c.green as f32 / 255.0, b: c.blue as f32 / 255.0, a: opacity }
}

/// `text` is the transform to the drawing inside a text's outlines: usvg leaves
/// their `abs_transform` at identity (resvg draws them through the text's own
/// transform), so a label in a transformed group would land, scaled, near the origin.
fn collect(group: &usvg::Group, text: Option<Transform>, legacy: bool, rider: bool, out: &mut Vec<Prim>) {
    let legacy = legacy || group.id() == LEGACY_ID;
    let rider = rider || group.id().starts_with(RIDER_ID);
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, text.map(|t| t.pre_concat(g.transform())), legacy, rider, out),
            usvg::Node::Text(t) => {
                let flat = t.flattened();
                collect(flat, Some(t.abs_transform().pre_concat(flat.transform())), legacy, rider, out)
            }
            usvg::Node::Path(p) => {
                if !p.is_visible() {
                    continue;
                }
                let to_drawing = text.unwrap_or_else(|| p.abs_transform());
                let opacity = group_opacity(p);
                let fill = p.fill().and_then(|f| match f.paint() {
                    usvg::Paint::Color(c) => Some(color(*c, f.opacity().get() * opacity)),
                    _ => None, // the background grid pattern is drawn by the UI
                });
                let even_odd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
                let stroke = p.stroke().and_then(|s| match s.paint() {
                    usvg::Paint::Color(c) => Some(Stroke {
                        color: color(*c, s.opacity().get() * opacity),
                        width: s.width().get() * scale(to_drawing),
                        cap: match s.linecap() {
                            usvg::LineCap::Butt => Cap::Butt,
                            usvg::LineCap::Round => Cap::Round,
                            usvg::LineCap::Square => Cap::Square,
                        },
                        round_join: s.linejoin() == usvg::LineJoin::Round,
                        dash: s.dasharray().map(|d| d.to_vec()).unwrap_or_default(),
                    }),
                    _ => None,
                });
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                out.push(Prim { segs: segments(p.data(), to_drawing), fill, even_odd, stroke, legacy, rider });
            }
            usvg::Node::Image(_) => {}
        }
    }
}

fn group_opacity(_p: &usvg::Path) -> f32 {
    // The side view uses no group opacity below 1 (checked on the sample);
    // per-element opacity is already folded into fill/stroke opacity by usvg.
    1.0
}

fn scale(t: Transform) -> f32 {
    ((t.sx * t.sy - t.kx * t.ky).abs()).sqrt()
}

fn segments(path: &usvg::tiny_skia_path::Path, t: Transform) -> Vec<Seg> {
    let map = |p: usvg::tiny_skia_path::Point| {
        let mut q = p;
        t.map_point(&mut q);
        [q.x, q.y]
    };
    path.segments()
        .map(|s| match s {
            PathSegment::MoveTo(p) => Seg::Move(map(p)),
            PathSegment::LineTo(p) => Seg::Line(map(p)),
            PathSegment::QuadTo(c, p) => Seg::Quad(map(c), map(p)),
            PathSegment::CubicTo(c1, c2, p) => Seg::Cubic(map(c1), map(c2), map(p)),
            PathSegment::Close => Seg::Close,
        })
        .collect()
}

#[cfg(not(target_family = "wasm"))]
fn now() -> std::time::Instant {
    std::time::Instant::now()
}
#[cfg(not(target_family = "wasm"))]
fn elapsed_micros(t: std::time::Instant) -> u128 {
    t.elapsed().as_micros()
}
#[cfg(target_family = "wasm")]
fn now() -> f64 {
    crate::app::now_ms()
}
#[cfg(target_family = "wasm")]
fn elapsed_micros(t: f64) -> u128 {
    ((crate::app::now_ms() - t).max(0.0) * 1000.0) as u128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_in_a_transformed_group_keeps_its_place_and_size() {
        // Like cable_drawing's route tags: a label inside the drawing's transformed group.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300"><g transform="translate(100 50) scale(2)"><text x="10" y="20" font-size="10">HT-1</text></g></svg>"#;
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(drawing_font().to_vec());
        let options = usvg::Options { font_family: "DejaVu Sans".into(), fontdb: Arc::new(db), ..Default::default() };
        let tree = usvg::Tree::from_str(svg, &options).unwrap();
        let mut prims = Vec::new();
        collect(tree.root(), None, false, false, &mut prims);
        let points: Vec<[f32; 2]> = prims
            .iter()
            .flat_map(|p| &p.segs)
            .filter_map(|s| match s {
                Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => Some(*p),
                Seg::Close => None,
            })
            .collect();
        let (min_x, max_x) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        let (min_y, max_y) = points.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
        // Starts at x 100 + 2 * 10, baseline at y 50 + 2 * 20 (no descenders), cap height about 2 * 7.
        assert!((min_x - 120.0).abs() < 3.0, "left {min_x}");
        assert!(max_y <= 91.0 && max_y > 85.0, "baseline {max_y}");
        assert!(max_y - min_y > 12.0, "height {}", max_y - min_y);
        assert!(max_x - min_x > 30.0, "width {}", max_x - min_x);
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_catalogue_is_parsed_once_and_lent_to_the_forms() {
        // Ponytail audit #259: the drivetrain and component forms parsed their own copies.
        let _engine = Engine::new().unwrap();
        let records = catalog_records();
        let mut file: Value = serde_json::from_str(CATALOG).unwrap();
        let shard = bikecraft_core::parts::slider_catalog();
        for key in ["components", "sources"] {
            file[key].as_array_mut().unwrap().extend(shard[key].as_array().unwrap().iter().cloned());
        }
        assert_eq!(records.components, *file["components"].as_array().unwrap());
        assert_eq!(records.sources, *file["sources"].as_array().unwrap());
        let _again = Engine::new().unwrap();
        assert!(std::ptr::eq(records, catalog_records()));
    }

    #[test]
    fn the_font_subset_covers_every_text() {
        let face = ttf_parser::Face::parse(FONT, 0).unwrap();
        // Every shell table in `i18n::SHELL_FILES` (all six languages on native),
        // so a package's new file is covered without editing this test.
        let shell = crate::i18n::SHELL.iter().map(|(_, text)| *text);
        let texts = [
            include_str!("../assets/i18n/studio.it.json"),
            include_str!("../assets/i18n/studio.en.json"),
            include_str!("../assets/i18n/studio.de.json"),
            include_str!("../assets/i18n/studio.es.json"),
            include_str!("../assets/i18n/studio.fr.json"),
            include_str!("../assets/i18n/studio.pt.json"),
            CATALOG,
            SAMPLE_DOCUMENT,
            "⌘⇧⌃⌥⌫⏎↔→←↑↓▸▾▴▲▼°±×⌀…–—•✓",
        ];
        let missing: std::collections::BTreeSet<char> =
            texts.into_iter().chain(shell).flat_map(|t| t.chars()).filter(|c| !c.is_control() && face.glyph_index(*c).is_none()).collect();
        assert!(missing.is_empty(), "missing from DejaVuSans-subset.ttf: {missing:?}");
    }

    #[test]
    fn side_view_converts_and_scrubs() {
        let engine = Engine::new().unwrap();
        let doc = Engine::sample_document();
        let d = engine.side(&doc, "it").unwrap();
        assert!(d.prims.len() > 30, "{} prims", d.prims.len());
        assert_eq!(d.handles.len(), 2, "head and rear handles: {:?}", d.handles);
        let dim = d.dimension.clone().unwrap();
        let next = engine.set_dimension(&doc, &dim, dim.value + 10.0).unwrap();
        let d2 = engine.side(&next, "en").unwrap();
        let got = d2.dimension.unwrap().value;
        assert!((got - (dim.value + 10.0)).abs() < 0.01, "{got} vs {}", dim.value + 10.0);
        let next = engine.set_geometry(&doc, &[("reach", 390.0), ("stack", 610.0)]).unwrap();
        let d3 = engine.side(&next, "it").unwrap();
        assert!((d3.reach - 390.0).abs() < 0.01);
        assert!((d3.geometry["stack"].as_f64().unwrap() - 610.0).abs() < 0.01);
        assert!(engine.set_geometry(&doc, &[("head_angle", 20.0)]).is_err());
    }

    #[test]
    fn readings_edit_like_studio() {
        let engine = Engine::new().unwrap();
        let doc = Engine::sample_document();
        let d = engine.side(&doc, "it").unwrap();
        assert!(d.prims.iter().any(|p| p.legacy), "the BB drop group is marked");
        assert!(d.nodes.iter().any(|n| n.id == "head") && d.nodes.iter().all(|n| !n.id.starts_with("component/")));
        assert!(d.parts.iter().any(|p| p.id == "down_tube" && p.diameter > 30.0));
        let mut report = Vec::new();
        for row in bikecraft_presentation::standard_dimensions::readings(&d.scene) {
            let editable = Engine::editable(&d.scene, &doc, row.id);
            let step = if bikecraft_presentation::standard_dimensions::is_angle(row.id) { 0.5 } else { 5.0 };
            let result = engine.set_reading(&doc, &d.scene, row.id, row.value + step);
            match (editable, result) {
                (true, Ok(next)) => {
                    let after = engine.side(&next, "it").unwrap();
                    let got = bikecraft_presentation::standard_dimensions::readings(&after.scene)
                        .into_iter()
                        .find(|r| r.id == row.id)
                        .unwrap()
                        .value;
                    assert!((got - row.value - step).abs() < 0.01, "{}: {} -> {got}, wanted {}", row.id, row.value, row.value + step);
                    report.push(row.id);
                }
                (false, Err(_)) => {}
                (e, r) => panic!("{}: editable {e} but {:?}", row.id, r.map(|_| ())),
            }
        }
        assert!(report.len() >= 10, "{report:?}");
        let head = d.nodes.iter().find(|n| n.id == "head").unwrap();
        let next = engine.move_node(&doc, &d.scene, "head", [head.xy[0] as f64 + 10.0, head.xy[1] as f64]).unwrap();
        let after = engine.side(&next, "it").unwrap();
        let moved = after.nodes.iter().find(|n| n.id == "head").unwrap();
        assert!((moved.xy[0] - head.xy[0] - 10.0).abs() < 0.05, "{:?} -> {:?}", head.xy, moved.xy);
        // Primary fields: ground reach and stack set together.
        let next = engine.set_values(&doc, &d.scene, &[("reach", 380.0), ("stack", 610.0)]).unwrap();
        let after = engine.side(&next, "it").unwrap();
        assert!((Engine::shown_value(&after, "reach").unwrap() - 380.0).abs() < 0.01);
        assert!((Engine::shown_value(&after, "stack").unwrap() - 610.0).abs() < 0.01);
    }

    #[test]
    fn starters_and_new_projects() {
        let engine = Engine::new().unwrap();
        let starters = engine.starters();
        assert!(starters.iter().any(|s| s.id == "road"), "{starters:?}");
        let doc = engine.new_project("gravel", "it").unwrap();
        let d = engine.side(&doc, "it").unwrap();
        assert_eq!(d.name, "Gravel");
        let next = engine.set_geometry(&doc, &[("reach", d.reach + 5.0)]).unwrap();
        assert!((engine.side(&next, "it").unwrap().reach - d.reach - 5.0).abs() < 0.01);
    }
}
