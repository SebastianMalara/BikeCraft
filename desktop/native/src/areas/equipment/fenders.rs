use eframe::egui;
use serde_json::{json, Value};

use super::controls::{self, Field};
use crate::i18n::I18n;

pub const FIELDS: &[Field] = &[
    Field::new("gap_mm", "fender.gap", 10.0, -12.0, 75.0),
    Field::new("inner_width_mm", "fender.width", 60.0, 20.0, 180.0),
    Field::new("start_deg", "fender.start", 35.0, -180.0, 180.0),
    Field::new("sweep_deg", "fender.sweep", 150.0, 20.0, 270.0),
    Field::new("lip_depth_mm", "fender.edgeDepth", 12.0, 0.0, 45.0),
    Field::new("thickness_mm", "fender.thickness", 1.5, 0.5, 5.0),
];
pub const STAY_FIELDS: &[Field] = &[
    Field::new("angle_deg", "fender.contact", 140.0, -180.0, 180.0),
    Field::new("diameter_mm", "fender.rod", 4.0, 2.0, 8.0),
    Field::new("eyelet_x_mm", "fender.eyeletX", 0.0, -40.0, 40.0),
    Field::new("eyelet_z_mm", "fender.eyeletZ", 0.0, -40.0, 40.0),
    Field::new("eyelet_outboard_mm", "fender.eyeletY", 5.0, 0.0, 30.0),
];

pub struct Draft {
    pub shell: Value,
    pub stay: Value,
    pub with_stays: bool,
    pub radius: String,
}

impl Draft {
    pub fn invalid_radius(&self) -> bool {
        !self.radius.trim().is_empty()
            && self
                .radius
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .is_none_or(|value| !(50.0..=800.0).contains(&value))
    }

    pub fn new(saved: &Value) -> Self {
        Self {
            shell: controls::draft(saved, FIELDS),
            stay: controls::draft(&saved["stay"], STAY_FIELDS),
            with_stays: saved["stay"].is_object(),
            radius: saved["fixed_inner_radius_mm"].as_f64().map_or_else(String::new, |n| n.to_string()),
        }
    }

    pub fn changes(&self) -> Value {
        let mut shell = self.shell.clone();
        let fixed = !self.radius.trim().is_empty();
        // A fixed-radius fender may have a resolved gap outside the editable range.
        // Studio omits that derived value when saving, retaining the driving radius.
        if fixed && !(-12.0..=75.0).contains(&shell["gap_mm"].as_f64().unwrap_or(f64::NAN)) {
            shell.as_object_mut().unwrap().remove("gap_mm");
        }
        shell["fixed_inner_radius_mm"] = if fixed {
            self.radius
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map_or_else(|| json!(self.radius), |n| json!(n))
        } else {
            Value::Null
        };
        shell["stay"] = if self.with_stays { self.stay.clone() } else { Value::Null };
        shell
    }

    pub fn form(&mut self, ui: &mut egui::Ui, details: &mut bool, focus: Option<&str>, tr: &I18n) {
        ui.label(tr.t("fender.help"));
        egui::Grid::new("fender-basic").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
            FIELDS[0].show_enabled(ui, &mut self.shell, tr, focus, self.radius.trim().is_empty());
            for field in &FIELDS[1..4] {
                field.show(ui, &mut self.shell, tr, focus);
            }
        });
        if !self.radius.trim().is_empty() {
            ui.label(tr.t("fender.fixedNote"));
        }
        let response = egui::CollapsingHeader::new(tr.t("fender.details")).open(Some(*details)).show(ui, |ui| {
            egui::Grid::new("fender-profile").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
                FIELDS[4].show(ui, &mut self.shell, tr, focus);
                let label = ui.label(tr.t("fender.radius"));
                let response =
                    ui.add(egui::TextEdit::singleline(&mut self.radius).desired_width(100.0)).labelled_by(label.id);
                if focus == Some("fixed_inner_radius_mm") {
                    response.request_focus();
                }
                ui.end_row();
                FIELDS[5].show(ui, &mut self.shell, tr, focus);
            });
            ui.checkbox(&mut self.with_stays, tr.t("fender.withStays"));
            if self.with_stays {
                ui.strong(tr.t("fender.eyelets"));
                controls::fields(ui, "fender-stays", &mut self.stay, STAY_FIELDS, tr, focus);
            }
        });
        if response.header_response.clicked() {
            *details = !*details;
        }
    }
}

pub fn summary(report: &Value, tr: &I18n) -> Vec<String> {
    let Some(sides) = report["sides"].as_object().filter(|sides| !sides.is_empty()) else { return Vec::new() };
    let mut rows = Vec::new();
    for (side, report) in sides {
        let clearance = &report["shell_clearance"];
        let status = clearance["status"].as_str().unwrap_or("separated");
        let mm = controls::format_number(clearance["minimum_mm"].as_f64().unwrap_or_default(), tr);
        rows.push(controls::row(
            tr,
            &tr.t(&format!("fender.{side}")),
            &tr.f(&format!("fender.state.{status}"), &[("mm", &mm)]),
        ));
    }
    rows.push(tr.t("fender.scope"));
    rows
}

pub fn error_key(error: &str) -> Option<(&'static str, &'static str)> {
    error.contains("within its angular span").then_some(("fender.arcError", "angle_deg"))
}
