//! Read-only boss access study, with explicit tool direction and stale-result guards.
use std::collections::BTreeMap;

use eframe::egui;
use serde_json::{json, Value};

use super::controls::{self, Field};
use super::{accessories, available};
use crate::area::Cx;
use crate::i18n::I18n;
use crate::project::Project;

const FIELDS: &[Field] = &[
    Field::new("tool_radius_mm", "bossAccess.radius", 5.0, 1.0, 30.0),
    Field::new("approach_length_mm", "bossAccess.length", 100.0, 5.0, 300.0),
];

pub struct Study {
    pub open: bool,
    selected: String,
    settings: Value,
    tool_enabled: bool,
    tool_details: bool,
    focus_direction: bool,
    direction: [f64; 3],
    selected_bosses: BTreeMap<String, usize>,
    report: Option<Value>,
    snapshot: Option<Value>,
    result_mount: String,
    status: Option<&'static str>,
    error: Option<&'static str>,
}

impl Default for Study {
    fn default() -> Self {
        Self {
            open: false,
            selected: String::new(),
            settings: json!({"tool_radius_mm":5.0, "approach_length_mm":100.0, "include_frame_tubes":false, "include_seat_tube":false, "include_rear_rack":false}),
            tool_enabled: false,
            tool_details: false,
            focus_direction: false,
            direction: [0.0; 3],
            selected_bosses: BTreeMap::new(),
            report: None,
            snapshot: None,
            result_mount: String::new(),
            status: None,
            error: None,
        }
    }
}

impl Study {
    fn clear(&mut self, stale: bool) {
        self.report = None;
        self.snapshot = None;
        self.status = stale.then_some("bossAccess.stale");
        self.error = None;
    }

    pub fn sync(&mut self, document: &Value) {
        if self.snapshot.as_ref().is_some_and(|snapshot| snapshot != document) {
            self.clear(true);
        }
        let mounts = accessories::mounts(document);
        if !mounts.iter().any(|row| row["id"] == self.selected) {
            self.selected = mounts.first().and_then(|row| row["id"].as_str()).unwrap_or("").to_string();
        }
        let count =
            mounts.iter().find(|row| row["id"] == self.selected).and_then(|row| row["count"].as_u64()).unwrap_or(0)
                as usize;
        let boss = self.selected_bosses.entry(self.selected.clone()).or_insert(1);
        if *boss > count {
            *boss = 1;
        }
        if !available(document) {
            self.open = false;
            self.clear(false);
        }
    }

    pub fn configuration(&self) -> Value {
        let mut configuration = self.settings.clone();
        if self.tool_enabled {
            configuration["tool_approach"] = json!({"mount_id": self.selected,
                "boss_index": self.selected_bosses.get(&self.selected).copied().unwrap_or(1), "outward_direction": self.direction});
        }
        configuration
    }

    pub fn run(&mut self, project: &Project) -> Result<(), String> {
        self.sync(project.document());
        if !available(project.document()) || self.selected.is_empty() {
            return Ok(());
        }
        self.clear(false);
        if self.tool_enabled
            && (self.direction.iter().any(|value| !value.is_finite())
                || (self.direction.iter().map(|value| value * value).sum::<f64>().sqrt() - 1.0).abs() > 1e-6)
        {
            self.tool_details = true;
            self.focus_direction = true;
            self.error = Some("bossAccess.toolUnit");
            return Ok(());
        }
        let configuration = self.configuration();
        match project
            .query("project.boss_access", json!({"document": project.document(), "configuration": configuration}))
        {
            Ok(report) => {
                self.snapshot = Some(project.document().clone());
                self.result_mount = self.selected.clone();
                self.report = Some(report);
                self.status = Some("bossAccess.done");
                Ok(())
            }
            Err(error) => {
                self.error = Some(if error.to_lowercase().contains("tool approach") {
                    self.tool_details = true;
                    self.focus_direction = true;
                    "bossAccess.toolOutward"
                } else {
                    "bossAccess.failed"
                });
                Err(error)
            }
        }
    }

    pub fn window(&mut self, cx: &mut Cx) {
        self.sync(cx.project.document());
        if !self.open {
            return;
        }
        let previous = (self.configuration(), self.selected.clone());
        let mut calculate = false;
        let focus_direction = std::mem::take(&mut self.focus_direction);
        let escape = cx.egui.input(|input| input.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-boss-access")).show(cx.egui, |ui| {
            ui.set_width(600.0);
            ui.heading(cx.t("bossAccess.title"));
            ui.label(cx.t("bossAccess.help"));
            let mounts = accessories::mounts(cx.project.document());
            if mounts.is_empty() {
                ui.label(cx.t("bossAccess.unavailable"));
            }
            egui::ScrollArea::vertical().max_height((cx.egui.content_rect().height() - 180.0).max(220.0)).show(
                ui,
                |ui| {
                    ui.add_enabled_ui(!mounts.is_empty(), |ui| {
                        egui::Grid::new("boss-access-settings").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
                            ui.label(cx.t("bossAccess.mount"));
                            egui::ComboBox::from_id_salt("boss-access-mount").selected_text(&self.selected).show_ui(
                                ui,
                                |ui| {
                                    for mount in &mounts {
                                        if let Some(id) = mount["id"].as_str() {
                                            ui.selectable_value(&mut self.selected, id.to_string(), id);
                                        }
                                    }
                                },
                            );
                            ui.end_row();
                            for field in FIELDS {
                                field.show(ui, &mut self.settings, cx.tr, None);
                            }
                        });
                        for (key, label) in [
                            ("include_frame_tubes", "bossAccess.frame"),
                            ("include_seat_tube", "bossAccess.seat"),
                            ("include_rear_rack", "bossAccess.rack"),
                        ] {
                            let mut value = self.settings[key].as_bool().unwrap_or(false);
                            ui.checkbox(&mut value, cx.t(label));
                            self.settings[key] = json!(value);
                        }
                        ui.label(cx.t("bossAccess.rackHelp"));
                        let response = egui::CollapsingHeader::new(cx.t("bossAccess.tool"))
                            .open(Some(self.tool_details))
                            .show(ui, |ui| {
                                ui.checkbox(&mut self.tool_enabled, cx.t("bossAccess.toolEnable"));
                                ui.label(cx.t("bossAccess.toolHelp"));
                                if self.tool_enabled {
                                    let count = mounts
                                        .iter()
                                        .find(|row| row["id"] == self.selected)
                                        .and_then(|row| row["count"].as_u64())
                                        .unwrap_or(0) as usize;
                                    let boss = self.selected_bosses.entry(self.selected.clone()).or_insert(1);
                                    if *boss > count {
                                        *boss = 1;
                                    }
                                    egui::Grid::new("boss-access-tool").num_columns(2).show(ui, |ui| {
                                        ui.label(cx.t("bossAccess.toolBoss"));
                                        egui::ComboBox::from_id_salt("boss-access-boss")
                                            .selected_text(boss.to_string())
                                            .show_ui(ui, |ui| {
                                                for index in 1..=count {
                                                    ui.selectable_value(boss, index, index.to_string());
                                                }
                                            });
                                        ui.end_row();
                                        for (index, (axis, value)) in
                                            ["X", "Y", "Z"].into_iter().zip(&mut self.direction).enumerate()
                                        {
                                            let label = ui.label(axis);
                                            let response = ui
                                                .add(
                                                    egui::DragValue::new(value)
                                                        .speed(0.01)
                                                        .max_decimals(12)
                                                        .custom_parser(|text| {
                                                            text.trim().replace(',', ".").parse::<f64>().ok()
                                                        }),
                                                )
                                                .labelled_by(label.id);
                                            if focus_direction && index == 0 {
                                                response.request_focus();
                                            }
                                            ui.end_row();
                                        }
                                    });
                                }
                            });
                        if response.header_response.clicked() {
                            self.tool_details = !self.tool_details;
                        }
                        calculate = ui.button(cx.t("bossAccess.run")).clicked();
                    });
                    if let Some(key) = self.error {
                        ui.colored_label(ui.visuals().error_fg_color, cx.t(key));
                    }
                    if let Some(report) = &self.report {
                        for row in report_rows(report, &self.result_mount, cx.tr) {
                            ui.label(row);
                        }
                    }
                    if let Some(key) = self.status {
                        let count =
                            self.report.as_ref().map_or(0, |report| selected_rows(report, &self.result_mount).len());
                        ui.label(cx.tr.f(key, &[("count", &count.to_string())]));
                    }
                },
            );
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
            }
        });
        if previous != (self.configuration(), self.selected.clone()) {
            self.clear(self.report.is_some());
            cx.egui.request_repaint();
        }
        if calculate {
            if let Err(error) = self.run(cx.project) {
                cx.fail(error);
            }
        }
        if response.is_top_modal && !response.any_popup_open && escape {
            self.open = false;
        }
    }

    /// Called only by the area's explicit real-window screenshot hook.
    pub fn screenshot(&mut self, project: &Project, details: bool) {
        self.sync(project.document());
        self.tool_details = details;
        self.settings["include_frame_tubes"] = json!(true);
        self.settings["include_seat_tube"] = json!(true);
        self.settings["include_rear_rack"] = json!(true);
        if details {
            if let Some(boss) = project.preview()["accessories"]["mounts"]
                .as_array()
                .and_then(|mounts| mounts.iter().find(|mount| mount["id"] == self.selected))
                .and_then(|mount| mount["bosses"].as_array())
                .and_then(|bosses| bosses.first())
            {
                self.tool_enabled = true;
                self.direction = std::array::from_fn(|index| boss["axis"][index].as_f64().unwrap_or_default());
            }
        }
        let _ = self.run(project);
    }
}

fn selected_rows<'a>(report: &'a Value, selected: &str) -> Vec<&'a Value> {
    report["rows"].as_array().into_iter().flatten().filter(|row| row["mount_id"] == selected).collect()
}

fn xyz(direction: &Value, tr: &I18n) -> String {
    ["X", "Y", "Z"]
        .into_iter()
        .enumerate()
        .map(|(index, axis)| {
            format!("{axis} {}", controls::format_number(direction[index].as_f64().unwrap_or_default(), tr))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn report_rows(report: &Value, selected: &str, tr: &I18n) -> Vec<String> {
    let mut output = Vec::new();
    for row in selected_rows(report, selected) {
        output.push(tr.f(
            "bossAccess.direction",
            &[("index", &row["boss_index"].to_string()), ("xyz", &xyz(&row["insertion_direction"], tr))],
        ));
        if row["tool_approach"].is_object() {
            output.push(tr.f(
                "bossAccess.toolDirection",
                &[
                    ("xyz", &xyz(&row["tool_approach"]["outward_direction"], tr)),
                    (
                        "angle",
                        &controls::format_number(
                            row["tool_approach"]["angle_from_boss_axis_deg"].as_f64().unwrap_or_default(),
                            tr,
                        ),
                    ),
                ],
            ));
        }
        let mut pairs = Vec::new();
        for key in ["bottle_pairs", "frame_tube_pairs", "rear_rack_pairs"] {
            for pair in row[key].as_array().into_iter().flatten() {
                let target = if let Some(id) = pair["part_id"].as_str() {
                    tr.t(&format!("bossAccess.rackPart.{id}"))
                } else if let Some(id) = pair["tube_id"].as_str() {
                    tr.t(&format!("attachment.tube.{id}"))
                } else {
                    tr.f("bossAccess.bottle", &[("id", pair["bottle_id"].as_str().unwrap_or(""))])
                };
                let bounds = match (pair["lower_mm"].as_f64(), pair["upper_mm"].as_f64()) {
                    (Some(lower), Some(upper)) if lower.is_finite() && upper.is_finite() => tr.f(
                        "bossAccess.bounds",
                        &[
                            ("lower", &controls::format_number(lower, tr)),
                            ("upper", &controls::format_number(upper, tr)),
                        ],
                    ),
                    _ => String::new(),
                };
                pairs.push(tr.f(
                    "bossAccess.pair",
                    &[
                        ("target", &target),
                        ("state", &tr.t(&format!("bossAccess.{}", pair["status"].as_str().unwrap_or("indeterminate")))),
                        ("bounds", &bounds),
                    ],
                ));
            }
        }
        if row["rear_rack_status"] == "not_evaluated" {
            pairs.push(tr.t("bossAccess.rackMissing"));
        }
        if pairs.is_empty() {
            pairs.push(tr.t("bossAccess.noPairs"));
        }
        output.extend(pairs);
    }
    output
}

#[cfg(test)]
#[path = "boss_access_tests.rs"]
mod tests;
