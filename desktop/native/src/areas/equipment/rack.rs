use eframe::egui;
use serde_json::{json, Value};

use super::controls::{self, Field};
use crate::i18n::I18n;

pub const FIELDS: &[Field] = &[
    Field::new("deck_height_mm", "rack.height", 380.0, 90.0, 650.0),
    Field::new("deck_offset_mm", "rack.offset", -55.0, -300.0, 200.0),
    Field::new("deck_length_mm", "rack.length", 300.0, 120.0, 500.0),
    Field::new("deck_width_mm", "rack.width", 125.0, 70.0, 250.0),
    Field::new("lower_radius_mm", "rack.lowerRadius", 16.0, 0.0, 70.0),
    Field::new("lower_angle_deg", "rack.lowerAngle", 135.0, -180.0, 180.0),
    Field::new("lower_outboard_mm", "rack.lowerOffset", 4.0, 0.0, 35.0),
    Field { scale: 100.0, ..Field::new("upper_fraction", "rack.upperPosition", 0.32, 0.05, 0.95) },
    Field::new("upper_outboard_mm", "rack.upperOffset", 5.0, 0.0, 35.0),
    Field::new("rod_diameter_mm", "rack.rod", 10.0, 5.0, 18.0),
    Field::new("deck_thickness_mm", "rack.deckThickness", 6.0, 2.0, 25.0),
    Field::new("deck_pitch_deg", "rack.tilt", 0.0, -30.0, 30.0),
];

pub fn draft(saved: &Value) -> Value {
    let mut draft = controls::draft(saved, FIELDS);
    draft["lower_reference"] = json!(saved["lower_reference"].as_str().unwrap_or("dropout"));
    draft
}

pub fn form(ui: &mut egui::Ui, draft: &mut Value, details: &mut bool, focus: Option<&str>, tr: &I18n) {
    ui.label(tr.t("rack.help"));
    controls::fields(ui, "rack-basic", draft, &FIELDS[..4], tr, focus);
    let response = egui::CollapsingHeader::new(tr.t("rack.details")).open(Some(*details)).show(ui, |ui| {
        egui::Grid::new("rack-reference").num_columns(2).show(ui, |ui| {
            controls::choice(
                ui,
                draft,
                "lower_reference",
                "rack.lowerReference",
                &[("dropout", "rack.dropout"), ("axle", "rack.axle")],
                tr,
            );
        });
        controls::fields(ui, "rack-details", draft, &FIELDS[4..], tr, focus);
        ui.label(tr.t("rack.referenceHelp"));
    });
    if response.header_response.clicked() {
        *details = !*details;
    }
}

pub fn summary(report: &Value, tr: &I18n) -> Vec<String> {
    if !report.is_object() {
        return Vec::new();
    }
    let mut rows = vec![match report["lower_plate_site"]["status"].as_str() {
        Some(status) => tr.t(&format!("rack.mount.{status}")),
        None => tr.t("rack.axleNominal"),
    }];
    if let Some(clearances) = report["clearance"].as_object() {
        for (target, result) in clearances {
            rows.push(controls::row(
                tr,
                &tr.t(&format!("rack.target.{target}")),
                &controls::clearance(tr, result, "attachment.clearance.overlap"),
            ));
        }
    }
    rows
}

pub fn error_key(error: &str) -> Option<(&'static str, &'static str)> {
    if error.contains("nonzero length") {
        Some(("rack.zeroLength", "deck_height_mm"))
    } else if error.contains("Rack cargo requires") {
        Some(("rack.needsUnload", "deck_height_mm"))
    } else {
        None
    }
}
