//! Snapshot-based fixture setup, cut list and per-tube stock/miter reports.
use super::{
    construction as c,
    form::{self, Field},
    miter_model,
    study::{self, Query},
};
use crate::{
    area::{Area, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};

const FIELDS: [Field; 3] = [
    Field("tilt_deg", "shop.tilt", -45.0, 45.0, false),
    Field("head_lower_extension_mm", "shop.lower", -100.0, 100.0, false),
    Field("head_upper_extension_mm", "shop.upper", -100.0, 100.0, false),
];
fn defaults() -> Value {
    json!({"origin":"bb","tilt_deg":0.0,"head_lower_extension_mm":0.0,"head_upper_extension_mm":0.0})
}
fn setup(value: &Value) -> Result<Value, &'static str> {
    form::validate(value, &FIELDS).map_err(|_| "shop.invalidFixture")?;
    if !["bb", "rear_axle"].contains(&value["origin"].as_str().unwrap_or_default()) {
        return Err("shop.invalidFixture");
    }
    Ok(value.clone())
}
fn label(tr: &I18n, prefix: &str, id: &str) -> String {
    let key = format!("{prefix}.{id}");
    if I18n::has(&key) {
        tr.t(&key)
    } else {
        id.into()
    }
}
fn range(tr: &I18n, value: &Value) -> String {
    value.as_array().map_or("—".into(), |values| {
        format!("{} mm", values.iter().map(|value| study::number(tr, value)).collect::<Vec<_>>().join("–"))
    })
}
fn member_summary(row: &Value, tr: &I18n) -> Vec<(String, String)> {
    let stock = &row["stock"];
    let mut entries = vec![
        (tr.t("shop.label0"), label(tr, "shop.basisLabels", row["basis"].as_str().unwrap_or_default())),
        (tr.t("shop.label1"), stock["code"].as_str().unwrap_or("—").into()),
        (tr.t("shop.label2"), stock["source"].as_str().unwrap_or("—").into()),
        (
            tr.t("shop.label3"),
            stock["reversed"]
                .as_bool()
                .map_or("—".into(), |reversed| tr.t(if reversed { "shop.label4" } else { "shop.label5" })),
        ),
        (tr.t("shop.label6"), study::length(tr, &stock["trim_start_mm"])),
        (tr.t("shop.label7"), study::length(tr, &stock["trim_end_mm"])),
    ];
    for cut in row["cuts"].as_array().into_iter().flatten() {
        let flange = cut["flange_status"].as_str().unwrap_or_default();
        let status = if ["outside_sector", "axial_edge", "unresolved_footprint"].contains(&flange) {
            label(tr, "shop.flangeLabels", flange)
        } else {
            label(tr, "shop.statusLabels", cut["status"].as_str().unwrap_or_default())
        };
        entries.push((label(tr, "shop.jointLabels", cut["joint"].as_str().unwrap_or_default()), status));
        for (key, field) in [("shop.label8", "outer_depth_mm"), ("shop.label9", "inner_depth_mm")] {
            if cut[field].is_array() {
                entries.push((tr.t(key), range(tr, &cut[field])));
            }
        }
    }
    if row["finished"].is_object() {
        for (key, field, is_range) in [
            ("shop.label10", "pointwise_span_mm", true),
            ("shop.label11", "axial_envelope_mm", false),
            ("shop.label12", "outer_top_span_mm", false),
            ("shop.label13", "outer_bottom_span_mm", false),
        ] {
            entries.push((
                tr.t(key),
                if is_range { range(tr, &row["finished"][field]) } else { study::length(tr, &row["finished"][field]) },
            ));
        }
    } else {
        let curved = row["basis"] == "declared_path"
            && c::num(row, "developed_length_mm", 0.0) - c::num(row, "center_to_center_mm", 0.0) > 1e-6;
        let paired = row["cuts"].as_array().is_some_and(|cuts| cuts.len() == 2);
        entries.push((
            tr.t("shop.label14"),
            tr.t(if curved && paired {
                if row["id"].as_str().unwrap_or_default().ends_with("_bridge") {
                    "shop.label15"
                } else {
                    "shop.label16"
                }
            } else {
                "shop.label17"
            }),
        ));
    }
    entries
}
pub struct Workshop {
    open: bool,
    cutlist: bool,
    settings: Value,
    snapshot: Value,
    report: Option<Value>,
    query: Query,
    stale: bool,
    selected: String,
    setup_open: bool,
    status: String,
    screenshot_checked: bool,
}
impl Default for Workshop {
    fn default() -> Self {
        Self {
            open: false,
            cutlist: false,
            settings: defaults(),
            snapshot: Value::Null,
            report: None,
            query: Query::default(),
            stale: false,
            selected: String::new(),
            setup_open: false,
            status: String::new(),
            screenshot_checked: false,
        }
    }
}
impl Workshop {
    fn open(&mut self, cx: &Cx) {
        if !miter_model::ordinary(cx.project) {
            return;
        }
        self.open = true;
        self.cutlist = false;
        self.snapshot = cx.project.document().clone();
        self.report = None;
        self.query.clear();
        self.setup_open = false;
        self.calculate(cx);
    }
    fn invalidate(&mut self) {
        self.stale = true;
        self.query.clear();
        self.status = "shop.stale".into();
    }
    fn calculate(&mut self, cx: &Cx) {
        self.stale = true;
        self.query.clear();
        self.status.clear();
        match setup(&self.settings) {
            Ok(setup) => self.query.start(cx, "frame.workshop", json!({"document":self.snapshot,"setup":setup})),
            Err(key) => {
                self.query.error = key.into();
                self.setup_open = true;
            }
        }
    }
    fn csv(&self) -> Option<(&'static str, &str)> {
        let report = self.report.as_ref()?;
        if self.cutlist {
            Some(("distinta-taglio.csv", report["cutlist_csv"].as_str()?))
        } else if !self.stale {
            Some(("quote-attrezzaggio.csv", report["fixture_csv"].as_str()?))
        } else {
            None
        }
    }
}
impl Area for Workshop {
    fn id(&self) -> &'static str {
        "workshop"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.strong(cx.t("shop.entry"));
        if ui.add_enabled(miter_model::ordinary(cx.project), egui::Button::new(cx.t("shop.open"))).clicked() {
            self.open(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="workshop") {
            self.open(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.query.poll() {
            if let Some(report) = self.query.report.take() {
                let rows = report["cutlist"]["members"].as_array().map(Vec::as_slice).unwrap_or_default();
                if !rows.iter().any(|row| row["id"] == self.selected) {
                    self.selected = rows
                        .iter()
                        .find(|row| row["id"] == "down_tube")
                        .or(rows.first())
                        .and_then(|r| r["id"].as_str())
                        .unwrap_or_default()
                        .into();
                }
                self.report = Some(report);
                self.stale = false;
                self.status = "shop.updated".into();
            } else {
                self.setup_open = true;
            }
        }
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            match std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() {
                Ok("workshop") => self.open(cx),
                Ok("cutlist") => {
                    self.open(cx);
                    self.cutlist = true;
                }
                _ => {}
            }
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.open = false;
        self.query.clear();
        self.report = None;
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let (mut close, mut calculate, mut reset, mut download) = (false, false, false, false);
        let mut changed = false;
        let tr = cx.tr;
        let response = egui::Modal::new(egui::Id::new("frame-workshop")).show(cx.egui, |ui| {
            ui.set_width(780.0);
            ui.heading(tr.t("shop.title"));
            ui.label(tr.t("shop.help"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cutlist, false, tr.t("shop.fixture"));
                ui.selectable_value(&mut self.cutlist, true, tr.t("shop.cutlist"));
            });
            if self.query.busy() {
                ui.spinner();
                ui.label(tr.t("shop.calculating"));
            }
            egui::ScrollArea::vertical().max_height(600.0).show(ui, |ui| {
                if !self.cutlist {
                    egui::CollapsingHeader::new(tr.t("shop.setup")).open(self.setup_open.then_some(true)).show(
                        ui,
                        |ui| {
                            self.setup_open = false;
                            let before = self.settings.clone();
                            form::choice(
                                ui,
                                tr,
                                &mut self.settings,
                                "origin",
                                "shop.origin",
                                &[("bb", "shop.bb"), ("rear_axle", "shop.rear")],
                            );
                            form::fields(ui, tr, &mut self.settings, &FIELDS);
                            changed = before != self.settings;
                            ui.weak(tr.t("shop.setupHelp"));
                            ui.horizontal(|ui| {
                                reset = ui.button(tr.t("shop.reset")).clicked();
                                calculate =
                                    ui.add_enabled(!self.query.busy(), egui::Button::new(tr.t("shop.apply"))).clicked();
                            });
                        },
                    );
                    if !self.status.is_empty() {
                        ui.label(tr.t(&self.status));
                    }
                    if !self.query.error.is_empty() {
                        let key = if ["shop.invalidFixture", "Invalid fixture tilt, extension or support spacing"]
                            .contains(&self.query.error.as_str())
                        {
                            "shop.invalidFixture"
                        } else {
                            "shop.failure"
                        };
                        ui.colored_label(ui.visuals().error_fg_color, tr.t(key));
                    }
                    ui.weak(tr.t("shop.coordinates"));
                    if let Some(report) = &self.report {
                        egui::Grid::new("workshop-fixture-points").striped(true).show(ui, |ui| {
                            for key in ["shop.reference", "X", "Y", "Z"] {
                                ui.strong(if key.len() == 1 { key.into() } else { tr.t(key) });
                            }
                            ui.end_row();
                            for point in report["fixture"]["points"].as_array().into_iter().flatten() {
                                ui.label(label(tr, "shop.pointLabels", point["id"].as_str().unwrap_or_default()));
                                for n in point["point_mm"].as_array().into_iter().flatten() {
                                    ui.monospace(study::number(tr, n));
                                }
                                ui.end_row();
                            }
                        });
                        egui::CollapsingHeader::new(tr.t("shop.angles")).show(ui, |ui| {
                            egui::Grid::new("workshop-settings").show(ui, |ui| {
                                for row in report["fixture"]["settings"].as_array().into_iter().flatten() {
                                    ui.label(label(tr, "shop.settingLabels", row["id"].as_str().unwrap_or_default()));
                                    ui.label(format!(
                                        "{}{}",
                                        study::number(tr, &row["value"]),
                                        if row["unit"] == "deg" { "°" } else { " mm" }
                                    ));
                                    ui.end_row();
                                }
                            });
                        });
                    }
                } else {
                    ui.strong(tr.t("shop.cutlist"));
                    ui.weak(tr.t("shop.cutHelp"));
                    if let Some(report) = &self.report {
                        let rows = report["cutlist"]["members"].as_array().map(Vec::as_slice).unwrap_or_default();
                        egui::Grid::new("workshop-cut-list").striped(true).show(ui, |ui| {
                            for key in ["shop.tube", "shop.cc", "shop.developed", "shop.stock"] {
                                ui.strong(tr.t(key));
                            }
                            ui.end_row();
                            for row in rows {
                                ui.label(label(tr, "shop.memberLabels", row["id"].as_str().unwrap_or_default()));
                                for value in [
                                    &row["center_to_center_mm"],
                                    &row["developed_length_mm"],
                                    &row["stock"]["length_mm"],
                                ] {
                                    ui.monospace(study::number(tr, value));
                                }
                                ui.end_row();
                            }
                        });
                        egui::CollapsingHeader::new(tr.t("shop.detail")).show(ui, |ui| {
                            ui.label(tr.t("shop.member"));
                            egui::ComboBox::from_id_salt("workshop-member")
                                .selected_text(label(tr, "shop.memberLabels", &self.selected))
                                .show_ui(ui, |ui| {
                                    for row in rows {
                                        if let Some(id) = row["id"].as_str() {
                                            ui.selectable_value(
                                                &mut self.selected,
                                                id.into(),
                                                label(tr, "shop.memberLabels", id),
                                            );
                                        }
                                    }
                                });
                            if let Some(row) = rows.iter().find(|row| row["id"] == self.selected) {
                                egui::Grid::new("workshop-member-details").show(ui, |ui| {
                                    for (name, value) in member_summary(row, tr) {
                                        ui.label(egui::RichText::new(name).monospace());
                                        ui.label(value);
                                        ui.end_row();
                                    }
                                });
                            }
                        });
                    }
                }
            });
            ui.horizontal(|ui| {
                close = ui.button(tr.t("common.close")).clicked();
                download = ui
                    .add_enabled(
                        self.csv().is_some(),
                        egui::Button::new(tr.t(if self.cutlist {
                            "shop.downloadCutlist"
                        } else {
                            "shop.downloadFixture"
                        })),
                    )
                    .clicked();
            });
        });
        if changed {
            self.invalidate();
        }
        if reset {
            self.settings = defaults();
            self.calculate(cx);
        } else if calculate {
            self.calculate(cx);
        }
        if download {
            if let Some((name, data)) = self.csv() {
                if let Err(error) = study::save(name, data.as_bytes()) {
                    cx.fail(error);
                }
            }
        }
        if close || c::cancelled(&response) {
            self.open = false;
            self.query.clear();
            self.report = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::road;
    #[test]
    fn fixture_setup_and_cut_list_use_snapshot_and_do_not_edit_project() {
        let p = road();
        let before = p.document().clone();
        let mut w = Workshop { snapshot: before.clone(), ..Workshop::default() };
        let mut fixture = defaults();
        fixture["origin"] = json!("rear_axle");
        fixture["tilt_deg"] = json!(12.0);
        fixture["head_lower_extension_mm"] = json!(15);
        fixture["head_upper_extension_mm"] = json!(-5);
        let report =
            p.query("frame.workshop", json!({"document":w.snapshot,"setup":setup(&fixture).unwrap()})).unwrap();
        assert!(report["fixture"]["points"].as_array().unwrap().len() > 10);
        assert!(report["cutlist"]["members"].as_array().unwrap().iter().any(|m| m["id"] == "down_tube"));
        assert!(!member_summary(&report["cutlist"]["members"][0], &I18n::new("en")).is_empty());
        let fixture_csv = report["fixture_csv"].as_str().unwrap().to_string();
        let cutlist_csv = report["cutlist_csv"].as_str().unwrap().to_string();
        w.report = Some(report);
        w.stale = false;
        assert_eq!(w.csv(), Some(("quote-attrezzaggio.csv", fixture_csv.as_str())));
        w.invalidate();
        assert!(w.csv().is_none());
        w.cutlist = true;
        assert_eq!(w.csv(), Some(("distinta-taglio.csv", cutlist_csv.as_str())));
        let recalculated = p.query("frame.workshop", json!({"document":w.snapshot,"setup":defaults()})).unwrap();
        assert_ne!(recalculated["fixture_csv"], fixture_csv);
        assert_eq!(recalculated["cutlist_csv"], cutlist_csv);
        assert_eq!(p.document(), &before);
        let folder = std::path::PathBuf::from(
            std::env::var_os("BIKECRAFT_FRAME_FIXTURES").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
        );
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("fixture.csv"), fixture_csv).unwrap();
        std::fs::write(folder.join("cutlist.csv"), cutlist_csv).unwrap();
    }
    #[test]
    fn setup_bounds_and_reset_match_the_studio_form() {
        for (key, value) in
            [("tilt_deg", 46.0), ("head_lower_extension_mm", 101.0), ("head_upper_extension_mm", -101.0)]
        {
            let mut s = defaults();
            s[key] = json!(value);
            assert_eq!(setup(&s).unwrap_err(), "shop.invalidFixture");
        }
        let mut s = defaults();
        s["origin"] = json!("head");
        assert!(setup(&s).is_err());
        s = defaults();
        assert!(setup(&s).is_ok());
        let p = road();
        let s = json!({"origin":"bb","tilt_deg":0,"head_lower_extension_mm":-100,"head_upper_extension_mm":-100});
        assert!(p
            .query("frame.workshop", json!({"document":p.document(),"setup":s}))
            .unwrap_err()
            .contains("Invalid fixture"));
    }
}
