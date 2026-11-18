//! Pinned UCI profiles and optional measured overrides; never edits the project.
use super::{ordinary_tools, study_ui as s};
use crate::area::{Area, Bar, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;
const FEB: &str = "uci-road-mass-2026-02";
const OCT: &str = "uci-road-mass-2026-10-19";
const FEB_SOURCE:&str="https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5aae17c36c642105a2806a1e3011f93f/1-GEN-20260201-E.pdf";
const OCT_SOURCE:&str="https://assets.ctfassets.net/761l7gh5x5an/MiBPXV3F9Y4jGKqffTUNr/5d3842a851946a9d416273b67bd50ae5/1-GEN-20261019-E.pdf#page=75";
#[derive(Default)]
pub(super) struct Uci {
    open: bool,
    profile: String,
    fields: Vec<Value>,
    values: BTreeMap<String, String>,
    report: Option<Value>,
    document: Value,
    error: Option<String>,
    changed: bool,
    capture: bool,
    invalid: Option<String>,
}
impl Uci {
    fn open(&mut self, cx: &Cx) {
        self.open = true;
        self.profile = FEB.into();
        self.fields.clear();
        self.values.clear();
        self.error = None;
        self.solve(cx);
    }
    fn solve(&mut self, cx: &Cx) {
        self.report = None;
        self.error = None;
        self.invalid = None;
        let mut values = serde_json::Map::new();
        for (id, text) in &self.values {
            if !active(id, &self.profile) || text.trim().is_empty() {
                continue;
            }
            let Ok(v) = text.trim().parse::<f64>() else {
                self.invalid = Some(id.clone());
                break;
            };
            if !v.is_finite() {
                self.invalid = Some(id.clone());
                break;
            }
            values.insert(id.clone(), json!(v));
        }
        if let Some(id) = &self.invalid {
            self.error = Some(s::text(cx, "uci.invalid", &[("label", cx.t(&format!("uci.field.{id}")))]));
            return;
        }
        match cx.project.query(
            "project.uci",
            json!({"document":cx.project.document(),"profile":self.profile,"measurements":values}),
        ) {
            Ok(r) => {
                for row in r["checks"].as_array().into_iter().flatten() {
                    if !self.fields.iter().any(|old| old["id"] == row["id"]) {
                        self.fields.push(row.clone());
                    }
                }
                self.report = Some(r);
                self.document = cx.project.document().clone();
                self.changed = false;
            }
            Err(e) => {
                if let Some(id) = e.strip_prefix("Misura UCI non valida: ").and_then(|v| v.strip_suffix('.')) {
                    self.invalid = Some(id.into());
                    self.error = Some(s::text(cx, "uci.invalid", &[("label", cx.t(&format!("uci.field.{id}")))]));
                } else {
                    self.error = Some(e);
                }
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.report.is_some() && self.document != *cx.project.document() {
            self.report = None;
            self.changed = false;
        }
        ui.label(cx.t("uci.intro"));
        ui.label(cx.t("uci.profile"));
        let mut profile_changed = false;
        for (id, key) in [(FEB, "uci.february"), (OCT, "uci.october")] {
            profile_changed |= ui.radio_value(&mut self.profile, id.into(), cx.t(key)).changed();
        }
        if profile_changed {
            self.solve(cx);
        }
        ui.hyperlink_to(cx.t("uci.rules"), if self.profile == OCT { OCT_SOURCE } else { FEB_SOURCE });
        if self.profile == OCT {
            ui.weak(cx.t("uci.spokesHelp"));
        }
        if self.changed {
            ui.label(cx.t("uci.changed"));
        }
        if let Some(r) = &self.report {
            ui.label(s::text(
                cx,
                "uci.totals",
                &[
                    ("within", super::controls::number(&r["counts"]["within_limits"], cx.tr)),
                    ("outside", super::controls::number(&r["counts"]["outside_limits"], cx.tr)),
                    ("missing", super::controls::number(&r["counts"]["needs_measurement"], cx.tr)),
                ],
            ));
            for row in r["checks"].as_array().into_iter().flatten().filter(|row| row["basis"] != "missing") {
                render_row(ui, cx, row);
            }
            if r["checks"].as_array().is_some_and(|rows| rows.iter().any(|row| row["basis"] == "missing")) {
                ui.collapsing(cx.t("uci.needsInput"), |ui| {
                    for row in r["checks"].as_array().into_iter().flatten().filter(|row| row["basis"] == "missing") {
                        render_row(ui, cx, row);
                    }
                });
            }
        }
        let invalid = self.invalid.clone();
        let mut changed = false;
        egui::CollapsingHeader::new(cx.t("uci.inputs")).open(invalid.as_ref().map(|_| true)).show(ui, |ui| {
            ui.weak(cx.t("uci.inputsHelp"));
            for group in ["frame", "wheels", "fit"] {
                egui::CollapsingHeader::new(cx.t(&format!("uci.group.{group}")))
                    .open(
                        invalid
                            .as_ref()
                            .filter(|id| self.fields.iter().any(|r| r["id"] == id.as_str() && r["group"] == group))
                            .map(|_| true),
                    )
                    .show(ui, |ui| {
                        for row in self.fields.iter().filter(|r| r["group"] == group) {
                            let id = row["id"].as_str().unwrap();
                            if !active(id, &self.profile) {
                                continue;
                            }
                            let suffix = unit(row["unit"].as_str().unwrap_or("mm"));
                            let label = format!(
                                "{}{}",
                                cx.t(&format!("uci.field.{id}")),
                                if suffix.is_empty() { String::new() } else { format!(" ({})", suffix.trim()) }
                            );
                            let response = s::input(ui, &label, self.values.entry(id.into()).or_default());
                            if invalid.as_deref() == Some(id) {
                                response.request_focus();
                            }
                            changed |= response.changed();
                        }
                    });
            }
        });
        if changed {
            self.report = None;
            self.error = None;
            self.invalid = None;
            self.changed = true;
        }
        s::error(ui, &self.error);
        ui.horizontal(|ui| {
            if ui.button(cx.t("uci.recalculate")).clicked() {
                self.solve(cx);
            }
            if ui.add_enabled(self.report.is_some(), egui::Button::new(cx.t("uci.download"))).clicked() {
                cx.report(s::save_json(self.report.as_ref().unwrap(), "bikecraft-uci.json"), None);
            }
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
            }
        });
    }
}
fn active(id: &str, profile: &str) -> bool {
    profile == OCT
        || !["front_spoke_count", "rear_spoke_count", "front_spoke_section_max", "rear_spoke_section_max"].contains(&id)
}
fn unit(id: &str) -> &str {
    match id {
        "count" => "",
        "deg" => "°",
        _ => " mm",
    }
}
fn render_row(ui: &mut egui::Ui, cx: &Cx, row: &Value) {
    let id = row["id"].as_str().unwrap_or("");
    let status = row["status"].as_str().unwrap_or("");
    let suffix = unit(row["unit"].as_str().unwrap_or("mm"));
    ui.group(|ui| {
        ui.strong(cx.t(&format!("uci.field.{id}")));
        let value = if row["value"].is_null() {
            String::new()
        } else {
            format!(" · {}", s::unit(&row["value"], cx.tr, suffix))
        };
        ui.label(format!("{}{value}", cx.t(&format!("uci.state.{status}"))));
        let amount = |key| s::unit(&row[key], cx.tr, suffix);
        let limit = if row["min"].is_null() {
            format!("≤ {}", amount("max"))
        } else if row["max"].is_null() {
            format!("≥ {}", amount("min"))
        } else {
            format!("{} – {}", amount("min"), amount("max"))
        };
        ui.small(format!(
            "{} · {limit} · Art. {}",
            cx.t(&format!("uci.basis.{}", row["basis"].as_str().unwrap_or(""))),
            row["article"].as_str().unwrap_or("")
        ));
    });
}
impl Area for Uci {
    fn id(&self) -> &'static str {
        "uci"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Geometry]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("uci.title"))).clicked() {
            self.open(cx);
        }
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Drawing {
            self.panel(Panel::Geometry, ui, cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if matches!(r,Request::Open(id)if id=="uci") {
            if ordinary_tools(cx.project.document()) {
                self.open(cx);
            } else {
                cx.fail(cx.t("special.catalog.active"));
            }
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t("uci.title"))
            .id(egui::Id::new("components.uci"))
            .open(&mut open)
            .default_size([760., 650.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(700.).show(ui, |ui| self.content(ui, cx));
            });
        self.open &= open;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if std::env::var("BIKECRAFT_COMPONENTS_STUDY").as_deref() == Ok("uci") {
                self.open(cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn both_pinned_profiles_measurements_invalid_inputs_and_report_lifetime() {
        let mut h = Harness::new();
        let before = h.project.document().clone();
        let mut uci = Uci::default();
        h.with(|cx| uci.open(cx));
        assert!(uci.report.is_some());
        assert!(!uci.fields.iter().any(|r| r["id"] == "front_spoke_count"));
        uci.profile = OCT.into();
        h.with(|cx| uci.solve(cx));
        assert!(uci.fields.iter().any(|r| r["id"] == "front_spoke_count"));
        uci.values.insert("front_spoke_count".into(), "11".into());
        uci.values.insert("front_spoke_section_max".into(), "10.5".into());
        h.with(|cx| uci.solve(cx));
        let report = uci.report.as_ref().unwrap();
        let checks = report["checks"].as_array().unwrap();
        assert_eq!(checks.iter().find(|r| r["id"] == "front_spoke_count").unwrap()["status"], "outside_limits");
        assert_eq!(checks.iter().find(|r| r["id"] == "front_spoke_section_max").unwrap()["value"], 10.5);
        h.evidence("uci-october", report);
        uci.profile = FEB.into();
        h.with(|cx| uci.solve(cx));
        assert!(uci.report.as_ref().unwrap()["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["id"] != "front_spoke_count"));
        uci.profile = OCT.into();
        uci.values.insert("front_spoke_count".into(), "NaN".into());
        h.with(|cx| uci.solve(cx));
        assert!(uci.report.is_none());
        assert_eq!(uci.invalid.as_deref(), Some("front_spoke_count"));
        assert!(uci.error.as_ref().unwrap().contains(&h.tr.t("uci.field.front_spoke_count")));
        assert_eq!(before, *h.project.document());
        uci.values.clear();
        h.with(|cx| uci.solve(cx));
        h.project.edit("assembly.front_end", json!({}), None).unwrap();
        h.frame(Vec::new(), |ui, cx| uci.content(ui, cx));
        assert!(uci.report.is_none());
    }
    #[test]
    fn profile_radio_is_a_real_native_control_and_never_adds_history() {
        let mut h = Harness::new();
        let mut uci = Uci::default();
        h.with(|cx| uci.open(cx));
        let revision = h.project.revision();
        let label = h.tr.t("uci.october");
        h.click(&label, |ui, cx| uci.content(ui, cx));
        assert_eq!(uci.profile, OCT);
        assert!(uci.report.is_some());
        assert_eq!(h.project.revision(), revision);
        assert!(!h.project.can_undo());
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let out = h.frame(Vec::new(), |ui, cx| uci.content(ui, cx));
            let strings = Harness::texts(&out);
            assert!(strings.iter().any(|(t, _)| t == &h.tr.t("uci.spokesHelp")));
        }
    }
}
