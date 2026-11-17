//! Studio's ground and plan-chainline readouts. Quantities come from the core.
use crate::area::{Cx, Request};
use crate::i18n::I18n;
use eframe::egui;
use serde_json::Value;

pub const GROUND: [(&str, &str, &str); 5] = [
    ("metrics.trail", "trail_mm", "mm"),
    ("metrics.standover", "standover_mm", "mm"),
    ("metrics.headAngle", "effective_head_angle_deg", "°"),
    ("metrics.groundFront", "front_center_ground_mm", "mm"),
    ("metrics.groundRear", "rear_center_ground_mm", "mm"),
];

pub fn decimal(value: f64, digits: usize, tr: &I18n) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    // Intl.NumberFormat uses half-expand, unlike Rust's ties-to-even formatter.
    let factor = 10_f64.powi(digits as i32);
    let rounded = (value * factor).round() / factor;
    let text = format!("{rounded:.digits$}");
    if tr.language() == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}

pub fn ground(ui: &mut egui::Ui, cx: &mut Cx) {
    egui::Grid::new("ground-metrics").show(ui, |ui| {
        for (label, key, unit) in GROUND {
            ui.label(cx.t(label));
            let value = cx.project.preview()["metrics"][key].as_f64();
            ui.label(value.filter(|v| v.is_finite()).map_or_else(
                || "—".into(),
                |v| format!("{}{}{unit}", decimal(v, 1, cx.tr), if unit == "°" { "" } else { " " }),
            ));
            ui.end_row();
        }
    });
    ui.label(cx.t("metrics.groundHelp"));
    ui.label(cx.t("metrics.groundDefinitions"));
    ui.add_enabled_ui(super::availability::ordinary(cx.project.document()), |ui| {
        ui.horizontal(|ui| {
            if ui.button(cx.t("metrics.uci")).clicked() {
                cx.request(Request::Open("uci".into()));
            }
            if ui.button(cx.t("metrics.lean")).clicked() {
                cx.request(Request::Open("lean".into()));
            }
        });
    });
}

pub fn chainlines(metrics: &Value, mean: bool) -> Option<[f64; 3]> {
    let [front, rear] = if mean {
        ["front_chainline_mean_mm", "rear_chainline_mean_mm"]
    } else {
        ["front_chainline_selected_mm", "rear_chainline_selected_mm"]
    }
    .map(|key| metrics[key].as_f64());
    let (front, rear) = (front?, rear?);
    if !front.is_finite() || !rear.is_finite() {
        return None;
    }
    let offset = front - rear;
    Some([front, rear, if offset.abs() < 0.05 { 0. } else { offset }])
}

pub fn chainline(ui: &mut egui::Ui, mean: &mut bool, show: &mut bool, cx: &mut Cx) {
    ui.label(cx.t("planChainline.reference"));
    egui::ComboBox::from_id_salt("plan-chainline-mode")
        .selected_text(cx.t(if *mean { "planChainline.mean" } else { "planChainline.active" }))
        .show_ui(ui, |ui| {
            ui.selectable_value(mean, false, cx.t("planChainline.active"));
            ui.selectable_value(mean, true, cx.t("planChainline.mean"));
        });
    ui.checkbox(show, cx.t("planChainline.show"));
    let values = chainlines(&cx.project.preview()["drivetrain"]["metrics"], *mean);
    egui::Grid::new("plan-chainline-values").show(ui, |ui| {
        let labels = if *mean {
            ["planChainline.meanFront", "planChainline.meanRear", "planChainline.offset"]
        } else {
            ["planChainline.activeFront", "planChainline.activeRear", "planChainline.offset"]
        };
        for (index, label) in labels.into_iter().enumerate() {
            ui.label(cx.t(label));
            ui.label(values.map_or_else(
                || "—".into(),
                |v| {
                    let value = format!(
                        "{}{}",
                        if index == 2 && v[index] > 0. { "+" } else { "" },
                        decimal(v[index], 1, cx.tr)
                    );
                    cx.tr.f("planChainline.dimension", &[("value", &value)])
                },
            ));
            ui.end_row();
        }
    });
    ui.label(cx.t(if *mean { "planChainline.meanHelp" } else { "planChainline.activeHelp" }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn active_and_mean_chainlines_use_the_studio_fields_and_zero_threshold() {
        let metrics = json!({"front_chainline_selected_mm":45.,"rear_chainline_selected_mm":44.96,
            "front_chainline_mean_mm":47.,"rear_chainline_mean_mm":48.});
        assert_eq!(chainlines(&metrics, false), Some([45., 44.96, 0.]));
        assert_eq!(chainlines(&metrics, true), Some([47., 48., -1.]));
        assert_eq!(chainlines(&Value::Null, true), None);
    }
    #[test]
    fn ground_readouts_are_solved_and_all_texts_exist_in_six_languages() {
        let project = crate::project::road();
        for (label, key, _) in GROUND {
            assert!(project.preview()["metrics"][key].as_f64().is_some(), "{key}");
            assert!(I18n::has(label));
        }
        assert_eq!(decimal(45., 1, &I18n::new("it")), "45,0");
        assert_eq!(decimal(45., 1, &I18n::new("en")), "45.0");
        assert_eq!(decimal(45.05, 1, &I18n::new("it")), "45,1");
        assert_eq!(decimal(-2.25, 1, &I18n::new("en")), "-2.3");
        assert_eq!(decimal(f64::NAN, 1, &I18n::new("en")), "—");
    }
}
