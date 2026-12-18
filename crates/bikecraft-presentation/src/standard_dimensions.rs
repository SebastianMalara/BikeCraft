//! Standard dimension readings: Studio's `standard-dimensions.js`.
//!
//! - [`readings`] (`standardReadings`): the 16 readings of a solved side
//!   preview, with their measured points, kinds, lanes and datum pairs.
//! - [`chosen`] (`chosen`): the readings the user's choice keeps, with the
//!   steps of the document's `dimension_layout`.
//! - [`with_standard_annotations`] (`withStandardAnnotations`,
//!   `readingAnnotation`): a document copy carrying the readings as drawing
//!   annotations, which `sheet::from_payload` and the DXF draw at sheet scale.
//! - [`layout`], [`with_layout`], [`with_step`], [`reset_layout`]: the
//!   `frame.dimension_layout` edits behind dragging a reading and "Reset layout".
//! - [`place`] (`drawStandards`): where the lines and labels go on a screen of a
//!   given size, clear of the drawing's blockers and of each other; [`layers`]
//!   turns the result into Studio's three SVG layers.
//!
//! Lengths are drawing units (mm, y down) for readings and CSS pixels for
//! placement, exactly as in Studio.

/// The box type of [`Placement::blockers`] and [`Placed::rect`] (CSS px).
pub use crate::svg_tree::Rect;
use crate::svg_tree::{js_number, Element, Node};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

/// How a reading measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Horizontal,
    Vertical,
    Aligned,
    Angle,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::Aligned => "aligned",
            Self::Angle => "angle",
        }
    }
}

/// The datum pair an annotation with the same meaning uses (`datumPair`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// `horizontal`, `vertical`, `aligned` or `inclination`.
    pub kind: &'static str,
    pub a: &'static str,
    pub b: &'static str,
}

/// One reading: its value (mm or degrees) and two points in drawing units.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub id: &'static str,
    pub value: f64,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub kind: Kind,
    /// The preferred distance of the dimension line on screen, in CSS px.
    pub lane: f64,
    pub pair: Option<Pair>,
    /// The step of the document's layout (`dimension_layout[id]`).
    pub step: Option<i64>,
}

/// (id, code on the drawing, message key of the full name), in Studio's order.
pub const LABELS: [(&str, &str, &str); 16] = [
    (
        "effective_top_tube",
        "ETT",
        "drawing.standardDimensions.virtualTop",
    ),
    ("top_tube", "TT", "drawing.standardDimensions.topChord"),
    ("stack", "Stack", "geometry.field.stack"),
    ("reach", "Reach", "geometry.field.reach"),
    ("seat_length", "ST", "geometry.field.seat_length"),
    ("head_length", "HT", "geometry.field.head_length"),
    (
        "lower_headset_stack",
        "LHS",
        "geometry.field.lower_headset_stack",
    ),
    ("fork_length", "A-C", "geometry.field.fork_length"),
    ("fork_offset", "Rake", "geometry.field.fork_offset"),
    ("bb_drop", "BBD", "geometry.field.bb_drop"),
    ("chainstay", "CS", "geometry.field.chainstay"),
    ("wheelbase", "WB", "drawing.standardDimensions.wheelbase"),
    ("front_center", "FC", "geometry.field.front_center"),
    ("trail", "Trail", "metrics.trail"),
    ("seat_angle", "SA", "geometry.field.seat_angle"),
    ("head_angle", "HA", "geometry.field.head_angle"),
];

/// The groups of the drawing settings dialog.
pub const GROUPS: [(&str, &[&str]); 3] = [
    (
        "fit",
        &["stack", "reach", "effective_top_tube", "seat_angle"],
    ),
    (
        "frame",
        &[
            "top_tube",
            "seat_length",
            "bb_drop",
            "chainstay",
            "wheelbase",
        ],
    ),
    (
        "frontEnd",
        &[
            "head_length",
            "head_angle",
            "lower_headset_stack",
            "fork_length",
            "fork_offset",
            "front_center",
            "trail",
        ],
    ),
];

/// The readings a phone shows.
pub const PHONE_KEYS: [&str; 6] = [
    "stack",
    "reach",
    "bb_drop",
    "wheelbase",
    "seat_angle",
    "head_angle",
];

/// Most annotations a document carries.
pub const MAX_ANNOTATIONS: usize = 40;
/// Lane spacing on screen and on the sheet, and the layout limit.
pub const GRID_STEP: f64 = 22.;
pub const SHEET_STEP: f64 = 30.;
pub const LAYOUT_LIMIT: i64 = 20;

const LANGUAGES: [&str; 6] = ["it", "en", "de", "es", "fr", "pt"];
const MESSAGES: [(&str, [&str; 6]); 17] = [
    ("drawing.standardDimensions.virtualTop", ["Orizzontale virtuale", "Virtual top tube", "Virtuelles Oberrohr", "Tubo superior virtual", "Tube supérieur virtuel", "Tubo superior virtual"]),
    ("drawing.standardDimensions.topChord", ["Orizzontale c–c", "Top tube c–c", "Oberrohr M–M", "Tubo superior c–c", "Tube supérieur c–c", "Tubo superior c–c"]),
    ("geometry.field.stack", ["Stack", "Stack", "Stack", "Stack", "Stack", "Stack"]),
    ("geometry.field.reach", ["Reach", "Reach", "Reach", "Reach", "Reach", "Reach"]),
    ("geometry.field.seat_length", ["Lunghezza piantone", "Seat tube length", "Sitzrohrlänge", "Longitud del tubo del sillín", "Longueur du tube de selle", "Comprimento do tubo do selim"]),
    ("geometry.field.head_length", ["Tubo sterzo", "Head tube length", "Steuerrohrlänge", "Longitud del tubo de dirección", "Longueur de la douille de direction", "Comprimento do tubo da direção"]),
    ("geometry.field.lower_headset_stack", ["Stack serie sterzo inferiore", "Lower headset stack", "Untere Steuersatzhöhe", "Altura inferior de la dirección", "Hauteur du jeu de direction inférieur", "Altura inferior da caixa de direção"]),
    ("geometry.field.fork_length", ["Asse-corona", "Axle to crown", "Achse bis Gabelkrone", "Distancia del eje a la corona", "Distance axe–té de fourche", "Distância do eixo à coroa"]),
    ("geometry.field.fork_offset", ["Offset forcella", "Fork offset", "Gabelversatz", "Avance de la horquilla", "Déport de fourche", "Desvio da forqueta"]),
    ("geometry.field.bb_drop", ["Drop movimento", "BB drop", "Tretlagerabsenkung", "Caída del pedalier", "Abaissement du pédalier", "Desnível do movimento pedaleiro"]),
    ("geometry.field.chainstay", ["Carro diretto", "Direct chainstay length", "Direkte Kettenstrebenlänge", "Longitud directa de las vainas", "Longueur directe des bases", "Comprimento direto das escoras inferiores"]),
    ("drawing.standardDimensions.wheelbase", ["Passo", "Wheelbase", "Radstand", "Distancia entre ejes", "Empattement", "Distância entre eixos"]),
    ("geometry.field.front_center", ["Avancentro orizzontale", "Horizontal front-centre", "Horizontale Vorderbaulänge", "Distancia horizontal del pedalier al eje delantero", "Distance horizontale du pédalier à l’axe avant", "Distância horizontal do movimento pedaleiro ao eixo dianteiro"]),
    ("metrics.trail", ["Avancorsa (trail)", "Trail", "Nachlauf", "Avance", "Chasse", "Avanço da direção"]),
    ("geometry.field.seat_angle", ["Angolo sella (corda)", "Seat angle (chord)", "Sitzwinkel (Sehne)", "Ángulo del tubo del sillín (recta entre extremos)", "Angle du tube de selle (corde)", "Ângulo do tubo do selim (corda)"]),
    ("geometry.field.head_angle", ["Angolo sterzo", "Head angle", "Lenkwinkel", "Ángulo de dirección", "Angle de direction", "Ângulo da direção"]),
    ("export.svgDescription", ["Disegno statico esportato da BikeCraft Studio. Lunghezze in millimetri, angoli in gradi; 1 unità SVG = 1 mm.", "Static drawing exported from BikeCraft Studio. Lengths in millimetres, angles in degrees; 1 SVG unit = 1 mm.", "Statische Zeichnung aus BikeCraft Studio. Längen in Millimetern, Winkel in Grad; 1 SVG-Einheit = 1 mm.", "Dibujo estático exportado desde BikeCraft Studio. Longitudes en milímetros, ángulos en grados; 1 unidad SVG = 1 mm.", "Dessin statique exporté depuis BikeCraft Studio. Longueurs en millimètres, angles en degrés ; 1 unité SVG = 1 mm.", "Desenho estático exportado do BikeCraft Studio. Comprimentos em milímetros, ângulos em graus; 1 unidade SVG = 1 mm."]),
];

/// Studio's text for a message key used here, in `language` (Italian fallback).
pub fn text(key: &str, language: &str) -> &'static str {
    let index = LANGUAGES.iter().position(|l| *l == language).unwrap_or(0);
    MESSAGES
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, texts)| texts[index])
}

/// The code drawn on the reading ("Stack", "HA").
pub fn code(id: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == id).map_or("?", |l| l.1)
}

/// The message key of the reading's full name.
pub fn message(id: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == id).map_or("", |l| l.2)
}

pub fn is_angle(id: &str) -> bool {
    id.ends_with("_angle")
}

/// JavaScript's `Math.round`: halves go up.
pub(crate) fn js_round(x: f64) -> f64 {
    if x - x.floor() == 0.5 {
        x.ceil()
    } else {
        x.round()
    }
}

/// Studio's `number(value, digits)`: up to `digits` decimals, trailing zeros
/// dropped, halves away from zero, no grouping, the language's decimal mark.
pub fn number(value: f64, digits: usize, language: &str) -> String {
    let scale = 10f64.powi(digits as i32);
    let scaled = value * scale;
    let exact_half = (scaled - scaled.trunc()).abs() == 0.5 && scaled / scale == value;
    let mut text = if exact_half {
        let rounded = scaled.trunc() + scaled.signum();
        format!("{:.*}", digits, rounded / scale)
    } else {
        format!("{value:.digits$}")
    };
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" {
        return "0".into();
    }
    if language == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}

/// The label drawn on a reading: its code and value ("Stack 604.2", "HA 68.87°").
pub fn label(id: &str, value: f64, language: &str) -> String {
    let value = number(value, if id == "head_angle" { 2 } else { 1 }, language);
    format!(
        "{} {value}{}",
        code(id),
        if is_angle(id) { "°" } else { "" }
    )
}

/// The accessible description: the full name and value with its unit.
pub fn description(id: &str, value: f64, language: &str) -> String {
    let value = number(value, if id == "head_angle" { 2 } else { 1 }, language);
    format!(
        "{} {value}{}",
        text(message(id), language),
        if is_angle(id) { "°" } else { " mm" }
    )
}

/// JavaScript truthiness of a JSON value.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0. && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn finite(value: &Value) -> Option<f64> {
    value.as_f64().filter(|x| x.is_finite())
}

/// The readings of a solved side preview (`standardReadings`), without the ones
/// lacking a finite value or a point. The old reference-frame studies only
/// expose a wheelbase between the wheels their SVG draws.
pub fn readings(scene: &Value) -> Vec<Reading> {
    let g = &scene["ground_controls"];
    let spec = &scene["effective_geometry"];
    let metrics = &scene["metrics"];
    let xy = |key: &str| -> Option<[f64; 2]> {
        let p = scene["ground_points"][key].as_array()?;
        Some([p.first()?.as_f64()?, -p.get(2)?.as_f64()?])
    };
    let row =
        |id, value: Option<f64>, a: Option<[f64; 2]>, b: Option<[f64; 2]>, kind, lane, pair| {
            Some(Reading {
                id,
                value: value?,
                a: a?,
                b: b?,
                kind,
                lane,
                pair,
                step: None,
            })
        };
    let datum = |kind, a, b| Some(Pair { kind, a, b });
    use Kind::*;
    if truthy(&scene["reference_frame_controls"]) {
        let mut hubs: Vec<[f64; 2]> = scene["svg"]
            .as_str()
            .and_then(|svg| crate::svg_tree::parse(svg).ok())
            .map(|svg| {
                svg.select_str("[data-special-wheel]")
                    .iter()
                    .map(|path| {
                        let wheel = svg.at(path);
                        let n = |k| {
                            wheel
                                .get(k)
                                .and_then(|v| v.trim().parse().ok())
                                .unwrap_or(f64::NAN)
                        };
                        [n("cx"), n("cy")]
                    })
                    .collect()
            })
            .unwrap_or_default();
        hubs.sort_by(|a, b| a[0].total_cmp(&b[0]));
        return row(
            "wheelbase",
            finite(&metrics["wheelbase"]),
            hubs.first().copied(),
            hubs.last().copied(),
            Horizontal,
            75.,
            None,
        )
        .into_iter()
        .collect();
    }
    let (Some(bb), Some(head), Some(lower), Some(seat), Some(rear), Some(front), Some(crown)) = (
        xy("bb"),
        xy("head_top"),
        xy("head_bottom"),
        xy("seat_top"),
        xy("rear_axle"),
        xy("front_axle"),
        xy("fork_crown"),
    ) else {
        return Vec::new();
    };
    let chord = &scene["editable_parts"]["top_tube"]["side"];
    let chord_point = |i: usize| -> Option<[f64; 2]> {
        let p = chord["points"].get(i)?.as_array()?;
        Some([p.first()?.as_f64()?, p.get(1)?.as_f64()?])
    };
    let ground = finite(&metrics["bb_height_mm"]);
    let trail = finite(&metrics["trail_mm"]);
    let rake_length = (head[0] - lower[0]).hypot(head[1] - lower[1]);
    let offset = finite(&spec["fork_offset"]);
    // The witness runs perpendicular to the steering axis, using the solved rake.
    let rake = offset.map(|o| {
        [
            front[0] - (lower[1] - head[1]) / rake_length * o,
            front[1] + (lower[0] - head[0]) / rake_length * o,
        ]
    });
    let cargo = truthy(&spec["front_cargo"]);
    let tandem = truthy(&spec["tandem_variant"]);
    let fit = !(cargo || tandem);
    let ett = finite(&g["effective_top_tube"]);
    [
        row(
            "wheelbase",
            finite(&metrics["wheelbase"]),
            Some(rear),
            Some(front),
            Horizontal,
            155.,
            datum("horizontal", "rear_axle", "front_axle"),
        ),
        row(
            "stack",
            finite(&g["stack"]).filter(|_| fit),
            Some(bb),
            Some(head),
            Vertical,
            -115.,
            datum("vertical", "bb", "head_top"),
        ),
        row(
            "reach",
            finite(&g["reach"]).filter(|_| fit),
            Some(bb),
            Some(head),
            Horizontal,
            -62.,
            datum("horizontal", "bb", "head_top"),
        ),
        row(
            "bb_drop",
            finite(&g["bb_drop"]),
            Some(bb),
            Some(rear),
            Vertical,
            18.,
            datum("vertical", "bb", "rear_axle"),
        ),
        row(
            "front_center",
            finite(&g["front_center"]),
            Some(bb),
            Some(front),
            Horizontal,
            48.,
            datum("horizontal", "bb", "front_axle"),
        ),
        row(
            "chainstay",
            finite(&spec["chainstay"]).filter(|_| !tandem),
            Some(rear),
            Some(bb),
            Aligned,
            26.,
            datum("aligned", "rear_axle", "bb"),
        ),
        row(
            "effective_top_tube",
            ett.filter(|_| fit),
            ett.map(|e| [head[0] - e, head[1]]),
            Some(head),
            Horizontal,
            -38.,
            None,
        ),
        row(
            "top_tube",
            finite(&chord["length"]).filter(|_| fit),
            chord_point(0),
            chord_point(1),
            Aligned,
            -32.,
            datum("aligned", "top_seat_joint", "top_head_joint"),
        ),
        row(
            "seat_length",
            finite(&spec["seat_length"]),
            Some(bb),
            Some(seat),
            Aligned,
            -93.,
            datum("aligned", "bb", "seat_top"),
        ),
        row(
            "head_length",
            finite(&spec["head_length"]),
            Some(head),
            Some(lower),
            Aligned,
            -46.,
            datum("aligned", "head_top", "head_bottom"),
        ),
        row(
            "lower_headset_stack",
            finite(&spec["lower_headset_stack"]),
            Some(lower),
            Some(crown),
            Aligned,
            -87.,
            datum("aligned", "head_bottom", "fork_crown"),
        ),
        row(
            "fork_length",
            finite(&spec["fork_length"]),
            Some(crown),
            Some(front),
            Aligned,
            -52.,
            datum("aligned", "fork_crown", "front_axle"),
        ),
        row("fork_offset", offset, rake, Some(front), Aligned, 29., None),
        row(
            "trail",
            trail,
            ground.map(|g| [front[0], g]),
            ground.zip(trail).map(|(g, t)| [front[0] + t, g]),
            Horizontal,
            -30.,
            None,
        ),
        row(
            "seat_angle",
            finite(&g["seat_angle"]),
            Some(bb),
            Some(seat),
            Angle,
            -65.,
            None,
        ),
        row(
            "head_angle",
            finite(&g["head_angle"]),
            Some(lower),
            Some(head),
            Angle,
            78.,
            datum("inclination", "head_bottom", "head_top"),
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Whether a drawing annotation measures the same thing as a reading
/// (`sameReading`): the same kind between the same two datums.
pub fn same_reading(reading: &Reading, annotation: &Value) -> bool {
    let Some(pair) = reading.pair else {
        return false;
    };
    let anchors = annotation["anchors"].as_array();
    if annotation["kind"] != pair.kind || anchors.is_none_or(|a| a.len() != 2) {
        return false;
    }
    let keys: Vec<Option<&str>> = anchors
        .unwrap()
        .iter()
        .map(|a| {
            (a["kind"] == "datum")
                .then(|| a["datum"].as_str())
                .flatten()
        })
        .collect();
    (keys[0] == Some(pair.a) && keys[1] == Some(pair.b))
        || (keys[0] == Some(pair.b) && keys[1] == Some(pair.a))
}

fn frame(document: &Value) -> &Value {
    document
        .get("frame")
        .filter(|f| !f.is_null())
        .unwrap_or(document)
}

/// The document's dimension layout (`projectLayout`): reading id → step.
pub fn layout(document: &Value) -> Map<String, Value> {
    frame(document)["dimension_layout"]
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// A copy of the document with `layout` as its dimension layout; an empty
/// layout removes the field (`commit`). Apply it as one document edit.
pub fn with_layout(document: &Value, layout: Map<String, Value>) -> Value {
    let mut copy = document.clone();
    let target = if copy.get("frame").is_some_and(|f| !f.is_null()) {
        &mut copy["frame"]
    } else {
        &mut copy
    };
    if let Some(object) = target.as_object_mut() {
        if layout.is_empty() {
            object.remove("dimension_layout");
        } else {
            object.insert("dimension_layout".into(), Value::Object(layout));
        }
    }
    copy
}

/// A copy with one reading moved to `step` (a drag or an arrow key).
pub fn with_step(document: &Value, id: &str, step: i64) -> Value {
    let mut steps = layout(document);
    steps.insert(id.into(), json!(step.clamp(-LAYOUT_LIMIT, LAYOUT_LIMIT)));
    with_layout(document, steps)
}

/// "Reset layout": a copy without `dimension_layout`.
pub fn reset_layout(document: &Value) -> Value {
    with_layout(document, Map::new())
}

/// The user's choice of readings (Studio keeps it in its preferences).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The "Standard dimensions" switch.
    pub active: bool,
    /// Reading ids switched off in the drawing settings.
    pub hidden: BTreeSet<String>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            active: true,
            hidden: BTreeSet::new(),
        }
    }
}

/// The readings an export carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub active: bool,
    /// Whether the view is the side view (the only one with readings).
    pub side: bool,
    pub rows: Vec<Reading>,
    /// The ground height under the BB (`metrics.bb_height_mm`).
    pub ground: Option<f64>,
    /// Codes of the readings switched off.
    pub hidden: Vec<&'static str>,
}

/// The drawing annotations the drawing resolved (`status: resolved`).
fn resolved_annotations(scene: &Value) -> Vec<&Value> {
    let resolved = |id: &Value| {
        scene["drawing"]["annotations"]
            .as_array()
            .is_some_and(|rows| {
                rows.iter()
                    .any(|row| row["id"] == *id && row["status"] == "resolved")
            })
    };
    frame(&scene["document"])["drawing_annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|annotation| resolved(&annotation["id"]))
        .collect()
}

/// The readings the choice keeps for an export (`chosen`): every reading not
/// switched off and not already drawn by an added dimension of the same
/// meaning, each with its layout step. Only the side view has readings.
pub fn chosen(scene: &Value, view: &str, choice: &Choice) -> Chosen {
    if view != "side" {
        return Chosen {
            active: choice.active,
            side: false,
            rows: Vec::new(),
            ground: None,
            hidden: Vec::new(),
        };
    }
    let all = readings(scene);
    let custom = resolved_annotations(scene);
    let steps = layout(&scene["document"]);
    let mut rows: Vec<Reading> = if choice.active {
        all.iter()
            .filter(|row| {
                !choice.hidden.contains(row.id) && !custom.iter().any(|a| same_reading(row, a))
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    for row in &mut rows {
        row.step = steps.get(row.id).and_then(Value::as_i64);
    }
    Chosen {
        active: choice.active,
        side: true,
        rows,
        ground: finite(&scene["metrics"]["bb_height_mm"]),
        hidden: all
            .iter()
            .filter(|row| choice.active && choice.hidden.contains(row.id))
            .map(|row| code(row.id))
            .collect(),
    }
}

/// Whether the drawing's own BB reading (`[data-view-part=dimensions]`) is
/// replaced by the standard set on screen (`data-standard-replaced`).
pub fn replaces_drawing_drop(scene: &Value, choice: &Choice) -> bool {
    let custom = resolved_annotations(scene);
    choice.active
        || readings(scene)
            .iter()
            .find(|row| row.id == "bb_drop")
            .is_some_and(|drop| custom.iter().any(|a| same_reading(drop, a)))
}

/// The readings shown on the live screen (`refresh`): the chosen ones, only
/// when the drawing's dimensions are visible, the phone subset on a phone.
pub fn on_screen(
    scene: &Value,
    view: &str,
    choice: &Choice,
    dimensions_visible: bool,
    phone: bool,
) -> Vec<Reading> {
    if !dimensions_visible {
        return Vec::new();
    }
    let mut rows = chosen(scene, view, choice).rows;
    if phone {
        rows.retain(|row| PHONE_KEYS.contains(&row.id));
    }
    rows
}

fn json_number(value: f64) -> Value {
    if value == 0. {
        return json!(0);
    }
    if value.fract() == 0. && value.abs() < 9e15 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn round3(value: f64) -> f64 {
    js_round(value * 1000.) / 1000.
}

fn point_anchor([x, y]: [f64; 2]) -> Value {
    json!({"kind":"point", "x_mm": json_number(round3(x)), "z_mm": json_number(round3(-y))})
}

fn datum_anchors(pair: Pair) -> Value {
    json!([{"kind":"datum","datum":pair.a}, {"kind":"datum","datum":pair.b}])
}

/// The fixed sheet lanes in drawing units (`sheetLines`).
fn sheet_line(id: &str, a: [f64; 2], b: [f64; 2], ground: f64) -> Option<(char, f64)> {
    Some(match id {
        "wheelbase" => ('y', ground + 80.),
        "front_center" => ('y', ground + 45.),
        "trail" => ('y', ground + 15.),
        "reach" => ('y', a[1].min(b[1]) - 75.),
        "effective_top_tube" => ('y', a[1].min(b[1]) - 35.),
        "stack" => ('x', a[0].max(b[0]) + 200.),
        "bb_drop" => ('x', a[0].min(b[0]) - 35.),
        "fork_length" => ('s', -60.),
        "lower_headset_stack" => ('s', 130.),
        _ => return None,
    })
}

/// A reading as a drawing annotation (`readingAnnotation`).
pub fn reading_annotation(row: &Reading, ground: Option<f64>) -> Value {
    let id = format!("standard-{}", row.id.replace('_', "-"));
    let label = code(row.id);
    let (a, b) = (row.a, row.b);
    let step = row.step.unwrap_or(0) as f64;
    if row.kind == Kind::Angle {
        let (vertex, end, radius) = if row.id == "seat_angle" {
            ("bb", "seat_top", 110.)
        } else {
            ("head_bottom", "head_top", 85.)
        };
        // The angle opens from the horizontal behind the vertex, as BikeCraft reads it.
        return json!({"id": id, "kind": "angle", "label": label, "offset_mm": json_number((radius + step * SHEET_STEP).clamp(15., 500.)),
            "anchors": [point_anchor([a[0] - 100., a[1]]), {"kind":"datum","datum":vertex}, {"kind":"datum","datum":end}]});
    }
    let kind = row.pair.map_or(row.kind.as_str(), |pair| pair.kind);
    let anchors = row
        .pair
        .map_or_else(|| json!([point_anchor(a), point_anchor(b)]), datum_anchors);
    let lane = ground.and_then(|ground| sheet_line(row.id, a, b, ground));
    let mut offset = match kind {
        "horizontal" => {
            let line = match lane {
                Some(('y', y)) => y,
                _ => {
                    (if row.lane < 0. {
                        a[1].min(b[1])
                    } else {
                        a[1].max(b[1])
                    }) + row.lane
                }
            };
            (a[1] + b[1]) / 2. - line
        }
        "vertical" => {
            let line = match lane {
                Some(('x', x)) => x,
                _ => {
                    (if row.lane < 0. {
                        a[0].min(b[0])
                    } else {
                        a[0].max(b[0])
                    }) + row.lane
                }
            };
            line - (a[0] + b[0]) / 2.
        }
        _ => match lane {
            Some(('s', side)) => side,
            _ => -row.lane,
        },
    };
    offset += step * SHEET_STEP * if kind == "vertical" { 1. } else { -1. };
    json!({"id": id, "kind": kind, "label": label, "anchors": anchors, "offset_mm": json_number(round3(offset.clamp(-2000., 2000.)))})
}

/// A document copy carrying the readings as drawing annotations.
#[derive(Clone, Debug, PartialEq)]
pub struct StandardDocument {
    pub document: Value,
    /// Codes of the readings included.
    pub codes: Vec<&'static str>,
    /// Codes left out because the document already has 40 annotations.
    pub excluded: Vec<&'static str>,
}

/// `withStandardAnnotations`: the readings become annotations of a copy of the
/// document, after its own, up to 40 in all. `sheet::from_payload` and
/// `dxf_source` take the copy unchanged.
pub fn with_standard_annotations(
    document: &Value,
    rows: &[Reading],
    ground: Option<f64>,
) -> StandardDocument {
    let mut copy = document.clone();
    let assembly = truthy(&copy["assembly_version"]);
    let target = if assembly {
        &mut copy["frame"]
    } else {
        &mut copy
    };
    let existing: Vec<Value> = target["drawing_annotations"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let room = MAX_ANNOTATIONS.saturating_sub(existing.len());
    let (included, excluded) = rows.split_at(room.min(rows.len()));
    if !included.is_empty() {
        let mut all = existing;
        all.extend(included.iter().map(|row| reading_annotation(row, ground)));
        target["drawing_annotations"] = Value::Array(all);
    }
    StandardDocument {
        document: copy,
        codes: included.iter().map(|row| code(row.id)).collect(),
        excluded: excluded.iter().map(|row| code(row.id)).collect(),
    }
}

/// What an export carries (`exportStandards`): the document with the readings
/// as annotations and the codes to report. `drawn` lists the readings the
/// drawing export placed (the DXF carries those); `None` means every chosen
/// reading (the sheet has room for all of them).
pub fn export_standards(
    document: &Value,
    chosen: &Chosen,
    drawn: Option<&[&str]>,
) -> (StandardDocument, Vec<&'static str>) {
    let rows: Vec<Reading> = match drawn {
        Some(ids) => chosen
            .rows
            .iter()
            .filter(|row| ids.contains(&row.id))
            .cloned()
            .collect(),
        None => chosen.rows.clone(),
    };
    let result = with_standard_annotations(document, &rows, chosen.ground);
    let left = drawn.map_or_else(Vec::new, |ids| {
        chosen
            .rows
            .iter()
            .filter(|row| !ids.contains(&row.id))
            .map(|row| code(row.id))
            .collect()
    });
    let mut excluded = chosen.hidden.clone();
    excluded.extend(left);
    excluded.extend(result.excluded.iter().copied());
    (result, excluded)
}

// ---------------------------------------------------------------------------
// Screen placement (`drawStandards`).

/// The SVG element on screen: its CSS size and the matrix from drawing units to
/// CSS px relative to its top-left corner (`getScreenCTM` with a uniform
/// scale `a` and translation `e`, `f`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub e: f64,
    pub f: f64,
}

impl Screen {
    /// The screen of an SVG of `width` × `height` CSS px showing `view_box`
    /// (`xMidYMid meet`, the default).
    pub fn fit(width: f64, height: f64, view_box: [f64; 4]) -> Self {
        let scale = (width / view_box[2]).min(height / view_box[3]);
        Self {
            width,
            height,
            scale,
            e: (width - view_box[2] * scale) / 2. - view_box[0] * scale,
            f: (height - view_box[3] * scale) / 2. - view_box[1] * scale,
        }
    }

    pub fn point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [x * self.scale + self.e, y * self.scale + self.f]
    }

    /// The layers' transform back to drawing units.
    pub fn layer_transform(&self) -> String {
        format!(
            "translate({} {}) scale({})",
            js_number(-self.e / self.scale),
            js_number(-self.f / self.scale),
            js_number(1. / self.scale)
        )
    }
}

/// Text size of the readings: 12 px, or 15 px with "Larger editor text".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadingSize {
    pub font: f64,
    pub height: f64,
    pub baseline: f64,
}

impl ReadingSize {
    pub fn new(large_text: bool) -> Self {
        if large_text {
            Self {
                font: 15.,
                height: 23.,
                baseline: 16.5,
            }
        } else {
            Self {
                font: 12.,
                height: 19.,
                baseline: 13.5,
            }
        }
    }
}

/// A reading placed on screen, in CSS px.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: &'static str,
    pub value: f64,
    pub kind: Kind,
    pub label: String,
    pub description: String,
    /// The label box.
    pub rect: Rect,
    /// The witness and dimension lines, ticks and leader (SVG path data).
    pub path: String,
    /// The draggable part of the line (SVG path data).
    pub grip: String,
    /// The drag direction on screen, the lane step and its range.
    pub axis: [f64; 2],
    pub step: i64,
    pub spacing: f64,
    pub min: i64,
    pub max: i64,
}

fn offset([x, y]: [f64; 2], [dx, dy]: [f64; 2], amount: f64) -> [f64; 2] {
    [x + dx * amount, y + dy * amount]
}

fn midpoint(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.]
}

fn pt([x, y]: [f64; 2]) -> String {
    format!("{},{}", js_number(x), js_number(y))
}

fn dimension_axis(kind: Kind, a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = nonzero(dx.hypot(dy));
    match kind {
        Kind::Horizontal => [0., 1.],
        Kind::Vertical => [1., 0.],
        Kind::Angle => {
            let bisector = [dx / length - 1., dy / length];
            let radius = nonzero(bisector[0].hypot(bisector[1]));
            [bisector[0] / radius, bisector[1] / radius]
        }
        Kind::Aligned => [-dy / length, dx / length],
    }
}

/// JavaScript's `x || 1` for lengths.
fn nonzero(x: f64) -> f64 {
    if x == 0. || x.is_nan() {
        1.
    } else {
        x
    }
}

fn lane_distance(kind: Kind, a: [f64; 2], b: [f64; 2], lane: f64) -> f64 {
    let sign = if lane > 0. {
        1.
    } else if lane < 0. {
        -1.
    } else {
        0.
    };
    match kind {
        Kind::Horizontal => lane + sign * (b[1] - a[1]).abs() / 2.,
        Kind::Vertical => lane + sign * (b[0] - a[0]).abs() / 2.,
        _ => lane,
    }
}

struct Witness {
    path: String,
    grip: String,
    center: [f64; 2],
    connection: [f64; 2],
}

fn dimension_line(
    kind: Kind,
    a: [f64; 2],
    b: [f64; 2],
    distance: f64,
    axis: [f64; 2],
    step: i64,
) -> Witness {
    let middle = midpoint(a, b);
    if kind == Kind::Angle {
        let radius = 26. + step as f64 * GRID_STEP / 2.;
        let length = nonzero((b[0] - a[0]).hypot(b[1] - a[1]));
        let tip = offset(a, [(b[0] - a[0]) / length, (b[1] - a[1]) / length], radius);
        let start = [a[0] - radius, a[1]];
        let sweep = if b[1] < a[1] { 1 } else { 0 };
        let r = js_number(radius);
        let grip = format!("M {} A {r},{r} 0 0 {sweep} {}", pt(start), pt(tip));
        return Witness {
            path: grip.clone(),
            grip,
            connection: offset(a, axis, radius),
            center: offset(
                [a[0] + distance, a[1] - 22.],
                axis,
                step as f64 * GRID_STEP / 2.,
            ),
        };
    }
    let actual = offset(middle, axis, distance);
    let (start, end) = match kind {
        Kind::Horizontal => ([a[0], actual[1]], [b[0], actual[1]]),
        Kind::Vertical => ([actual[0], a[1]], [actual[0], b[1]]),
        _ => (offset(a, axis, distance), offset(b, axis, distance)),
    };
    let tick = |p| {
        format!(
            "M {} L {}",
            pt(offset(p, axis, -3.)),
            pt(offset(p, axis, 3.))
        )
    };
    Witness {
        path: format!(
            "M {} L {} L {} L {} {} {}",
            pt(a),
            pt(start),
            pt(end),
            pt(b),
            tick(start),
            tick(end)
        ),
        grip: format!("M {} L {}", pt(start), pt(end)),
        center: actual,
        connection: actual,
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// Everything `place` needs besides the readings.
pub struct Placement<'a> {
    pub screen: Screen,
    /// Boxes the labels must stay clear of, in CSS px (see
    /// `export_variant::blockers`).
    pub blockers: Vec<Rect>,
    /// The width of a label in CSS px at `600 <font>px system-ui`.
    pub text_width: &'a dyn Fn(&str) -> f64,
    pub narrow: bool,
    pub large_text: bool,
    pub language: &'a str,
    /// A reading being dragged and its step.
    pub drag: Option<(&'a str, i64)>,
}

/// Place the readings on screen (`drawStandards`): each label in the first lane
/// and shift where it is inside the screen and clear of the blockers and the
/// labels before it, else in the nearest clear spot with a leader; a reading
/// with no room at all is left out.
pub fn place(rows: &[Reading], placement: &Placement) -> Vec<Placed> {
    let screen = placement.screen;
    let (canvas_w, canvas_h) = (screen.width, screen.height);
    let mut blockers = placement.blockers.clone();
    let fit = |b: &Rect, blockers: &[Rect]| {
        b.left >= 5.
            && b.top >= 5.
            && b.right <= canvas_w - 5.
            && b.bottom <= canvas_h - 5.
            && blockers.iter().all(|o| !overlaps(b, o))
    };
    let size = ReadingSize::new(placement.large_text);
    let mut out = Vec::new();
    for row in rows {
        let angle = row.kind == Kind::Angle;
        let label = label(row.id, row.value, placement.language);
        let description = description(row.id, row.value, placement.language);
        let width = (placement.text_width)(&label).ceil() + 10.;
        let height = size.height;
        let box_at = |[x, y]: [f64; 2]| Rect {
            left: x - width / 2.,
            right: x + width / 2.,
            top: y - height / 2.,
            bottom: y + height / 2.,
        };
        let (a, b) = (screen.point(row.a), screen.point(row.b));
        let lane = row.lane * if placement.narrow { 0.45 } else { 1. };
        let mut distances: Vec<f64> = [0., 1., -1., 2., -2., 3., -3., 4., -4.]
            .iter()
            .map(|step| lane + step * GRID_STEP)
            .collect();
        distances.extend([-lane, -lane + GRID_STEP, -lane - GRID_STEP]);
        let axis = dimension_axis(row.kind, a, b);
        let base = lane_distance(row.kind, a, b, lane);
        let spacing = if angle { GRID_STEP / 2. } else { GRID_STEP };
        let at_step = |step: i64| {
            dimension_line(
                row.kind,
                a,
                b,
                if angle {
                    lane
                } else {
                    base + spacing * step as f64
                },
                axis,
                step,
            )
        };
        let requested = match placement.drag {
            Some((id, step)) if id == row.id => Some(step),
            _ => row.step,
        };
        let (mut min, mut max) = (if angle { -1 } else { -LAYOUT_LIMIT }, LAYOUT_LIMIT);
        // Keep at least the center of the grip reachable while moving it.
        let reachable = |step| {
            let [x, y] = at_step(step).connection;
            x >= 5. && x <= canvas_w - 5. && y >= 5. && y <= canvas_h - 5.
        };
        let visible: Vec<i64> = (min..=max).filter(|step| reachable(*step)).collect();
        if let (Some(first), Some(last)) = (visible.first(), visible.last()) {
            (min, max) = (*first, *last);
        }
        let pinned = requested.is_some();
        let fixed_step = requested.map_or(0, |step| step.clamp(min, max.max(min)));
        let candidates: Vec<(i64, Witness)> = if pinned {
            vec![(fixed_step, at_step(fixed_step))]
        } else {
            distances
                .iter()
                .map(|distance| {
                    let actual = lane_distance(row.kind, a, b, *distance);
                    let step = if angle {
                        0
                    } else {
                        js_round((actual - base) / spacing) as i64
                    };
                    (step, dimension_line(row.kind, a, b, actual, axis, 0))
                })
                .collect()
        };
        let mut found = None;
        'search: for (step, witness) in candidates {
            for dx in [0., -35., 35., -75., 75.] {
                let candidate = box_at(offset(witness.center, [1., 0.], dx));
                if fit(&candidate, &blockers) {
                    found = Some((step, witness, candidate));
                    break 'search;
                }
            }
        }
        if found.is_none() {
            // Keep the chosen lane and put the value in the closest clear space.
            let witness = at_step(fixed_step);
            let [x, y] = witness.center;
            let (lo_x, hi_x) = (width / 2. + 6., canvas_w - width / 2. - 6.);
            let (lo_y, hi_y) = (height / 2. + 6., canvas_h - height / 2. - 6.);
            let clamp = |v: f64, lo: f64, hi: f64| lo.max(hi.min(v));
            let mut xs = vec![x, lo_x, hi_x];
            let mut ys = vec![y, lo_y, hi_y];
            for o in &blockers {
                xs.push(clamp(o.left - width / 2. - 1., lo_x, hi_x));
                xs.push(clamp(o.right + width / 2. + 1., lo_x, hi_x));
                ys.push(clamp(o.top - height / 2. - 1., lo_y, hi_y));
                ys.push(clamp(o.bottom + height / 2. + 1., lo_y, hi_y));
            }
            let unique = |values: Vec<f64>| {
                let mut seen: Vec<f64> = Vec::new();
                for v in values {
                    if !seen.contains(&v) {
                        seen.push(v);
                    }
                }
                seen
            };
            let mut best = f64::INFINITY;
            let mut chosen = None;
            for px in unique(xs) {
                for &py in &unique(ys.clone()) {
                    let gap = (px - x).powi(2) + (py - y).powi(2);
                    if gap >= best {
                        continue;
                    }
                    let candidate = box_at([px, py]);
                    if !fit(&candidate, &blockers) {
                        continue;
                    }
                    best = gap;
                    chosen = Some(candidate);
                }
            }
            if chosen.is_none() && pinned {
                chosen = Some(box_at([
                    clamp(x, width / 2. + 5., canvas_w - width / 2. - 5.),
                    clamp(y, height / 2. + 5., canvas_h - height / 2. - 5.),
                ]));
            }
            match chosen {
                Some(rect) => found = Some((fixed_step, witness, rect)),
                None => continue,
            }
        }
        let (step, witness, rect) = found.expect("placed");
        blockers.push(Rect {
            left: rect.left - 4.,
            right: rect.right + 4.,
            top: rect.top - 4.,
            bottom: rect.bottom + 4.,
        });
        let location = [rect.left + width / 2., rect.top + height / 2.];
        let leader = if (location[0] - witness.center[0]).hypot(location[1] - witness.center[1])
            > 12.
            || angle
        {
            format!(" M {} L {}", pt(witness.connection), pt(location))
        } else {
            String::new()
        };
        out.push(Placed {
            id: row.id,
            value: row.value,
            kind: row.kind,
            label,
            description,
            rect,
            path: witness.path + &leader,
            grip: witness.grip,
            axis,
            step,
            spacing,
            min,
            max,
        });
    }
    out
}

/// The three layers Studio draws (`drawStandards`): the lines, the grips and
/// the readings, each a `<g data-standard-dimension-layer>` mapping CSS px
/// back to drawing units. `exported` writes them as `staticDrawing` leaves
/// them in a file: no editor attributes, grips removed, colours inline.
pub(crate) fn layers(
    placed: &[Placed],
    screen: &Screen,
    large_text: bool,
    exported: bool,
) -> [Element; 3] {
    let transform = screen.layer_transform();
    let layer = || {
        Element::new(
            "g",
            &[
                ("data-standard-dimension-layer", ""),
                ("pointer-events", "none"),
                ("transform", &transform),
            ],
        )
    };
    let (mut lines, mut hits, mut readings) = (layer(), layer(), layer());
    hits.set("aria-hidden", "true");
    lines.set("aria-hidden", "true");
    let size = ReadingSize::new(large_text);
    for p in placed {
        let mut line = Element::new(
            "path",
            &[("d", &p.path), ("data-standard-dimension-line", p.id)],
        );
        if exported {
            line.set("fill", "none");
            line.set("stroke", "#637d8e");
            line.set("stroke-width", "1");
        }
        lines.children.push(Node::Element(line));
        if !exported {
            hits.children.push(Node::Element(Element::new(
                "path",
                &[("d", &p.grip), ("data-dimension-grip", p.id)],
            )));
        }
        let value = js_number(p.value);
        let mut group = Element::new(
            "g",
            &[("data-standard-dimension", p.id), ("data-value", &value)],
        );
        if exported {
            group.set("role", "img");
            group.set("aria-label", p.description.clone());
        } else {
            group.set("role", "slider");
            group.set("tabindex", "0");
            group.set("aria-label", p.description.clone());
            group.set("aria-describedby", "dimension-layout-instructions");
            group.set("aria-valuemin", p.min.min(p.step).to_string());
            group.set("aria-valuemax", p.max.max(p.step).to_string());
            group.set("aria-valuenow", p.step.to_string());
            if p.kind == Kind::Horizontal {
                group.set("aria-orientation", "vertical");
            }
        }
        let mut title = Element::new("title", &[]);
        title.set_text(p.description.clone());
        let width = p.rect.right - p.rect.left;
        let height = p.rect.bottom - p.rect.top;
        let mut rect = Element::new(
            "rect",
            &[
                ("x", &js_number(p.rect.left)),
                ("y", &js_number(p.rect.top)),
                ("width", &js_number(width)),
                ("height", &js_number(height)),
                ("rx", "4"),
            ],
        );
        let mut text = Element::new(
            "text",
            &[
                ("x", &js_number(p.rect.left + width / 2.)),
                ("y", &js_number(p.rect.top + size.baseline)),
            ],
        );
        text.set_text(p.label.clone());
        if exported {
            rect.set("fill", "#fafcff");
            rect.set("stroke", "#a6b9c7");
            rect.set("stroke-width", ".65");
            text.set("fill", "#1b394d");
            text.set("font-family", "system-ui, sans-serif");
            text.set("font-weight", "600");
            text.set("text-anchor", "middle");
            text.set("font-size", if large_text { "15" } else { "12" });
        }
        group.children = vec![
            Node::Element(title),
            Node::Element(rect),
            Node::Element(text),
        ];
        readings.children.push(Node::Element(group));
    }
    [lines, hits, readings]
}

/// Put the three layers in a drawing where Studio puts them: the lines right
/// after the grid (or the background rectangle), the grips after the lines,
/// the readings on top.
pub(crate) fn insert_layers(svg: &mut Element, [lines, hits, readings]: [Element; 3]) {
    svg.remove_all(svg.select_str("[data-standard-dimension-layer]"));
    let grid = svg
        .select_str(crate::drawing_parts::GRID_SELECTOR)
        .into_iter()
        .next();
    let (parent, index) = match grid {
        Some(path) => {
            let (last, parent) = path.split_last().expect("not the root");
            (parent.to_vec(), last + 1)
        }
        None => {
            let background = svg
                .children
                .iter()
                .position(|child| matches!(child, Node::Element(e) if e.name == "rect"));
            (Vec::new(), background.map_or(0, |i| i + 1))
        }
    };
    let host = svg.at_mut(&parent);
    host.children.insert(index, Node::Element(hits));
    host.children.insert(index, Node::Element(lines));
    svg.children.push(Node::Element(readings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_studio() {
        assert_eq!(number(604.19, 1, "en"), "604.2");
        assert_eq!(number(604.0, 1, "it"), "604");
        assert_eq!(number(68.8656, 1, "de"), "68,9");
        assert_eq!(number(0.25, 1, "en"), "0.3");
        for lang in ["it", "en", "de", "es", "fr", "pt"] {
            assert_eq!(number(-0.04, 1, lang), "0");
            assert_eq!(number(384.98, 1, lang), "385");
            assert_eq!(number(69.99, 1, lang), "70");
            assert_eq!(
                number(71.25, 2, lang),
                if lang == "en" { "71.25" } else { "71,25" }
            );
        }
        assert_eq!(label("head_angle", 71.25, "en"), "HA 71.25°");
        assert_eq!(
            description("head_angle", 71.25, "it"),
            "Angolo sterzo 71,25°"
        );
        assert_eq!(description("stack", 604.19, "it"), "Stack 604,2 mm");
        assert_eq!(js_round(-2.5), -2.);
        assert_eq!(js_round(2.5), 3.);
    }

    #[test]
    fn layout_edits_set_and_reset_the_frame_field() {
        let assembly = json!({"assembly_version":1, "frame":{"geometry":{}}});
        let moved = with_step(&assembly, "stack", 30);
        assert_eq!(moved["frame"]["dimension_layout"], json!({"stack":20}));
        assert_eq!(layout(&moved).len(), 1);
        assert_eq!(reset_layout(&moved), assembly);
        let frame = json!({"geometry":{}, "dimension_layout":{"wheelbase":-2}});
        assert!(reset_layout(&frame).get("dimension_layout").is_none());
    }

    #[test]
    fn extreme_layout_steps_keep_the_sheet_angle_valid() {
        for step in [-LAYOUT_LIMIT, LAYOUT_LIMIT] {
            let reading = Reading {
                id: "head_angle",
                value: 71.25,
                a: [420., -420.],
                b: [390., -550.],
                kind: Kind::Angle,
                lane: 78.,
                pair: None,
                step: Some(step),
            };
            let rows = json!([reading_annotation(&reading, Some(276.))]);
            assert!(bikecraft_core::annotations::read(&rows).is_ok(), "{rows}");
        }
    }

    #[test]
    fn annotations_fill_up_to_forty() {
        let row = Reading {
            id: "wheelbase",
            value: 1000.,
            a: [-400., 0.],
            b: [600., 0.],
            kind: Kind::Horizontal,
            lane: 155.,
            pair: Some(Pair {
                kind: "horizontal",
                a: "rear_axle",
                b: "front_axle",
            }),
            step: Some(1),
        };
        let existing: Vec<Value> = (0..39).map(|i| json!({"id": format!("a{i}")})).collect();
        let document = json!({"drawing_annotations": existing});
        let result = with_standard_annotations(&document, &[row.clone(), row.clone()], Some(300.));
        assert_eq!(result.codes, vec!["WB"]);
        assert_eq!(result.excluded, vec!["WB"]);
        let added = &result.document["drawing_annotations"][39];
        assert_eq!(added["id"], "standard-wheelbase");
        // Ground lane 300 + 80 below the axle line, one sheet step further.
        assert_eq!(added["offset_mm"], json!(-410));
    }
}
