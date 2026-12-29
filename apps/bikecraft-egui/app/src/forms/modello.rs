//! 3D › Vista (U4 P5): the View, Section and Measure panels over the preview mesh,
//! and the Bodies tree group. The canvas is `model3d.rs`; the generate, export and
//! appearance commands are P6's (`genera.rs`).
//!
//! Studio's CAD preview dialog (`cad-preview.js: bindCadPreview`) is the
//! reference: its section fields (enable, normal axis, position, reverse) and its
//! measurement choices (first and second body, then one of six extreme vertices)
//! with the coordinates, deltas and distance it writes. Everything here is view
//! state in `Doc::model`: no panel changes the document or adds an undo step.

use serde_json::Value;
use super::{Behaviour, Ctx, Draft, Eye, Field, Form, Kind, Outcome, Panel, TreeGroup, TreeRow, Unit, no_action};
use crate::app::BikeCraftApp;
use crate::i18n::Lang;
use crate::model3d::{self, Model, Pick, State, VIEWS, distance};

pub const PANELS: &[Panel] = &[
    Panel { cmd: "orbit", frame_lock: false, build: build_view, apply: no_apply, instant: view_instant, action: view_action },
    Panel { cmd: "section", frame_lock: false, build: build_section, apply: apply_section, instant: section_instant, action: no_action },
    Panel { cmd: "measure3d", frame_lock: false, build: build_measure, apply: no_apply, instant: measure_instant, action: measure_action },
];

fn no_apply(_: &Draft) -> Outcome {
    Ok(None)
}

/// A body's name in the interface: Studio's member label when it has one, else
/// the plan's id in words.
pub fn body_label(lang: Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value, scene: &Value, id: &str) -> String {
    let base = id.split('#').next().unwrap_or(id);
    let label = match base {
        "rear_chain_drive" => lang.t("shop.memberLabels.chainstay_drive").to_owned(),
        "rear_chain_left" => lang.t("shop.memberLabels.chainstay_left").to_owned(),
        "rear_seat_drive" => lang.t("shop.memberLabels.seatstay_drive").to_owned(),
        "rear_seat_left" => lang.t("shop.memberLabels.seatstay_left").to_owned(),
        "rear_chain_bridge" => lang.t("shop.memberLabels.chain_bridge").to_owned(),
        "rear_seat_bridge" => lang.t("shop.memberLabels.seat_bridge").to_owned(),
        "rear_dropout_drive" => lang.t("rear.part.dropout_drive").to_owned(),
        "rear_dropout_left" => lang.t("rear.part.dropout_left").to_owned(),
        _ => {
            let (part, segment) = match base.rsplit_once('_') {
                Some((part @ ("front_end_handlebar_left" | "front_end_handlebar_right"), number)) if number.parse::<u32>().is_ok() => {
                    (part, Some(number))
                }
                _ => (base, None),
            };
            let key = format!("m3d.body.{part}");
            if lang.has(&key) {
                let name = lang.t(&key);
                segment.map_or_else(|| name.to_owned(), |number| format!("{name} · {number}"))
            } else {
                generated_label(lang, tubes, document, scene, base).unwrap_or_else(|| crate::workspace::part_label(lang, tubes, base))
            }
        }
    };
    // A tube the person named reads as typed.
    if base.starts_with("extra_") && base.replace('_', "-").ends_with(label.as_str()) {
        return label;
    }
    let mut c = label.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => lang.t("cadPreview.measure.unnamed").replace("{index}", ""),
    }
}

/// Bodies the core names by a pattern: fittings, joint beads and extra tubes.
fn generated_label(lang: Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value, scene: &Value, id: &str) -> Option<String> {
    let fitting_name = |lang: Lang, id: &str| super::record_names::part(lang, document, id);
    // A gusset's body is `feature_gusset_<id>`; its item says joint and tubes.
    let gussets = scene["gussets"]["items"].as_array().into_iter().flatten();
    if let Some(item) = gussets.into_iter().find(|g| g["body"] == id.strip_prefix("feature_").unwrap_or(id)) {
        return Some(super::record_names::gusset(lang, tubes, item));
    }
    if let Some(fitting) = id.strip_prefix("envelope_") {
        return Some(lang.f("m3d.body.envelope", &[("name", &fitting_name(lang, fitting))]));
    }
    if let Some(fitting) = id.strip_prefix("feature_") {
        return Some(lang.f("m3d.body.feature", &[("name", &fitting_name(lang, fitting))]));
    }
    if let Some(joint) = id.strip_prefix("fillet_") {
        let joint = super::officina::joint_name(lang, tubes, joint);
        return Some(lang.f("m3d.body.fillet", &[("joint", &joint)]));
    }
    // `cad/studies.rs` writes an extra tube's id with "_" for "-".
    let tube = id.strip_prefix("extra_")?;
    let tube = tube.strip_prefix("tube_").unwrap_or(tube).replace('_', "-");
    Some(crate::workspace::part_label(lang, tubes, &format!("extra_tube_{tube}")))
}

/// Studio's body options (`resetMeasurement`): unnamed bodies numbered,
/// repeated names followed by their number.
fn body_options(lang: Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value, scene: &Value, m: &Model) -> Vec<(String, String)> {
    let labels: Vec<String> = m.bodies.iter().map(|b| body_label(lang, tubes, document, scene, &b.id)).collect();
    labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let text = if m.bodies[i].id.is_empty() {
                lang.f("cadPreview.measure.unnamed", &[("index", &(i + 1).to_string())])
            } else if labels.iter().filter(|o| *o == l).count() > 1 {
                format!("{l} · {}", i + 1)
            } else {
                l.clone()
            };
            (i.to_string(), text)
        })
        .collect()
}

fn section_key(section: &str) -> String {
    match section {
        "sliding_dropouts" | "dropout_plates" | "bridge_brake_holes" => format!("cad.{section}"),
        "cables" => "m3d_cables".into(),
        "seating" => "m3d_seating".into(),
        _ => format!("library.field.{section}"),
    }
}

/// An omitted part or section's name in the interface.
pub(crate) fn section_label(lang: Lang, section: &str) -> String {
    lang.t(&section_key(section)).to_string()
}

/// What the preview and its OBJ leave out, when anything: the attached geometry
/// the CAD plan does not model yet.
pub(crate) fn omitted_note(lang: Lang, omitted: &[String]) -> Option<String> {
    omitted_note_for(lang, omitted, crate::commands::WEB)
}

pub(crate) fn omitted_note_for(lang: Lang, omitted: &[String], online: bool) -> Option<String> {
    (!omitted.is_empty()).then(|| {
        let names: Vec<String> = omitted.iter().map(|s| section_label(lang, s)).collect();
        let attached_only = omitted.iter().all(|id| bikecraft_core::cad::ATTACHED_SECTIONS.contains(&id.as_str()));
        let key = if !attached_only {
            "cad.omitted"
        } else if online {
            "m3d_omitted_online"
        } else {
            "m3d_omitted"
        };
        lang.f(key, &[("sections", &names.join(", "))])
    })
}

fn state<'a>(c: &'a Ctx) -> &'a State {
    &c.app.doc().model
}

/// The common head of the three panels: the model, or why there is none.
fn model_or_note(c: &Ctx, form: &mut Form) -> Option<std::sync::Arc<Model>> {
    let st = state(c);
    match &st.model {
        Some(m) => Some(m.clone()),
        None => {
            match &st.error {
                Some(e) => form.notes.push(crate::model3d::cause_panel(e).map_or_else(|| e.clone(), |(text, _)| c.t(text))),
                None => form.notes.push(c.t("m3d_open_view")),
            }
            None
        }
    }
}

// ----- View (orbit) --------------------------------------------------------------------------

fn build_view(c: &Ctx) -> Form {
    let mut form = Form::default();
    // First, so it can be turned off again when the coped mesh fails.
    form.push(super::genera::cope_field(c));
    let Some(m) = model_or_note(c, &mut form) else { return form };
    let st = state(c);
    let mut views = vec![(String::new(), "—".to_string())];
    views.extend(VIEWS.iter().map(|(id, ..)| (id.to_string(), c.t(&format!("m3d_view_{id}")))));
    form.push(c.choice("view", "m3d_view", views, st.standard_view().unwrap_or("")).behaviour(Behaviour::Instant));
    let mut bodies = vec![(String::new(), c.t("m3d_body_none"))];
    bodies.extend(m.bodies.iter().zip(body_options(c.lang, &c.app.tubes(), &c.app.doc().document, &c.app.doc().drawing.scene, &m)).map(|(b, (_, l))| (b.id.clone(), l)));
    let body = c.sel("body", "");
    form.push(c.choice("body", "m3d_body", bodies, &body).behaviour(Behaviour::Selector));
    if let Some(b) = m.bodies.iter().find(|b| b.id == body) {
        let size = [0, 1, 2].map(|i| c.lang.number(f64::from(b.max[i] - b.min[i]), 1));
        form.info("size", &c.t("m3d_size"), format!("{} × {} × {} mm", size[0], size[1], size[2]));
        form.push(c.check("visible", "m3d_visible", !st.hidden.contains(&b.id)).behaviour(Behaviour::Instant));
        form.push(Field::new("frame_body", c.t("m3d_frame_body"), Kind::Button, ""));
    }
    if !st.hidden.is_empty() {
        form.push(Field::new("show_all", c.t("m3d_show_all"), Kind::Button, ""));
    }
    form.info("bodies", &c.t("bodies"), m.bodies.len().to_string());
    form.info("triangles", &c.t("m3d_triangles"), m.triangles().to_string());
    // What the preview leaves out comes first, where a short panel still shows it.
    form.notes.extend(omitted_note(c.lang, &m.omitted));
    form.notes.push(c.t("m3d_orbit_help"));
    form.notes.extend(m.limitations.iter().map(|note| limitation(c.lang, &c.app.tubes(), &c.app.doc().document, &c.app.doc().drawing.scene, note)));
    form
}

fn limitation(lang: Lang, tubes: &bikecraft_core::FamilyTubes, document: &Value, scene: &Value, note: &str) -> String {
    if let Some((id, reason)) = note.split_once(": ") {
        if reason.starts_with("no complete miter template") {
            return lang.f("genera.copeIncomplete", &[("joint", lang.t(&format!("miter.joint.{id}")))]);
        }
        if reason.starts_with("ends not coped") {
            return lang.f("genera.copeUnsupported", &[("tube", &body_label(lang, tubes, document, scene, id))]);
        }
    }
    note.to_owned()
}

fn view_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    if key == super::genera::COPE {
        super::genera::output_instant(app, key, value)?;
        // Refresh size and triangle readings before the panel resets its draft.
        crate::model3d::load(app);
        return Ok(None);
    }
    let body = app.panel().and_then(|p| p.sel.get("body").cloned()).unwrap_or_default();
    let st = &mut app.doc_mut().model;
    match key {
        "view" => {
            if let Some((_, yaw, pitch)) = VIEWS.iter().find(|(id, ..)| *id == value) {
                st.look(*yaw, *pitch);
            }
        }
        "visible" if !body.is_empty() => st.set_visible(&body, value == "true"),
        _ => {}
    }
    Ok(None)
}

fn view_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    let body = app.panel().and_then(|p| p.sel.get("body").cloned()).unwrap_or_default();
    let st = &mut app.doc_mut().model;
    match key {
        "frame_body" if !body.is_empty() => st.frame_body(&body),
        "show_all" => st.show_all(),
        _ => {}
    }
    Ok(None)
}

// ----- Section -------------------------------------------------------------------------------

fn build_section(c: &Ctx) -> Form {
    let mut form = Form { transient_draft: true, ..Form::default() };
    let Some(m) = model_or_note(c, &mut form) else { return form };
    let s = state(c).section;
    form.push(c.check("on", "cadPreview.section.enable", s.on).behaviour(Behaviour::Instant));
    let axes = (0..3).map(|i| (i.to_string(), c.t(&format!("cadPreview.section.{}", ["x", "y", "z"][i])))).collect();
    form.push(c.choice("axis", "cadPreview.section.axis", axes, &s.axis.to_string()).behaviour(Behaviour::Instant).enabled(s.on));
    let (lo, hi) = (m.first[s.axis], m.last[s.axis]);
    let mut pos = c.num("position", "cadPreview.section.position", Unit::Mm, Some(f64::from(s.position))).enabled(s.on && lo < hi);
    pos = pos.hint(c.lang.f(
        "m3d_position_range",
        &[("min", &c.units.format(lo, c.lang)), ("max", &c.units.format(hi, c.lang)), ("unit", c.units.suffix())],
    ));
    form.push(pos);
    form.push(c.check("reversed", "cadPreview.section.reverse", s.reversed).behaviour(Behaviour::Instant).enabled(s.on));
    form.notes.push(c.t("m3d_position_hint"));
    form
}

/// Apply sees the app read-only: the typed position waits in `Doc::model` for the
/// canvas, which clamps it to the model as Studio's range input does.
fn apply_section(d: &Draft) -> Outcome {
    if let Some(v) = d.get("position").and_then(|v| v.as_f64()) {
        d.app.doc().model.typed_position.set(Some(v as f32));
    }
    Ok(None)
}

fn section_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let st = &mut app.doc_mut().model;
    match key {
        "on" => st.set_section(value == "true"),
        "axis" => {
            if let Ok(a) = value.parse::<usize>() {
                st.set_axis(a);
            }
        }
        "reversed" => st.section.reversed = value == "true",
        _ => {}
    }
    Ok(None)
}

// ----- Measure -------------------------------------------------------------------------------

/// The body and extreme of a measured point as the panel's choice values.
fn pick_values(p: Option<Pick>) -> (String, String) {
    match p {
        None => (String::new(), String::new()),
        Some(Pick::Extreme { body, which }) => (body.map_or(String::new(), |b| b.to_string()), which.to_string()),
        Some(Pick::Vertex { body, .. }) => (body.to_string(), "v".into()),
    }
}

fn build_measure(c: &Ctx) -> Form {
    let mut form = Form::default();
    let Some(m) = model_or_note(c, &mut form) else { return form };
    let st = state(c);
    form.heading(&c.t("cadPreview.measure.title"));
    let mut bodies = vec![(String::new(), c.t("cadPreview.measure.whole"))];
    bodies.extend(body_options(c.lang, &c.app.tubes(), &c.app.doc().document, &c.app.doc().drawing.scene, &m));
    let extremes = |picked: bool| {
        let mut v = vec![(String::new(), "—".to_string())];
        v.extend(
            ["xmin", "xmax", "ymin", "ymax", "zmin", "zmax"]
                .iter()
                .enumerate()
                .map(|(i, k)| (i.to_string(), c.t(&format!("cadPreview.measure.{k}")))),
        );
        if picked {
            v.push(("v".into(), c.t("m3d_picked")));
        }
        v
    };
    for (side, p, body_key, which_key) in [
        ("a", st.measure.a, "cadPreview.measure.bodyA", "cadPreview.measure.a"),
        ("b", st.measure.b, "cadPreview.measure.bodyB", "cadPreview.measure.b"),
    ] {
        let (body, which) = pick_values(p);
        form.push(c.choice(&format!("{side}_body"), body_key, bodies.clone(), &body).behaviour(Behaviour::Instant));
        form.push(
            c.choice(&format!("{side}_which"), which_key, extremes(matches!(p, Some(Pick::Vertex { .. }))), &which)
                .behaviour(Behaviour::Instant),
        );
    }
    let (a, b) = st.measure.points(&m);
    // Studio writes the coordinates and deltas as sentences; here a table in the
    // panel's width (the same numbers, two decimals), then Studio's distance line.
    let n = |v: f64| c.lang.number(v, 2);
    let mut rows = Vec::new();
    for (p, key) in [(a, "cadPreview.measure.a"), (b, "cadPreview.measure.b")] {
        if let Some(p) = p {
            rows.push(vec![c.t(key), n(f64::from(p[0])), n(f64::from(p[1])), n(f64::from(p[2]))]);
        }
    }
    let both = a.zip(b).map(|(a, b)| distance(a, b));
    if let Some((d, _)) = both {
        rows.push(vec!["Δ".to_string(), n(d[0]), n(d[1]), n(d[2])]);
    }
    if !rows.is_empty() {
        let columns = vec![String::new(), "X mm".into(), "Y mm".into(), "Z mm".into()];
        form.push(Field::new("coords", "", Kind::Table { columns, rows }, ""));
    }
    if let Some((_, dist)) = both {
        let text = c.lang.f("cadPreview.measure.distance", &[("distance", &n(dist))]);
        form.info("distance", &text, String::new());
    }
    if a.is_some() || b.is_some() {
        form.push(Field::new("clear", c.t("m3d_clear"), Kind::Button, ""));
    }
    form.notes.push(c.t("m3d_pick_help"));
    form.notes.push(c.t("cadPreview.measure.help"));
    form
}

fn measure_instant(app: &mut BikeCraftApp, key: &str, value: &str) -> Outcome {
    let st = &mut app.doc_mut().model;
    let Some((side, what)) = key.split_once('_') else { return Ok(None) };
    let slot = if side == "a" { &mut st.measure.a } else { &mut st.measure.b };
    // Studio's defaults: the first point at minimum X, the second at maximum X.
    let default_which = usize::from(side == "b");
    let (body, which) = match *slot {
        Some(Pick::Extreme { body, which }) => (body, which),
        Some(Pick::Vertex { body, .. }) => (Some(body), default_which),
        None => (None, default_which),
    };
    match what {
        "body" => *slot = Some(Pick::Extreme { body: value.parse().ok(), which }),
        "which" => {
            if let Ok(w) = value.parse::<usize>() {
                *slot = Some(Pick::Extreme { body, which: w.min(5) });
            } else if value.is_empty() {
                *slot = None;
            }
        }
        _ => {}
    }
    Ok(None)
}

fn measure_action(app: &mut BikeCraftApp, key: &str) -> Outcome {
    if key == "clear" {
        let st = &mut app.doc_mut().model;
        st.measure = model3d::Measure::default();
        st.hover = None;
    }
    Ok(None)
}

// ----- tree ----------------------------------------------------------------------------------

/// The Bodies row's eye: show or hide that body.
fn show_body(app: &mut BikeCraftApp, sel: &[(String, String)], on: bool) {
    if let Some((_, id)) = sel.iter().find(|(key, _)| key == "body") {
        app.doc_mut().model.set_visible(id, on);
    }
}

/// The Bodies group: one row per body of the preview mesh; a row opens the View
/// panel on that body, which selects and frames it. Hidden bodies say so.
/// Without a mesh, one row says the preview is unavailable (its View panel
/// shows why); attached geometry the preview leaves out follows the bodies.
pub fn tree(app: &BikeCraftApp) -> Vec<TreeGroup> {
    if !app.has_doc() {
        return Vec::new();
    }
    let st = &app.doc().model;
    let lang = app.lang();
    let Some(m) = &st.model else {
        if st.error.is_none() {
            return Vec::new();
        }
        let row = TreeRow { label: lang.t("m3d_unavailable").to_string(), value: String::new(), cmd: "orbit", sel: Vec::new(), eye: None };
        return vec![TreeGroup { icon: "box", label: lang.t("bodies").to_string(), rows: vec![row] }];
    };
    let omitted = m.omitted.iter().map(|section| TreeRow {
        label: section_label(lang, section),
        value: lang.t("m3d_not_shown").to_string(),
        cmd: "orbit",
        sel: Vec::new(),
        eye: None,
    });
    // Frame features the model only marks, with the reason (#231).
    let marked = m.markers.iter().map(|(id, reason)| TreeRow {
        label: if reason == "route" {
            super::record_names::titled(lang, &app.doc().document, "cables.route.title", super::record_names::Of::Route, id)
        } else {
            let name = super::record_names::part(lang, &app.doc().document, id);
            if name == *id { body_label(lang, &app.tubes(), &app.doc().document, &app.doc().drawing.scene, id) } else { name }
        },
        value: lang.t(&format!("m3d_marker_{reason}")).to_string(),
        cmd: "orbit",
        sel: Vec::new(),
        eye: None,
    });
    let rows = m
        .bodies
        .iter()
        .zip(body_options(lang, &app.tubes(), &app.doc().document, &app.doc().drawing.scene, m))
        .map(|(b, (_, label))| TreeRow {
            label,
            value: if st.hidden.contains(&b.id) { lang.t("m3d_hidden").to_string() } else { String::new() },
            cmd: "orbit",
            sel: vec![("body".to_string(), b.id.clone())],
            eye: Some(Eye { shown: !st.hidden.contains(&b.id), set: show_body }),
        })
        .chain(omitted)
        .chain(marked)
        .collect();
    vec![TreeGroup { icon: "box", label: lang.t("bodies").to_string(), rows }]
}

#[cfg(test)]
mod tests {
    use super::{omitted_note, omitted_note_for, section_key, BikeCraftApp};
    use crate::i18n::Lang;

    #[test]
    fn every_cad_omission_has_text_in_all_six_languages() {
        // The attached sections, rear plates, web-only sleeve omissions and preview-only drilling.
        let omitted = bikecraft_core::cad::ATTACHED_SECTIONS.into_iter().chain([
            "sliding_dropouts", "dropout_plates", "seat_sleeve", "seat_sleeve_lower", "bridge_brake_holes",
        ]);
        for id in omitted {
            let key = section_key(id);
            for lang in Lang::ALL {
                assert!(lang.has(&key), "{key} is missing in {}", lang.code());
                assert!(!lang.t(&key).trim().is_empty(), "{key} is empty in {}", lang.code());
            }
        }
    }

    #[test]
    fn native_preview_does_not_report_built_sleeves_as_omitted() {
        use serde_json::{json, Value};

        let mut document: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/core_contract/v1/assembly_flat.json"
        )).unwrap();
        for key in ["seat_sleeve", "seat_sleeve_lower"] {
            document["frame"]["geometry"][key] =
                json!({"length_mm": 60, "wall_mm": 1.5, "setback_mm": 8, "radial_gap_mm": 0.2});
        }
        let ctx = egui::Context::default();
        let mut app = BikeCraftApp::new(&ctx, Default::default(), false);
        assert!(app.load(document, None, "open", false));
        crate::model3d::load(&mut app);
        let model = app.doc().model.model.as_ref().unwrap();
        for key in ["seat_sleeve", "seat_sleeve_lower"] {
            assert!(model.bodies.iter().any(|body| body.id == key), "{key}");
        }
        assert!(omitted_note(Lang::En, &model.omitted).is_none());
    }

    #[test]
    fn online_preview_names_the_sleeves_reported_by_the_worker() {
        let omitted = ["seat_sleeve".to_owned(), "seat_sleeve_lower".to_owned()];
        assert_eq!(
            omitted_note_for(Lang::En, &omitted, true).as_deref(),
            Some("Not in this model: Upper sleeve, Lower sleeve."),
        );
    }

    #[test]
    fn omitted_note_drops_native_cad_sentence_on_online_only() {
        let attached = vec!["rack".to_string(), "fenders".to_string()];
        let structural = vec!["sliding_dropouts".to_string()];
        for lang in Lang::ALL {
            let online = omitted_note_for(lang, &attached, true).expect("Online omission note");
            let native = omitted_note_for(lang, &attached, false).expect("native omission note");
            assert!(native.starts_with(&online), "Online keeps the localized {{sections}} list ({})", lang.code());
            assert!(online.len() < native.len(), "Online drops the native CAD sentence ({})", lang.code());
            assert_eq!(omitted_note_for(lang, &structural, true), omitted_note_for(lang, &structural, false));
        }
    }
}
