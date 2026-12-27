//! Disegno › Confronta (U4 P2): against a revision (a step of this tab's history,
//! the current state or a project file), against a photo (two-point
//! calibration) and the deltas, as Studio's `drawing-comparison.js`
//! (`studio.compare`, `studio.calibrate_photo`, `studio.morph`, `studio.gif`).
//!
//! The comparison, the reference and the photo are view state of the tab (Studio
//! keeps them in the dialog): nothing here changes the document or adds a step.

use std::{cell::RefCell, collections::HashMap};

use bikecraft_presentation::{comparison, morph};
use bikecraft_ui_kit::theme;
use serde_json::{json, Value};

use super::{Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::{step_label, BikeCraftApp};
use crate::export_job::{Export, Then};
use crate::{preview, sheet_pdf};
use sheet_pdf::job::Job;

#[path = "confronta/calibrations.rs"]
mod calibrations;
use calibrations::{Data, Datum, Point, Template};

pub const PANELS: &[Panel] = &[
    Panel { cmd: "vs_revision", frame_lock: false, build: revision, apply: no_apply, instant, action },
    Panel { cmd: "vs_photo", frame_lock: false, build: photo, apply: no_apply, instant, action },
    Panel { cmd: "deltas", frame_lock: false, build: deltas, apply: no_apply, instant, action },
];

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

/// `drawing-comparison.js: anchorIds`.
pub const ANCHORS: [&str; 4] = ["bb", "rear_axle", "front_axle", "head_top"];
const OPACITY: [u8; 8] = [0, 15, 30, 45, 55, 70, 85, 100];
const PHOTO_BYTES: usize = 12_000_000;
const PROJECT_BYTES: usize = 512_000;
/// Longest side of the photo kept for the previews.
const PREVIEW_SIDE: u32 = 1600;

pub const SVG_FILE: &str = "bikecraft-comparison.svg";
pub const CSV_FILE: &str = "revision-differences.csv";
pub const GIF_FILE: &str = "bikecraft-morph.gif";

const OPEN_JSON: &str = "confronta.json";
const OPEN_PHOTO: &str = "confronta.photo";

// ----- per-tab state ---------------------------------------------------------------------

struct Reference {
    document: Value,
    /// The legend line saying where it came from.
    origin: String,
    serial: u64,
}

pub struct Photo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// A PNG of at most [`PREVIEW_SIDE`] pixels, as a data URL, drawn at the
    /// photo's own size (`width` × `height`) so the calibration matrix applies.
    href: String,
    /// `studio.calibrate_photo`'s result.
    pub calibration: Option<Value>,
    sha256: String,
    recipe: Option<[Point; 2]>,
}

#[derive(Clone, PartialEq)]
struct Key {
    revision: String,
    reference: Option<u64>,
    anchor: String,
    language: &'static str,
}

#[derive(Default)]
struct Compare {
    reference: Option<Reference>,
    serial: u64,
    cache: Option<(Key, Result<Value, String>)>,
    photo: Option<Photo>,
    templates: Option<Result<calibrations::Library, String>>,
    status: Option<String>,
}

thread_local! {
    static STATE: RefCell<HashMap<u64, Compare>> = RefCell::default();
}

#[inline(never)]
pub(crate) fn close_tab(id: u64) {
    STATE.with(|state| state.borrow_mut().remove(&id));
}

fn with<R>(app: &BikeCraftApp, f: impl FnOnce(&mut Compare) -> R) -> R {
    STATE.with(|state| f(state.borrow_mut().entry(app.doc().id).or_default()))
}

fn set_status(app: &BikeCraftApp, status: Option<String>) {
    with(app, |c| c.status = status);
}

fn sel<'a>(app: &'a BikeCraftApp, key: &str, default: &'a str) -> &'a str {
    app.panel().and_then(|p| p.sel.get(key)).map_or(default, String::as_str)
}

fn anchor(app: &BikeCraftApp) -> String {
    sel(app, "anchor", "bb").to_owned()
}

/// Studio's `studio.compare` payload: the current document, the reference when
/// comparing against a revision, the anchor and the interface language.
pub fn payload(app: &BikeCraftApp, reference: Option<&Value>, anchor: &str) -> Value {
    let mut payload = json!({"current": app.doc().document, "anchor": anchor, "language": app.lang().code()});
    if let Some(reference) = reference {
        payload["reference"] = reference.clone();
    }
    payload
}

/// The comparison for the panel (cached per revision, reference and anchor).
/// The photo panel compares the current drawing alone, as Studio's photo mode.
fn result(app: &BikeCraftApp, with_reference: bool) -> Result<Value, String> {
    let anchor = anchor(app);
    with(app, |c| {
        let reference = c.reference.as_ref().filter(|_| with_reference);
        let key = Key {
            revision: app.doc().history.revision().to_owned(),
            reference: reference.map(|r| r.serial),
            anchor: anchor.clone(),
            language: app.lang().code(),
        };
        if let Some((_, found)) = c.cache.as_ref().filter(|(cached, _)| *cached == key) {
            return found.clone();
        }
        let found = comparison::from_payload(&payload(app, reference.map(|r| &r.document), &anchor), app.engine.resources())
            .map_err(|error| error.message);
        c.cache = Some((key, found.clone()));
        found
    })
}

fn has_reference(app: &BikeCraftApp) -> bool {
    with(app, |c| c.reference.is_some())
}

/// JavaScript's number printing for the opacity attribute (`55 / 100`).
fn js_fraction(percent: u8) -> String {
    match percent {
        0 => "0".into(),
        100 => "1".into(),
        p => format!("{}", f64::from(p) / 100.0),
    }
}

fn opacity(app: &BikeCraftApp) -> u8 {
    sel(app, "opacity", "55").parse().unwrap_or(55)
}

/// The comparison SVG with the reference layer at the chosen opacity
/// (`updateOpacity`).
fn comparison_svg(svg: &str, percent: u8) -> String {
    svg.replacen(
        r#"data-comparison-layer="reference" filter="url(#reference-color)" opacity=".55""#,
        &format!(r#"data-comparison-layer="reference" filter="url(#reference-color)" opacity="{}""#, js_fraction(percent)),
        1,
    )
}

// ----- shared fields -------------------------------------------------------------------------

fn button(c: &Ctx, key: &str, label: &str, enabled: bool) -> Field {
    Field::new(key, c.t(label), Kind::Button, "").enabled(enabled)
}

fn opacity_field(c: &Ctx) -> Field {
    let selected = opacity(c.app);
    let mut options = OPACITY.to_vec();
    if let Err(index) = options.binary_search(&selected) {
        options.insert(index, selected);
    }
    let options = options.into_iter().map(|p| (p.to_string(), format!("{p} %"))).collect();
    c.choice("opacity", "comparison.opacity", options, sel(c.app, "opacity", "55")).behaviour(Behaviour::Instant)
}

fn anchor_options(c: &Ctx, manual: bool) -> Vec<(String, String)> {
    let mut ids: Vec<&str> = ANCHORS.to_vec();
    if manual {
        ids.push("manual");
    }
    ids.into_iter().map(|id| (id.to_owned(), c.t(&format!("comparison.anchor.{id}")))).collect()
}

fn number(value: f64, digits: usize, c: &Ctx) -> String {
    bikecraft_presentation::standard_dimensions::number(value, digits, c.lang.code())
}

fn signed(value: f64, c: &Ctx) -> String {
    let text = number(value.abs(), 3, c);
    if value > 0.0005 {
        format!("+{text}")
    } else if value < -0.0005 {
        format!("−{text}")
    } else {
        text
    }
}

/// The deltas table (`paint`: label, reference → current, unit, delta).
fn deltas_table(c: &Ctx, result: &Value) -> Field {
    let rows = result["deltas"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    let unit = row["unit"].as_str().unwrap_or_default();
                    vec![
                        row["label"].as_str().unwrap_or_default().to_owned(),
                        format!("{} {unit}", number(row["reference"].as_f64().unwrap_or(f64::NAN), 3, c)),
                        format!("{} {unit}", number(row["current"].as_f64().unwrap_or(f64::NAN), 3, c)),
                        signed(row["delta"].as_f64().unwrap_or(0.0), c),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();
    let columns = vec![c.t("quote.measure"), c.t("comparison.evidence.reference"), c.t("comparison.evidence.current"), c.t("quote.delta")];
    Field::new("deltas", c.t("comparison.deltas"), Kind::Table { columns, rows }, "")
}

fn evidence_table(c: &Ctx, result: &Value) -> Option<Field> {
    let changes = result["evidence_changes"].as_array().filter(|rows| !rows.is_empty())?;
    let basis = |value: &Value| -> String {
        if !value.is_object() {
            return c.t("comparison.evidenceNone");
        }
        let kind = value["basis"].as_str().unwrap_or_default();
        let key = format!("comparison.evidenceBasis.{kind}");
        let kind = if c.lang.has(&key) { c.t(&key) } else { kind.to_owned() };
        [Some(kind), value["reference"].as_str().map(str::to_owned), value["note"].as_str().map(str::to_owned)]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let rows = changes
        .iter()
        .map(|row| {
            let field = row["field"].as_str().unwrap_or_default();
            let label = format!("geometry.field.{field}");
            vec![if c.lang.has(&label) { c.t(&label) } else { field.to_owned() }, basis(&row["before"]), basis(&row["after"])]
        })
        .collect();
    let columns = vec![c.t("quote.measure"), c.t("comparison.evidence.reference"), c.t("comparison.evidence.current")];
    Some(Field::new("evidence", c.t("comparison.evidence"), Kind::Table { columns, rows }, ""))
}

fn legend(c: &Ctx, result: &Value, reference: bool) -> String {
    let layer = |key: &str, layer: &Value| {
        let revision: String = layer["revision"].as_str().unwrap_or_default().chars().take(12).collect();
        c.lang.f(key, &[("project", layer["project"].as_str().unwrap_or_default()), ("revision", &revision)])
    };
    let mut labels = vec![layer("comparison.legendCurrent", &result["current"])];
    if reference && result["reference"].is_object() {
        labels.push(layer("comparison.legendReference", &result["reference"]));
        if let Some(origin) = with(c.app, |state| state.reference.as_ref().map(|r| r.origin.clone())) {
            labels.push(origin);
        }
    }
    labels.join(" | ")
}

fn status_note(c: &Ctx, form: &mut Form) {
    if let Some(status) = with(c.app, |state| state.status.clone()) {
        form.notes.push(status);
    }
}

// ----- against a revision --------------------------------------------------------------------

/// The earlier states of this tab, latest first (Studio's `undoHistory`, reversed).
fn earlier(app: &BikeCraftApp) -> Vec<(usize, String)> {
    let history = &app.doc().history;
    let lang = app.lang();
    (0..history.current())
        .rev()
        .enumerate()
        .map(|(n, index)| {
            let key = if n == 0 { "comparison.historyLatest" } else { "comparison.historyEarlier" };
            let step = &history.steps()[index];
            (index, format!("{} · {}", lang.f(key, &[("count", &(n + 1).to_string())]), step_label(lang, step).0))
        })
        .collect()
}

#[inline(never)]
pub(super) fn revision(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Form::default() };
    f.notes.push(c.t("comparison.help"));
    f.heading(&c.t("comparison.reference"));
    let history = earlier(c.app);
    if let Some((first, _)) = history.first() {
        let options = history.iter().map(|(index, label)| (index.to_string(), label.clone())).collect();
        f.push(
            c.choice("history", "comparison.sessionHistory", options, &c.sel("history", &first.to_string())).behaviour(Behaviour::Selector),
        );
        f.push(button(c, "use_history", "comparison.useHistory", true));
    }
    f.push(button(c, "capture", "comparison.capture", true));
    f.push(button(c, OPEN_JSON, "comparison.json", true));
    let reference = has_reference(c.app);
    if reference {
        f.push(button(c, "clear_reference", "comparison.clearRevision", true));
    }
    f.push(c.choice("anchor", "comparison.anchor", anchor_options(c, false), &anchor(c.app)).behaviour(Behaviour::Instant));
    match result(c.app, true) {
        Ok(result) => {
            if reference {
                f.push(opacity_field(c));
            }
            let svg = if reference && result["svg"].is_string() {
                comparison_svg(result["svg"].as_str().unwrap_or_default(), opacity(c.app))
            } else {
                result["current"]["svg"].as_str().unwrap_or_default().to_owned()
            };
            f.push(Field::new("preview", legend(c, &result, reference), Kind::Svg { svg, height: 280.0 }, ""));
            if reference && result["reference"].is_object() {
                f.push(deltas_table(c, &result));
                if let Some(evidence) = evidence_table(c, &result) {
                    f.push(evidence);
                }
                f.push(button(c, "download_svg", "comparison.downloadSvg", true));
                f.push(button(c, "download_csv", "comparison.downloadDeltas", result["csv"].is_string()));
                morph_fields(c, &mut f);
            } else {
                f.notes.push(c.t("comparison.captureHelp"));
            }
        }
        Err(error) => f.notes.push(error),
    }
    status_note(c, &mut f);
    f
}

fn morph_fields(c: &Ctx, f: &mut Form) {
    f.heading(&c.t("comparison.morph"));
    f.notes.push(c.t("comparison.morphHelp"));
    let plain = |key: &str, label: &str, min: f64, max: f64, value: &str| {
        Field::new(key, c.t(label), Kind::Number { unit: Unit::Plain, min: Some(min - 1.0), max: Some(max + 1.0) }, value)
    };
    f.push(plain("frames", "comparison.frames", 2.0, 48.0, "12"));
    f.push(plain("width", "comparison.width", 160.0, 1200.0, "800"));
    f.push(plain("delay", "comparison.delay", 20.0, 5000.0, "120"));
    let alignments = [("bb", "comparison.anchor.bb"), ("rear_wheel", "comparison.rearWheel"), ("center", "comparison.center")]
        .iter()
        .map(|(value, key)| (value.to_string(), c.t(key)))
        .collect();
    f.push(c.choice("alignment", "comparison.gifAlignment", alignments, "bb"));
    f.push(c.check("repeat", "comparison.repeat", true));
    f.push(c.check("boomerang", "comparison.boomerang", false));
    f.push(button(c, "gif", "comparison.downloadMorph", true));
}

// ----- against a photo -------------------------------------------------------------------------

pub const PHOTO_PICKER_FIELD: &str = "confronta.photo_picker";

const POINTS: [(&str, &str); 2] = [("A", "rear_axle"), ("B", "front_axle")];

/// A typed text kept across rebuilds, or the default.
fn typed(c: &Ctx, key: &str, default: &str) -> String {
    c.sel.get(&format!("t:{key}")).cloned().unwrap_or_else(|| default.to_owned())
}

#[inline(never)]
pub(super) fn photo(c: &Ctx) -> Form {
    let mut f = Form { window: true, ..Form::default() };
    f.diagram = Some("guide_photo");
    f.notes.push(c.t("comparison.photoHelp"));
    f.push(button(c, OPEN_PHOTO, "quote.photoFile", true));
    let loaded =
        with(c.app, |state| state.photo.as_ref().map(|p| (p.name.clone(), p.width, p.height, p.href.clone(), p.calibration.clone())));
    let Some((name, width, height, href, calibration)) = loaded else {
        template_fields(c, &mut f, None, false);
        status_note(c, &mut f);
        return f;
    };
    f.info("photo", &c.t("comparison.photo"), format!("{name} · {width} × {height} px"));
    f.push(button(c, "clear_photo", "comparison.clearPhoto", true));
    f.heading(&c.t("comparison.calibrateWith"));
    let points = POINTS.iter().map(|(point, _)| (point.to_string(), point.to_string())).collect();
    f.push(c.choice("pick_point", "comparison.pointToPlace", points, sel(c.app, "pick_point", "A")).behaviour(Behaviour::Instant));
    let svg = photo_points(c, &href, width, height);
    f.push(Field::new(PHOTO_PICKER_FIELD, c.t("comparison.picker"), Kind::Svg { svg, height: 280.0 }, ""));
    f.push(button(c, "calibrate", "comparison.applyCalibration", result(c.app, false).is_ok()));
    for (point, default) in POINTS {
        let p = point.to_lowercase();
        let letter = if point == "A" { 'A' } else { 'B' };
        f.heading(&c.lang.f("comparison.point", &[("point", point)]));
        let px = |axis: &str, max: u32| {
            let key = format!("{p}{axis}");
            Field::new(
                &key,
                format!("{point} · {} (px)", axis.to_uppercase()),
                Kind::Number { unit: Unit::Plain, min: None, max: None },
                typed(c, &key, ""),
            )
            .letter(letter)
            .hint(format!("0–{max}"))
        };
        f.push(px("x", width));
        f.push(px("y", height));
        let target = c.sel(&format!("{p}target"), default);
        f.push(
            Field::new(
                format!("{p}target"),
                c.lang.f("comparison.pointMatch", &[("point", point)]),
                Kind::Choice(anchor_options(c, true)),
                target.clone(),
            )
            .letter(letter)
            .behaviour(Behaviour::Instant),
        );
        if target == "manual" {
            for axis in ["x", "z"] {
                let key = format!("{p}m{axis}");
                f.push(
                    Field::new(
                        &key,
                        format!("{point} · {} (mm)", axis.to_uppercase()),
                        Kind::Number { unit: Unit::Mm, min: None, max: None },
                        typed(c, &key, ""),
                    )
                    .letter(letter),
                );
            }
        }
    }
    match (result(c.app, false), &calibration) {
        (Ok(current), Some(calibration)) => {
            f.push(opacity_field(c));
            let svg = photo_overlay(&current, &href, width, height, calibration, opacity(c.app));
            let mut label = legend(c, &current, false);
            let scale = number(calibration["scale_mm_per_px"].as_f64().unwrap_or(f64::NAN), 3, c);
            label.push_str(" | ");
            label.push_str(&c.lang.f("comparison.legendPhoto", &[("file", &name), ("scale", &scale)]));
            f.push(Field::new("preview", label, Kind::Svg { svg, height: 280.0 }, ""));
        }
        (Err(error), _) => f.notes.push(error),
        _ => {}
    }
    template_fields(c, &mut f, Some(&name), calibration.is_some());
    status_note(c, &mut f);
    f
}

/// The photo with its calibration markers (Studio's paintPicker).
fn photo_points(c: &Ctx, href: &str, width: u32, height: u32) -> String {
    let radius = f64::from(width.min(height)) / 33.0;
    let mut marks = String::new();
    for (point, _) in POINTS {
        let p = point.to_lowercase();
        let value = |axis: &str| typed(c, &format!("{p}{axis}"), "").trim().replace(',', ".").parse::<f64>().ok();
        let Some((x, y)) = value("x").zip(value("y")) else { continue };
        marks.push_str(&format!(
            r##"<circle cx="{x}" cy="{y}" r="{radius}" data-theme="marker" fill="black" stroke="white" stroke-width="{}"/><text x="{x}" y="{}" text-anchor="middle" font-size="{radius}" data-theme="marker-label" fill="white">{point}</text>"##,
            radius / 8.0,
            y + radius / 3.0
        ));
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"><image href="{href}" width="{width}" height="{height}"/>{marks}</svg>"#
    )
}

/// The current drawing with the calibrated photo under it (`paint`).
fn photo_overlay(result: &Value, href: &str, width: u32, height: u32, calibration: &Value, percent: u8) -> String {
    let svg = result["current"]["svg"].as_str().unwrap_or_default();
    let matrix: Vec<String> = calibration["matrix_svg"].as_array().map(|m| m.iter().map(|n| n.to_string()).collect()).unwrap_or_default();
    let image = format!(
        r#"<image href="{href}" width="{width}" height="{height}" transform="matrix({})" data-comparison-layer="reference" opacity="{}"/>"#,
        matrix.join(" "),
        js_fraction(percent)
    );
    // Prepend inside the root element, after its start tag.
    match svg.find('>') {
        Some(end) if svg[..end].ends_with('/') => svg.to_owned(),
        Some(end) => format!("{}{image}{}", &svg[..=end], &svg[end + 1..]),
        None => svg.to_owned(),
    }
}

/// `openPhoto`'s checks, then a preview copy as a PNG data URL.
pub fn open_photo(name: &str, bytes: &[u8], lang: crate::i18n::Lang) -> Result<Photo, String> {
    if bytes.len() > PHOTO_BYTES {
        return Err(lang.t("comparison.photoTooBig").into());
    }
    let png = bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    let jpeg = bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
    if !png && !jpeg {
        return Err(lang.t("comparison.photoFormat").into());
    }
    let image = preview::decode_image(bytes).map_err(|_| lang.t("comparison.photoUnreadable").to_owned())?;
    let [w, h] = image.resolution();
    let (width, height) = (w as u32, h as u32);
    if width == 0 || height == 0 || width > 16_000 || height > 16_000 || u64::from(width) * u64::from(height) > 40_000_000 {
        return Err(lang.t("comparison.photoSize").into());
    }
    let href = preview_png(&image).ok_or_else(|| lang.t("comparison.photoUnreadable").to_owned())?;
    Ok(Photo {
        name: name.to_owned(),
        width,
        height,
        href,
        calibration: None,
        sha256: bikecraft_host::json::sha256_hex(bytes),
        recipe: None,
    })
}

fn preview_png(image: &egui::ColorImage) -> Option<String> {
    let [w, h] = image.resolution();
    let data: Vec<u8> = image.pixels().iter().flat_map(|c| c.to_array()).collect();
    let source = tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w as u32, h as u32)?)?;
    let scale = (PREVIEW_SIDE as f32 / w.max(h) as f32).min(1.0);
    let (pw, ph) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    let mut small = tiny_skia::Pixmap::new(pw, ph)?;
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
    small.draw_pixmap(0, 0, source.as_ref(), &paint, tiny_skia::Transform::from_scale(pw as f32 / w as f32, ph as f32 / h as f32), None);
    let png = small.encode_png().ok()?;
    Some(format!("data:image/png;base64,{}", base64(&png)))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// One calibration point: the photo pixel, its target datum (or `manual`) and the typed X/Z.
pub type CalibrationPoint<'a> = ([f64; 2], &'a str, Option<[f64; 2]>);

/// Studio's `fitPhoto` payload: the photo size, the two pixels and the two
/// targets (a datum of the current drawing or typed X/Z).
pub fn calibration_payload(app: &BikeCraftApp, image_size: [u32; 2], points: &[CalibrationPoint; 2]) -> Result<Value, String> {
    let current = result(app, false)?;
    let mut source = Vec::new();
    let mut target = Vec::new();
    for (pixel, datum, manual) in points {
        let xz = if *datum == "manual" {
            *manual
        } else {
            let xz = &current["current"]["datums_mm"][*datum];
            xz[0].as_f64().zip(xz[1].as_f64()).map(|(x, z)| [x, z])
        };
        let Some(xz) = xz.filter(|xz| xz.iter().chain(pixel).all(|n| n.is_finite())) else {
            return Err(app.lang().t("comparison.fillPoints").into());
        };
        source.push(json!(pixel));
        target.push(json!(xz));
    }
    Ok(json!({"image_size_px": image_size, "source_points_px": source, "target_points_mm": target, "language": app.lang().code()}))
}

fn draft_text(app: &BikeCraftApp, key: &str) -> Option<String> {
    let form = app.form()?;
    let index = form.fields.iter().position(|f| f.key == key)?;
    app.panel()?.draft.get(index).map(|t| t.trim().to_owned())
}

fn calibrate(app: &BikeCraftApp) -> Result<(), String> {
    let Some(size) = photo_size(app) else { return Ok(()) };
    let units = app.settings.units;
    let read = |key: &str, unit| draft_text(app, key).and_then(|t| super::parse(units, unit, &t)).unwrap_or(f64::NAN);
    let recipe = POINTS.map(|(point, default)| {
        let p = point.to_lowercase();
        let pixel = [read(&format!("{p}x"), Unit::Plain), read(&format!("{p}y"), Unit::Plain)];
        let target = sel(app, &format!("{p}target"), default);
        if target == "manual" {
            Point::Manual { pixel, xz_mm: [read(&format!("{p}mx"), Unit::Mm), read(&format!("{p}mz"), Unit::Mm)] }
        } else {
            let datum = Datum::from_id(target).or_else(|| Datum::from_id(default)).expect("default photo datum");
            Point::Datum { pixel, datum }
        }
    });
    let calibration = fit_photo(app, size, &recipe)?;
    show_calibration(app, calibration, recipe);
    Ok(())
}

fn fit_photo(app: &BikeCraftApp, size: [u32; 2], recipe: &[Point; 2]) -> Result<Value, String> {
    let payload = calibration_payload(app, size, &recipe.map(|point| point.parts()))?;
    comparison::calibration(&payload, app.engine.resources()).map_err(|e| app.engine.refused(e))
}

fn show_calibration(app: &BikeCraftApp, calibration: Value, recipe: [Point; 2]) -> String {
    let angle =
        bikecraft_presentation::standard_dimensions::number(calibration["rotation_svg_deg"].as_f64().unwrap_or(0.0), 3, app.lang().code());
    let status = app.lang().f("comparison.aligned", &[("angle", &angle)]);
    with(app, |c| {
        if let Some(photo) = &mut c.photo {
            photo.calibration = Some(calibration);
            photo.recipe = Some(recipe);
        }
        c.status = Some(status.clone());
    });
    status
}

fn photo_size(app: &BikeCraftApp) -> Option<[u32; 2]> {
    with(app, |state| state.photo.as_ref().map(|p| [p.width, p.height]))
}

/// Paint the photo picker and convert a click inside the fitted image to source pixels.
/// The shared form renderer routes the returned point after it saves the text draft.
#[inline(never)]
pub fn draw_photo_picker(app: &BikeCraftApp, ui: &mut egui::Ui, label: &str, svg: &str, height: f32) -> Option<[f64; 2]> {
    use bikecraft_ui_kit::theme::{self, size};
    use egui::{pos2, vec2, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind};

    let [width, height_px] = photo_size(app)?;
    let t = theme::tokens(ui.ctx());
    ui.label(egui::RichText::new(label).size(size::FONT_SMALL).color(t.text_dim));
    let (frame, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let painter = ui.painter();
    painter.rect(frame, egui::CornerRadius::same(size::RADIUS_MD), t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let inner = frame.shrink(4.0);
    let ppp = ui.ctx().pixels_per_point();
    let w = (inner.width() * ppp).round() as u32;
    let h = (inner.height() * ppp).round() as u32;
    let texture = match preview::svg_texture(ui.ctx(), app.engine.svg_options(), svg, w, h) {
        Ok(texture) => texture,
        Err(error) => {
            painter.text(inner.center(), Align2::CENTER_CENTER, error, theme::font(size::FONT_SMALL), t.error);
            return None;
        }
    };
    let img = Rect::from_center_size(inner.center(), texture.resolution_vec2() / ppp);
    painter.image(texture.id(), img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::TEXTURE_TINT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, label));
    if response.hover_pos().is_some_and(|point| img.contains(point)) {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    ui.add_space(6.0);
    let point = response.interact_pointer_pos().filter(|point| response.clicked() && img.contains(*point))?;
    let x = f64::from((point.x - img.left()) / img.width()) * f64::from(width);
    let y = f64::from((point.y - img.top()) / img.height()) * f64::from(height_px);
    Some([x, y])
}

/// Record the selected marker and advance to the other, as Studio's picker click.
#[inline(never)]
pub fn pick_photo_point(app: &mut BikeCraftApp, pixel: [f64; 2]) {
    let Some(size) = photo_size(app) else { return };
    if pixel.into_iter().zip(size).any(|(n, limit)| !(0.0..=f64::from(limit)).contains(&n)) {
        return;
    }
    stash(app);
    let lang = app.lang();
    let (point, next) = if sel(app, "pick_point", "A") == "A" { ("a", "B") } else { ("b", "A") };
    if let Some(panel) = app.panel_mut() {
        for (axis, number) in ["x", "y"].into_iter().zip(pixel) {
            panel.sel.insert(format!("t:{point}{axis}"), lang.number(number, 2));
        }
        panel.sel.insert("pick_point".into(), next.into());
    }
    mark_stale(app);
    app.reset_draft();
}

fn mark_stale(app: &BikeCraftApp) {
    if calibration(app).is_some() {
        set_status(app, Some(app.lang().t("comparison.staleCalibration").into()));
    }
}

fn template_fields(c: &Ctx, f: &mut Form, photo_name: Option<&str>, calibrated: bool) {
    let names = with(c.app, |state| {
        state
            .templates
            .get_or_insert_with(calibrations::load)
            .as_ref()
            .map(|library| library.keys().cloned().collect::<Vec<_>>())
            .map_err(Clone::clone)
    });
    if photo_name.is_some() || names.as_ref().is_ok_and(|names| !names.is_empty()) {
        f.heading(&c.t("comparison.templates"));
    }
    if let Some(name) = photo_name {
        f.push(Field::new("template_name", c.t("quote.calibrationName"), Kind::Text, typed(c, "template_name", name)));
        f.push(button(c, "save_template", "quote.saveCalibration", calibrated));
    }
    match names {
        Ok(names) if !names.is_empty() => {
            let selected = template_name(c.app, &names);
            let options = names.iter().map(|name| (name.clone(), name.clone())).collect();
            f.push(c.choice("template", "quote.savedCalibration", options, selected).behaviour(Behaviour::Instant));
            f.push(button(c, "apply_template", "quote.applyCalibration", photo_name.is_some()));
            f.push(button(c, "delete_template", "quote.deleteCalibration", true));
        }
        Err(detail) => f.notes.push(storage_error(c.app, &detail)),
        _ => {}
    }
}

fn template_name<'a>(app: &BikeCraftApp, names: &'a [String]) -> &'a str {
    let selected = sel(app, "template", "");
    names.iter().find(|name| name.as_str() == selected).or_else(|| names.first()).map_or("", String::as_str)
}

fn storage_error(app: &BikeCraftApp, detail: &str) -> String {
    app.lang().f("quote.calibrationStorageError", &[("detail", detail)])
}

fn update_template_cache(app: &BikeCraftApp, library: calibrations::Library) {
    // All project tabs share the library. Reload it when another tab next builds the panel.
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        for compare in state.values_mut() {
            compare.templates = None;
        }
        state.entry(app.doc().id).or_default().templates = Some(Ok(library));
    });
}

fn templates_action(app: &mut BikeCraftApp, key: &str) -> Result<(), String> {
    let lang = app.lang();
    stash(app);
    if key == "save_template" {
        let Some(template) = photo_template(app) else { return Ok(()) };
        let Some(name) = draft_text(app, "template_name").filter(|name| !name.is_empty()) else {
            return Err(app.invalid_panel_field("template_name", lang.t("quote.calibrationNameRequired").into()));
        };
        let library = calibrations::update(|library| {
            library.insert(name.clone(), template);
        })
        .map_err(|e| storage_error(app, &e))?;
        update_template_cache(app, library);
        if let Some(panel) = app.panel_mut() {
            panel.sel.insert("template".into(), name);
        }
        set_status(app, Some(lang.t("quote.calibrationSaved").into()));
    } else {
        let selected = with(app, |state| {
            let library = state.templates.get_or_insert_with(calibrations::load).as_ref().map_err(|e| storage_error(app, e))?;
            let names: Vec<_> = library.keys().cloned().collect();
            let name = template_name(app, &names);
            Ok::<_, String>(library.get(name).map(|template| (name.to_owned(), template.clone())))
        })?;
        let Some((name, template)) = selected else { return Ok(()) };
        if key == "apply_template" {
            apply_photo_template(app, &template)?;
        } else {
            let library = calibrations::update(|library| {
                library.remove(&name);
            })
            .map_err(|e| storage_error(app, &e))?;
            update_template_cache(app, library);
            set_status(app, Some(lang.t("quote.calibrationDeleted").into()));
        }
    }
    app.reset_draft();
    Ok(())
}

/// Studio's saveTemplate: use the applied recipe, even if the draft has since changed.
pub fn photo_template(app: &BikeCraftApp) -> Option<Value> {
    with(app, |c| {
        let photo = c.photo.as_ref()?;
        let template = Template {
            template_version: 1,
            kind: "photo_calibration".into(),
            data: Data {
                sha256: photo.sha256.clone(),
                image_size_px: [photo.width, photo.height],
                points: photo.recipe?,
                opacity: opacity(app),
            },
        };
        serde_json::to_value(template).ok()
    })
}

/// Studio's templateFile action: validate the original photo and refit the recipe
/// to the current project's datums before changing the panel or the overlay.
pub fn apply_photo_template(app: &mut BikeCraftApp, template: &Value) -> Result<(), String> {
    let lang = app.lang();
    let data = Template::read(template).ok_or_else(|| lang.t("comparison.invalidTemplate").to_owned())?;
    if !with(app, |c| {
        c.photo.as_ref().is_some_and(|photo| photo.sha256 == data.sha256 && [photo.width, photo.height] == data.image_size_px)
    }) {
        return Err(lang.t("comparison.templateOtherPhoto").into());
    }
    let calibration = fit_photo(app, data.image_size_px, &data.points)?;
    let units = app.settings.units;
    if let Some(panel) = app.panel_mut() {
        for ((point, _), recipe) in POINTS.into_iter().zip(data.points) {
            let p = point.to_lowercase();
            let ([x, y], target, manual) = recipe.parts();
            panel.sel.insert(format!("t:{p}x"), x.to_string());
            panel.sel.insert(format!("t:{p}y"), y.to_string());
            panel.sel.insert(format!("{p}target"), target.into());
            for (axis, value) in ["x", "z"].into_iter().zip(manual.unwrap_or([f64::NAN; 2])) {
                let key = format!("t:{p}m{axis}");
                if value.is_finite() {
                    panel.sel.insert(key, units.show(value).to_string());
                } else {
                    panel.sel.remove(&key);
                }
            }
        }
        panel.sel.insert("opacity".into(), data.opacity.to_string());
    }
    let status = show_calibration(app, calibration, data.points);
    set_status(app, Some(lang.f("comparison.templateApplied", &[("status", &status)])));
    app.reset_draft();
    Ok(())
}

// ----- deltas ------------------------------------------------------------------------------------

#[inline(never)]
pub(super) fn deltas(c: &Ctx) -> Form {
    let mut f = Form::default();
    if !has_reference(c.app) {
        f.notes.push(c.t("comparison.captureHelp"));
        f.push(button(c, "capture", "comparison.capture", true));
        return f;
    }
    match result(c.app, true) {
        Ok(result) if result["reference"].is_object() => {
            f.info("legend", &c.t("comparison.reference"), legend(c, &result, true));
            f.push(deltas_table(c, &result));
            f.push(button(c, "download_csv", "comparison.downloadDeltas", result["csv"].is_string()));
        }
        Ok(_) => f.notes.push(c.t("comparison.captureHelp")),
        Err(error) => f.notes.push(error),
    }
    status_note(c, &mut f);
    f
}

// ----- actions -----------------------------------------------------------------------------------

/// The files the panels write, with Studio's names: the comparison SVG, the
/// deltas CSV and the morph GIF.
pub fn file(app: &BikeCraftApp, key: &str) -> Result<(&'static str, Vec<u8>), String> {
    let (_, bytes) = export(app, key)?.into_bytes()?;
    Ok((file_name(key), bytes))
}

fn file_name(key: &str) -> &'static str {
    match key {
        "download_svg" => SVG_FILE,
        "download_csv" => CSV_FILE,
        _ => GIF_FILE,
    }
}

/// The file for `key`; the GIF is an encoder job (U5: the web build's export worker).
fn export(app: &BikeCraftApp, key: &str) -> Result<Export, String> {
    match key {
        "download_svg" => {
            let result = result(app, true)?;
            Ok(Export::ready(SVG_FILE, preview::paper_svg(app, &comparison_svg(result["svg"].as_str().unwrap_or_default(), opacity(app)))?))
        }
        "download_csv" => Ok(Export::ready(CSV_FILE, result(app, true)?["csv"].as_str().unwrap_or_default())),
        "gif" => Ok(Export::encode(GIF_FILE, gif(app)?)),
        _ => Err(app.lang().t("core.exportFailed").into()),
    }
}

/// Studio's `studio.morph` payload from the panel's fields.
pub fn morph_payload(app: &BikeCraftApp) -> Result<Value, String> {
    let reference =
        with(app, |c| c.reference.as_ref().map(|r| r.document.clone())).ok_or_else(|| app.lang().t("comparison.captureHelp").to_owned())?;
    let frames = gif_number(app, "frames", 12.0, (2.0, 48.0))?;
    Ok(json!({
        "from": reference, "to": app.doc().document, "frame_count": frames as i64,
        "alignment": draft_text(app, "alignment").unwrap_or_else(|| "bb".into()), "language": app.lang().code(),
    }))
}

/// The GIF settings (`width_px`, `delay_ms`, `repeat`, `boomerang`).
pub fn gif_settings(app: &BikeCraftApp) -> Result<Value, String> {
    let width = gif_number(app, "width", 800.0, (160.0, 1200.0))?;
    let delay = gif_delay(app)?;
    let check = |key: &str, default: bool| draft_text(app, key).map_or(default, |t| t == "true");
    Ok(json!({"width_px": width as i64, "delay_ms": delay as i64, "repeat": check("repeat", true), "boomerang": check("boomerang", false)}))
}

/// A GIF box as typed: empty keeps its default; anything else that is not a whole
/// number in its range is refused on that box.
fn gif_number(app: &BikeCraftApp, key: &'static str, default: f64, range: (f64, f64)) -> Result<f64, String> {
    let text = draft_text(app, key).unwrap_or_default();
    let value = if text.is_empty() { default } else { text.replace(',', ".").parse().unwrap_or(f64::NAN) };
    super::not_whole(app, key, key, range, value).map_or(Ok(value), Err)
}

/// The delay box, by the encoder's own range and step: empty keeps its default.
fn gif_delay(app: &BikeCraftApp) -> Result<f64, String> {
    use sheet_pdf::animation::{DELAY_MS, DELAY_STEP_MS};
    let (min, max) = (f64::from(*DELAY_MS.start()), f64::from(*DELAY_MS.end()));
    let text = draft_text(app, "delay").unwrap_or_default();
    let value = if text.is_empty() { 120.0 } else { text.replace(',', ".").parse().unwrap_or(f64::NAN) };
    if (min..=max).contains(&value) && value % f64::from(DELAY_STEP_MS) == 0.0 {
        return Ok(value);
    }
    let said = format!("delay must be from {min} to {max} ms in steps of {DELAY_STEP_MS} ms");
    let refusal = bikecraft_core::Refusal {
        rule: "step",
        names: ["delay", "", ""],
        nums: [Some(min), Some(max)],
        words: Some(Box::new(["delay".to_owned(), String::new()])),
        ..Default::default()
    };
    app.engine.restore(crate::engine::Fail { text: said.clone(), core: Some(Some(Box::new(refusal))), ..Default::default() });
    Err(said)
}

fn gif(app: &BikeCraftApp) -> Result<Job, String> {
    let animation = morph::from_payload(&morph_payload(app)?, app.engine.resources()).map_err(|e| app.engine.refused(e))?;
    let frames: Vec<String> = serde_json::from_value(animation["frames"].clone()).map_err(|e| e.to_string())?;
    let options = gif_settings(app)?;
    serde_json::from_value::<sheet_pdf::animation::Options>(options.clone()).map_err(|_| app.lang().t("core.exportFailed").to_owned())?;
    let frames = frames.iter().map(|svg| preview::paper_svg(app, svg)).collect::<Result<_, _>>()?;
    Ok(Job::Gif { frames, options, background: Some(theme::PAPER.to_array()) })
}

/// A project file as the reference (`jsonFile` change): Studio compares before
/// keeping it, so a file the core rejects changes nothing.
pub fn open_project(app: &BikeCraftApp, name: String, bytes: &[u8]) -> Result<(), String> {
    let lang = app.lang();
    if bytes.len() > PROJECT_BYTES {
        return Err(lang.t("comparison.projectTooBig").into());
    }
    let document: Value = serde_json::from_slice(bytes).map_err(|_| lang.t("comparison.unreadableJson").to_owned())?;
    comparison::from_payload(&payload(app, Some(&document), &anchor(app)), app.engine.resources()).map_err(|e| app.engine.refused(e))?;
    let status = lang.f("comparison.referenceOpened", &[("file", &name)]);
    set_reference(app, Some(document), name, Some(status));
    Ok(())
}

/// A photo for the comparison (`imageFile` change); the typed points reset.
pub fn load_photo(app: &mut BikeCraftApp, name: &str, bytes: &[u8]) -> Result<(), String> {
    let lang = app.lang();
    let photo = open_photo(name, bytes, lang)?;
    with(app, |c| {
        c.photo = Some(photo);
        c.templates = None;
        c.status = Some(lang.t("comparison.photoOpened").into());
    });
    if let Some(panel) = app.panel_mut() {
        panel.sel.retain(|key, _| !key.starts_with("t:") && key != "pick_point");
    }
    app.reset_draft();
    Ok(())
}

/// The current comparison result (the panel's, for tests and the tree).
pub fn current(app: &BikeCraftApp) -> Result<Value, String> {
    result(app, true)
}

/// The photo's calibration, once applied.
pub fn calibration(app: &BikeCraftApp) -> Option<Value> {
    with(app, |c| c.photo.as_ref().and_then(|p| p.calibration.clone()))
}

fn set_reference(app: &BikeCraftApp, document: Option<Value>, origin: String, status: Option<String>) {
    with(app, |c| {
        c.serial += 1;
        let serial = c.serial;
        c.reference = document.map(|document| Reference { document, origin, serial });
        c.status = status;
    });
}

#[inline(never)]
pub(super) fn action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let lang = app.lang();
    match key {
        "capture" => {
            set_reference(app, Some(app.doc().document.clone()), String::new(), Some(lang.t("comparison.captured").into()));
        }
        "use_history" => {
            let index = sel(app, "history", "").parse::<usize>().ok().or_else(|| earlier(app).first().map(|(i, _)| *i));
            if let Some(step) = index.and_then(|i| app.doc().history.steps().get(i)) {
                let origin = lang.t("comparison.historyReference").to_owned();
                set_reference(app, Some(step.document.clone()), origin.clone(), Some(origin));
            }
        }
        "clear_reference" => set_reference(app, None, String::new(), Some(lang.t("comparison.revisionRemoved").into())),
        OPEN_JSON => {
            let Some((name, bytes)) = app.take_panel_file() else {
                app.pick_panel_file(OPEN_JSON);
                return Ok(None);
            };
            open_project(app, name, &bytes)?;
        }
        OPEN_PHOTO => {
            let Some((name, bytes)) = app.take_panel_file() else {
                app.pick_panel_file(OPEN_PHOTO);
                return Ok(None);
            };
            load_photo(app, &name, &bytes)?;
        }
        "clear_photo" => with(app, |c| {
            c.photo = None;
            c.status = Some(lang.t("comparison.photoRemoved").into());
        }),
        "save_template" | "apply_template" | "delete_template" => templates_action(app, key)?,
        "calibrate" => {
            stash(app);
            calibrate(app)?;
            app.reset_draft();
        }
        "download_svg" | "download_csv" => crate::export_job::save(app, export(app, key)?, None)?,
        "gif" => {
            let ready: Then = |app| set_status(app, Some(app.lang().t("comparison.gifReady").into()));
            crate::export_job::save(app, export(app, key)?, Some(ready))?;
        }
        _ => {}
    }
    Ok(None)
}

/// Keep the typed numbers across a rebuild (a target change, a calibration).
fn stash(app: &mut BikeCraftApp) {
    let Some(form) = app.form() else { return };
    let Some(panel) = app.panel_mut() else { return };
    for (field, text) in form.fields.iter().zip(&panel.draft) {
        if matches!(field.kind, Kind::Number { .. } | Kind::Text) {
            panel.sel.insert(format!("t:{}", field.key), text.clone());
        }
    }
}

#[inline(never)]
pub(super) fn instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    stash(app);
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert(key.into(), value.into());
    }
    if key.ends_with("target") {
        mark_stale(app);
    }
    Ok(None)
}

// ----- tree ----------------------------------------------------------------------------------------

/// The Comparisons group: the reference, the photo and the deltas, when set.
#[inline(never)]
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let lang = app.lang();
    let row = |label: String, value: String, cmd| TreeRow { label, value, cmd, sel: Vec::new(), eye: None };
    let (reference, photo) =
        with(app, |c| (c.reference.is_some().then_some(()), c.photo.as_ref().map(|p| (p.name.clone(), p.calibration.is_some()))));
    let mut rows = Vec::new();
    if reference.is_some() {
        // The reference revision, short like the legend's, so the label keeps its room.
        let compared = result(app, true).ok();
        let value =
            compared.as_ref().and_then(|r| r["reference"]["revision"].as_str()).map(|r| r.chars().take(7).collect()).unwrap_or_default();
        rows.push(row(lang.t("cmd.vs_revision").into(), value, "vs_revision"));
        let count = compared.and_then(|r| r["deltas"].as_array().map(Vec::len)).unwrap_or(0);
        rows.push(row(lang.t("cmd.deltas").into(), count.to_string(), "deltas"));
    }
    if let Some((name, calibrated)) = photo {
        rows.push(row(lang.t("cmd.vs_photo").into(), if calibrated { format!("{name} ✓") } else { name }, "vs_photo"));
    }
    if rows.is_empty() {
        return Vec::new();
    }
    vec![TreeGroup { icon: "bc-compare-revision", label: lang.t("quote.comparisons").into(), rows }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_project_releases_only_that_tabs_comparison() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Default::default(), false);
        app.open_sample();
        let closed_id = app.doc().id;
        let reference = app.doc().document.clone();
        set_reference(&app, Some(reference), "Saved revision".into(), None);
        load_photo(&mut app, "reference.jpg", include_bytes!("../../tests/data/photo-16x8.jpg")).unwrap();
        current(&app).unwrap();
        with(&app, |c| assert!(c.reference.is_some() && c.photo.is_some() && c.cache.is_some()));

        app.open_sample();
        let remaining_id = app.doc().id;
        current(&app).unwrap();
        app.request_close(0);

        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.doc().id, remaining_id);
        STATE.with(|state| {
            let state = state.borrow();
            assert!(!state.contains_key(&closed_id), "the closed project still owns its Compare data");
            assert!(state[&remaining_id].cache.is_some());
        });
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn opacity_prints_as_javascript() {
        assert_eq!(js_fraction(55), "0.55");
        assert_eq!(js_fraction(100), "1");
        assert_eq!(js_fraction(0), "0");
    }
}
