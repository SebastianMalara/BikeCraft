//! Study dimensions share the panel's SVG, keyboard and pointer renderer.

use crate::forms::{studi, studi::Study, Behaviour, Ctx, Field, Kind, Unit};
use crate::i18n::Lang;
use egui::{Id, Ui};
use serde_json::Value;

/// The panel's numbers on which the frame and the saved study disagree:
/// row, unit, the frame's, the study's.
fn differences(ctx: &Ctx, study: Study, fields: &[Field]) -> Vec<(usize, Unit, Value, Value)> {
    let source = study.source(ctx);
    let saved = study.saved(ctx.app, &source);
    let held = study.held(&ctx.app.doc().document, &source);
    if !saved.is_object() || held.is_null() {
        return Vec::new();
    }
    // A number typed and not applied is left alone, and out of the line.
    let panel = ctx.app.panel();
    let typed = |key: &str| {
        panel.is_some_and(|p| {
            let row = p.draft_keys.iter().position(|k| k == key);
            row.and_then(|i| p.draft.get(i).zip(p.draft_base.get(i))).is_some_and(|(text, base)| text.trim() != base.trim())
        })
    };
    let mut rows = Vec::new();
    for (row, field) in fields.iter().enumerate() {
        let key = field.key.as_str();
        if typed(key) {
            continue;
        }
        let section = studi::section(key);
        let Some(frame) = held[section].get(key) else { continue };
        // A load size the study left empty differs too; any other absent number is not the study's.
        let kept = saved[section].get(key).cloned().or_else(|| key.starts_with("load_").then_some(Value::Null));
        // The wheel sizes are choices, without a unit of their own.
        let unit = field.unit().unwrap_or(Unit::Mm);
        let text = |value: &Value| value.as_f64().map(|v| crate::forms::format(ctx.lang, ctx.units, unit, v));
        if let Some(kept) = kept.filter(|kept| text(kept) != text(frame)) {
            rows.push((row, unit, frame.clone(), kept));
        }
    }
    // After a refused save, a number that takes part in the refusal is the example.
    let refused = ctx.sel.get(studi::REFUSED).map(String::as_str).unwrap_or_default();
    let partner = if refused.contains("deck must extend") {
        "deck_front_from_axle_mm"
    } else if refused.contains("deck underside") {
        "deck_thickness_mm"
    } else {
        ""
    };
    rows.sort_by_key(|(row, ..)| {
        let key = fields[*row].key.as_str();
        !(key == partner || refused.contains(key) || refused.contains("A deck ahead") && key == "deck_front_from_axle_mm")
    });
    rows
}

/// One example of what differs, how many more, and the button to the other side.
#[inline(never)]
pub(in crate::forms) fn numbers_line(ctx: &Ctx, study: Study, fields: &[Field]) -> Option<Field> {
    let differences = differences(ctx, study, fields);
    let (row, unit, frame, saved) = differences.first()?;
    if !ctx.lang.has("diagram.studies.frameLine") {
        return None;
    }
    let (line, button) = if study.shows_saved(ctx.app, &study.source(ctx)) {
        ("diagram.studies.studyLine", "diagram.studies.useFrame")
    } else {
        ("diagram.studies.frameLine", "diagram.studies.useStudy")
    };
    let text = |value: &Value| {
        value
            .as_f64()
            .map_or("—".to_owned(), |v| crate::forms::with_unit(ctx.lang, ctx.units, *unit, crate::forms::format(ctx.lang, ctx.units, *unit, v)))
    };
    let more = match differences.len() - 1 {
        0 => String::new(),
        1 => ctx.t("diagram.studies.oneMore"),
        n => ctx.lang.f("diagram.studies.more", &[("n", &n.to_string())]),
    };
    let field = crate::forms::clean(&fields[*row].label);
    let line = ctx.lang.f(line, &[("field", &field), ("frame", &text(frame)), ("study", &text(saved)), ("more", &more)]);
    Some(Field::new(studi::NUMBERS, ctx.t(button), Kind::Button, line).behaviour(Behaviour::Instant))
}

/// The other side's text for each row that differs.
#[inline(never)]
pub(in crate::forms) fn other_numbers(ctx: &Ctx, study: Study, fields: &[Field]) -> Vec<(usize, String)> {
    let saved_shown = study.shows_saved(ctx.app, &study.source(ctx));
    differences(ctx, study, fields)
        .into_iter()
        .map(|(row, unit, frame, saved)| {
            let value = if saved_shown { frame } else { saved }.as_f64();
            // The exact number: more decimals than usual when the shown ones would round it.
            let exact = |v: f64| {
                let shown = crate::forms::format(ctx.lang, ctx.units, unit, v);
                let raw = if unit == Unit::Mm { ctx.units.show(v) } else { v };
                let reads = |text: &String| crate::forms::parse(ctx.units, unit, text) == Some(v);
                if reads(&shown) {
                    return shown;
                }
                (1..=12).map(|d| ctx.lang.number(raw, d)).find(reads).unwrap_or_else(|| ctx.lang.number(raw, 12))
            };
            let text = match fields[row].kind {
                Kind::Choice(_) => value.map(|v| v.to_string()),
                _ => value.map(exact),
            };
            (row, text.unwrap_or_default())
        })
        .collect()
}

pub(super) fn matches(id: &str) -> bool {
    id.starts_with("study_")
}

pub(super) fn svg(lang: Lang, id: &str) -> String {
    lang.f(
        &format!("diagram.{id}.svg"),
        &[("title", super::text(lang, id, "title")), ("overhang", super::text(lang, "study_longtail_deck", "overhang"))],
    )
}

#[inline(never)]
pub(in crate::forms) fn tabs(ui: &mut egui::Ui, lang: Lang, active: &str, fields: &[crate::forms::Field]) -> Option<(&'static str, usize)> {
    let mut selected = None;
    ui.horizontal_wrapped(|ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| n.set_role(egui::Role::TabList));
        for (index, field) in fields.iter().enumerate() {
            if let crate::forms::Kind::PanelDiagram(view) = field.kind {
                let active = view == active;
                let tab = ui.selectable_label(active, super::text(lang, view, "tab"));
                ui.ctx().accesskit_node_builder(tab.id, |n| {
                    n.set_role(egui::Role::Tab);
                    n.set_selected(active);
                });
                if tab.clicked() && !active {
                    selected = Some((view, index));
                }
            }
        }
    });
    selected
}

#[inline(never)]
pub(in crate::forms) fn error(lang: Lang, form: &crate::forms::Form, error: &str) -> String {
    let message = lang.t("diagram.studies.invalid");
    let named = if error.contains("A deck ahead") {
        "deck_front_from_axle_mm"
    } else if error.contains("deck must extend") {
        "deck_length_mm"
    } else if error.contains("deck underside") {
        "deck_top_from_axle_mm"
    } else if error.contains("Handlebar angle") {
        "handlebar_deg"
    } else {
        ""
    };
    if let Some(field) = form.fields.iter().filter(|f| f.letter.is_some()).find(|f| f.key == named || error.contains(&f.key)) {
        format!("{} · {message}", field.label)
    } else {
        message.to_owned()
    }
}

#[inline(never)]
pub(in crate::forms) fn readings(ctx: &Ctx, study: Study, result: &Value) -> Vec<Vec<String>> {
    let mm = |v: &Value, digits: usize| {
        v.as_f64().map_or("—".to_owned(), |v| format!("{} {}", ctx.lang.number(ctx.units.show(v), digits), ctx.units.suffix()))
    };
    let angle = |v: &Value, digits: usize| v.as_f64().map_or("—".to_owned(), |v| format!("{}°", ctx.lang.number(v, digits)));
    let metric = |key: &str, value: String| vec![ctx.t(key), value];
    match study {
        Study::LongJohn => vec![
            metric("bakfiets.forkAngle", angle(&result["pose"]["fork_deg"], 1)),
            metric("bakfiets.rod", mm(&result["tie_rod_length_mm"], 1)),
            metric("bakfiets.wheelbase", mm(&result["neutral"]["wheelbase_ground_mm"], 1)),
            metric("study.state", ctx.t(&format!("special.bakfiets.{}", result["state"].as_str().unwrap_or_default()))),
        ],
        Study::Longtail => {
            let ground = &result["ground"];
            let deck = &result["deck"]["ground"];
            let checks = &result["checks"];
            let state = ctx.t(&format!("longtail.state.{}", checks["state"].as_str().unwrap_or_default()));
            let clearance = if checks["tire_deck_clearance_mm"].is_number() {
                format!("{} · {state}", mm(&checks["tire_deck_clearance_mm"], 1))
            } else {
                state
            };
            vec![
                metric("longtail.metric.wheelbase", mm(&ground["wheelbase_mm"], 1)),
                metric("longtail.metric.length", mm(&ground["overall_length_envelope_mm"], 1)),
                metric("longtail.metric.deckTop", mm(&deck["top_at_axle_mm"], 1)),
                metric("longtail.metric.overhang", mm(&deck["rear_overhang_mm"], 1)),
                metric("longtail.metric.bb", mm(&ground["bb_height_mm"], 1)),
                metric("longtail.metric.trail", mm(&ground["trail_mm"], 1)),
                metric("longtail.metric.pitch", angle(&ground["pitch_deg"], 2)),
                metric("longtail.metric.clearance", clearance),
            ]
        }
        Study::Tandem => {
            let circuit = |v: &Value| match v["state"].as_str() {
                Some("solved") => mm(&v["ideal_loop_length_mm"], 2),
                Some("misaligned") => ctx.app.lang().f(
                    "special.tandem.misaligned",
                    &[("value", &ctx.lang.number(v["chainline_offset_mm"].as_f64().unwrap_or_default().abs(), 2))],
                ),
                _ => ctx.t("special.tandem.overlap"),
            };
            vec![
                metric("tandem.wheelbase", mm(&result["ground"]["wheelbase_mm"], 2)),
                metric("tandem.timing", circuit(&result["timing"])),
                metric("tandem.drive", circuit(&result["final_drive"])),
                metric("tandem.ratio", result["timing"]["speed_ratio"].as_f64().map_or("—".to_owned(), |v| ctx.lang.number(v, 2))),
            ]
        }
        Study::Power => Vec::new(),
    }
}

#[inline(never)]
pub(in crate::forms) fn focused_row(ui: &Ui, fields: &[crate::forms::Field], opened: u64) -> Option<usize> {
    let active = ui.memory(|m| m.focused());
    fields
        .iter()
        .position(|field| {
            let id = if matches!(field.kind, crate::forms::Kind::Choice(_)) {
                ui.data(|data| data.get_temp::<Id>(Id::NULL.with(("diagram-choice", opened, &field.key)))).unwrap_or(Id::NULL)
            } else {
                Id::NULL.with(("form-field", &field.key))
            };
            active == Some(id) && ui.ctx().read_response(id).is_some_and(|response| response.interact_rect.is_positive())
        })
        .or_else(|| ui.data(|data| data.get_temp::<usize>(Id::NULL.with(("study-visible-row", opened)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bikecraft_ui_kit::theme::{self, Accent, Tokens};
    use egui::Color32;

    #[test]
    fn study_art_has_contrasting_guides_and_separate_targets() {
        let dark = Tokens::new(true, Accent::Blue);
        let luminance = |color: Color32| {
            let channel = |c: u8| {
                let c = f64::from(c) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        };
        for ink in [dark.drawing.dimension, dark.accent] {
            assert!((luminance(ink) + 0.05) / (luminance(dark.drawing.bg) + 0.05) >= 4.5);
        }
        for (id, count) in [
            ("study_long_john_side", 7),
            ("study_long_john_deck", 8),
            ("study_longtail_deck", 8),
            ("study_longtail_wheels", 11),
            ("study_tandem_fit", 8),
            ("study_tandem_chains", 9),
        ] {
            let marks = super::super::text(Lang::En, id, "marks");
            let keys: Vec<_> = marks.split(';').map(|entry| entry.split_once(' ').unwrap().0).collect();
            assert_eq!(keys.len(), count);
            for lang in Lang::ALL {
                assert!(lang.has(&format!("diagram.{id}.tab")));
                let art = svg(lang, id);
                let themed = crate::preview::themed_svg(&art, &dark, false, false).unwrap();
                assert!(themed.contains(&format!("stroke=\"{}\"", theme::hex(dark.drawing.dimension))));
                let tree = usvg::roxmltree::Document::parse(&themed).unwrap();
                let guides: Vec<_> = tree.descendants().filter_map(|node| node.attribute("data-d")).collect();
                assert_eq!(guides, keys);
                assert!(!art.contains("{title}"));
            }
            let xy: Vec<_> = keys.iter().map(|key| super::super::mark(marks, key).unwrap()).collect();
            for (i, a) in xy.iter().enumerate() {
                for b in &xy[i + 1..] {
                    let dx = (a[0] - b[0]).abs() * 232.0;
                    let dy = (a[1] - b[1]).abs() * (232.0 * 232.0 / 360.0);
                    assert!(dx >= 24.0 || dy >= 24.0, "{id}: overlapping targets {a:?}, {b:?}");
                }
            }
        }
    }
}
