//! 3D › Aspetto: frame paint and tube-relative artwork.

use bikecraft_core::appearance::{self, Appearance, Art, Mark};
use serde_json::{json, Value};

use super::{no_action, no_instant, Ctx, Draft, Field, Form, Kind, Outcome, Panel, TreeGroup, Unit};
use crate::{app::BikeCraftApp, engine};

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
];

pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}

fn read(app: &BikeCraftApp) -> Result<Appearance, String> {
    engine::frame(&app.doc().document).get("appearance").map_or_else(|| Ok(Appearance::default()), appearance::read).map_err(|e| e.message)
}

fn part_label(c: &Ctx, part: &str) -> String {
    c.t(&format!("appearance.{part}"))
}

fn colours(c: &Ctx) -> Form {
    let mut form = Form::default();
    let look = read(c.app).unwrap_or_default();
    form.push(Field::new("base", c.t("appearance.frameColour"), Kind::Text, look.base.unwrap_or_default()));
    form.heading(&c.t("appearance.partColours"));
    for &part in PARTS {
        form.push(Field::new(part, part_label(c, part), Kind::Text, look.colors.get(part).cloned().unwrap_or_default()));
    }
    form.notes.push(c.t("appearance_hex_help"));
    form
}

fn apply_colours(d: &Draft) -> Outcome {
    let mut look = read(d.app)?;
    for (key, value) in d.pairs() {
        let colour = value.as_str().filter(|s| !s.is_empty()).map(str::to_ascii_lowercase);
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
    form.heading(&c.lang.f(legend, &[("id", &mark.id)]));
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
            super::format(c.units, unit, value),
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
        if let Some(colour) = d.get(&mark_key(mark, "color")).and_then(Value::as_str) {
            next["color"] = json!(colour.to_ascii_lowercase());
        }
        for &(field, _) in PLACEMENT {
            if let Some(value) = d.get(&mark_key(mark, field)) {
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
            next["art"]["text"] = json!(d.draft[i]);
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
        "size_mm": 16, "rotation_deg": 0, "color": "#ffffff",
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
        color: "#ffffff".into(),
        art,
    };
    let focus = mark_key(&mark, if logo { "tube" } else { "text" });
    let include = mark_key(&mark, "include");
    pending.push(mark);

    let old_len = panel.draft.len();
    let revision = draft_revision(app);
    let panel = app.panel_mut().unwrap();
    panel.sel.insert(REVISION.into(), revision);
    panel.sel.insert(STAGED.into(), json!(pending).to_string());
    panel.error = None;
    let form = app.form().unwrap();
    let panel = app.panel_mut().unwrap();
    panel.draft.extend(form.fields[old_len..].iter().map(|f| if f.key == include { "true".into() } else { f.value.clone() }));
    panel.focus = form.fields.iter().position(|f| f.key == focus);
    Ok(())
}
