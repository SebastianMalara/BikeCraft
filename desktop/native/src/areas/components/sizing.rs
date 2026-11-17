//! Studio chain/belt sizing settings and complete core result presentation.
use super::{
    controls::{self, Edits},
    drive_parts, study_ui as s,
};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};
#[derive(Default)]
pub(super) struct Sizing {
    counts: String,
    extra: String,
    saved: Value,
}
pub(super) fn counts(text: &str) -> Result<Vec<u32>, ()> {
    let tokens: Vec<_> =
        text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()).collect();
    if tokens.len() > 30 {
        return Err(());
    }
    let mut values = Vec::new();
    for t in tokens {
        if !t.bytes().all(|c| c.is_ascii_digit()) {
            return Err(());
        }
        let n = t.parse().map_err(|_| ())?;
        if !(8..=1000).contains(&n) || values.contains(&n) {
            return Err(());
        }
        values.push(n);
    }
    Ok(values)
}
impl Sizing {
    pub fn panel(&mut self, ui: &mut egui::Ui, cx: &Cx, drive: &Value, result: &Value) -> Option<(Value, Edits)> {
        let current = if drive["sizing"].is_object() {
            drive["sizing"].clone()
        } else {
            json!({"mode":"derailleur","extra_pairs":null,"belt_pitch_mm":11,"belt_teeth":[]})
        };
        if self.saved != current {
            self.counts = current["belt_teeth"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            self.extra =
                if current["extra_pairs"].is_null() { String::new() } else { current["extra_pairs"].to_string() };
            self.saved = current.clone();
        }
        let mut edits = Edits::default();
        edits.select(
            ui,
            cx.tr,
            &current,
            "mode",
            "sizing.mode",
            &[("derailleur", "sizing.derailleur"), ("single_speed", "sizing.single"), ("belt", "sizing.belt")],
        );
        if current["mode"] == "belt" {
            edits.number(ui, cx.tr, &current, "belt_pitch_mm", "sizing.pitch");
            let r = s::input(ui, &cx.t("sizing.counts"), &mut self.counts).on_hover_text(cx.t("sizing.countsHint"));
            match counts(&self.counts) {
                Ok(values) => {
                    if r.changed() {
                        edits.changes.insert("belt_teeth".into(), json!(values));
                        edits.ended = true;
                    }
                }
                Err(()) => {
                    ui.colored_label(egui::Color32::RED, cx.t("sizing.invalidCounts"));
                }
            }
            if edits.changes.get("belt_pitch_mm").is_some_and(|v| v.as_f64().is_none_or(|v| v <= 5. || v >= 30.)) {
                edits.changes.remove("belt_pitch_mm");
                ui.colored_label(egui::Color32::RED, cx.t("sizing.invalidPitch"));
            }
        } else {
            let r = s::input(ui, &cx.t("sizing.extra"), &mut self.extra);
            if r.changed() {
                let value = if self.extra.trim().is_empty() {
                    Some(Value::Null)
                } else {
                    self.extra.parse::<i32>().ok().filter(|v| (-10..=10).contains(v)).map(|n| json!(n))
                };
                if let Some(v) = value {
                    edits.changes.insert("extra_pairs".into(), v);
                    edits.ended = true;
                }
            }
        }
        render(ui, cx, result);
        ui.weak(cx.t("sizing.help"));
        (!edits.changes.is_empty()).then(|| (drive_parts::merge(&current, &edits), edits))
    }
}
fn fit(cx: &Cx, row: &Value, travel: &Value) -> String {
    if !row["center_distance_mm"].is_number() {
        return cx.t("sizing.unresolved");
    }
    let key = if travel["kind"] == "fixed" {
        if row["within_travel"] == true {
            "sizing.matchesFixed"
        } else {
            "sizing.requiresDifferent"
        }
    } else if row["within_travel"] == true {
        "sizing.withinTravel"
    } else {
        "sizing.outsideTravel"
    };
    s::text(
        cx,
        "sizing.fit",
        &[("distance", controls::number(&row["center_distance_mm"], cx.tr)), ("range", cx.t(key))],
    )
}
fn render(ui: &mut egui::Ui, cx: &Cx, r: &Value) {
    if !r.is_object() {
        return;
    }
    let pair =
        s::text(cx, "sizing.pair", &[("front", r["front_teeth"].to_string()), ("rear", r["rear_teeth"].to_string())]);
    if r["status"] == "not_coplanar" || r["status"] == "overlapping_sprockets" {
        ui.label(s::text(
            cx,
            if r["status"] == "not_coplanar" { "sizing.notCoplanar" } else { "sizing.overlap" },
            &[("pair", pair)],
        ));
    } else if r["mode"] == "belt" {
        ui.label(s::text(
            cx,
            "sizing.nominal",
            &[
                ("pair", pair),
                ("value", controls::number(&r["nominal_teeth"], cx.tr)),
                (
                    "basis",
                    cx.t(if r["candidate_basis"] == "theoretical" { "sizing.theoretical" } else { "sizing.entered" }),
                ),
            ],
        ));
        for c in r["candidates"].as_array().into_iter().flatten() {
            ui.label(s::text(
                cx,
                "sizing.candidate",
                &[
                    ("count", c["teeth"].to_string()),
                    ("length", controls::number(&c["length_mm"], cx.tr)),
                    ("fit", fit(cx, c, &r["travel"])),
                ],
            ));
        }
    } else {
        ui.label(s::text(
            cx,
            "sizing.chain",
            &[
                ("pair", pair),
                ("count", r["links"].to_string()),
                ("minimum", r["minimum_links"].to_string()),
                ("warning", if r["status"] == "below_minimum" { cx.t("sizing.below") } else { String::new() }),
            ],
        ));
        if r["mode"] == "single_speed" {
            let c = &r["fixed_chain_fit"];
            ui.label(s::text(
                cx,
                if c.is_object() { "sizing.singleFit" } else { "sizing.align" },
                &[("fit", fit(cx, c, &r["travel"]))],
            ));
        }
    }
    ui.label(s::text(
        cx,
        if r["travel"]["kind"] == "slider" { "sizing.slider" } else { "sizing.fixed" },
        &[
            ("current", controls::number(&r["center_distance_mm"], cx.tr)),
            ("min", controls::number(&r["travel"]["min_mm"], cx.tr)),
            ("max", controls::number(&r["travel"]["max_mm"], cx.tr)),
            ("offset", controls::number(&r["chainline_offset_mm"], cx.tr)),
        ],
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_match_studios_tokenization_limits_and_distinct_integer_validation() {
        assert_eq!(counts(" 100, 108; 120\n130 "), Ok(vec![100, 108, 120, 130]));
        for text in ["8,8", "7", "1001", "9.0", "9e1", "-9", "NaN", "90, 10x"] {
            assert_eq!(counts(text), Err(()), "{text}");
        }
        assert_eq!(counts(""), Ok(vec![]));
        assert!(counts(&(8..39).map(|n| n.to_string()).collect::<Vec<_>>().join(",")).is_err());
    }
    #[test]
    fn all_three_modes_and_candidates_come_from_the_core_without_changing_gear_selection() {
        let mut p = crate::project::road();
        p.edit("assembly.drivetrain", json!({}), None).unwrap();
        for mode in ["derailleur", "single_speed", "belt"] {
            p.edit("assembly.drivetrain",json!({"changes":{"sizing":{"mode":mode,"extra_pairs":null,"belt_pitch_mm":11,"belt_teeth":[108,120]}}}),None).unwrap();
            let m = &p.preview()["drivetrain"]["metrics"];
            assert_eq!(m["sizing"]["mode"], mode);
            assert!(m["combinations"].as_array().unwrap().len() > 1);
            assert!(m["selected"]["ratio"].as_f64().unwrap() > 0.);
            let before = p.document().clone();
            assert!(p
                .edit("assembly.drivetrain", json!({"changes":{"sizing":{"mode":mode,"belt_pitch_mm":5}}}), None)
                .is_err());
            assert_eq!(p.document(), &before);
        }
    }
}
