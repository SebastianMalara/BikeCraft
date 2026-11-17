//! Temporary steering sweep of explicitly selected free route waypoints.
use super::{
    available, cables,
    controls::{self, Field},
};
use crate::{
    area::{Cx, Pending},
    core::Engine,
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const FIELDS: &[Field] = &[
    Field::new("from_deg", "cableStudy.from", -70.0, -70.0, 70.0),
    Field::new("to_deg", "cableStudy.to", 70.0, -70.0, 70.0),
    Field::new("step_deg", "cableStudy.step", 10.0, 1.0, 35.0),
];

pub fn has_points(document: &Value) -> bool {
    cables::rows(document, "routes")
        .iter()
        .any(|route| route["waypoints"].as_array().into_iter().flatten().any(Value::is_array))
}

pub struct Study {
    open: bool,
    pub settings: Value,
    pub moving: BTreeMap<String, BTreeSet<usize>>,
    pub bottles: bool,
    snapshot: Value,
    submitted: Option<(Value, Value)>,
    pending: Pending<Result<Value, String>>,
    pub report: Option<Value>,
    status: Option<&'static str>,
    error: Option<&'static str>,
    clearance: bool,
    generation: u64,
    submitted_generation: u64,
    focus: Option<&'static str>,
}
impl Default for Study {
    fn default() -> Self {
        Self {
            open: false,
            settings: controls::draft(&Value::Null, FIELDS),
            moving: BTreeMap::new(),
            bottles: false,
            snapshot: Value::Null,
            submitted: None,
            pending: Pending::default(),
            report: None,
            status: None,
            error: None,
            clearance: false,
            generation: 0,
            submitted_generation: 0,
            focus: None,
        }
    }
}
impl Study {
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn open(&mut self, document: &Value) {
        if available(document) && has_points(document) {
            self.generation += 1;
            self.open = true;
            self.snapshot = document.clone();
            self.moving.clear();
            self.report = None;
            self.status = None;
            self.error = None;
            self.clearance = false;
        }
    }
    pub fn sync(&mut self, document: &Value) {
        if !available(document) {
            self.open = false;
            self.report = None;
            return;
        }
        if self.open && &self.snapshot != document {
            self.generation += 1;
            self.snapshot = document.clone();
            self.moving.clear();
            self.report = None;
            self.error = None;
            self.status = Some("cableStudy.projectChanged");
        }
    }
    pub fn configuration(&self) -> Result<Value, &'static str> {
        if self.settings["from_deg"].as_f64() >= self.settings["to_deg"].as_f64() {
            return Err("cableStudy.badRange");
        }
        let moving: BTreeMap<_, _> = self.moving.iter().filter(|(_, indices)| !indices.is_empty()).collect();
        if moving.is_empty() {
            return Err("cableStudy.selectPoint");
        }
        let mut configuration = self.settings.clone();
        configuration["moving_waypoints"] = json!(moving);
        if self.bottles {
            configuration["include_frame_bottles"] = json!(true);
        }
        Ok(configuration)
    }
    pub fn start(&mut self, cx: &mut Cx) {
        let configuration = match self.configuration() {
            Ok(value) => value,
            Err(key) => {
                self.error = Some(key);
                self.focus = Some(if key == "cableStudy.badRange" { "from_deg" } else { "point" });
                return;
            }
        };
        let document = cx.project.document().clone();
        self.snapshot = document.clone();
        self.submitted = Some((document.clone(), configuration.clone()));
        self.submitted_generation = self.generation;
        self.report = None;
        self.error = None;
        self.status = Some("cableStudy.running");
        self.pending.start(cx.egui, move || {
            Engine::new()?.run("project.cable_steering", json!({"document":document,"configuration":configuration}))
        });
    }
    pub fn poll(&mut self, cx: &mut Cx) {
        self.sync(cx.project.document());
        if let Some(result) = self.pending.take() {
            let current = self.configuration().ok();
            if self.submitted_generation != self.generation
                || !self.open
                || !self.submitted.as_ref().is_some_and(|(document, configuration)| {
                    document == cx.project.document() && Some(configuration) == current.as_ref()
                })
            {
                return;
            }
            match result {
                Ok(report) => {
                    self.report = Some(report);
                    self.status = Some("cableStudy.done");
                }
                Err(error) => {
                    self.status = None;
                    self.error = Some(if error.contains("Bottle clearance study exceeds") {
                        "cableStudy.bottleBudget"
                    } else {
                        "cableStudy.failed"
                    });
                    cx.fail(error);
                }
            }
        }
    }
    pub fn screenshot(&mut self, cx: &mut Cx) {
        for route in cables::rows(cx.project.document(), "routes") {
            for (index, point) in route["waypoints"].as_array().into_iter().flatten().enumerate() {
                if point.is_array() {
                    self.moving.entry(route["id"].as_str().unwrap_or("").into()).or_default().insert(index + 1);
                    break;
                }
            }
        }
        self.bottles = true;
        self.clearance = true;
        if let Ok(configuration) = self.configuration() {
            match cx.project.query(
                "project.cable_steering",
                json!({"document":cx.project.document(),"configuration":configuration}),
            ) {
                Ok(report) => {
                    self.report = Some(report);
                    self.status = Some("cableStudy.done");
                }
                Err(error) => cx.fail(error),
            }
        }
    }
    pub fn window(&mut self, cx: &mut Cx) {
        self.sync(cx.project.document());
        if !self.open {
            return;
        }
        let previous = (self.settings.clone(), self.moving.clone(), self.bottles);
        let mut focus = self.focus.take();
        let mut run = false;
        let escape = cx.egui.input(|input| input.key_pressed(egui::Key::Escape));
        let response = egui::Modal::new(egui::Id::new("equipment-cable-steering")).show(cx.egui, |ui| {
            ui.set_width(660.0);
            ui.heading(cx.t("cableStudy.title"));
            ui.label(cx.t("cableStudy.help"));
            egui::ScrollArea::vertical().max_height((cx.egui.content_rect().height() - 160.0).max(200.0)).show(
                ui,
                |ui| {
                    controls::fields(ui, "cable-sweep", &mut self.settings, FIELDS, cx.tr, focus);
                    for route in cables::rows(cx.project.document(), "routes") {
                        let id = route["id"].as_str().unwrap_or("");
                        ui.strong(format!(
                            "{} · {id}",
                            cx.t(&format!("cables.purpose.{}", route["purpose"].as_str().unwrap_or("other")))
                        ));
                        for (index, point) in route["waypoints"].as_array().into_iter().flatten().enumerate() {
                            if point.is_array() {
                                let selected = self.moving.entry(id.into()).or_default();
                                let mut value = selected.contains(&(index + 1));
                                let xyz = point
                                    .as_array()
                                    .unwrap()
                                    .iter()
                                    .map(|n| controls::format_digits(n.as_f64().unwrap_or_default(), 1, cx.tr))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                let response = ui.checkbox(
                                    &mut value,
                                    cx.tr.f("cableStudy.point", &[("index", &(index + 1).to_string()), ("xyz", &xyz)]),
                                );
                                if focus == Some("point") {
                                    response.request_focus();
                                    focus = None;
                                }
                                if value {
                                    selected.insert(index + 1);
                                } else {
                                    selected.remove(&(index + 1));
                                }
                            } else {
                                ui.label(cx.tr.f(
                                    "cableStudy.fixed",
                                    &[
                                        ("index", &(index + 1).to_string()),
                                        ("guide", point["guide"].as_str().unwrap_or("")),
                                        ("channel", &point["channel"].to_string()),
                                    ],
                                ));
                            }
                        }
                    }
                    let response = egui::CollapsingHeader::new(cx.t("cableStudy.clearance"))
                        .open(Some(self.clearance))
                        .show(ui, |ui| {
                            ui.checkbox(&mut self.bottles, cx.t("cableStudy.bottles"));
                            ui.label(cx.t("cableStudy.bottlesHelp"));
                        });
                    if response.header_response.clicked() {
                        self.clearance = !self.clearance;
                    }
                    run = ui.add_enabled(!self.pending.busy(), egui::Button::new(cx.t("cableStudy.run"))).clicked();
                    if let Some(key) = self.error {
                        ui.colored_label(ui.visuals().error_fg_color, cx.t(key));
                    }
                    if let Some(key) = self.status {
                        ui.label(cx.t(key));
                    }
                    ui.label(cx.t("cableStudy.scope"));
                    if let Some(report) = &self.report {
                        for line in report_lines(report, cx.tr) {
                            ui.label(line);
                        }
                    }
                },
            );
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
                self.report = None;
            }
        });
        if previous != (self.settings.clone(), self.moving.clone(), self.bottles) {
            self.generation += 1;
            self.report = None;
            self.error = None;
            self.status = Some("cableStudy.changed");
            cx.egui.request_repaint();
        }
        if run {
            self.start(cx);
        }
        if response.is_top_modal && !response.any_popup_open && escape {
            self.open = false;
            self.report = None;
        }
    }
}

fn coordinate(value: &Value, tr: &I18n, round: Option<bool>) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|number| {
            let value = number.as_f64().unwrap_or_default();
            controls::format_digits(
                match round {
                    Some(false) => (value * 10.0).floor() / 10.0,
                    Some(true) => (value * 10.0).ceil() / 10.0,
                    None => value,
                },
                1,
                tr,
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
pub fn report_lines(report: &Value, tr: &I18n) -> Vec<String> {
    let mut lines = vec![tr.f(
        "cableStudy.actualStep",
        &[("step", &controls::format_number(report["step_deg"].as_f64().unwrap_or_default(), tr))],
    )];
    for route in report["routes"].as_array().into_iter().flatten() {
        lines.push(tr.f(
            "cableStudy.summary",
            &[
                ("id", route["id"].as_str().unwrap_or("")),
                ("feasible", &route["feasible_pose_count"].to_string()),
                ("failed", &route["failed_pose_count"].to_string()),
            ],
        ));
        let poses = route["poses"].as_array().cloned().unwrap_or_default();
        let pairs: Vec<_> = poses
            .iter()
            .flat_map(|pose| pose["bottle_clearances"].as_object().into_iter().flat_map(|rows| rows.values()))
            .collect();
        if !pairs.is_empty() {
            lines.push(tr.f(
                "cableStudy.bottleSummary",
                &[
                    ("overlaps", &pairs.iter().filter(|row| row["status"] == "overlap").count().to_string()),
                    ("unknown", &pairs.iter().filter(|row| row["status"] == "indeterminate").count().to_string()),
                ],
            ));
        } else if poses.iter().any(|pose| pose["bottle_clearances"].is_object()) {
            lines.push(tr.t("cableStudy.noBottles"));
        }
        if route["sampled_envelope_mm"].is_object() {
            let bounds = &route["sampled_envelope_mm"];
            lines.push(tr.f(
                "cableStudy.bounds",
                &[("min", &coordinate(&bounds["min"], tr, None)), ("max", &coordinate(&bounds["max"], tr, None))],
            ));
        } else {
            lines.push(tr.t("cableStudy.noBounds"));
        }
        if route["continuous_outer_envelope_mm"].is_object() {
            let bounds = &route["continuous_outer_envelope_mm"];
            lines.push(tr.f(
                "cableStudy.outerBounds",
                &[
                    ("min", &coordinate(&bounds["min"], tr, Some(false))),
                    ("max", &coordinate(&bounds["max"], tr, Some(true))),
                ],
            ));
        }
        for pose in poses {
            let status = pose["status"].as_str().unwrap_or("unresolved");
            let status = if ["feasible", "sharp_waypoint", "insufficient_length", "unresolved"].contains(&status) {
                tr.t(&format!("cableStudy.status.{status}"))
            } else {
                status.to_string()
            };
            let mut line = tr.f(
                "cableStudy.pose",
                &[
                    ("angle", &controls::format_number(pose["angle_deg"].as_f64().unwrap_or_default(), tr)),
                    ("status", &status),
                ],
            );
            for (field, key) in [("length_mm", "cableStudy.length"), ("available_radius_mm", "cableStudy.radius")] {
                if let Some(value) = pose[field].as_f64().filter(|v| v.is_finite()) {
                    line.push_str(" · ");
                    line.push_str(&tr.f(key, &[("value", &controls::format_digits(value, 1, tr))]));
                }
            }
            lines.push(line);
            if let Some(rows) = pose["bottle_clearances"].as_object() {
                for (id, row) in rows {
                    lines.push(tr.f(
                        "cableStudy.bottleRow",
                        &[
                            ("id", id),
                            (
                                "status",
                                &tr.t(&format!(
                                    "cableStudy.bottle.{}",
                                    row["status"].as_str().unwrap_or("indeterminate")
                                )),
                            ),
                            ("lower", &controls::format_number(row["lower_mm"].as_f64().unwrap_or_default(), tr)),
                            ("upper", &controls::format_number(row["upper_mm"].as_f64().unwrap_or_default(), tr)),
                        ],
                    ));
                }
            }
        }
    }
    lines
}
