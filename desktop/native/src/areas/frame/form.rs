//! Area-local native controls for Studio's bounded JSON form fields.
use super::construction as c;
use crate::i18n::I18n;
use eframe::egui;
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub struct Field(pub &'static str, pub &'static str, pub f64, pub f64, pub bool);

pub fn fields(ui: &mut egui::Ui, tr: &I18n, value: &mut Value, fields: &[Field]) {
    for Field(key, label, min, _, optional) in fields {
        if !value.is_object() {
            *value = json!({});
        }
        if *optional {
            let mut present = !value[key].is_null();
            if ui.checkbox(&mut present, tr.t(label)).changed() {
                value[*key] = if present { json!(min.max(1.0)) } else { Value::Null };
            }
            if !present {
                continue;
            }
        }
        if let Some(mut number) = value[key].as_f64() {
            c::number(ui, tr, label, &mut number);
            value[*key] = json!(number);
        } else {
            ui.horizontal(|ui| {
                let label = ui.label(tr.t(label));
                let mut text = value[key].as_str().unwrap_or_default().to_string();
                if ui.add(egui::TextEdit::singleline(&mut text).desired_width(100.0)).labelled_by(label.id).changed() {
                    value[*key] =
                        text.parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| json!(text), |n| json!(n));
                }
            });
        }
    }
}
pub fn validate(value: &Value, fields: &[Field]) -> Result<(), &'static str> {
    for Field(key, _, min, max, optional) in fields {
        if *optional && value[key].is_null() {
            continue;
        }
        if !value[key].as_f64().is_some_and(|number| c::bounded(number, *min, *max)) {
            return Err("geometry.invalid");
        }
    }
    Ok(())
}
pub fn choice(
    ui: &mut egui::Ui,
    tr: &I18n,
    value: &mut Value,
    key: &str,
    label: &str,
    options: &[(&str, &str)],
) -> bool {
    ui.label(tr.t(label));
    let before = value[key].as_str().unwrap_or(options[0].0).to_string();
    let mut selected = before.clone();
    egui::ComboBox::from_id_salt(key)
        .selected_text(tr.t(options.iter().find(|(id, _)| *id == selected).map_or("", |(_, key)| key)))
        .show_ui(ui, |ui| {
            for (id, key) in options {
                ui.selectable_value(&mut selected, (*id).to_string(), tr.t(key));
            }
        });
    value[key] = json!(selected);
    selected != before
}
pub fn toggle(ui: &mut egui::Ui, tr: &I18n, value: &mut Value, key: &str, label: &str) {
    let mut on = value[key] == true;
    if ui.checkbox(&mut on, tr.t(label)).changed() {
        if on {
            value[key] = json!(true);
        } else if let Some(object) = value.as_object_mut() {
            object.remove(key);
        }
    }
}
