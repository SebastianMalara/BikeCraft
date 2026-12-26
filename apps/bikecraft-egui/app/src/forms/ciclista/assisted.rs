//! One draft and one editor for the wizard and the profile. Floor readings are
//! transient. The profile keeps the exact saved millimetres behind rounded text.
use super::{anthropometry, parse, reference, Ctx, Form, Unit, PROVENANCE};
use crate::{
    app::BikeCraftApp,
    form_ui::{badge, form_svg},
    i18n::Lang,
    settings::Units,
};
use bikecraft_ui_kit::{
    theme::{self, size},
    widgets,
};
use egui::{vec2, RichText, Ui};
use serde_json::{json, Map, Value};

const NUMBERS: [&str; 6] = ["thigh_mm", "shank_mm", "shoulder_width_mm", "hip_height", "knee_height", "ankle_height"];
const SOURCES: [&str; 2] = ["leg_provenance", "shoulder_provenance"];
pub const COUNT: usize = NUMBERS.len() + SOURCES.len();
pub type Texts = [String; COUNT];
pub const FIRST: &str = NUMBERS[0];

fn label(i: usize) -> String {
    format!("body.{}", NUMBERS[i])
}

pub fn load(body: &Value, units: Units, lang: Lang) -> Texts {
    std::array::from_fn(|i| {
        if i < NUMBERS.len() {
            body[NUMBERS[i]].as_f64().map(|mm| units.format(mm, lang)).unwrap_or_default()
        } else {
            body[SOURCES[i - NUMBERS.len()]].as_str().unwrap_or("").into()
        }
    })
}

pub fn fields(ctx: &Ctx, form: &mut Form, body: &Value) {
    // Keep the entire optional draft as text. Only the active input method
    // (segments or heights) participates in validation.
    for (key, value) in NUMBERS.into_iter().chain(SOURCES).zip(load(body, ctx.units, ctx.lang)) {
        let title = if SOURCES.contains(&key) { "riderProfile.provenance".into() } else { format!("body.{key}") };
        form.push(super::Field::new(key, ctx.t(&title), super::Kind::Text, value));
    }
}

fn heights(text: &Texts) -> bool {
    text[3..6].iter().any(|v| !v.trim().is_empty())
}

fn number(text: &Texts, before: &Value, units: Units, lang: Lang, i: usize) -> Result<Option<f64>, String> {
    let v = text[i].trim();
    if v.is_empty() {
        return Ok(None);
    }
    if let Some(mm) = before[NUMBERS[i]].as_f64().filter(|mm| units.format(*mm, Lang::En) == v.replace(',', ".")) {
        return Ok(Some(mm));
    }
    parse(units, Unit::Mm, v)
        .filter(|n| n.is_finite() && *n > 0.)
        .map(Some)
        .ok_or_else(|| lang.f("field_invalid", &[("field", lang.t(&label(i))), ("text", v)]))
}

pub fn range(lang: Lang, field: &str, units: Units, lo: f64, hi: f64) -> String {
    let dim = |v, upper| crate::forms::limit_text(lang, units, Unit::Mm, v, upper);
    lang.f("geometry.range.closed", &[("field", field), ("min", &dim(lo, false)), ("max", &dim(hi, true))])
}

fn legs(text: &Texts, before: &Value, units: Units, lang: Lang) -> Result<Option<(f64, f64)>, String> {
    let read = |i| number(text, before, units, lang, i);
    let (a, b) = if heights(text) {
        let (Some(hip), Some(knee), Some(ankle)) = (read(3)?, read(4)?, read(5)?) else { return Err(lang.t("body.allHeights").into()) };
        (hip - knee, knee - ankle)
    } else {
        match (read(0)?, read(1)?) {
            (None, None) => return Ok(None),
            (Some(a), Some(b)) => (a, b),
            _ => return Err(lang.t("body.pair").into()),
        }
    };
    for (i, val) in [a, b].into_iter().enumerate() {
        if !(150.0..=700.).contains(&val) {
            return Err(range(lang, lang.t(&label(i)), units, 150., 700.));
        }
    }
    Ok(Some((a, b)))
}

fn shoulders(text: &Texts, before: &Value, units: Units, lang: Lang) -> Result<Option<f64>, String> {
    let value = number(text, before, units, lang, 2)?;
    if value.is_some_and(|v| !(200.0..=600.).contains(&v)) {
        return Err(range(lang, lang.t(&label(2)), units, 200., 600.));
    }
    Ok(value)
}

pub fn valid(text: &Texts, before: &Value, units: Units) -> bool {
    legs(text, before, units, Lang::En).is_ok() && shoulders(text, before, units, Lang::En).is_ok()
}

pub fn write(text: &Texts, before: &Value, units: Units, lang: Lang, body: &mut Map<String, Value>) -> Result<(), String> {
    let pair = legs(text, before, units, lang)?;
    let width = shoulders(text, before, units, lang)?;
    let values = [pair.map(|p| p.0), pair.map(|p| p.1), width];
    for (key, value) in NUMBERS.into_iter().zip(values) {
        body.remove(key);
        if let Some(mm) = value {
            body.insert(key.into(), json!(mm));
        }
    }
    for (i, key) in SOURCES.into_iter().enumerate() {
        body.remove(key);
        if values[i * 2].is_some() && !text[i + 6].is_empty() {
            body.insert(key.into(), json!(text[i + 6]));
        }
    }
    if pair.is_some() || width.is_some() {
        body.insert("protocol".into(), json!("bikecraft-body-v2"));
    }
    Ok(())
}

fn disclosure(ui: &mut Ui, title: &str, key: &str) -> bool {
    let id = ui.make_persistent_id(key);
    let mut open = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let arrow = if open { "−" } else { "+" };
    if ui.add(egui::Button::new(format!("{arrow}  {title}")).wrap().min_size(vec2(ui.available_width(), 28.))).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    open
}

fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(size::FONT_SMALL).color(theme::tokens(ui.ctx()).text));
}

fn source(ui: &mut Ui, lang: Lang, source: &mut String, key: &str) {
    note(ui, lang.t("riderProfile.provenance"));
    let options = [("", "body.inherit"), PROVENANCE[0], PROVENANCE[1], PROVENANCE[2]];
    let selected = options.iter().find(|(k, _)| *k == source).unwrap_or(&options[0]);
    let combo = egui::ComboBox::from_id_salt(key).width(ui.available_width() - 2.).wrap().selected_text(lang.t(selected.1));
    widgets::drop_down(ui, combo, None, &mut |ui, _| {
        for (k, name) in options {
            let row = ui.selectable_value(source, k.into(), lang.t(name));
            widgets::list_row(&row, source == k);
        }
    });
}

fn diagram(ui: &mut Ui, app: &BikeCraftApp, text: &mut Texts, svg: &str, marks: &[(usize, f32, f32)], height: f32) {
    let lang = app.lang();
    let units = app.settings.units;
    let img = form_svg(ui, app.engine.svg_options(), "", svg, height, false);
    for (j, &(i, x, y)) in marks.iter().enumerate() {
        let id = ui.make_persistent_id(NUMBERS[i]);
        let letter = ((b'A' + j as u8) as char).to_string();
        let focus = id.with("focus");
        if ui.data_mut(|d| d.remove_temp::<bool>(focus)).is_some() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if let Some(img) = img {
            let at = img.min + vec2(x * img.width(), y * img.height());
            if badge(ui, id.with("mark"), img, at, (&letter, lang.t(&label(i)), true), ui.memory(|m| m.has_focus(id)), false).clicked() {
                ui.data_mut(|d| d.insert_temp(focus, true));
                ui.ctx().request_repaint();
            }
        }
        let row = widgets::Row { letter: Some(&letter), label: lang.t(&label(i)), unit: units.suffix(), label_width: 110., invalid: false };
        widgets::number_row(ui, id, row, &mut text[i]);
    }
}

pub struct Inputs<'a> {
    pub rider: &'a Value,
    pub front: &'a Value,
    pub measurements: anthropometry::BodyInputs,
    pub estimated: bool,
}

pub fn show(ui: &mut Ui, app: &BikeCraftApp, text: &mut Texts, inputs: Inputs<'_>) {
    let lang = app.lang();
    let units = app.settings.units;
    let body = &inputs.rider["body_measurements"];
    let dim = |mm| format!("{} {}", units.format(mm, lang), units.suffix());
    let warning = |ui: &mut Ui, e: &str| {
        ui.colored_label(app.tokens.error, e);
    };
    let open = disclosure(ui, lang.t("body.legs"), "body.legs");
    if open {
        note(ui, lang.t("body.mismatch"));
        note(ui, lang.t("body.stance"));
        let id = ui.make_persistent_id("floor_mode");
        let mut floor = heights(text) || ui.data(|d| d.get_temp(id)).unwrap_or(false);
        if ui.checkbox(&mut floor, lang.t("body.floor")).changed() {
            ui.data_mut(|d| d.insert_temp(id, floor));
            if !floor {
                text[3..6].fill(String::new());
            }
        }
        let marks: &[_] = if floor { &[(3, 0.10, 0.18), (4, 0.19, 0.51), (5, 0.28, 0.83)] } else { &[(0, 0.78, 0.35), (1, 0.78, 0.67)] };
        diagram(ui, app, text, include_str!("../../../assets/rider-legs.svg"), marks, 184.);
        if heights(text) {
            // After saving, the draft reloads the pair alone. Show it directly.
            ui.data_mut(|d| d.remove::<bool>(id));
        }
        if ui.button(lang.t("body.clear")).clicked() {
            text[0].clear();
            text[1].clear();
            text[3..7].fill(String::new());
        }
    }
    let mut profile = false;
    match legs(text, body, units, lang) {
        Err(e) => warning(ui, &e),
        Ok(pair) => {
            let model = anthropometry::estimate_with_legs(inputs.measurements, pair);
            profile = !model.derived_fields.is_empty();
            let origin = match model.derived_fields.get(FIRST).map(String::as_str) {
                Some(FIRST) => lang.t("library.basis.measured").to_owned(),
                Some(key) => format!("{} · {}", lang.t("riderGuide.estimate"), lang.t(&format!("riderProfile.field.{key}"))),
                None => lang.t("body.example").to_owned(),
            };
            note(ui, &origin);
            note(
                ui,
                &format!(
                    "{} {} · {} {}",
                    lang.t(&label(0)),
                    dim(model.thigh_mm.unwrap_or(450.)),
                    lang.t(&label(1)),
                    dim(model.shank_mm.unwrap_or(430.))
                ),
            );
            for w in anthropometry::leg_warnings(
                inputs.measurements.reference_group,
                inputs.measurements.inseam_mm.filter(|_| !inputs.estimated),
                pair,
            ) {
                note(
                    ui,
                    &lang.f(
                        "body.advice",
                        &[
                            ("field", lang.t(&format!("body.{}", w.field))),
                            ("entered", &dim(w.entered_mm)),
                            ("expected", &dim(w.expected_mm)),
                        ],
                    ),
                );
            }
        }
    }
    if open {
        note(ui, lang.t("body.landmarks"));
        note(ui, lang.t("body.repeat"));
        source(ui, lang, &mut text[6], SOURCES[0]);
    }
    let open = disclosure(ui, lang.t("body.shoulder_width_mm"), "body.shoulders");
    if open {
        note(ui, lang.t("body.shoulderMethod"));
        diagram(ui, app, text, include_str!("../../../assets/rider-shoulders.svg"), &[(2, 0.5, 0.13)], 119.);
        note(ui, lang.t("body.repeat"));
        source(ui, lang, &mut text[7], SOURCES[1]);
        if ui.button(lang.t("body.clearShoulder")).clicked() {
            text[2].clear();
            text[7].clear();
        }
    }
    match shoulders(text, body, units, lang) {
        Err(e) => warning(ui, &e),
        Ok(None) => note(ui, lang.t("body.absent")),
        Ok(Some(width)) => {
            if let Some(hint) = anthropometry::hood_spacing(inputs.front, Some(width)) {
                let sizes = hint.try_mm.into_iter().map(dim).collect::<Vec<_>>().join(lang.t("body.or"));
                note(ui, &lang.f("body.hint", &[("width", &dim(width)), ("sizes", &sizes), ("current", &dim(hint.current_mm))]));
                if open {
                    form_svg(
                        ui,
                        app.engine.svg_options(),
                        lang.t("body.hoods"),
                        include_str!("../../../assets/rider-hoods.svg"),
                        96.,
                        false,
                    );
                    note(ui, lang.t("body.check"));
                }
            } else {
                note(ui, &dim(width));
            }
        }
    }
    note(
        ui,
        lang.t(match inputs.rider["avatar_basis"].as_str() {
            Some("entered") => "body.entered",
            None if inputs.rider.is_object() => "body.legacy",
            _ if profile => "body.profile",
            _ => "riderProfile.avatar.example",
        }),
    );
}

pub fn profile(ui: &mut Ui, app: &BikeCraftApp, form: &Form, draft: &mut [String], start: usize) {
    let rider = &app.doc().document["rider"];
    let body = &rider["body_measurements"];
    let at = |key: &str| form.fields.iter().position(|f| f.key == key).unwrap();
    let value = |key: &str| {
        let i = at(key);
        if form.fields[i].value == draft[i] {
            body[key].as_f64()
        } else {
            parse(app.settings.units, Unit::Mm, &draft[i])
        }
    };
    let i = at("inseam_mm");
    let estimated = super::estimated_reading(
        app.lang(),
        app.settings.units,
        &body["estimated_fields"],
        &super::setting(&super::context(app), "prefill_values"),
        &form.fields[i],
        &draft[i],
    );
    let inputs = Inputs {
        rider,
        front: &app.doc().document["front_end"],
        measurements: anthropometry::BodyInputs {
            height_mm: value("height_mm"),
            inseam_mm: value("inseam_mm"),
            torso_mm: value("torso_mm"),
            arm_mm: value("arm_mm"),
            foot_mm: value("foot_mm"),
            reference_group: reference(&json!(draft[at("reference_group")])),
        },
        estimated,
    };
    show(ui, app, (&mut draft[start..start + COUNT]).try_into().unwrap(), inputs);
}
