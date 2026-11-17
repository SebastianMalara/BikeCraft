//! Small native-only UI helpers for area 2 studies.
use crate::{area::Cx, i18n::I18n};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn input(ui: &mut egui::Ui, label: &str, value: &mut String) -> egui::Response {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(100.)).labelled_by(label.id)
    })
    .inner
}
pub(super) fn readings(values: &BTreeMap<String, String>) -> Value {
    let mut out = serde_json::Map::new();
    for (key, text) in values {
        if let Ok(v) = text.trim().parse::<f64>() {
            if v.is_finite() {
                out.insert(key.clone(), json!(v));
            }
        }
    }
    Value::Object(out)
}
pub(super) fn save_json(value: &Value, name: &str) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name(name).save_file() {
        let mut bytes = bytes;
        bytes.push(b'\n');
        std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(super) fn text(cx: &Cx, key: &str, values: &[(&str, String)]) -> String {
    cx.tr.f(key, &values.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>())
}
pub(super) fn unit(value: &Value, tr: &I18n, suffix: &str) -> String {
    if value.is_number() {
        format!("{}{}", super::controls::number(value, tr), suffix)
    } else {
        "—".into()
    }
}
pub(super) fn error(ui: &mut egui::Ui, error: &Option<String>) {
    if let Some(e) = error {
        ui.colored_label(egui::Color32::from_rgb(180, 45, 40), e);
    }
}
/// Monotone-chain hull in drawing coordinates; both studies use conservative envelopes.
pub(super) fn hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let half = |iter: Vec<[f64; 2]>| {
        let mut out: Vec<[f64; 2]> = Vec::new();
        for p in iter {
            while out.len() > 1 {
                let a = out[out.len() - 2];
                let b = out[out.len() - 1];
                if (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0. {
                    break;
                }
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut result = half(points.clone());
    points.reverse();
    result.extend(half(points));
    result
}
