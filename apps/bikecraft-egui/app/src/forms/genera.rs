//! 3D › Aspetto (frame paint and tube-relative artwork), 3D › Genera (the 3D
//! build as a background job, Open in SolidCraft or FreeCAD) and 3D › Esporta
//! (STEP, single bodies, preview mesh, reports), with the Generated tree group.

use bikecraft_core::appearance::{self, Appearance, Art, Mark};
use bikecraft_ui_kit::theme;
use egui::Color32;
use serde_json::{json, Value};

use super::{no_action, no_instant, Behaviour, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::{app::BikeCraftApp, engine, i18n::Lang};

pub(crate) const APPEARANCE_PREVIEW: &str = "appearance.preview";

const PARTS: &[&str] = &["top_tube", "down_tube", "seat_tube", "head_tube", "seat_stays", "chain_stays", "bb_shell", "fork"];
const PLACEMENT: &[(&str, Unit)] =
    &[("station_pct", Unit::Pct), ("offset_mm", Unit::Mm), ("size_mm", Unit::Mm), ("rotation_deg", Unit::Deg)];
const MAX_MARKS: usize = 12;
const IMPORT: &str = "appearance.import";
const ADD_TEXT: &str = "appearance.addText";
const REVISION: &str = "appearance.revision";
const STAGED: &str = "appearance.staged";
const PICK: &str = "appearance.pick";

pub const PANELS: &[Panel] = &[
    Panel { cmd: "colours", frame_lock: false, build: colours, apply: apply_colours, instant: no_instant, action: no_action },
    Panel { cmd: "decals", frame_lock: false, build: decals, apply: apply_decals, instant: no_instant, action: decal_action },
    output_panel("generate_step", generate_form),
    output_panel("open_solidcraft", open_solidcraft_form),
    output_panel("open_freecad", open_freecad_form),
    output_panel("export_step", step_form),
    output_panel("export_bodies", bodies_form),
    output_panel("export_mesh", mesh_form),
    output_panel("export_reports", reports_form),
];

fn read(app: &BikeCraftApp) -> Result<Appearance, String> {
    engine::frame(&app.doc().document).get("appearance").map_or_else(|| Ok(Appearance::default()), appearance::read).map_err(|e| app.engine.refused(e))
}

fn part_label(c: &Ctx, part: &str) -> String {
    c.t(&format!("appearance.{part}"))
}

fn appearance_preview(c: &Ctx, form: &mut Form, look: &Appearance) {
    if look.base.is_none() && look.colors.is_empty() && look.marks.is_empty() {
        return;
    }
    type Cached = (u64, String, crate::i18n::Lang, String);
    thread_local! {
        static PREVIEW: std::cell::RefCell<Option<Cached>> = const { std::cell::RefCell::new(None) };
    }
    let doc = c.app.doc();
    let revision = doc.history.revision();
    let cached = PREVIEW.with_borrow(|stored| {
        stored.as_ref().filter(|(id, rev, lang, _)| *id == doc.id && rev == revision && *lang == c.lang).map(|(_, _, _, svg)| svg.clone())
    });
    let svg = cached.or_else(|| {
        let scene =
            bikecraft_presentation::preview_in_language(&doc.document, "side", c.app.engine.resources(), Some(&json!(c.lang.code())), None)
                .ok()?;
        let mut svg = scene["svg"].as_str()?.to_owned();
        engine::mark_appearance(&mut svg, look).ok()?;
        if !super::ciclista::asking() {
            PREVIEW.with_borrow_mut(|stored| *stored = Some((doc.id, revision.into(), c.lang, svg.clone())));
        }
        Some(svg)
    });
    if let Some(svg) = svg {
        form.push(Field::new(APPEARANCE_PREVIEW, "", Kind::Svg { svg, height: 140.0 }, ""));
    }
}

/// The colour an unpainted frame shows in the 3D view: the theme's frame material.
fn theme_colour(app: &BikeCraftApp) -> Color32 {
    app.tokens.model_materials()[0]
}

fn parse_hex_colour(text: &str) -> Option<Color32> {
    let text = text.trim();
    (text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| Color32::from_hex(text).ok())
        .flatten()
}

fn field_text<'a>(form: &'a Form, draft: &'a [String], key: &str) -> Option<(&'a Field, &'a str)> {
    let index = form.fields.iter().position(|f| f.key == key)?;
    Some((&form.fields[index], draft.get(index)?.as_str()))
}

#[derive(Clone, Copy, PartialEq)]
enum ColourSource {
    Own,
    Base,
    Theme,
}

/// Resolve one field against its fallback. Clear wins over committed paint;
/// malformed input keeps the committed value, then the fallback.
fn resolve_field(form: &Form, draft: &[String], key: &str, fallback: (Color32, ColourSource)) -> (Color32, ColourSource, bool) {
    let Some((field, text)) = field_text(form, draft, key) else { return (fallback.0, fallback.1, false) };
    let committed = parse_hex_colour(&field.value);
    if text.trim() == field.value.trim() {
        if let Some(colour) = committed {
            return (colour, ColourSource::Own, false);
        }
        return (fallback.0, fallback.1, false);
    }
    if text.trim().is_empty() {
        return (fallback.0, fallback.1, false);
    }
    if let Some(colour) = parse_hex_colour(text) {
        return (colour, ColourSource::Own, false);
    }
    if let Some(colour) = committed {
        return (colour, ColourSource::Own, true);
    }
    (fallback.0, fallback.1, true)
}

/// The live colour, inheritance hint and format state shared by the form and its wells.
#[derive(Clone, Debug)]
pub(crate) struct ColourResolution {
    pub color: Color32,
    pub hex: String,
    pub hint: Option<String>,
    pub invalid: bool,
}

pub(crate) fn resolve_colour(app: &BikeCraftApp, lang: Lang, form: &Form, draft: &[String], key: &str) -> ColourResolution {
    let theme = theme_colour(app);
    let (base, base_source, base_invalid) = resolve_field(form, draft, "base", (theme, ColourSource::Theme));
    let (color, source, invalid) = if key == "base" {
        (base, base_source, base_invalid)
    } else {
        let inherited = if base_source == ColourSource::Own { ColourSource::Base } else { ColourSource::Theme };
        resolve_field(form, draft, key, (base, inherited))
    };
    let hint = if invalid {
        None
    } else if key == "base" {
        if source == ColourSource::Theme {
            Some(lang.f("appearance_inherits_theme", &[("colour", &theme::hex(theme))]))
        } else {
            Some(lang.t("appearance_hex_format").to_owned())
        }
    } else {
        match source {
            ColourSource::Own => None,
            ColourSource::Base => Some(lang.f("appearance_inherits_base", &[("colour", &theme::hex(base))])),
            ColourSource::Theme => Some(lang.f("appearance_inherits_default", &[("colour", &theme::hex(theme))])),
        }
    };
    ColourResolution { color, hex: theme::hex(color), hint, invalid }
}

/// Colour fields show the accepted format and, when blank, the colour they
/// inherit (the frame colour, else the theme's); the form draws its swatch.
fn colours(c: &Ctx) -> Form {
    let mut form = Form::default();
    let look = read(c.app).unwrap_or_default();
    appearance_preview(c, &mut form, &look);
    form.push(Field::new("base", c.t("appearance.frameColour"), Kind::Text, look.base.clone().unwrap_or_default()));
    form.heading(&c.t("appearance.partColours"));
    for &part in PARTS {
        form.push(Field::new(part, part_label(c, part), Kind::Text, look.colors.get(part).cloned().unwrap_or_default()));
    }
    let draft: Vec<String> = form.fields.iter().map(|f| f.value.clone()).collect();
    for index in 0..form.fields.len() {
        if form.fields[index].key == "base" || PARTS.contains(&form.fields[index].key.as_str()) {
            let hint = resolve_colour(c.app, c.lang, &form, &draft, &form.fields[index].key).hint;
            form.fields[index].hint = hint;
        }
    }
    form.notes.push(c.t("appearance_hex_help"));
    form
}

fn apply_colours(d: &Draft) -> Outcome {
    let mut look = read(d.app)?;
    for (key, value) in d.pairs() {
        let colour = value.as_str().filter(|s| !s.is_empty()).map(str::to_ascii_lowercase);
        if colour.as_deref().is_some_and(|text| parse_hex_colour(text).is_none()) {
            return Err(d.field_error(key, d.app.lang().t("appearance.badColour").to_owned()));
        }
        match (key, colour) {
            ("base", colour) => look.base = colour,
            (part, Some(colour)) => {
                look.colors.insert(part.to_owned(), colour);
            }
            (part, None) => {
                look.colors.remove(part);
            }
        }
    }
    apply(d.app, look)
}

fn draft_revision(app: &BikeCraftApp) -> String {
    let history = &app.doc().history;
    format!("{}:{}", history.revision(), history.steps().len())
}

fn staged(app: &BikeCraftApp, revision: Option<&String>, marks: Option<&String>) -> Vec<Mark> {
    // Apply/undo rebuild the shared form. Only the history step that owns this
    // draft can display its uncommitted additions.
    if revision.is_some_and(|r| *r == draft_revision(app)) {
        marks.and_then(|m| serde_json::from_str(m).ok()).unwrap_or_default()
    } else {
        Vec::new()
    }
}

fn decals(c: &Ctx) -> Form {
    let look = read(c.app).unwrap_or_default();
    let pending = staged(c.app, c.sel.get(REVISION), c.sel.get(STAGED));
    let can_add = look.marks.len() + pending.len() < MAX_MARKS;
    let mut form = Form::default();
    appearance_preview(c, &mut form, &look);
    form.push(Field::new(ADD_TEXT, c.t(ADD_TEXT), Kind::Button, "").enabled(can_add));
    form.push(Field::new(IMPORT, c.t(IMPORT), Kind::Button, "").enabled(can_add));
    if look.marks.is_empty() && pending.is_empty() {
        form.notes.push(c.t("appearance.help"));
    }
    for mark in &look.marks {
        decal_fields(c, &mut form, mark, false);
    }
    for mark in &pending {
        decal_fields(c, &mut form, mark, true);
    }
    form
}

fn mark_key(mark: &Mark, field: &str) -> String {
    format!("{}:{field}", mark.id)
}

fn decal_fields(c: &Ctx, form: &mut Form, mark: &Mark, new: bool) {
    let text = match &mark.art {
        Art::Text { text } => Some(text.as_str()),
        Art::Vector { .. } => None,
    };
    let legend = if text.is_some() { "appearance.textLegend" } else { "appearance.logoLegend" };
    // The app's own `decal-<n>` reads as its number.
    form.heading(&c.lang.f(legend, &[("id", bikecraft_core::generated_number(&mark.id, "decal-").unwrap_or(&mark.id))]));
    if let Some(text) = text {
        form.push(Field::new(mark_key(mark, "text"), c.t("appearance.decalText"), Kind::Text, text.trim()));
    }
    let tubes = PARTS[..4].iter().map(|&part| (part.to_owned(), part_label(c, part))).collect();
    form.push(c.choice(&mark_key(mark, "tube"), "appearance.tube", tubes, &mark.tube));
    form.push(
        Field::new(mark_key(mark, "color"), c.t("appearance.decalColour"), Kind::Text, &mark.color).hint(c.t("appearance_hex_format")),
    );
    for (&(field, unit), value) in PLACEMENT.iter().zip([mark.station_pct / 100.0, mark.offset_mm, mark.size_mm, mark.rotation_deg]) {
        // The core validates Studio's inclusive bounds.
        form.push(Field::new(
            mark_key(mark, field),
            c.t(&format!("appearance.{field}")),
            Kind::Number { unit, min: None, max: None },
            super::format(c.lang, c.units, unit, value),
        ));
    }
    let (key, label) = if new { ("include", "appearance_include_decal") } else { ("remove", "appearance.remove") };
    form.push(c.check(&mark_key(mark, key), label, false));
}

fn apply_decals(d: &Draft) -> Outcome {
    let mut look = read(d.app)?;
    let saved = look.marks.len();
    let pending = staged(d.app, d.sel.get(REVISION), d.sel.get(STAGED));
    look.marks.extend(pending);
    let mut marks = Vec::new();
    for (index, mark) in look.marks.iter().enumerate() {
        let checked = |field| d.get(&mark_key(mark, field)).and_then(Value::as_bool) == Some(true);
        if checked("remove") || (index >= saved && !checked("include")) {
            continue;
        }
        let mut next = json!(mark);
        if let Some(tube) = d.get(&mark_key(mark, "tube")) {
            next["tube"] = tube.clone();
        }
        let colour_key = mark_key(mark, "color");
        if let Some(colour) = d.get(&colour_key).and_then(Value::as_str) {
            if parse_hex_colour(colour).is_none() {
                return Err(d.field_error(&colour_key, "Invalid decal identifier, tube, placement or color".into()));
            }
            next["color"] = json!(colour.to_ascii_lowercase());
        }
        for &(field, unit) in PLACEMENT {
            if let Some(value) = d.get(&mark_key(mark, field)) {
                let (lo, hi) = match field {
                    "station_pct" => (0., 100.),
                    "offset_mm" => (-60., 60.),
                    "size_mm" => (4., 120.),
                    _ => (-180., 180.),
                };
                // The station is typed in percent; its parsed value is a fraction.
                let key = mark_key(mark, field);
                match value.as_f64() {
                    Some(v) if field == "station_pct" => d.in_range(&key, Unit::Percent, v * 100., lo, hi)?,
                    Some(v) => d.in_range(&key, unit, v, lo, hi)?,
                    None => {}
                }
                next[field] = if field == "station_pct" {
                    // The form's percentage parser yields a fraction; Studio
                    // sends the exact percentage typed into its input.
                    let text = d.text(&mark_key(mark, field)).unwrap_or_default();
                    json!(text.replace(',', ".").parse::<f64>().ok())
                } else {
                    value.clone()
                };
            }
        }
        let text_key = mark_key(mark, "text");
        if let Some(i) = d.form.fields.iter().position(|f| f.key == text_key && d.get(&f.key).is_some()) {
            let text = &d.draft[i];
            if text.trim().is_empty() || text.chars().count() > 40 || text.chars().any(char::is_control) {
                return Err(d.field_error(&text_key, d.app.lang().t("refusal.decalText").into()));
            }
            next["art"]["text"] = json!(text);
        }
        marks.push(next);
    }
    project_appearance(d.app, look.base, look.colors, marks)
}

fn apply(app: &BikeCraftApp, look: Appearance) -> Outcome {
    let marks = look.marks.iter().map(|mark| json!(mark)).collect();
    project_appearance(app, look.base, look.colors, marks)
}

fn project_appearance(
    app: &BikeCraftApp,
    base: Option<String>,
    colors: std::collections::BTreeMap<String, String>,
    marks: Vec<Value>,
) -> Outcome {
    // Studio frame-appearance.js: bindFrameAppearance's submit sends the whole
    // appearance, always with colors and marks, and with base only if enabled.
    let mut look = json!({});
    if let Some(base) = base {
        look["base"] = json!(base);
    }
    look["colors"] = json!(colors);
    look["marks"] = json!(marks);
    app.engine.operation("project.appearance", json!({"document": app.doc().document, "appearance": look})).map(Some)
}

fn decal_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let art = match key {
        ADD_TEXT => Art::Text { text: "BikeCraft".into() },
        IMPORT => {
            let Some((_, bytes)) = app.take_panel_file() else {
                let ticket = pick_ticket(app);
                app.panel_mut().unwrap().sel.insert(PICK.into(), ticket);
                app.pick_panel_file(IMPORT);
                return Ok(None);
            };
            let ticket = pick_ticket(app);
            if app.panel_mut().unwrap().sel.remove(PICK).as_deref() != Some(ticket.as_str()) {
                return Ok(None);
            }
            logo(&bytes).ok_or_else(|| app.lang().t("appearance.invalidLogo").to_owned())?
        }
        _ => return Ok(None),
    };
    stage_decal(app, art)?;
    Ok(None)
}

fn pick_ticket(app: &BikeCraftApp) -> String {
    // Studio ignores a file result if its editor changed while the file read was pending.
    let panel = app.panel().unwrap();
    json!([draft_revision(app), panel.sel.get(STAGED), panel.draft]).to_string()
}

fn logo(bytes: &[u8]) -> Option<Art> {
    if bytes.len() > 64 * 1024 {
        return None;
    }
    let file: Value = serde_json::from_slice(bytes).ok()?;
    let mark = json!({
        "id": "decal-1", "tube": "head_tube", "station_pct": 50, "offset_mm": 0,
        "size_mm": 16, "rotation_deg": 0, "color": bikecraft_ui_kit::theme::hex(bikecraft_ui_kit::theme::PAPER),
        "art": {"kind": "vector", "polygons": file.get("polygons")?},
    });
    let mut look = appearance::read(&json!({"marks": [mark]})).ok()?;
    Some(look.marks.pop()?.art)
}

fn stage_decal(app: &mut BikeCraftApp, art: Art) -> Result<(), String> {
    let look = read(app)?;
    let panel = app.panel().unwrap();
    let mut pending = staged(app, panel.sel.get(REVISION), panel.sel.get(STAGED));
    if look.marks.len() + pending.len() >= MAX_MARKS {
        return Ok(());
    }
    let id = (1..=MAX_MARKS).map(|i| format!("decal-{i}")).find(|id| look.marks.iter().chain(&pending).all(|mark| mark.id != *id)).unwrap();
    let logo = matches!(art, Art::Vector { .. });
    let mark = Mark {
        id,
        tube: if logo { "head_tube" } else { "down_tube" }.into(),
        station_pct: 50.0,
        offset_mm: 0.0,
        size_mm: if logo { 16.0 } else { 20.0 },
        rotation_deg: 0.0,
        color: bikecraft_ui_kit::theme::hex(bikecraft_ui_kit::theme::PAPER),
        art,
    };
    let focus = mark_key(&mark, if logo { "tube" } else { "text" });
    let include = mark_key(&mark, "include");
    pending.push(mark);

    let revision = draft_revision(app);
    let marks = json!(pending).to_string();
    crate::forms::tubi::restructure(
        app,
        |sel| {
            sel.insert(REVISION.into(), revision);
            sel.insert(STAGED.into(), marks);
        },
        &[(include, "true".into())],
    );
    let form = app.form().unwrap();
    app.panel_mut().unwrap().focus = form.fields.iter().position(|f| f.key == focus);
    Ok(())
}

// ----- 3D › Genera and 3D › Esporta ---------------------------------------------------
//
// Studio builds the 3D model on its local server (`studio.js: startBuild`,
// `runBuildCommand`, `/api/build/*`) and shows the job's state, its downloads and
// the body exports. Here the same results come from the core without a server:
// `project.cad_plan` (C1), `project.cad_mesh` (C2) and, natively, `project.cad_step`
// (C3, with its validation report), run as a background job with progress and
// cancel. Exports and builds never change the document or add a history step.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::app::ToastKind;
use crate::io;

const GENERATE: &str = "genera.generate";
const CANCEL: &str = "genera.cancel";
const BODY: &str = "genera.body";
const OPEN_SOLIDCRAFT: &str = "genera.open.solidcraft";
const OPEN_FREECAD: &str = "genera.open.freecad";
/// Download buttons: the field key is the export key of [`encode`].
pub const DOWNLOAD_STEP: &str = "download_step";
pub const DOWNLOAD_BODY_STEP: &str = "download_body_step";
pub const DOWNLOAD_BODY_OBJ: &str = "download_body_obj";
pub const DOWNLOAD_OBJ: &str = "download_obj";
pub const DOWNLOAD_VALIDATION: &str = "download_validation";
pub const DOWNLOAD_MASS: &str = "download_mass";
pub const DOWNLOAD_BOM: &str = "download_bom";

/// STEP needs cadrum and OCCT, which only the native build links.
const STEP: bool = cfg!(not(target_family = "wasm"));
/// The settings flag (#265) the 3D view and every 3D export share: the core's
/// `cope_tube_ends`. Off unless set, as the plain export default (#292).
pub const COPE: &str = "cope_tube_ends";

pub fn cope(app: &BikeCraftApp) -> bool {
    app.settings.flags.get(COPE) == Some(&true)
}

#[cfg(not(target_family = "wasm"))]
fn cad_payload(app: &BikeCraftApp) -> Value {
    json!({"document": app.doc().document, "cope_tube_ends": cope(app)})
}

/// The Cope tube ends switch, in the View panel and the 3D export panels.
pub fn cope_field(c: &Ctx) -> Field {
    c.check(COPE, "genera.copeEnds", cope(c.app)).hint(c.t("genera.copeHint")).behaviour(Behaviour::Instant)
}

pub(super) fn output_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key == COPE {
        app.settings.flags.insert(COPE.into(), value == "true");
    }
    Ok(None)
}

const fn output_panel(cmd: &'static str, build: fn(&Ctx) -> Form) -> Panel {
    Panel { cmd, frame_lock: false, build, apply: no_apply, instant: output_instant, action: output_action }
}

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

/// A program that opens the generated STEP (Q77): installed copies only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    SolidCraft,
    FreeCad,
}

impl Program {
    pub fn name(self) -> &'static str {
        match self {
            Self::SolidCraft => "SolidCraft",
            Self::FreeCad => "FreeCAD",
        }
    }

    /// The installed program: `BIKECRAFT_SOLIDCRAFT_APP` / `BIKECRAFT_FREECAD_APP`
    /// (empty: treat as absent), else the usual places. Looked up once per run.
    pub fn locate(self) -> Option<std::path::PathBuf> {
        #[cfg(not(target_family = "wasm"))]
        {
            use std::sync::OnceLock;
            static FOUND: [OnceLock<Option<std::path::PathBuf>>; 2] = [OnceLock::new(), OnceLock::new()];
            FOUND[self as usize].get_or_init(|| self.search()).clone()
        }
        #[cfg(target_family = "wasm")]
        None
    }

    #[cfg(not(target_family = "wasm"))]
    fn search(self) -> Option<std::path::PathBuf> {
        use std::path::{Path, PathBuf};
        let (variable, app, executables): (&str, &str, &[&str]) = match self {
            Self::SolidCraft => ("BIKECRAFT_SOLIDCRAFT_APP", "SolidCraft.app", &["solidcraft", "SolidCraft"]),
            Self::FreeCad => ("BIKECRAFT_FREECAD_APP", "FreeCAD.app", &["freecad", "FreeCAD"]),
        };
        if let Some(path) = std::env::var_os(variable) {
            return (!path.is_empty() && Path::new(&path).exists()).then(|| PathBuf::from(path));
        }
        let mut candidates = Vec::new();
        if cfg!(target_os = "macos") {
            candidates.push(Path::new("/Applications").join(app));
            if let Some(home) = std::env::var_os("HOME") {
                candidates.push(Path::new(&home).join("Applications").join(app));
            }
        }
        let suffix = if cfg!(windows) { ".exe" } else { "" };
        for dir in std::env::var_os("PATH").iter().flat_map(std::env::split_paths) {
            candidates.extend(executables.iter().map(|name| dir.join(format!("{name}{suffix}"))));
        }
        if cfg!(windows) && self == Self::FreeCad {
            for root in ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os) {
                let found = std::fs::read_dir(&root).into_iter().flatten().flatten().map(|entry| entry.path());
                candidates.extend(
                    found
                        .filter(|path| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("FreeCAD")))
                        .map(|path| path.join("bin").join("freecad.exe")),
                );
            }
        }
        candidates.into_iter().find(|path| path.exists())
    }
}

/// Where Open in writes the STEP and the program that opens it.
#[derive(Clone, Debug)]
pub struct Opener {
    pub program: Program,
    pub path: std::path::PathBuf,
    pub dir: std::path::PathBuf,
}

impl Opener {
    fn installed(program: Program) -> Option<Self> {
        Some(Self { program, path: program.locate()?, dir: std::env::temp_dir().join("bikecraft-step") })
    }

    /// Write `step` as `<stem>.step` and open it; the written file on success.
    fn open(&self, stem: &str, step: &str) -> Result<std::path::PathBuf, String> {
        #[cfg(not(target_family = "wasm"))]
        {
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            let file = self.dir.join(format!("{stem}.step"));
            std::fs::write(&file, step).map_err(|e| e.to_string())?;
            let mut command = if cfg!(target_os = "macos") && self.path.extension().is_some_and(|e| e == "app") {
                let mut open = std::process::Command::new("open");
                open.arg("-a").arg(&self.path);
                open
            } else {
                std::process::Command::new(&self.path)
            };
            command.arg(&file).spawn().map_err(|e| e.to_string())?;
            Ok(file)
        }
        #[cfg(target_family = "wasm")]
        {
            let _ = (stem, step);
            Err("native app only".into())
        }
    }
}

// ----- the build job --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Plan,
    Mesh,
    Step,
    Bodies,
}

impl Stage {
    fn key(self) -> &'static str {
        match self {
            Self::Plan => "genera.stage.plan",
            Self::Mesh => "genera.stage.mesh",
            Self::Step => "genera.stage.step",
            Self::Bodies => "genera.stage.bodies",
        }
    }
}

/// What a finished build produced (Studio's `record.download` and `body_downloads`).
#[derive(Debug)]
pub struct Output {
    /// The plan's body names, in plan order.
    pub bodies: Vec<String>,
    pub mesh: Arc<bikecraft_core::cad::PreviewMesh>,
    /// `project.cad_step`'s text and validation report (native).
    pub step: Option<String>,
    pub report: Option<Value>,
    /// One STEP per body, in plan order (native).
    pub body_steps: Vec<(String, String)>,
    /// The core's engine metadata of the build.
    pub metadata: Value,
}

#[derive(Debug)]
enum Failure {
    Cancelled,
    Failed(String),
    /// `project.cad_step` refused the geometry (Studio's `step.unsupported`).
    #[cfg(not(target_family = "wasm"))]
    Step(String),
}

#[derive(Default)]
struct Progress {
    stage: Stage,
    done: usize,
    total: usize,
    body: String,
    result: Option<Result<Output, Failure>>,
    /// The STEP file Open in wrote, or why it could not.
    opened: Option<(Program, Result<std::path::PathBuf, String>)>,
}

/// Shared between the UI thread and the worker.
#[derive(Default)]
struct Shared {
    cancel: AtomicBool,
    progress: Mutex<Progress>,
    open: Mutex<Option<Opener>>,
}

struct Job {
    revision: String,
    digest: String,
    shared: Arc<Shared>,
    /// The build ended without results: cancelled, or failed with a message.
    ended: Option<Failure>,
}

/// A finished build of one project tab.
pub struct Built {
    pub revision: String,
    pub name: String,
    /// The first 12 hex digits of the saved document's SHA-256.
    pub digest: String,
    pub output: Arc<Output>,
}

#[derive(Default)]
struct Entry {
    job: Option<Job>,
    built: Option<Built>,
    /// The current revision's preview mesh, for exports without a build (web).
    mesh: Option<(String, Arc<bikecraft_core::cad::PreviewMesh>)>,
    /// The last Open in: the program and the STEP file written, or the error.
    opened: Option<(Program, Result<std::path::PathBuf, String>)>,
}

thread_local! {
    // Per project tab, by its id: every load opens a new tab with a new id, so a
    // tab's builds always belong to its own history. The UI thread owns it;
    // workers share `Shared`.
    static BUILDS: RefCell<BTreeMap<u64, Entry>> = RefCell::default();
}

static WAKER: Mutex<Option<egui::Context>> = Mutex::new(None);

/// The native window's context, so a running build repaints the panel when it
/// moves on (`main.rs`). Without it the panel updates on the next frame.
pub fn set_waker(ctx: egui::Context) {
    if let Ok(mut waker) = WAKER.lock() {
        *waker = Some(ctx);
    }
}

fn wake() {
    if let Some(ctx) = WAKER.lock().ok().and_then(|w| w.clone()) {
        ctx.request_repaint();
    }
}

fn with_entry<R>(app: &BikeCraftApp, f: impl FnOnce(&mut Entry) -> R) -> R {
    let id = app.doc().id;
    BUILDS.with(|builds| {
        let mut builds = builds.borrow_mut();
        // Forget closed tabs.
        builds.retain(|other, _| *other == id || app.doc_index(*other).is_some());
        f(builds.entry(id).or_default())
    })
}

/// Toggling the switch invalidates both the rendered mesh and generated files.
pub(crate) fn revision(app: &BikeCraftApp) -> String {
    let revision = app.doc().history.revision();
    if cope(app) {
        format!("{revision}+coped")
    } else {
        revision.to_string()
    }
}

fn digest(document: &Value) -> String {
    bikecraft_host::json::sha256_hex(&bikecraft_host::project::save(document))[..12].to_string()
}

/// Move a finished job's results into the tab (called before every read).
fn sync(app: &BikeCraftApp) {
    let name = app.doc().name(app.lang());
    with_entry(app, |entry| {
        let Some(job) = entry.job.as_mut() else { return };
        let mut progress = job.shared.progress.lock().unwrap();
        if let Some(opened) = progress.opened.take() {
            entry.opened = Some(opened);
        }
        match progress.result.take() {
            Some(Ok(output)) => {
                drop(progress);
                let job = entry.job.take().unwrap();
                entry.built = Some(Built { revision: job.revision, name, digest: job.digest, output: Arc::new(output) });
            }
            Some(Err(failure)) => {
                drop(progress);
                job.ended = Some(failure);
            }
            None => {}
        }
    });
}

/// The state shown in the panels and the tree.
#[derive(Debug, PartialEq)]
pub enum State {
    Idle,
    Running { stage: Stage, done: usize, total: usize, body: String, cancelling: bool },
    Cancelled,
    Failed(String),
    Complete { current: bool, bodies: usize },
}

pub fn state(app: &BikeCraftApp) -> State {
    sync(app);
    let current = revision(app);
    with_entry(app, |entry| match &entry.job {
        Some(Job { ended: Some(Failure::Cancelled), .. }) => State::Cancelled,
        Some(Job { ended: Some(Failure::Failed(message)), .. }) => State::Failed(message.clone()),
        #[cfg(not(target_family = "wasm"))]
        Some(Job { ended: Some(Failure::Step(reason)), .. }) => State::Failed(app.lang().f("step.unsupported", &[("reason", reason)])),
        Some(job) => {
            let progress = job.shared.progress.lock().unwrap();
            State::Running {
                stage: progress.stage,
                done: progress.done,
                total: progress.total,
                body: progress.body.clone(),
                cancelling: job.shared.cancel.load(Ordering::SeqCst),
            }
        }
        None => match &entry.built {
            Some(built) => State::Complete { current: built.revision == current, bodies: built.output.bodies.len() },
            None => State::Idle,
        },
    })
}

/// The last finished build of the active tab, as the panels show it.
pub struct BuiltView {
    pub name: String,
    pub digest: String,
    pub output: Arc<Output>,
    /// Built from the tab's current revision (Studio: `build.currentResults`).
    pub current: bool,
}

/// The last finished build of the active tab, if any.
pub fn built(app: &BikeCraftApp) -> Option<BuiltView> {
    sync(app);
    let current = revision(app);
    with_entry(app, |entry| {
        entry.built.as_ref().map(|b| BuiltView {
            name: b.name.clone(),
            digest: b.digest.clone(),
            output: b.output.clone(),
            current: b.revision == current,
        })
    })
}

/// Block until the active tab's build has finished (tests, smokes).
pub fn wait(app: &BikeCraftApp) {
    loop {
        if !matches!(state(app), State::Running { .. }) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Start a build of the active tab's current revision (no-op while one runs).
pub fn start(app: &mut BikeCraftApp, open: Option<Opener>) {
    if matches!(state(app), State::Running { .. }) {
        if let Some(open) = open {
            with_entry(app, |entry| {
                if let Some(job) = &entry.job {
                    *job.shared.open.lock().unwrap() = Some(open);
                }
            });
        }
        return;
    }
    #[cfg(not(target_family = "wasm"))]
    let payload = cad_payload(app);
    let digest = digest(&app.doc().document);
    #[cfg(not(target_family = "wasm"))]
    let stem = stem(app, &digest);
    let shared = Arc::new(Shared { open: Mutex::new(open), ..Shared::default() });
    let job = Job { revision: revision(app), digest, shared: shared.clone(), ended: None };
    with_entry(app, |entry| entry.job = Some(job));
    #[cfg(target_family = "wasm")]
    crate::export_job::compute(mesh_job(app), move |result| {
        let result = result.map_err(Failure::Failed).and_then(|bytes| {
            if shared.cancel.load(Ordering::SeqCst) {
                return Err(Failure::Cancelled);
            }
            let mesh: bikecraft_core::cad::PreviewMesh = serde_json::from_slice(&bytes).map_err(|e| Failure::Failed(e.to_string()))?;
            if mesh.omitted.iter().any(|id| bikecraft_core::cad::ATTACHED_SECTIONS.contains(&id.as_str())) {
                return Err(Failure::Failed(bikecraft_core::cad::ATTACHED_ERROR.into()));
            }
            let bodies = mesh.bodies.iter().map(|b| b.id.clone()).collect();
            Ok(Output {
                bodies,
                mesh: Arc::new(mesh),
                step: None,
                report: None,
                body_steps: Vec::new(),
                metadata: bikecraft_core::engine_metadata(),
            })
        });
        shared.progress.lock().unwrap().result = Some(result);
        wake();
    });
    #[cfg(not(target_family = "wasm"))]
    let resources = app.engine.resources().clone();
    #[cfg(not(target_family = "wasm"))]
    let run = move || {
        let result = work(&payload, &resources, &shared);
        let open = shared.open.lock().unwrap().take();
        let opened = match (&result, open) {
            (Ok(Output { step: Some(step), .. }), Some(opener)) => Some((opener.program, opener.open(&stem, step))),
            _ => None,
        };
        let mut progress = shared.progress.lock().unwrap();
        progress.result = Some(result);
        progress.opened = opened;
        drop(progress);
        wake();
    };
    #[cfg(not(target_family = "wasm"))]
    std::thread::spawn(run);
}

/// Ask the running build to stop; it stops at the next stage and keeps nothing.
pub fn cancel(app: &BikeCraftApp) {
    with_entry(app, |entry| {
        if let Some(job) = &entry.job {
            job.shared.cancel.store(true, Ordering::SeqCst);
        }
    });
}

/// One core operation, as Studio's worker sends it; the result and the engine metadata.
fn operation(resources: &bikecraft_core::Resources, op: &str, payload: Value) -> Result<(Value, Value), Failure> {
    let mut response = bikecraft_core::execute(&json!({"contract_version": 1, "operation": op, "payload": payload}), resources);
    if response["ok"] != true {
        let error = &response["errors"][0];
        let message = error["message"].as_str().or(error["code"].as_str()).unwrap_or("error").to_string();
        return Err(Failure::Failed(message));
    }
    let result = response["result"].take();
    let metadata = json!({
        "contract_version": response["contract_version"],
        "engine": response["engine"],
        "generator_versions": response["generator_versions"],
    });
    Ok((result, metadata))
}

#[cfg(not(target_family = "wasm"))]
fn work(payload: &Value, resources: &bikecraft_core::Resources, shared: &Shared) -> Result<Output, Failure> {
    let step = |stage: Stage, done: usize, total: usize, body: &str| {
        if shared.cancel.load(Ordering::SeqCst) {
            return Err(Failure::Cancelled);
        }
        let mut progress = shared.progress.lock().unwrap();
        (progress.stage, progress.done, progress.total, progress.body) = (stage, done, total, body.to_string());
        drop(progress);
        wake();
        Ok(())
    };
    step(Stage::Plan, 0, 2, "")?;
    let (plan, metadata) = operation(resources, "project.cad_plan", payload.clone())?;
    let bodies: Vec<String> =
        plan["bodies"].as_array().into_iter().flatten().filter_map(|b| b["name"].as_str().map(str::to_owned)).collect();
    let total = if STEP { 3 + bodies.len() } else { 2 };
    step(Stage::Mesh, 1, total, "")?;
    let (mesh, _) = operation(resources, "project.cad_mesh", payload.clone())?;
    let mesh = Arc::new(serde_json::from_value(mesh).map_err(|e| Failure::Failed(e.to_string()))?);
    let mut output = Output { bodies, mesh, step: None, report: None, body_steps: Vec::new(), metadata };
    if STEP {
        step(Stage::Step, 2, total, "")?;
        let (mut export, _) = operation(resources, "project.cad_step", payload.clone()).map_err(step_failure)?;
        output.step = export["step"].as_str().map(str::to_owned);
        output.report = Some(export["report"].take());
        for (i, name) in output.bodies.clone().iter().enumerate() {
            step(Stage::Bodies, 3 + i, total, name)?;
            let mut body = payload.clone();
            body["body_name"] = json!(name);
            let (one, _) = operation(resources, "project.cad_step", body).map_err(step_failure)?;
            output.body_steps.push((name.clone(), one["step"].as_str().unwrap_or_default().to_owned()));
        }
    }
    step(Stage::Bodies, total, total, "")?;
    Ok(output)
}

#[cfg(not(target_family = "wasm"))]
fn step_failure(failure: Failure) -> Failure {
    match failure {
        Failure::Failed(reason) => Failure::Step(reason),
        other => other,
    }
}

/// The STEP file name Open in writes: the project's file name and the revision digest.
fn stem(app: &BikeCraftApp, digest: &str) -> String {
    format!("{}-{digest}", io::file_name_for(&app.doc().name(app.lang())).trim_end_matches(".json"))
}

#[cfg(target_family = "wasm")]
fn mesh_job(app: &BikeCraftApp) -> bikecraft_sheet_pdf::job::Job {
    // The preview drops the drivetrain and other unmodelled attachments.
    bikecraft_sheet_pdf::job::Job::CadMesh {
        cope: cope(app),
        document: app.doc().document.clone(),
        catalog: json!({"tubes": app.engine.resources().tubes}),
    }
}

/// None while Online loads the worker or computes this revision.
pub(crate) fn preview(app: &BikeCraftApp) -> Option<Result<bikecraft_core::cad::PreviewMesh, String>> {
    #[cfg(target_family = "wasm")]
    {
        let key = format!("cad:{}:{}", app.doc().id, revision(app));
        let result = crate::export_job::computed(&key, || mesh_job(app))?;
        Some(result.and_then(|data| serde_json::from_slice(&data).map_err(|e| e.to_string())))
    }
    #[cfg(not(target_family = "wasm"))]
    Some(
        bikecraft_core::cad::preview_mesh_with(&app.doc().document, bikecraft_core::cad::Space::Ground, cope(app), app.engine.resources())
            .map_err(|e| app.engine.refused(e)),
    )
}

/// The current revision's preview mesh: the build's when current, else computed
/// once per revision (`project.cad_mesh`, milliseconds; the web has no build).
pub fn current_mesh(app: &BikeCraftApp) -> Result<Arc<bikecraft_core::cad::PreviewMesh>, String> {
    if let Some(b) = built(app).filter(|b| b.current) {
        return Ok(b.output.mesh.clone());
    }
    let current = revision(app);
    if let Some(mesh) = with_entry(app, |entry| entry.mesh.as_ref().filter(|(r, _)| *r == current).map(|(_, m)| m.clone())) {
        return Ok(mesh);
    }
    let mesh = Arc::new(preview(app).ok_or_else(|| app.lang().t("genera.running").to_string())??);
    with_entry(app, |entry| entry.mesh = Some((current, mesh.clone())));
    Ok(mesh)
}

// ----- panels -----------------------------------------------------------------------------

fn button(c: &Ctx, key: &str, label: &str, enabled: bool) -> Field {
    Field::new(key, c.t(label), Kind::Button, "").enabled(enabled)
}

/// Studio's build feedback (`syncBuild`): the state, the progress and the last
/// build's revision, current or earlier.
fn status_fields(c: &Ctx, form: &mut Form) -> State {
    let state = state(c.app);
    let status = match &state {
        State::Idle => c.t("genera.idle"),
        State::Running { cancelling: true, .. } => c.t("build.state.cancelling"),
        State::Running { .. } => c.t("genera.running"),
        State::Cancelled => c.t("build.state.cancelled"),
        State::Failed(_) => c.t("build.state.failed"),
        State::Complete { .. } => c.t("build.state.complete"),
    };
    // Shown values must not change while the panel is open (a changed value reads
    // as a pending edit), so the build's state is the row's label.
    form.push(Field::new("genera.statusRow", status, Kind::Info, ""));
    if let State::Running { stage, done, total, body, .. } = &state {
        let stage = if body.is_empty() { c.t(stage.key()) } else { format!("{} · {body}", c.t(stage.key())) };
        let text = c.lang.f("genera.progress", &[("stage", &stage), ("done", &done.to_string()), ("total", &total.to_string())]);
        form.notes.push(text);
    }
    if let State::Failed(message) = &state {
        form.notes.push(message.clone());
    }
    if let Some(b) = built(c.app) {
        // The downloadable revision may be older than the current preview.
        let count = b.output.report.as_ref().and_then(|r| r["solid_count"].as_u64()).unwrap_or(b.output.bodies.len() as u64);
        let key = if count == 1 { "build.verifiedBody" } else { "build.verifiedBodies" };
        let bodies = if b.output.step.is_some() {
            c.lang.f(key, &[("count", &count.to_string())])
        } else {
            format!("{count} {}", c.t("genera.bodies").to_lowercase())
        };
        let label = format!("{} {} · {bodies}", c.t("genera.revision"), b.digest);
        let mut revision = Field::new("genera.revisionRow", label, Kind::Info, "");
        revision.hint = super::modello::omitted_note(c.lang, &b.output.mesh.omitted);
        form.push(revision);
        form.notes.push(c.t(if b.current { "build.currentResults" } else { "build.staleResults" }));
    }
    state
}

/// Generate, Retry or Cancel, as the state allows.
fn build_controls(c: &Ctx, form: &mut Form, state: &State) {
    match state {
        State::Running { cancelling, .. } => form.push(button(c, CANCEL, "build.cancel", !cancelling)),
        State::Cancelled | State::Failed(_) => form.push(button(c, GENERATE, "build.retry", true)),
        _ => form.push(button(c, GENERATE, "build.generate", true)),
    }
}

fn generate_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    // Keep the switch before the rows that appear when a build finishes.
    form.push(cope_field(c));
    let state = status_fields(c, &mut form);
    build_controls(c, &mut form, &state);
    if let Some(b) = built(c.app) {
        results_table(c, &mut form, &b);
    }
    form.notes.push(c.t("genera.scope"));
    form
}

/// The validation report per body: Studio lists the verified bodies; the
/// reopened volume and its difference from the expected one come from C3.
fn results_table(c: &Ctx, form: &mut Form, b: &BuiltView) {
    let columns = vec![c.t("genera.table.body"), c.t("genera.table.volume"), c.t("genera.table.difference")];
    let rows = match &b.output.report {
        Some(report) => report["bodies"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|body| {
                let volume = body["reopened_volume_mm3"].as_f64().unwrap_or(f64::NAN);
                let expected = body["expected_volume_mm3"].as_f64().unwrap_or(f64::NAN);
                let difference = if expected.abs() > 0.0 { (volume - expected) / expected * 100.0 } else { f64::NAN };
                // No "-0.000 %" for differences below the printed precision.
                let difference = if difference.abs() < 0.0005 { 0.0 } else { difference };
                vec![
                    body["name"].as_str().unwrap_or_default().to_owned(),
                    c.lang.number(volume, 0),
                    format!("{} %", c.lang.number(difference, 3)),
                ]
            })
            .collect(),
        None => b.output.bodies.iter().map(|name| vec![name.clone(), "—".into(), "—".into()]).collect(),
    };
    form.push(Field::new("genera.results", c.t("build.results"), Kind::Table { columns, rows }, ""));
}

fn open_form(c: &Ctx, program: Program, key: &str) -> Form {
    let mut form = Form::default();
    let name = program.name();
    let opener = Opener::installed(program);
    match &opener {
        Some(o) => {
            let file = o.path.file_name().map_or_else(|| o.path.display().to_string(), |f| f.to_string_lossy().into_owned());
            form.info("genera.programRow", &c.t("genera.program"), file);
        }
        None => form.notes.push(c.lang.f("genera.openIn.missing", &[("program", name)])),
    }
    let state = status_fields(c, &mut form);
    let running = matches!(state, State::Running { .. });
    let label = c.lang.f("genera.openIn", &[("program", name)]);
    form.push(Field::new(key, label, Kind::Button, "").enabled(opener.is_some() && STEP && !running));
    if running {
        let pending = with_entry(c.app, |entry| {
            entry.job.as_ref().and_then(|job| job.shared.open.lock().ok()?.as_ref().map(|o| o.program)) == Some(program)
        });
        if pending {
            form.notes.push(c.lang.f("genera.openIn.after", &[("program", name)]));
        }
        build_controls(c, &mut form, &state);
    }
    match with_entry(c.app, |entry| entry.opened.clone()) {
        Some((p, Ok(file))) if p == program => {
            form.notes.push(c.lang.f("genera.openIn.opened", &[("program", name), ("file", &file.display().to_string())]))
        }
        Some((p, Err(error))) if p == program => form.notes.push(error),
        _ => {}
    }
    form.notes.push(c.lang.f("genera.openIn.help", &[("program", name)]));
    form
}

fn open_solidcraft_form(c: &Ctx) -> Form {
    open_form(c, Program::SolidCraft, OPEN_SOLIDCRAFT)
}

fn open_freecad_form(c: &Ctx) -> Form {
    open_form(c, Program::FreeCad, OPEN_FREECAD)
}

fn step_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    form.push(cope_field(c));
    let state = status_fields(c, &mut form);
    let ready = built(c.app).is_some_and(|b| b.current && b.output.step.is_some());
    form.push(button(c, DOWNLOAD_STEP, "freecad.downloadStep", ready));
    build_controls(c, &mut form, &state);
    form.notes.push(c.t("genera.scope"));
    form
}

fn selected_body(app: &BikeCraftApp, sel: &BTreeMap<String, String>, mesh: &bikecraft_core::cad::PreviewMesh) -> Option<String> {
    let chosen = sel.get(BODY).filter(|name| mesh.bodies.iter().any(|b| b.id == **name));
    chosen.cloned().or_else(|| mesh.bodies.first().map(|b| b.id.clone())).filter(|_| app.has_doc())
}

fn bodies_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    form.push(cope_field(c));
    let mesh = match current_mesh(c.app) {
        Ok(mesh) => mesh,
        Err(error) => {
            form.notes.push(error);
            return form;
        }
    };
    let body = selected_body(c.app, c.sel, &mesh).unwrap_or_default();
    let tubes = c.app.tubes();
    let names = mesh.bodies.iter().map(|b| (b.id.clone(), super::modello::body_label(c.lang, &tubes, &c.app.doc().document, &c.app.doc().drawing.scene, &b.id))).collect();
    form.push(c.choice(BODY, "componentExport.body", names, &body).behaviour(Behaviour::Selector));
    form.push(button(c, DOWNLOAD_BODY_OBJ, "genera.bodyObj", !body.is_empty()));
    if STEP {
        let state = status_fields(c, &mut form);
        let ready = built(c.app).is_some_and(|b| b.current && b.output.body_steps.iter().any(|(name, _)| *name == body));
        form.push(button(c, DOWNLOAD_BODY_STEP, "componentExport.step", ready));
        build_controls(c, &mut form, &state);
    } else if let Some(note) = step_native_note(c.lang, STEP, crate::commands::online_edition()) {
        form.notes.push(note);
    }
    form
}

fn mesh_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    form.push(cope_field(c));
    match current_mesh(c.app) {
        Ok(mesh) => {
            let triangles: usize = mesh.bodies.iter().map(|b| b.indices.len() / 3).sum();
            form.info("genera.bodiesRow", &c.t("genera.bodies"), mesh.bodies.len().to_string());
            form.info("genera.trianglesRow", &c.t("genera.triangles"), triangles.to_string());
            form.push(button(c, DOWNLOAD_OBJ, "componentExport.obj", true));
            form.notes.extend(super::modello::omitted_note(c.lang, &mesh.omitted));
        }
        Err(error) => form.notes.push(error),
    }
    form.notes.push(c.t("genera.meshHelp"));
    form
}

fn reports_form(c: &Ctx) -> Form {
    let mut form = Form::default();
    if STEP {
        let state = status_fields(c, &mut form);
        let ready = built(c.app).is_some_and(|b| b.output.report.is_some());
        form.push(button(c, DOWNLOAD_VALIDATION, "build.report.validation", ready));
        build_controls(c, &mut form, &state);
    } else if let Some(note) = step_native_note(c.lang, STEP, crate::commands::online_edition()) {
        form.notes.push(note);
    }
    form.push(button(c, DOWNLOAD_MASS, "build.report.mass", true));
    form.push(button(c, DOWNLOAD_BOM, "build.report.bom", true));
    if c.scene()["mass_properties"].is_null() {
        form.notes.push(c.t("genera.massEstimated"));
    }
    form
}

// ----- files --------------------------------------------------------------------------------

use super::esporta::File;

/// `build_jobs.py: export_body`'s file name: runs of other characters become one
/// dash, dots and dashes trimmed, at most 100 characters.
pub fn body_file_name(body: &str, extension: &str) -> String {
    let mut name = String::new();
    let mut replaced = false;
    for ch in body.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
            name.push(ch);
            replaced = false;
        } else if !replaced {
            name.push('-');
            replaced = true;
        }
    }
    let name: String = name.trim_matches(|c| c == '.' || c == '-').chars().take(100).collect();
    format!("{}.{extension}", if name.is_empty() { "body" } else { &name })
}

fn obj(mesh: &bikecraft_core::cad::PreviewMesh) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    bikecraft_core::cad::write_obj(mesh, &mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// The mass report Studio's build writes (`solidcraft.py`: `mass-report.json`)
/// and its catalogue evidence. Without mass data in the project, the report of
/// `assembly.mass_properties` with no changes, on a copy (the document is untouched).
fn mass(app: &BikeCraftApp) -> Result<(Value, Vec<Value>, Value), String> {
    let lang = app.lang();
    let document = &app.doc().document;
    let (attached, metadata) =
        operation(app.engine.resources(), "assembly.mass_properties", json!({"document": document})).map_err(|failure| match failure {
            Failure::Failed(message) => message,
            #[cfg(not(target_family = "wasm"))]
            Failure::Step(message) => message,
            Failure::Cancelled => String::new(),
        })?;
    let scene = &app.doc().drawing.scene;
    let (report, evidence) = if scene["mass_properties"].is_null() {
        let preview = bikecraft_presentation::preview_in_language(
            &attached["document"],
            "side",
            app.engine.resources(),
            Some(&json!(lang.code())),
            None,
        )
        .map_err(|e| app.engine.refused(e))?;
        (preview["mass_properties"].clone(), super::esporta::catalog_evidence(&preview, lang))
    } else {
        (scene["mass_properties"].clone(), super::esporta::catalog_evidence(scene, lang))
    };
    if report.is_null() {
        return Err(lang.t("esporta.noBom").into());
    }
    Ok((report, evidence, metadata))
}

/// The file behind a download button, as Studio's build names it.
pub fn encode(app: &BikeCraftApp, key: &str) -> Result<File, String> {
    let lang = app.lang();
    let file = |name: &str, bytes: Vec<u8>| Ok(File { name: name.to_owned(), bytes });
    let not_built = || lang.t("genera.idle").to_owned();
    match key {
        DOWNLOAD_STEP => {
            let b = built(app).filter(|b| b.current).ok_or_else(not_built)?;
            file("frame.step", b.output.step.clone().ok_or_else(not_built)?.into_bytes())
        }
        DOWNLOAD_VALIDATION => {
            let b = built(app).ok_or_else(not_built)?;
            let report = b.output.report.as_ref().ok_or_else(not_built)?;
            file("validation.json", format!("{}\n", bikecraft_host::json::pretty(report)).into_bytes())
        }
        DOWNLOAD_BODY_STEP | DOWNLOAD_BODY_OBJ => {
            let mesh = current_mesh(app)?;
            let sel = app.panel().map(|p| p.sel.clone()).unwrap_or_default();
            let body = selected_body(app, &sel, &mesh).ok_or_else(not_built)?;
            if key == DOWNLOAD_BODY_STEP {
                let b = built(app).filter(|b| b.current).ok_or_else(not_built)?;
                let (_, step) = b.output.body_steps.iter().find(|(name, _)| *name == body).ok_or_else(not_built)?;
                return file(&body_file_name(&body, "step"), step.clone().into_bytes());
            }
            let one = bikecraft_core::cad::PreviewMesh {
                bodies: mesh.bodies.iter().filter(|b| b.id == body).cloned().collect(),
                limitations: Vec::new(),
                ..(*mesh).clone()
            };
            file(&body_file_name(&body, "obj"), obj(&one)?)
        }
        DOWNLOAD_OBJ => {
            // cad-preview.js names the file after the build's revision.
            let mesh = current_mesh(app)?;
            file(&format!("bikecraft-preview-{}.obj", digest(&app.doc().document)), obj(&mesh)?)
        }
        DOWNLOAD_MASS => {
            let (report, evidence, metadata) = mass(app)?;
            let document_sha256 = bikecraft_host::json::sha256_hex(&bikecraft_host::project::save(&app.doc().document));
            let mut out = json!({
                "schema_version": 1, "document_sha256": document_sha256,
                "engine_metadata": metadata, "mass_properties": report,
            });
            if !evidence.is_empty() {
                out["catalog_evidence"] = json!(evidence);
            }
            file("mass-report.json", format!("{}\n", bikecraft_host::json::pretty(&out)).into_bytes())
        }
        DOWNLOAD_BOM => {
            let (report, evidence, _) = mass(app)?;
            let report = super::esporta::named_report(app, &report);
            file("BOM.csv", super::esporta::mass_csv(&report, &evidence).into_bytes())
        }
        _ => Err(lang.t("core.exportFailed").into()),
    }
}

/// Open the current build's STEP in `opener`'s program; without a current
/// build, start one that opens it when it finishes.
pub fn open_with(app: &mut BikeCraftApp, opener: Opener) -> Result<(), String> {
    if !STEP {
        return Err(app.lang().t("native_only").into());
    }
    if let Some(b) = built(app).filter(|b| b.current) {
        if let Some(step) = &b.output.step {
            let program = opener.program;
            let opened = opener.open(&stem(app, &b.digest), step);
            with_entry(app, |entry| entry.opened = Some((program, opened.clone())));
            let file = opened?;
            let text = app.lang().f("genera.openIn.opened", &[("program", program.name()), ("file", &file.display().to_string())]);
            app.notify(text, ToastKind::Success);
            return Ok(());
        }
    }
    start(app, Some(opener));
    Ok(())
}

fn output_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    match key {
        GENERATE => start(app, None),
        CANCEL => cancel(app),
        OPEN_SOLIDCRAFT | OPEN_FREECAD => {
            let program = if key == OPEN_SOLIDCRAFT { Program::SolidCraft } else { Program::FreeCad };
            let opener = Opener::installed(program).ok_or_else(|| app.lang().f("genera.openIn.missing", &[("program", program.name())]))?;
            open_with(app, opener)?;
        }
        _ => {
            let file = encode(app, key)?;
            io::export_file(&file.name, &file.bytes)?;
        }
    }
    Ok(None)
}

// ----- tree ---------------------------------------------------------------------------------

/// The Generated group: the last build and its files; Open in for installed programs.
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let lang = app.lang();
    let state = state(app);
    if state == State::Idle {
        return Vec::new();
    }
    let row = |label: String, value: String, cmd: &'static str, sel: Vec<(String, String)>| TreeRow { label, value, cmd, sel, eye: None };
    let value = match &state {
        State::Running { done, total, .. } => format!("{done} / {total}"),
        State::Cancelled => lang.t("build.state.cancelled").to_owned(),
        State::Failed(_) => lang.t("build.state.failed").to_owned(),
        State::Complete { current: false, .. } => lang.t("genera.earlier").to_owned(),
        State::Complete { bodies, .. } => bodies.to_string(),
        State::Idle => String::new(),
    };
    let mut rows = vec![row(lang.t("genera.build").into(), value, "generate_step", Vec::new())];
    if let Some(b) = built(app) {
        if b.output.step.is_some() {
            rows.push(row(lang.t("build.step").into(), "frame.step".into(), "export_step", Vec::new()));
            rows.push(row(lang.t("build.report.validation").into(), "validation.json".into(), "export_reports", Vec::new()));
        }
        let triangles: usize = b.output.mesh.bodies.iter().map(|m| m.indices.len() / 3).sum();
        rows.push(row(
            lang.t("cmd.export_mesh").into(),
            lang.f("genera.triangleCount", &[("count", &triangles.to_string())]),
            "export_mesh",
            Vec::new(),
        ));
        for name in &b.output.bodies {
            let value = if b.output.body_steps.is_empty() { "OBJ" } else { "STEP" };
            rows.push(row(super::modello::body_label(lang, &app.tubes(), &app.doc().document, &app.doc().drawing.scene, name), value.into(), "export_bodies", vec![(BODY.into(), name.clone())]));
        }
    }
    for (program, cmd) in [(Program::SolidCraft, "open_solidcraft"), (Program::FreeCad, "open_freecad")] {
        if STEP && program.locate().is_some() {
            rows.push(row(lang.f("genera.openIn", &[("program", program.name())]), String::new(), cmd, Vec::new()));
        }
    }
    vec![TreeGroup { icon: "bc-generate-model", label: lang.t("genera.generated").into(), rows }]
}

/// The STEP-availability note shown in `bodies_form` and `reports_form` on
/// packaged Self-hosted Studio; Online Studio omits it and the native executable
/// shows real STEP controls instead.
fn step_native_note(lang: crate::i18n::Lang, step: bool, online: bool) -> Option<String> {
    (!step && !online).then(|| lang.t("genera.stepNative").to_owned())
}

#[cfg(test)]
mod tests {
    use super::{resolve_colour, step_native_note};
    use crate::app::BikeCraftApp;
    use crate::forms::Form;
    use crate::i18n::Lang;
    use crate::settings::Settings;

    #[test]
    fn step_native_note_is_omitted_on_online_and_kept_on_selfhost() {
        for lang in Lang::ALL {
            assert_eq!(step_native_note(lang, false, true), None, "Online omits note ({})", lang.code());
            assert_eq!(
                step_native_note(lang, false, false),
                Some(lang.t("genera.stepNative").to_owned()),
                "Self-hosted keeps note ({})",
                lang.code()
            );
            assert_eq!(step_native_note(lang, true, false), None, "Native executable has STEP buttons ({})", lang.code());
        }
    }

    #[test]
    fn draft_base_drives_blank_part_wells_and_hints_before_apply() {
        let mut app = BikeCraftApp::new(&egui::Context::default(), Settings::default(), false);
        app.open_sample();
        app.open_command("colours");
        let index = app.form().unwrap().fields.iter().position(|f| f.key == "base").unwrap();
        app.panel_mut().unwrap().draft[index] = "#275583".into();
        assert!(app.apply_panel());
        let document = app.doc().document.clone();
        let form: Form = app.form().unwrap();
        let mut draft: Vec<String> = form.fields.iter().map(|f| f.value.clone()).collect();
        let set = |draft: &mut [String], key: &str, value: &str| {
            let index = form.fields.iter().position(|f| f.key == key).unwrap();
            draft[index] = value.into();
        };
        let resolve = |app: &BikeCraftApp, form: &Form, draft: &[String], key: &str| resolve_colour(app, app.lang(), form, draft, key);

        set(&mut draft, "base", "");
        let theme = app.tokens.model_materials()[0];
        let base = resolve(&app, &form, &draft, "base");
        let part = resolve(&app, &form, &draft, "top_tube");
        assert_eq!(base.color, theme);
        assert_eq!(part.color, theme);
        assert!(part.hint.unwrap().contains(&bikecraft_ui_kit::theme::hex(theme)));

        set(&mut draft, "base", "#c0392b");
        let part = resolve(&app, &form, &draft, "top_tube");
        assert_eq!(part.hex, "#c0392b");
        assert!(part.hint.unwrap().contains("#c0392b"));

        set(&mut draft, "base", "#zz");
        let base = resolve(&app, &form, &draft, "base");
        let part = resolve(&app, &form, &draft, "top_tube");
        assert!(base.invalid);
        assert_eq!(base.hex, "#275583");
        assert_eq!(part.hex, "#275583");
        assert!(part.hint.unwrap().contains("#275583"));

        set(&mut draft, "base", "  #c0392b  ");
        let base = resolve(&app, &form, &draft, "base");
        assert!(!base.invalid);
        assert_eq!(base.hex, "#c0392b");
        assert_eq!(app.doc().document, document, "resolving a draft never applies it");
    }
}
