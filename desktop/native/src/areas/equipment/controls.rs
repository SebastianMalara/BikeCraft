//! Shared form controls. Limits, defaults and labels are copied from Studio's forms.

use eframe::egui;
use serde_json::{json, Value};

use crate::i18n::I18n;

pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    /// Display multiplier (rack stay position is a percentage).
    pub scale: f64,
}

impl Field {
    pub const fn new(name: &'static str, label: &'static str, default: f64, min: f64, max: f64) -> Self {
        Self { name, label, default, min, max, scale: 1.0 }
    }

    pub fn show(&self, ui: &mut egui::Ui, draft: &mut Value, tr: &I18n, focus: Option<&str>) {
        self.show_enabled(ui, draft, tr, focus, true);
    }

    pub fn show_enabled(&self, ui: &mut egui::Ui, draft: &mut Value, tr: &I18n, focus: Option<&str>, enabled: bool) {
        let mut value = draft[self.name].as_f64().unwrap_or(self.default) * self.scale;
        let label = ui.add_enabled(enabled, egui::Label::new(tr.t(self.label)));
        let response = ui
            .add_enabled(
                enabled,
                egui::DragValue::new(&mut value)
                    .speed(0.1)
                    .max_decimals(12)
                    .custom_parser(|text| text.trim().replace(',', ".").parse::<f64>().ok())
                    .range(self.min * self.scale..=self.max * self.scale)
                    .clamp_existing_to_range(false),
            )
            .labelled_by(label.id);
        if focus == Some(self.name) {
            response.request_focus();
        }
        if response.changed() {
            draft[self.name] = json!(value / self.scale);
        }
        ui.end_row();
    }
}

pub fn draft(saved: &Value, fields: &[Field]) -> Value {
    let mut draft = json!({});
    for field in fields {
        draft[field.name] = json!(saved[field.name].as_f64().unwrap_or(field.default));
    }
    draft
}

pub fn fields(ui: &mut egui::Ui, id: &str, draft: &mut Value, schema: &[Field], tr: &I18n, focus: Option<&str>) {
    egui::Grid::new(id).num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
        for field in schema {
            field.show(ui, draft, tr, focus);
        }
    });
}

pub fn choice(ui: &mut egui::Ui, draft: &mut Value, name: &str, label: &str, options: &[(&str, &str)], tr: &I18n) {
    let mut value = draft[name].as_str().unwrap_or_default().to_string();
    ui.label(tr.t(label));
    let selected = options.iter().find(|(id, _)| *id == value).map_or(value.clone(), |(_, key)| tr.t(key));
    egui::ComboBox::from_id_salt(name).selected_text(selected).show_ui(ui, |ui| {
        for (id, key) in options {
            ui.selectable_value(&mut value, (*id).into(), tr.t(key));
        }
    });
    draft[name] = json!(value);
    ui.end_row();
}

/// Studio's clearance summaries round down, so a lower bound is never overstated.
pub fn clearance(tr: &I18n, result: &Value, overlap_key: &str) -> String {
    let status = result["status"].as_str().unwrap_or("indeterminate");
    let key = if status == "overlap" { overlap_key.to_string() } else { format!("attachment.clearance.{status}") };
    let mm = format_number((result["lower_mm"].as_f64().unwrap_or_default() * 100.0).floor() / 100.0, tr);
    tr.f(&key, &[("mm", &mm)])
}

pub fn row(tr: &I18n, label: &str, result: &str) -> String {
    tr.f("attachment.row", &[("label", label), ("result", result)])
}

/// Like Studio's Intl.NumberFormat (at most two fractional digits).
pub fn format_number(value: f64, tr: &I18n) -> String {
    format_digits(value, 2, tr)
}

pub fn format_digits(value: f64, digits: usize, tr: &I18n) -> String {
    let text = format!("{value:.digits$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text };
    if tr.language() == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}

/// Explicit native-window evidence may start at a lower part of a long form.
/// Normal UI runs retain egui's own scroll position.
pub fn proof_scroll(area: egui::ScrollArea) -> egui::ScrollArea {
    if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
        if let Some(offset) =
            std::env::var("BIKECRAFT_NATIVE_EQUIPMENT_SCROLL").ok().and_then(|s| s.parse::<f32>().ok())
        {
            return area.vertical_scroll_offset(offset);
        }
    }
    area
}

#[cfg(test)]
pub fn check_fields(schema: &[Field]) {
    for field in schema {
        assert!(I18n::has(field.label), "{}", field.label);
        assert!((field.min..=field.max).contains(&field.default), "{}", field.name);
    }
}
