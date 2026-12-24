//! Disegno › Quote e note (U4 P2): the standard readings on the sheet and their
//! layout (`standard-dimensions.js`), added dimensions and notes
//! (`project.annotations`, `annotations.js`), the visible parts
//! (`drawing-parts.js`) and the drawing settings.
//!
//! The sheet carries this package's choices through a [`Look`]: P1's `sheet.rs`
//! renders the document copy with the chosen readings as annotations (as
//! `drawing-sheet.js` does) and drops the hidden parts from the page. Readings and
//! the "Standard dimensions" switch are the app's settings (shared with Progetto's
//! tree); the parts profiles are per tab, as Studio keeps them per session, with
//! the saved defaults in the settings' flags.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
};

use bikecraft_presentation::{
    drawing_parts::{self, Profile, Profiles, PART_GROUPS, WHEEL_MODES},
    standard_dimensions::{self as standards, Choice},
};
use egui::{pos2, Align2, Painter, Stroke};
use serde_json::{json, Value};
use usvg::roxmltree::{Document, Node};

use super::{no_instant, Behaviour, Ctx, Draft, Eye, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit};
use crate::app::{BikeCraftApp, Doc, Pick};
use crate::settings::Settings;
use crate::sheet::{self, PaperTransform, View};

pub const PANELS: &[Panel] = &[
    Panel { cmd: "standard_dims", frame_lock: false, build: readings, apply: no_apply, instant: readings_instant, action: layout_action },
    Panel { cmd: "reset_dims", frame_lock: false, build: reset, apply: no_apply, instant: no_instant, action: layout_action },
    Panel {
        cmd: "add_dim",
        frame_lock: false,
        build: annotation,
        apply: annotation_apply,
        instant: annotation_instant,
        action: annotation_action,
    },
    Panel {
        cmd: "add_note",
        frame_lock: false,
        build: annotation,
        apply: annotation_apply,
        instant: annotation_instant,
        action: annotation_action,
    },
    Panel { cmd: "visible_parts", frame_lock: false, build: parts, apply: no_apply, instant: parts_instant, action: parts_action },
    Panel {
        cmd: "drawing_settings",
        frame_lock: false,
        build: settings,
        apply: no_apply,
        instant: settings_instant,
        action: layout_action,
    },
];

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

fn button(c: &Ctx, key: &str, label: &str, enabled: bool) -> Field {
    Field::new(key, c.t(label), Kind::Button, "").enabled(enabled)
}

fn instant(field: Field) -> Field {
    field.behaviour(Behaviour::Instant)
}

/// The document with the solved scene's result keys: `chosen` reads the layout
/// and the added dimensions from `scene.document`, which the app's scene drops.
fn scene_with_document(doc: &Doc) -> Value {
    let mut scene = doc.drawing.scene.clone();
    if let Some(object) = scene.as_object_mut() {
        object.insert("document".into(), doc.document.clone());
    }
    scene
}

fn choice(settings: &Settings) -> Choice {
    Choice { active: settings.readings, hidden: settings.hidden_readings.iter().cloned().collect() }
}

// ----- the sheet's look -------------------------------------------------------------

/// What this package adds to the tab's sheet: the readings choice (side view
/// only) and the visible parts of the sheet's view. Part of the sheet's cache key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    choice: Option<Choice>,
    profile: Profile,
}

impl Look {
    pub fn for_doc(settings: &Settings, doc: &Doc) -> Self {
        let view = doc.sheet.view;
        Self {
            choice: (view == View::Side).then(|| choice(settings)),
            profile: with_profiles(doc.id, settings, |profiles| profiles.active(view.id()).clone()),
        }
    }

    /// Whether the sheet carries standard readings (side view, switch on).
    pub fn has_readings(&self) -> bool {
        self.choice.as_ref().is_some_and(|choice| choice.active)
    }

    pub(crate) fn apply_visibility(&self, svg: &mut String) {
        self.finish(svg, false);
    }

    pub fn without_readings(mut self) -> Self {
        self.choice = None;
        self
    }

    /// The document the sheet renders (`exportStandards`): a copy carrying the
    /// chosen readings as annotations, and whether the standard BB drop
    /// replaces the drawing's own reading (`owned`).
    pub fn document(&self, doc: &Doc) -> (Value, bool) {
        let Some(choice) = self.choice.as_ref().filter(|choice| choice.active) else { return (doc.document.clone(), false) };
        let chosen = standards::chosen(&scene_with_document(doc), "side", choice);
        let (standard, _) = standards::export_standards(&doc.document, &chosen, None);
        let owned = standard.codes.contains(&"BBD");
        (standard.document, owned)
    }

    /// The rendered sheet without the hidden parts (and without the drawing's
    /// own BB reading when the standard one replaces it: `withoutLegacyDrop`).
    pub fn finish(&self, svg: &mut String, owned: bool) {
        let ranges = {
            let Ok(xml) = Document::parse(svg) else { return };
            let mut ranges = Vec::new();
            if owned {
                if let Some(node) = xml.descendants().find(|node| node.attribute("data-view-part") == Some("dimensions")) {
                    ranges.push(node.range());
                }
            }
            ranges.extend(hidden_ranges(&xml, &self.profile));
            ranges
        };
        remove_ranges(svg, ranges);
    }
}

/// Parts the sheet never shows or that P1's sheet settings own.
fn sheet_part(id: &str) -> bool {
    !matches!(id, "grid" | "handles")
}

/// The elements `profile` hides on a page (`drawing-parts.js: apply`,
/// `applyWheelDetail`, `applyWheelView`): hidden parts and wheels go, a visible
/// wheel keeps only the segments of its detail mode.
fn hidden_ranges(xml: &Document, profile: &Profile) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    for (_, parts) in PART_GROUPS {
        for (id, selector, wheel) in *parts {
            if !sheet_part(id) {
                continue;
            }
            let selector = Selector::parse(selector);
            let nodes = xml.descendants().filter(|node| node.is_element() && selector.matches(*node));
            if profile.is_hidden(id) {
                ranges.extend(nodes.map(|node| node.range()));
            } else if let Some(position) = wheel {
                let mode = profile.wheel_mode(position);
                for node in nodes {
                    for segment in node.descendants().filter(|n| n.attribute("data-wheel-part").is_some()) {
                        let role = segment.attribute("data-wheel-part").unwrap_or_default();
                        if !(mode == "complete" || role == "tire" || (mode == "rim" && role == "rim")) {
                            ranges.push(segment.range());
                        }
                    }
                }
            }
        }
    }
    ranges
}

/// Remove byte ranges from `text`, keeping only the outermost of nested ones.
fn remove_ranges(text: &mut String, mut ranges: Vec<std::ops::Range<usize>>) {
    ranges.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut outer: Vec<std::ops::Range<usize>> = Vec::new();
    for range in ranges {
        if outer.last().is_none_or(|last| range.start >= last.end) {
            outer.push(range);
        }
    }
    for range in outer.into_iter().rev() {
        text.replace_range(range, "");
    }
}

/// The CSS selectors of `drawing_parts::PART_GROUPS`: comma lists of compounds
/// made of an optional tag, `[name]`, `[name="value"]` and `:not(…)`.
struct Selector(Vec<Compound>);

#[derive(Default)]
struct Compound {
    tag: Option<String>,
    attributes: Vec<(String, Option<String>)>,
    not: Vec<Compound>,
}

impl Selector {
    fn parse(text: &str) -> Self {
        Self(text.split(',').map(|part| Compound::parse(part.trim())).collect())
    }

    fn matches(&self, node: Node) -> bool {
        self.0.iter().any(|compound| compound.matches(node))
    }
}

impl Compound {
    fn parse(mut text: &str) -> Self {
        let mut compound = Self::default();
        let tag_end = text.find(['[', ':']).unwrap_or(text.len());
        if tag_end > 0 {
            compound.tag = Some(text[..tag_end].to_owned());
        }
        text = &text[tag_end..];
        loop {
            if let Some(rest) = text.strip_prefix(":not(") {
                let end = rest.find(')').unwrap_or(rest.len());
                compound.not.push(Self::parse(&rest[..end]));
                text = rest.get(end + 1..).unwrap_or_default();
            } else if let Some(rest) = text.strip_prefix('[') {
                let end = rest.find(']').unwrap_or(rest.len());
                let inner = &rest[..end];
                compound.attributes.push(match inner.split_once('=') {
                    Some((name, value)) => (name.to_owned(), Some(value.trim_matches('"').to_owned())),
                    None => (inner.to_owned(), None),
                });
                text = rest.get(end + 1..).unwrap_or_default();
            } else {
                break;
            }
        }
        compound
    }

    fn matches(&self, node: Node) -> bool {
        self.tag.as_ref().is_none_or(|tag| node.tag_name().name() == tag)
            && self.attributes.iter().all(|(name, value)| match (node.attribute(name.as_str()), value) {
                (Some(found), Some(value)) => found == value,
                (found, None) => found.is_some(),
                (None, Some(_)) => false,
            })
            && !self.not.iter().any(|not| not.matches(node))
    }
}

// ----- per-tab state ------------------------------------------------------------------

/// Tab id, revision and view of a cached part list.
type PresentKey = (u64, String, &'static str);

thread_local! {
    /// Each tab's visibility profiles (`drawing-parts.js` keeps them per session).
    static PROFILES: RefCell<HashMap<u64, Profiles>> = RefCell::default();
    /// The parts each view of a tab has, per revision (`render`: only those are listed).
    static PRESENT: RefCell<HashMap<PresentKey, Vec<&'static str>>> = RefCell::default();
}

const DEFAULTS: &str = "parts.defaults";

/// Keep Studio's shared profile and every plan profile in the drawing settings.
fn saved_defaults(settings: &Settings) -> Option<Profiles> {
    let flags = &settings.flags;
    if flags.get(DEFAULTS) != Some(&true) {
        return None;
    }
    let read = |prefix: &str| {
        let mut profile = Profile::reset(true);
        for id in drawing_parts::part_ids() {
            if flags.get(&format!("{prefix}.hidden.{id}")) == Some(&true) {
                profile.set_visible(id, false);
            }
        }
        for position in ["front", "rear"] {
            if let Some(mode) = WHEEL_MODES.iter().find(|mode| flags.get(&format!("{prefix}.wheel.{position}.{mode}")) == Some(&true)) {
                profile.wheels.insert(position.into(), (*mode).into());
            }
        }
        profile
    };
    // Keep reading the existing P2 shared keys. Presence of an enabled flag
    // distinguishes a remembered disabled profile from one never created.
    let separate = drawing_parts::PLAN_VIEWS
        .iter()
        .filter_map(|view| {
            let prefix = format!("parts.{view}");
            let enabled = *flags.get(&format!("{prefix}.enabled"))?;
            Some(((*view).into(), (read(&prefix), enabled)))
        })
        .collect();
    Some(Profiles { shared: read("parts"), separate })
}

fn save_defaults(settings: &mut Settings, profiles: &Profiles) {
    let flags = &mut settings.flags;
    flags.retain(|key, _| !key.starts_with("parts."));
    flags.insert(DEFAULTS.into(), true);
    let mut write = |prefix: &str, profile: &Profile, enabled: Option<bool>| {
        if let Some(enabled) = enabled {
            flags.insert(format!("{prefix}.enabled"), enabled);
        }
        for id in &profile.hidden {
            flags.insert(format!("{prefix}.hidden.{id}"), true);
        }
        for (position, mode) in &profile.wheels {
            flags.insert(format!("{prefix}.wheel.{position}.{mode}"), true);
        }
    };
    write("parts", &profiles.shared, None);
    for (view, (profile, enabled)) in &profiles.separate {
        write(&format!("parts.{view}"), profile, Some(*enabled));
    }
}

fn with_profiles<R>(doc: u64, settings: &Settings, f: impl FnOnce(&mut Profiles) -> R) -> R {
    PROFILES.with(|profiles| {
        let mut profiles = profiles.borrow_mut();
        let entry = profiles
            .entry(doc)
            .or_insert_with(|| saved_defaults(settings).unwrap_or_else(|| Profiles { shared: Profile::reset(true), ..Default::default() }));
        f(entry)
    })
}

/// The parts profile of the sheet's view for drawing exports
/// (`export_variant::Options::parts`), its grid following the sheet's grid.
pub fn export_profile(app: &BikeCraftApp, grid: bool) -> Profile {
    let doc = app.doc();
    let mut profile = with_profiles(doc.id, &app.settings, |p| p.active(doc.sheet.view.id()).clone());
    profile.apply_default_grid(grid);
    profile
}

fn active_mut<'a>(profiles: &'a mut Profiles, view: &str) -> &'a mut Profile {
    if profiles.separate.get(view).is_some_and(|(_, on)| *on) {
        &mut profiles.separate.get_mut(view).expect("separate profile").0
    } else {
        &mut profiles.shared
    }
}

/// The parts the current view's drawing has, and whether each wheel has detail
/// segments (`render`).
fn present(app: &BikeCraftApp) -> Vec<&'static str> {
    let doc = app.doc();
    let view = doc.sheet.view.id();
    let key = (doc.id, doc.history.revision().to_owned(), view);
    if let Some(found) = PRESENT.with(|present| present.borrow().get(&key).cloned()) {
        return found;
    }
    let found = bikecraft_presentation::preview_switchable(&doc.document, view, app.engine.resources())
        .ok()
        .and_then(|scene| {
            let svg = scene["svg"].as_str()?;
            let mut ids = drawing_parts::present_parts(svg).ok()?;
            let xml = Document::parse(svg).ok()?;
            for (position, id) in [("front", "front-wheel.detail"), ("rear", "rear-wheel.detail")] {
                let wheel = Selector::parse(&format!("[data-wheel=\"wheel.{position}\"]"));
                let detailed = xml
                    .descendants()
                    .filter(|node| node.is_element() && wheel.matches(*node))
                    .any(|node| node.descendants().any(|segment| segment.attribute("data-wheel-part").is_some_and(|role| role != "tire")));
                if detailed {
                    ids.push(id);
                }
            }
            Some(ids)
        })
        .unwrap_or_default();
    PRESENT.with(|present| {
        let mut present = present.borrow_mut();
        present.retain(|(doc, ..), _| *doc != key.0);
        present.insert(key, found.clone());
    });
    found
}

// ----- standard readings ----------------------------------------------------------------

/// Studio's export summary (`syncStandards`): the readings the sheet carries
/// and those left out.
fn readings_summary(c: &Ctx) -> String {
    let doc = c.app.doc();
    let chosen = standards::chosen(&scene_with_document(doc), "side", &choice(&c.app.settings));
    let (standard, excluded) = standards::export_standards(&doc.document, &chosen, None);
    let mut parts = vec![if chosen.active && !standard.codes.is_empty() {
        c.lang.f("export.standardIncluded", &[("codes", &standard.codes.join(", "))])
    } else if standard.codes.is_empty() && chosen.rows.is_empty() && chosen.active {
        c.t("export.standardNone")
    } else {
        c.t("export.standardOff")
    }];
    if chosen.active && !excluded.is_empty() {
        parts.push(c.lang.f("export.standardExcluded", &[("codes", &excluded.join(", "))]));
    }
    parts.join(" ")
}

fn reading_label(code: &str, name: &str) -> String {
    if code == name {
        code.to_string()
    } else {
        format!("{code} · {name}")
    }
}

fn readings(c: &Ctx) -> Form {
    let mut f = Form::default();
    let active = c.app.settings.readings;
    f.push(instant(c.check("active", "drawing.standardDimensions", active)));
    let view = if c.app.workspace == 0 { View::Side } else { c.app.doc().sheet.view };
    let is_phone = c.app.probe.screen_size.x < crate::chrome::PHONE_BAR;
    let phone_compact = c.app.phone_compact_readings(c.app.probe.screen_size.x);
    if view == View::Side {
        if is_phone {
            f.push(instant(c.check("phone_all", "phone_dims.show_all", !phone_compact)).enabled(active));
        }
        for (group, ids) in standards::GROUPS {
            f.heading(&c.t(&format!("drawing.settings.{group}")));
            for id in ids {
                let compact_suppressed = phone_compact && !standards::PHONE_KEYS.contains(id);
                let shown = !compact_suppressed && !c.app.settings.hidden_readings.iter().any(|hidden| hidden == id);
                let label = reading_label(standards::code(id), &c.t(standards::message(id)));
                f.push(instant(Field::new(format!("r:{id}"), label, Kind::Check, if shown { "true" } else { "false" })).enabled(active));
            }
        }
        f.info("summary", &c.t("drawing.standardDimensions"), readings_summary(c));
    }
    let ids = bikecraft_presentation::builder_readings::ids(view.id());
    if ids.clone().next().is_some() {
        f.heading(&c.t("quote.builderReadings"));
        for id in ids {
            let key = format!("sheet.reading.{id}");
            let shown = c.app.settings.flags.get(&key) == Some(&true);
            let label = c.t(&format!("quote.reading.{id}"));
            f.push(instant(Field::new(key, label, Kind::Check, if shown { "true" } else { "false" })).enabled(active));
        }
    } else {
        f.notes.push(c.t("quote.sideOnly"));
    }
    f
}

fn readings_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let on = value == "true";
    if key == "active" {
        app.settings.readings = on;
    } else if key == "phone_all" {
        app.set_phone_all_readings(on);
    } else if key
        .strip_prefix("sheet.reading.")
        .is_some_and(|id| bikecraft_presentation::builder_readings::ids(app.doc().sheet.view.id()).any(|valid| id == valid))
    {
        app.settings.flags.insert(key.into(), on);
    } else if let Some(id) = key.strip_prefix("r:") {
        let compact_suppressed = app.phone_compact_readings(app.probe.screen_size.x) && !standards::PHONE_KEYS.contains(&id);
        let hidden = app.settings.hidden_readings.iter().any(|h| h == id);
        if compact_suppressed && on {
            app.set_phone_all_readings(true);
            if hidden {
                app.toggle_reading(id);
            }
        } else if hidden == on {
            app.toggle_reading(id);
        }
    }
    Ok(None)
}

/// Studio's "Reset layout" (`drawing.layout.reset`), one undo step.
const RESET_LAYOUT: &str = "reset_layout";

fn layout_button(c: &Ctx) -> Field {
    let moved = !standards::layout(&c.app.doc().document).is_empty();
    button(c, RESET_LAYOUT, "drawing.layout.reset", moved)
}

fn reset(c: &Ctx) -> Form {
    let mut f = Form::default();
    let layout = standards::layout(&c.app.doc().document);
    let moved: Vec<&str> = standards::LABELS.iter().filter(|(id, ..)| layout.contains_key(*id)).map(|(_, code, _)| *code).collect();
    f.info("moved", &c.t("quote.moved"), if moved.is_empty() { "—".into() } else { moved.join(", ") });
    f.push(layout_button(c));
    f.notes.push(c.t("quote.sheetLayoutHelp"));
    f
}

fn layout_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == RESET_LAYOUT {
        // `reset_reading_layout` commits the step (`dimension_layout`).
        app.reset_reading_layout();
    }
    Ok(None)
}

// ----- drawing settings ------------------------------------------------------------------

fn settings(c: &Ctx) -> Form {
    let mut f = Form::default();
    f.push(instant(c.check("centerlines", "drawing.centerlines", c.app.doc().sheet.centerlines)));
    f.push(instant(c.check("grid", "sheet.grid", sheet::Options::for_app(c.app).grid)));
    f.push(instant(c.check("active", "drawing.standardDimensions", c.app.settings.readings)));
    f.push(layout_button(c));
    f.notes.push(c.t("quote.sheetLayoutHelp"));
    f
}

fn set_grid(app: &BikeCraftApp, on: bool) -> Result<(), String> {
    let mut options = sheet::Options::for_app(app);
    options.grid = on;
    sheet::apply_options(app, options)
}

fn settings_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let on = value == "true";
    match key {
        "centerlines" => app.doc_mut().sheet.centerlines = on,
        "grid" => set_grid(app, on)?,
        "active" => app.settings.readings = on,
        _ => {}
    }
    Ok(None)
}

// ----- visible parts ------------------------------------------------------------------------

fn parts(c: &Ctx) -> Form {
    let mut f = Form::default();
    let doc = c.app.doc();
    let view = doc.sheet.view;
    let present = present(c.app);
    let (profile, separate) =
        with_profiles(doc.id, &c.app.settings, |p| (p.active(view.id()).clone(), p.separate.get(view.id()).is_some_and(|(_, on)| *on)));
    f.notes.push(c.t("drawing.partsHelp"));
    if view != View::Side {
        let label = if view == View::Cockpit { "drawingLayers.separateCockpit" } else { "drawing.partsSeparate" };
        f.push(instant(c.check("separate", label, separate)));
    }
    for (group, parts) in PART_GROUPS {
        let rows: Vec<_> = parts.iter().filter(|(id, ..)| sheet_part(id) && present.contains(id)).collect();
        let grid = *group == "references";
        if rows.is_empty() && !grid {
            continue;
        }
        f.heading(&c.t(&drawing_parts::group_message(group)));
        for (id, _, wheel) in rows {
            let visible = !profile.is_hidden(id);
            f.push(instant(Field::new(format!("p:{id}"), c.t(&drawing_parts::part_message(id)), Kind::Check, visible.to_string())));
            let detail = format!("{id}.detail");
            if let Some(position) = (*wheel).filter(|_| present.iter().any(|p| *p == detail)) {
                let modes = WHEEL_MODES.iter().map(|mode| (mode.to_string(), c.t(&format!("drawingLayers.wheel.{mode}")))).collect();
                let label = format!("drawingLayers.detail.{position}");
                f.push(instant(c.choice(&format!("w:{position}"), &label, modes, profile.wheel_mode(position))).enabled(visible));
            }
        }
        if grid {
            f.push(instant(c.check("grid", "drawingLayers.part.grid", sheet::Options::for_app(c.app).grid)));
        }
    }
    let frame_parts =
        PART_GROUPS.iter().any(|(group, parts)| parts.iter().any(|(id, ..)| (*group == "frame" || *id == "fork") && present.contains(id)));
    f.push(button(c, "bare", "drawing.partsFrame", frame_parts));
    f.push(button(c, "reset", "drawing.partsReset", true));
    f.heading(&c.t("drawingLayers.defaults.title"));
    f.push(button(c, "save_defaults", "drawingLayers.defaults.save", true));
    f.push(button(c, "remove_defaults", "drawingLayers.defaults.remove", saved_defaults(&c.app.settings).is_some()));
    if let Some(status) = c.sel.get("status") {
        f.notes.push(c.t(status));
    }
    f
}

fn set_status(app: &mut BikeCraftApp, key: &str) {
    if let Some(panel) = app.panel_mut() {
        panel.sel.insert("status".into(), key.into());
    }
}

fn set_part_visible(app: &mut BikeCraftApp, part: &str, visible: bool) {
    let doc = app.doc();
    let view = doc.sheet.view.id();
    with_profiles(doc.id, &app.settings, |profiles| active_mut(profiles, view).set_visible(part, visible));
}

fn set_eye(app: &mut BikeCraftApp, values: &[(String, String)], visible: bool) {
    if let Some((_, part)) = values.iter().find(|(key, _)| key == "part") {
        set_part_visible(app, part, visible);
    }
}

fn parts_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let doc = app.doc().id;
    let view = app.doc().sheet.view.id();
    let settings = app.settings.clone();
    match key {
        "grid" => set_grid(app, value == "true")?,
        "separate" => with_profiles(doc, &settings, |p| {
            let on = value == "true";
            let shared = p.shared.clone();
            p.separate.entry(view.into()).or_insert((shared, on)).1 = on;
        }),
        _ if key.starts_with("p:") => set_part_visible(app, &key[2..], value == "true"),
        _ => with_profiles(doc, &settings, |p| {
            let profile = active_mut(p, view);
            if let Some(position) = key.strip_prefix("w:") {
                if WHEEL_MODES.contains(&value) {
                    profile.wheels.insert(position.into(), value.into());
                }
            }
        }),
    }
    if let Some(panel) = app.panel_mut() {
        panel.sel.remove("status");
    }
    Ok(None)
}

fn parts_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let doc = app.doc().id;
    let view = app.doc().sheet.view.id();
    let settings = app.settings.clone();
    let status = match key {
        "bare" => {
            with_profiles(doc, &settings, |p| active_mut(p, view).bare_frame());
            "drawingLayers.frameApplied"
        }
        "reset" => {
            with_profiles(doc, &settings, |p| {
                p.shared = Profile::reset(true);
                for (profile, _) in p.separate.values_mut() {
                    *profile = Profile::reset(true);
                }
            });
            "drawingLayers.reset"
        }
        "save_defaults" => {
            let profiles = with_profiles(doc, &settings, |p| p.clone());
            save_defaults(&mut app.settings, &profiles);
            "drawingLayers.defaults.saved"
        }
        "remove_defaults" => {
            app.settings.flags.retain(|key, _| !key.starts_with("parts."));
            "drawingLayers.defaults.removed"
        }
        _ => return Ok(None),
    };
    set_status(app, status);
    Ok(None)
}

// ----- added dimensions and notes ---------------------------------------------------------------

/// `annotations.js: datumIds`, in Studio's order.
pub const DATUMS: [&str; 13] = [
    "bb",
    "head_top",
    "head_bottom",
    "seat_top",
    "seat_bend",
    "rear_axle",
    "front_axle",
    "fork_crown",
    "top_head_joint",
    "down_head_joint",
    "top_seat_joint",
    "handlebar_center",
    "saddle_reference",
];
const KINDS: [&str; 6] = ["aligned", "horizontal", "vertical", "angle", "inclination", "note"];
const DEFAULT_ANCHORS: [&str; 3] = ["bb", "head_top", "seat_top"];
/// The pick actions, one per anchor row (`request_pick` takes a static key).
const PICKS: [&str; 3] = ["pick0", "pick1", "pick2"];
const POINT: &str = "point";
const MAX_ANNOTATIONS: usize = 40;

/// The saved annotations (`frame.drawing_annotations` or the root's).
pub fn items(document: &Value) -> &[Value] {
    let frame = document.get("frame").filter(|frame| !frame.is_null()).unwrap_or(document);
    frame["drawing_annotations"].as_array().map_or(&[], Vec::as_slice)
}

/// `annotationErrorId`: the core's message as Studio's text.
pub fn error_key(message: &str) -> &'static str {
    if message.contains("Choose distinct annotation anchors") {
        "annotation.errorDistinct"
    } else if message.contains("Invalid anchor count or annotation offset") {
        "annotation.errorCount"
    } else if message.contains("Annotation labels must") {
        "annotation.errorText"
    } else if message.contains("Drawing coordinates must") {
        "annotation.errorCoordinates"
    } else if message.contains("at most 40 annotations") {
        "annotation.errorLimit"
    } else {
        "annotation.errorGeneric"
    }
}

fn anchor_count(kind: &str) -> usize {
    match kind {
        "note" => 1,
        "angle" => 3,
        _ => 2,
    }
}

fn anchor_labels(kind: &str) -> [&'static str; 3] {
    if kind == "angle" {
        ["annotation.ray1", "annotation.vertex", "annotation.ray2"]
    } else {
        ["annotation.start", "annotation.end", "annotation.ray2"]
    }
}

fn angular(kind: &str) -> bool {
    matches!(kind, "angle" | "inclination")
}

fn datums(app: &BikeCraftApp) -> &serde_json::Map<String, Value> {
    static EMPTY: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    app.doc().drawing.scene["drawing"]["datums"].as_object().unwrap_or_else(|| EMPTY.get_or_init(Default::default))
}

/// The panel's state: the edited item, its kind and anchors. Typed texts are
/// kept in the selectors (`t:<field>`) while anchors change or a pick runs, for
/// the item they were typed for (`for`).
struct Editing<'a> {
    item: Option<&'a Value>,
    id: String,
    kind: String,
    sources: Vec<String>,
}

fn editing<'a>(app: &'a BikeCraftApp, cmd: &str, sel: &BTreeMap<String, String>) -> Editing<'a> {
    let id = sel.get("item").cloned().unwrap_or_default();
    let item = items(&app.doc().document).iter().find(|row| row["id"] == id.as_str());
    let fresh = sel.get("for").is_none_or(|owner| *owner != id);
    let saved_kind = item.and_then(|row| row["kind"].as_str()).unwrap_or(if cmd == "add_note" { "note" } else { "aligned" });
    let kind = sel.get("kind").filter(|_| !fresh).cloned().unwrap_or_else(|| saved_kind.to_owned());
    let sources = (0..3)
        .map(|i| {
            sel.get(&format!("src{i}")).filter(|_| !fresh).cloned().unwrap_or_else(|| {
                let anchor = item.map(|row| &row["anchors"][i]).filter(|anchor| anchor.is_object());
                match anchor {
                    Some(anchor) if anchor["kind"] == "point" => POINT.to_owned(),
                    Some(anchor) => anchor["datum"].as_str().unwrap_or(DEFAULT_ANCHORS[i]).to_owned(),
                    None => DEFAULT_ANCHORS[i].to_owned(),
                }
            })
        })
        .collect();
    Editing { item, id, kind, sources }
}

fn typed(sel: &BTreeMap<String, String>, id: &str, key: &str) -> Option<String> {
    sel.get("for").filter(|owner| *owner == id)?;
    sel.get(&format!("t:{key}")).cloned()
}

#[cfg_attr(target_family = "wasm", inline(never))]
pub(crate) fn selection_pending(units: crate::settings::Units, panel: &crate::app::ParamPanel, form: Option<&Form>) -> bool {
    if panel.annotation_baseline.is_empty() || panel.sel.get("for").is_some_and(|id| id != panel.sel.get("item").map_or("", String::as_str))
    {
        return false;
    }
    form.is_some_and(|form| {
        form.fields.iter().zip(&panel.draft).any(|(field, text)| {
            panel
                .annotation_baseline
                .iter()
                .find(|(key, _)| *key == field.key)
                .is_some_and(|(_, shown)| super::draft_differs(units, field.unit(), text, shown))
        })
    })
}

fn annotation(c: &Ctx) -> Form {
    let mut f = Form::default();
    let e = editing(c.app, c.app.panel().map_or("add_dim", |p| p.cmd), c.sel);
    let all = items(&c.app.doc().document);
    let mut list = vec![(String::new(), c.t("annotation.new"))];
    list.extend(all.iter().filter_map(|row| {
        let id = row["id"].as_str()?;
        let label = row["label"].as_str().map(str::trim).filter(|label| !label.is_empty());
        Some((
            id.to_owned(),
            label.map_or_else(|| c.t(&format!("annotation.kind.{}", row["kind"].as_str().unwrap_or("note"))), str::to_owned),
        ))
    }));
    f.push(c.choice("item", "annotation.item", list, &e.id).behaviour(Behaviour::Selector));
    let kinds = KINDS.iter().map(|kind| (kind.to_string(), c.t(&format!("annotation.kind.{kind}")))).collect();
    f.push(instant(c.choice("kind", "annotation.kind", kinds, &e.kind)));
    let label = typed(c.sel, &e.id, "label").unwrap_or_else(|| e.item.and_then(|row| row["label"].as_str()).unwrap_or_default().to_owned());
    f.push(Field::new("label", c.t("annotation.text"), Kind::Text, label));
    let available = datums(c.app);
    let labels = anchor_labels(&e.kind);
    for (i, source) in e.sources.iter().enumerate().take(anchor_count(&e.kind)) {
        f.heading(&c.t(labels[i]));
        let mut options: Vec<(String, String)> = DATUMS
            .iter()
            .filter(|datum| available.contains_key(**datum) || source == *datum)
            .map(|datum| {
                let name = c.t(&format!("annotation.datum.{datum}"));
                let text = if available.contains_key(*datum) { name } else { c.lang.f("annotation.unavailable", &[("datum", &name)]) };
                (datum.to_string(), text)
            })
            .collect();
        options.push((POINT.into(), c.t("annotation.fixed")));
        f.push(instant(c.choice(&format!("src{i}"), "annotation.anchor", options, source)));
        if source == POINT {
            let saved = e.item.map(|row| &row["anchors"][i]).filter(|anchor| anchor["kind"] == "point");
            for (axis, key) in [("x", "x_mm"), ("z", "z_mm")] {
                let field = format!("{axis}{i}");
                let shown = typed(c.sel, &e.id, &field).unwrap_or_else(|| {
                    super::format(c.lang, c.units, Unit::Mm, saved.and_then(|anchor| anchor[key].as_f64()).unwrap_or(0.0))
                });
                f.push(Field::new(
                    field,
                    format!("{} (mm)", axis.to_uppercase()),
                    Kind::Number { unit: Unit::Mm, min: None, max: None },
                    shown,
                ));
            }
        }
        f.push(button(c, PICKS[i], "annotation.pick", true));
    }
    let offset_label = if angular(&e.kind) { "annotation.arcRadius" } else { "annotation.offset" };
    let offset = typed(c.sel, &e.id, "offset")
        .unwrap_or_else(|| super::format(c.lang, c.units, Unit::Mm, e.item.and_then(|row| row["offset_mm"].as_f64()).unwrap_or(55.0)));
    f.push(Field::new("offset", c.t(offset_label), Kind::Number { unit: Unit::Mm, min: None, max: None }, offset));
    if let Some(item) = e.item {
        let measured = c.scene()["drawing"]["annotations"].as_array().and_then(|rows| rows.iter().find(|row| row["id"] == item["id"]));
        let text = match measured {
            Some(row) if row["status"] == "missing_datum" => c.t("annotation.missing"),
            Some(row) if row["status"] == "degenerate" => c.t("annotation.degenerate"),
            Some(row) => row["value"].as_f64().map_or_else(String::new, |value| {
                let digits = standards::number(value, 2, c.lang.code());
                c.lang.f("annotation.measurement", &[("value", &digits), ("unit", row["unit"].as_str().unwrap_or_default())])
            }),
            None => String::new(),
        };
        if !text.is_empty() {
            f.info("value", &c.t("annotation.item"), text);
        }
    }
    let full = e.item.is_none() && all.len() >= MAX_ANNOTATIONS;
    f.push(button(c, "save", if e.item.is_some() { "annotation.saveChanges" } else { "annotation.addToDrawing" }, !full));
    if e.item.is_some() {
        f.push(button(c, "remove", "annotation.remove", true));
    }
    if full {
        f.notes.push(c.t("annotation.errorLimit"));
    }
    if let Some(hint) = c.sel.get("hint").filter(|_| c.sel.get("for") == Some(&e.id)) {
        f.notes.push(hint.clone());
    }
    f.notes.push(c.t("annotation.help"));
    f
}

/// Keep the typed texts across a form rebuild (an anchor change or a pick).
fn stash(app: &mut BikeCraftApp) {
    let Some(form) = app.form() else { return };
    let Some(panel) = app.panel_mut() else { return };
    let id = panel.sel.get("item").cloned().unwrap_or_default();
    if panel.sel.get("for") != Some(&id) {
        panel.sel.retain(|key, _| !(key.starts_with("t:") || key.starts_with("src") || key == "kind" || key == "hint"));
        panel.sel.insert("for".into(), id);
        panel.annotation_baseline = form
            .fields
            .iter()
            .zip(&panel.draft_base)
            .filter(|(field, _)| {
                matches!(field.kind, Kind::Text | Kind::Number { .. }) || field.key == "kind" || field.key.starts_with("src")
            })
            .map(|(field, shown)| (field.key.clone(), shown.clone()))
            .collect();
    }
    for (field, text) in form.fields.iter().zip(&panel.draft) {
        if matches!(field.kind, Kind::Text | Kind::Number { .. }) {
            panel.sel.insert(format!("t:{}", field.key), text.clone());
        }
    }
    // The shown anchor sources and kind, until changed.
    for field in &form.fields {
        if field.key == "kind" || field.key.starts_with("src") {
            panel.sel.entry(field.key.clone()).or_insert_with(|| field.value.clone());
        }
    }
}

fn annotation_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    stash(app);
    let Some(panel) = app.panel_mut() else { return Ok(None) };
    if key == "kind" {
        // Studio resets an out-of-range offset when the kind becomes angular.
        let offset = panel.sel.get("t:offset").and_then(|text| text.trim().replace(',', ".").parse::<f64>().ok());
        if angular(value) && !offset.is_some_and(|offset| (15.0..=500.0).contains(&offset)) {
            panel.sel.insert("t:offset".into(), "55".into());
        }
    }
    panel.sel.insert(key.into(), value.into());
    panel.sel.remove("hint");
    Ok(None)
}

fn annotation_apply(d: &Draft) -> Outcome {
    let item = collect(d.app, d.form, d.draft, d.sel).map_err(|(field, error)| {
        d.error_field.set(field);
        error
    })?;
    let next = save(d.app, item)?;
    Ok(Some(next))
}

/// The item the form describes, Studio's `submit` payload row.
fn collect(app: &BikeCraftApp, form: &Form, draft: &[String], sel: &BTreeMap<String, String>) -> Result<Value, super::FormError> {
    let lang = app.lang();
    let cmd = app.panel().map_or("add_dim", |p| p.cmd);
    let e = editing(app, cmd, sel);
    let text = |key: &str| form.fields.iter().position(|f| f.key == key).map(|i| draft[i].trim().to_owned());
    let number = |key: &str, coordinate: bool| {
        let raw = text(key).unwrap_or_default();
        let value = super::parse(app.settings.units, Unit::Mm, &raw).ok_or_else(|| {
            let label = form.field(key).map_or(key, |f| f.label.as_str());
            let field = form.fields.iter().position(|field| field.key == key);
            (field, lang.f("field_invalid", &[("field", label), ("text", &raw)]))
        })?;
        if coordinate && value.abs() > 3000.0 {
            let field = form.fields.iter().position(|field| field.key == key);
            return Err((field, lang.t("annotation.errorCoordinates").into()));
        }
        Ok(value)
    };
    let mut anchors = Vec::new();
    for (i, source) in e.sources.iter().enumerate().take(anchor_count(&e.kind)) {
        anchors.push(if source == POINT {
            json!({"kind":"point", "x_mm": number(&format!("x{i}"), true)?, "z_mm": number(&format!("z{i}"), true)?})
        } else {
            json!({"kind":"datum", "datum": source})
        });
    }
    let id = if e.id.is_empty() { format!("a-{}", uuid()) } else { e.id.clone() };
    Ok(
        json!({"id": id, "kind": e.kind, "label": text("label").unwrap_or_default(), "anchors": anchors, "offset_mm": number("offset", false)?}),
    )
}

/// A random id in the shape of `crypto.randomUUID()`.
fn uuid() -> String {
    let mut bytes = [0u8; 16];
    let seed = crate::app::now_ms().to_bits() ^ crate::app::unix_now().rotate_left(32) ^ (std::ptr::addr_of!(bytes) as u64);
    let mut state = seed | 1;
    for byte in &mut bytes {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *byte = state as u8;
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

/// Studio's `commit("project.annotations", {annotations})`: the core settles
/// the document; its errors show as Studio's messages.
pub fn write(app: &BikeCraftApp, annotations: Vec<Value>) -> Result<Value, String> {
    let payload = json!({"document": app.doc().document, "annotations": annotations});
    app.engine.operation("project.annotations", payload).map_err(|message| app.lang().t(error_key(&message)).to_owned())
}

fn save(app: &BikeCraftApp, item: Value) -> Result<Value, String> {
    let current = items(&app.doc().document);
    let replaced = current.iter().any(|row| row["id"] == item["id"]);
    let next: Vec<Value> = if replaced {
        current.iter().map(|row| if row["id"] == item["id"] { item.clone() } else { row.clone() }).collect()
    } else {
        current.iter().cloned().chain([item]).collect()
    };
    write(app, next)
}

fn annotation_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    match key {
        "save" => {
            let form = app.form().unwrap_or_default();
            let (draft, sel) = app.panel().map(|p| (p.draft.clone(), p.sel.clone())).unwrap_or_default();
            let item = match collect(app, &form, &draft, &sel) {
                Ok(item) => item,
                Err((field, error)) => {
                    return Err(app.focus_panel_error(field, error));
                }
            };
            let item_id = item["id"].as_str().unwrap_or_default().to_owned();
            let next = save(app, item).map_err(|error| {
                let lang = app.lang();
                if error == lang.t("annotation.errorText") {
                    app.invalid_panel_field("label", error)
                } else if error == lang.t("annotation.errorCount") {
                    // This form builds the exact anchor count for the selected kind.
                    app.invalid_panel_field("offset", error)
                } else {
                    error
                }
            })?;
            if let Some(panel) = app.panel_mut() {
                panel
                    .sel
                    .retain(|key, _| !(key.starts_with("t:") || key.starts_with("src") || key == "kind" || key == "hint" || key == "for"));
                panel.annotation_baseline.clear();
                panel.sel.insert("item".into(), item_id);
            }
            Ok(Some(next))
        }
        "remove" => {
            let id = app.panel().and_then(|p| p.sel.get("item").cloned()).unwrap_or_default();
            let next = write(app, items(&app.doc().document).iter().filter(|row| row["id"] != id.as_str()).cloned().collect())?;
            if let Some(panel) = app.panel_mut() {
                panel.annotation_baseline.clear();
                panel.sel.clear();
            }
            Ok(Some(next))
        }
        _ => {
            if let Some(i) = PICKS.iter().position(|pick| *pick == key) {
                pick(app, i);
            }
            Ok(None)
        }
    }
}

/// "Choose on drawing" (`annotations.js` picker): a datum near the click sets
/// the anchor to it; a fixed point takes the click's X/Z.
fn pick(app: &mut BikeCraftApp, i: usize) {
    stash(app);
    let Some(answer) = app.take_pick() else {
        // Annotations belong to the side view.
        sheet::select_view(app, View::Side);
        app.doc_mut().sheet.overlay = Some(overlay);
        app.request_pick(PICKS[i]);
        return;
    };
    let lang = app.lang();
    let units = app.settings.units;
    let datum_xz = |id: &str| -> Option<[f64; 2]> {
        let xz = datums(app).get(id)?;
        Some([xz[0].as_f64()?, xz[1].as_f64()?])
    };
    let Some(source) = app.panel().and_then(|p| p.sel.get(&format!("src{i}")).cloned()) else { return };
    let (point, datum) = match &answer {
        Pick::Datum(id) => (datum_xz(id), DATUMS.contains(&id.as_str()).then(|| id.clone()).filter(|id| datum_xz(id).is_some())),
        Pick::Point([x, z]) => (Some([*x, *z]), None),
    };
    let mut updates: Vec<(String, String)> = Vec::new();
    let hint = if source == POINT {
        if let Some([x, z]) = point {
            updates.push((format!("t:x{i}"), super::format(app.lang(), units, Unit::Mm, x)));
            updates.push((format!("t:z{i}"), super::format(app.lang(), units, Unit::Mm, z)));
            lang.t("annotation.fixedUpdated").to_owned()
        } else {
            lang.f("annotation.nearPoint", &[("datum", "")])
        }
    } else if let Some(id) = datum {
        let name = lang.t(&format!("annotation.datum.{id}")).to_owned();
        updates.push((format!("src{i}"), id));
        lang.f("annotation.chosen", &[("datum", &name)])
    } else {
        lang.f("annotation.nearPoint", &[("datum", "")])
    };
    if let Some(panel) = app.panel_mut() {
        panel.sel.extend(updates);
        panel.sel.insert("hint".into(), hint);
    }
    app.reset_draft();
}

/// The anchors of the edited annotation on the sheet, lettered A, B, C, and
/// every datum while a pick waits (P1's overlay hook).
fn overlay(app: &BikeCraftApp, painter: &Painter, paper: PaperTransform) {
    let Some(panel) = app.panel().filter(|p| matches!(p.cmd, "add_dim" | "add_note")) else { return };
    if app.doc().sheet.view != View::Side {
        return;
    }
    let Ok(page) = sheet::current_page(app) else { return };
    let to_screen = |[x, z]: [f64; 2]| sheet::drawing_to_paper(&page, [x as f32, -z as f32]).map(|p| paper.to_screen(p));
    let t = app.tokens;
    let datums = datums(app);
    let coordinates = |id: &str| Some([datums.get(id)?[0].as_f64()?, datums.get(id)?[1].as_f64()?]);
    if app.pick_request().is_some() {
        for id in DATUMS {
            if let Some(at) = coordinates(id).and_then(to_screen) {
                painter.circle_stroke(at, 4.0, Stroke::new(1.5, t.accent));
            }
        }
    }
    let e = editing(app, panel.cmd, &panel.sel);
    let form = app.form().unwrap_or_default();
    let number = |key: &str| {
        let i = form.fields.iter().position(|f| f.key == key)?;
        super::parse(app.settings.units, Unit::Mm, panel.draft.get(i)?)
    };
    for (i, source) in e.sources.iter().enumerate().take(anchor_count(&e.kind)) {
        let xz =
            if source == POINT { number(&format!("x{i}")).zip(number(&format!("z{i}"))).map(|(x, z)| [x, z]) } else { coordinates(source) };
        let Some(at) = xz.and_then(to_screen) else { continue };
        painter.circle(at, 7.0, t.accent, Stroke::new(1.5, t.on_accent));
        painter.text(pos2(at.x, at.y), Align2::CENTER_CENTER, (b'A' + i as u8) as char, egui::FontId::proportional(9.0), t.on_accent);
    }
}

// ----- tree ------------------------------------------------------------------------------------

/// Drawing parts and annotations in the sheet tree.
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    let lang = app.lang();
    let rows: Vec<TreeRow> = items(&app.doc().document)
        .iter()
        .filter_map(|row| {
            let id = row["id"].as_str()?;
            let kind = row["kind"].as_str().unwrap_or("note");
            let label = row["label"].as_str().map(str::trim).filter(|label| !label.is_empty());
            let value = app.doc().drawing.scene["drawing"]["annotations"]
                .as_array()
                .and_then(|rows| rows.iter().find(|r| r["id"] == id))
                .and_then(|r| Some(format!("{} {}", standards::number(r["value"].as_f64()?, 1, lang.code()), r["unit"].as_str()?)))
                .unwrap_or_default();
            Some(TreeRow {
                label: label.map_or_else(|| lang.t(&format!("annotation.kind.{kind}")).to_owned(), str::to_owned),
                value,
                cmd: if kind == "note" { "add_note" } else { "add_dim" },
                sel: vec![("item".into(), id.into())],
                eye: None,
            })
        })
        .collect();
    let mut groups = Vec::new();
    if !rows.is_empty() {
        groups.push(TreeGroup { icon: "bc-dimension", label: lang.t("quote.annotations").into(), rows });
    }
    let parts = present(app);
    let doc = app.doc();
    let profile = with_profiles(doc.id, &app.settings, |profiles| profiles.active(doc.sheet.view.id()).clone());
    let rows: Vec<_> = parts
        .into_iter()
        .filter(|id| sheet_part(id) && !id.ends_with(".detail"))
        .map(|id| TreeRow {
            label: lang.t(&drawing_parts::part_message(id)).into(),
            value: String::new(),
            cmd: "visible_parts",
            sel: vec![("part".into(), id.into())],
            eye: Some(Eye { shown: !profile.is_hidden(id), set: set_eye }),
        })
        .collect();
    if !rows.is_empty() {
        groups.push(TreeGroup { icon: "bc-drawing-parts", label: lang.t("cmd.visible_parts").into(), rows });
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_match_like_the_browser() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><rect fill="url(#bike-grid)"/><g data-drivetrain="rear-derailleur"/><g data-drivetrain="rear-derailleur" data-drivetrain-part="chain_route"/><path data-tube="top_tube"/><path data-artwork-tube="top_tube"/><g data-rider="x"/></svg>"#;
        let xml = Document::parse(svg).unwrap();
        let count = |selector: &str| {
            let s = Selector::parse(selector);
            xml.descendants().filter(|n| n.is_element() && s.matches(*n)).count()
        };
        assert_eq!(count(drawing_parts::GRID_SELECTOR), 1);
        assert_eq!(count(r#"[data-drivetrain="rear-derailleur"]:not([data-drivetrain-part="chain_route"])"#), 1);
        assert_eq!(count(r#"[data-tube="top_tube"], [data-artwork-tube="top_tube"]"#), 2);
        assert_eq!(count("[data-rider]"), 1);
    }

    #[test]
    fn nested_ranges_are_removed_once() {
        let mut text = "0<a><b/></a>1<c/>2".to_owned();
        remove_ranges(&mut text, vec![1..12, 4..8, 13..17]);
        assert_eq!(text, "012");
    }
}
