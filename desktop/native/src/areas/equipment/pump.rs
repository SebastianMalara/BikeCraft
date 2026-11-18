use eframe::egui;
use serde_json::{json, Value};

use super::controls::{self, Field};
use crate::i18n::I18n;

pub const FIELDS: &[Field] = &[
    Field::new("distance_mm", "pump.distance", 40.0, 0.0, 1000.0),
    Field::new("offset_mm", "pump.offset", 6.0, -20.0, 80.0),
    Field::new("extended_length_mm", "pump.length", 390.0, 100.0, 650.0),
    Field::new("compression_mm", "pump.compression", 10.0, 0.0, 80.0),
    Field::new("travel_mm", "pump.travel", 30.0, 0.0, 80.0),
    Field::new("barrel_diameter_mm", "pump.diameter", 26.0, 16.0, 48.0),
    Field::new("clock_deg", "pump.clock", -90.0, -180.0, 180.0),
    Field::new("tilt_deg", "pump.tilt", 0.0, -30.0, 30.0),
    Field::new("head_roll_deg", "pump.headRoll", 0.0, -180.0, 180.0),
];

pub fn omitted(document: &Value, tube: &str) -> bool {
    let geometry = document.get("frame").unwrap_or(document).get("geometry");
    let key = match tube {
        "top_tube" => "omit_top_tube",
        "down_tube" => "omit_down_tube",
        _ => return false,
    };
    geometry.is_some_and(|geometry| geometry["topology"][key].as_bool().unwrap_or(false))
}

pub fn draft(saved: &Value, document: &Value) -> Value {
    let mut draft = controls::draft(saved, FIELDS);
    let default_tube = if omitted(document, "top_tube") { "seat_tube" } else { "top_tube" };
    draft["tube"] = json!(saved["tube"].as_str().unwrap_or(default_tube));
    draft["reference"] = json!(saved["reference"].as_str().unwrap_or("start"));
    draft["head_at_anchor"] = json!(saved["head_at_anchor"].as_bool().unwrap_or(true));
    draft
}

pub fn form(
    ui: &mut egui::Ui,
    draft: &mut Value,
    document: &Value,
    details: &mut bool,
    focus: Option<&str>,
    tr: &I18n,
) {
    ui.label(tr.t("pump.help"));
    egui::Grid::new("pump-choices").num_columns(2).show(ui, |ui| {
        ui.label(tr.t("attachment.tube"));
        let mut tube = draft["tube"].as_str().unwrap_or("top_tube").to_string();
        let labels =
            [("top_tube", "pump.topTube"), ("down_tube", "pump.downTube"), ("seat_tube", "attachment.tube.seat_tube")];
        let label = labels.iter().find(|(id, _)| *id == tube).unwrap().1;
        egui::ComboBox::from_id_salt("pump-tube").selected_text(tr.t(label)).show_ui(ui, |ui| {
            for (id, key) in labels {
                ui.add_enabled_ui(!omitted(document, id), |ui| {
                    ui.selectable_value(&mut tube, id.into(), tr.t(key));
                });
            }
        });
        draft["tube"] = json!(tube);
        ui.end_row();
        controls::choice(
            ui,
            draft,
            "reference",
            "attachment.reference",
            &[("start", "attachment.start"), ("end", "attachment.end")],
            tr,
        );
    });
    controls::fields(ui, "pump-basic", draft, &FIELDS[..4], tr, focus);
    let datum = tr.t(&format!("pump.datum.{}", draft["tube"].as_str().unwrap_or("top_tube")));
    ui.label(tr.f("pump.datum", &[("datum", &datum), ("orientation", &tr.t("pump.orientation"))]));
    let response = egui::CollapsingHeader::new(tr.t("pump.details")).open(Some(*details)).show(ui, |ui| {
        controls::fields(ui, "pump-details", draft, &FIELDS[4..], tr, focus);
        let mut head = draft["head_at_anchor"].as_bool().unwrap_or(true);
        ui.checkbox(&mut head, tr.t("pump.headAtAnchor"));
        draft["head_at_anchor"] = json!(head);
    });
    if response.header_response.clicked() {
        *details = !*details;
    }
}

pub fn summary(report: &Value, tr: &I18n) -> Vec<String> {
    if !report.is_object() {
        return Vec::new();
    }
    let length = controls::format_number(report["installed_length_mm"].as_f64().unwrap_or_default(), tr);
    let mut rows = vec![tr.f("pump.installedLength", &[("mm", &length)])];
    for stage in ["installed", "extended", "travel"] {
        rows.push(controls::row(
            tr,
            &tr.t(&format!("pump.stage.{stage}")),
            &controls::clearance(tr, &report["clearance"][stage], "pump.overlap"),
        ));
    }
    rows
}

pub fn error_key(error: &str) -> Option<(&'static str, &'static str)> {
    if error.contains("Pump compression must fit") {
        Some(("pump.strokeError", "compression_mm"))
    } else if error.contains("Pump anchor lies beyond") {
        Some(("pump.anchorError", "distance_mm"))
    } else {
        None
    }
}
