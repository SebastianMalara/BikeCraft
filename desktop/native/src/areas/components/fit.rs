//! Affine fit schemes, rider survey, comparisons and explicit core transactions.
use super::{ordinary_tools, study_ui as s};
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
pub(super) struct Fit {
    open: bool,
    rider: bool,
    scheme: Value,
    preset: Option<&'static str>,
    target: String,
    values: BTreeMap<String, String>,
    result: Option<Value>,
    error: Option<String>,
    status: String,
    capture: bool,
    applied: bool,
}
impl Fit {
    fn load(&mut self, cx: &Cx, replacement: Option<Value>) -> Result<(), String> {
        let mut payload = json!({"document":cx.project.document()});
        if let Some(v) = &replacement {
            payload["scheme"] = v.clone();
        }
        let response = cx.project.query("project.fit", payload)?;
        let wanted = response["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| (row["id"] == "rider_anatomy") == self.rider)
            .and_then(|r| r["id"].as_str());
        let Some(target) = wanted else {
            return Err(cx.t(if self.rider { "fit.noRiderTarget" } else { "fit.noBikeTarget" }));
        };
        self.scheme = response["scheme"].clone();
        self.target = target.into();
        self.preset = if replacement.is_none() {
            Some("reference")
        } else if replacement == Some(json!("rider-direct")) {
            Some("rider")
        } else {
            None
        };
        self.values.clear();
        self.invalidate();
        Ok(())
    }
    fn open(&mut self, cx: &Cx, rider: bool) {
        self.open = true;
        self.rider = rider;
        self.scheme = Value::Null;
        let result = self.load(cx, rider.then(|| json!("rider-direct")));
        if let Err(e) = result {
            self.error = Some(e);
        }
    }
    fn invalidate(&mut self) {
        self.result = None;
        self.applied = false;
        self.error = None;
        self.status.clear();
    }
    fn payload(&self) -> Value {
        json!({"scheme":self.scheme,"measurements":s::readings(&self.values)})
    }
    fn compare(&mut self, cx: &Cx) {
        self.invalidate();
        let mut payload = self.payload();
        payload["document"] = cx.project.document().clone();
        match cx.project.query("project.fit", payload) {
            Ok(r) => {
                self.result = Some(r);
                self.status = cx.t("fit.ready");
            }
            Err(e) => self.error = Some(explain(cx, &e)),
        }
    }
    fn apply(&mut self, cx: &mut Cx) {
        if self.applied || !self.row().is_some_and(|row| row["can_apply"] == true) {
            return;
        }
        let mut payload = self.payload();
        payload["target"] = json!(self.target);
        match cx.project.edit("project.fit.apply", payload, None) {
            Ok(()) => {
                self.compare(cx);
                self.status = cx.t(if self.target == "rider_anatomy" { "fit.riderSaved" } else { "fit.applied" });
                self.applied = true;
            }
            Err(e) => self.error = Some(explain(cx, &e)),
        }
    }
    fn row(&self) -> Option<&Value> {
        self.result.as_ref()?["targets"].as_array()?.iter().find(|r| r["id"] == self.target)
    }
    fn label(&self, cx: &Cx, id: &str) -> String {
        match self.preset {
            Some("rider") => cx.t(&format!("fit.axis.{id}_mm")),
            Some("reference") => cx.t(&format!("fit.input.{id}")),
            _ => self.scheme["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| r["id"] == id)
                .and_then(|r| r["label"].as_str())
                .unwrap_or(id)
                .into(),
        }
    }
    fn used(&self) -> BTreeSet<String> {
        let mut ids: BTreeSet<_> = self.scheme["targets"][&self.target]
            .as_object()
            .into_iter()
            .flat_map(|r| r.values())
            .flat_map(|v| v["terms"].as_object().into_iter().flat_map(|terms| terms.keys().cloned()))
            .collect();
        for input in self.scheme["inputs"].as_array().into_iter().flatten() {
            if input["id"].as_str().is_some_and(|id| ids.contains(id)) {
                if let Some(id) = input["estimate"]["from"].as_str() {
                    ids.insert(id.into());
                }
            }
        }
        ids
    }
    fn import(&mut self, cx: &Cx, path: &std::path::Path) -> Result<(), String> {
        if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 64_000 {
            return Err(cx.t("fit.size"));
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        if bytes.len() > 64_000 {
            return Err(cx.t("fit.size"));
        }
        let scheme = serde_json::from_slice(&bytes).map_err(|_| cx.t("fit.badJson"))?;
        self.load(cx, Some(scheme))
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t(if self.rider { "fit.riderHelp" } else { "fit.help" }));
        if self.scheme.is_null() {
            s::error(ui, &self.error);
            return;
        }
        ui.strong(
            self.preset
                .map(|p| cx.t(&format!("fit.{p}Name")))
                .unwrap_or_else(|| self.scheme["name"].as_str().unwrap_or("").into()),
        );
        let before = self.target.clone();
        if !self.rider {
            ui.label(cx.t("fit.target"));
            egui::ComboBox::from_id_salt("fit.target")
                .selected_text(cx.t(&format!("fit.target.{}", self.target)))
                .show_ui(ui, |ui| {
                    for id in self.scheme["targets"]
                        .as_object()
                        .into_iter()
                        .flat_map(|r| r.keys())
                        .filter(|id| id.as_str() != "rider_anatomy")
                    {
                        if ui
                            .selectable_value(&mut self.target, id.clone(), cx.t(&format!("fit.target.{id}")))
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
        }
        if self.target != before {
            self.invalidate();
        }
        let used = self.used();
        let mut changed = false;
        for input in self.scheme["inputs"].as_array().cloned().unwrap_or_default() {
            let id = input["id"].as_str().unwrap();
            if !used.contains(id) {
                continue;
            }
            let label = s::text(cx, "fit.inputLabel", &[("label", self.label(cx, id))]);
            changed |= s::input(ui, &label, self.values.entry(id.into()).or_default()).changed();
            if let Some(from) = input["estimate"]["from"].as_str() {
                ui.small(s::text(cx, "fit.estimateHelp", &[("label", self.label(cx, from))]));
            }
        }
        if changed {
            self.invalidate();
        }
        if ui.button(cx.t("fit.calculate")).clicked() {
            self.compare(cx);
        }
        ui.collapsing(cx.t("fit.custom"), |ui| {
            ui.weak(cx.t("fit.customHelp"));
            if ui.button(cx.t("fit.open")).clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                    if let Err(e) = self.import(cx, &path) {
                        self.error = Some(e);
                    }
                }
            }
            ui.horizontal(|ui| {
                if ui.button(cx.t("fit.export")).clicked() {
                    cx.report(s::save_json(&self.scheme, "schema-fit.json"), None);
                }
                if ui.button(cx.t("fit.reset")).clicked() {
                    if let Err(e) = self.load(cx, self.rider.then(|| json!("rider-direct"))) {
                        self.error = Some(e);
                    }
                }
            });
        });
        ui.label(&self.status);
        s::error(ui, &self.error);
        if let Some(row) = self.row().cloned() {
            ui.heading(cx.t(&format!("fit.target.{}", self.target)));
            for (index, axis) in row["axes"].as_array().into_iter().flatten().enumerate() {
                let axis = axis.as_str().unwrap();
                ui.strong(cx.t(&format!("fit.axis.{axis}")));
                let signed = if row["delta_mm"][index].is_number() {
                    format!("{} mm", super::controls::signed(&row["delta_mm"][index], cx.tr, 2))
                } else {
                    "—".into()
                };
                ui.label(s::text(
                    cx,
                    "fit.comparison",
                    &[
                        ("current", s::unit(&row["current_mm"][index], cx.tr, " mm")),
                        ("target", s::unit(&row["target_mm"][index], cx.tr, " mm")),
                        ("delta", signed),
                    ],
                ));
            }
            if row["current_basis"] == "example_rider" {
                ui.weak(cx.t("fit.example"));
            }
            if self.target == "rider_anatomy"
                && row["can_apply"] == true
                && cx.project.document()["assembly_version"].is_null()
            {
                ui.weak(cx.t("fit.createsAssembly"));
            }
            if let Some(reason) = row["reason"].as_str() {
                ui.label(explain(cx, reason));
            }
            let missing: Vec<_> = row["missing"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|id| self.label(cx, id))
                .collect();
            if !missing.is_empty() {
                ui.label(s::text(cx, "fit.missing", &[("labels", missing.join(", "))]));
            }
            for id in row["estimated"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let reading = &self.result.as_ref().unwrap()["readings"][id];
                ui.label(s::text(
                    cx,
                    "fit.estimate",
                    &[
                        ("label", self.label(cx, id)),
                        ("value", super::controls::number(&reading["value_mm"], cx.tr)),
                        ("source", self.label(cx, reading["from"].as_str().unwrap_or(""))),
                    ],
                ));
            }
            if row["can_apply"] == true {
                ui.weak(cx.t(&format!("fit.adjust.{}", self.target)));
            }
            if self.target == "rider_anatomy" {
                ui.collapsing(cx.t("fit.origins"), |ui| {
                    for axis in row["axes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                        let formula = &self.scheme["targets"][&self.target][axis];
                        let mut terms = Vec::new();
                        let offset = formula["offset_mm"].as_f64().unwrap_or(0.);
                        if offset != 0. || formula["terms"].as_object().is_none_or(|t| t.is_empty()) {
                            terms.push(format!("{} mm", super::controls::raw(&json!(offset), cx.tr)));
                        }
                        for (id, coef) in formula["terms"].as_object().into_iter().flat_map(|r| r.iter()) {
                            let reading = &self.result.as_ref().unwrap()["readings"][id];
                            let origin = if reading.is_null() {
                                cx.t("fit.readingMissing")
                            } else {
                                format!(
                                    "{} mm, {}",
                                    super::controls::raw(&reading["value_mm"], cx.tr),
                                    cx.t(if reading["basis"] == "estimated" {
                                        "fit.readingEstimated"
                                    } else {
                                        "fit.readingEntered"
                                    })
                                )
                            };
                            terms.push(format!(
                                "{} × {} ({origin})",
                                super::controls::raw(coef, cx.tr),
                                self.label(cx, id)
                            ));
                        }
                        ui.label(format!("{} = {}", cx.t(&format!("fit.axis.{axis}")), terms.join(" + ")));
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.applied && self.row().is_some_and(|r| r["can_apply"] == true),
                    egui::Button::new(cx.t(if self.target == "rider_anatomy" { "fit.saveRider" } else { "fit.apply" })),
                )
                .clicked()
            {
                self.apply(cx);
            }
            if ui.button(cx.t("common.close")).clicked() {
                self.open = false;
            }
        });
    }
}
fn explain(cx: &Cx, e: &str) -> String {
    if e.starts_with("Locked geometry fields cannot change:") {
        return cx.t("fit.locked");
    }
    for (message, key) in [
        ("Mancano le misure richieste.", "fit.required"),
        ("La formula produce una quota fuori intervallo.", "fit.outOfRange"),
        ("Aggiungi Sella e reggisella al progetto.", "fit.needsSeat"),
        ("Aggiungi Forcella e cockpit al progetto.", "fit.needsCockpit"),
        ("Aggiungi Trasmissione al progetto.", "fit.needsDrive"),
        ("Il progetto non raggiunge la quota indicata.", "fit.unreached"),
    ] {
        if message == e {
            return cx.t(key);
        }
    }
    e.into()
}
impl Area for Fit {
    fn id(&self) -> &'static str {
        "fit"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Seating, Panel::Rider]
    }
    fn panel(&mut self, p: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui
            .add_enabled(
                ordinary_tools(cx.project.document()),
                egui::Button::new(cx.t(if p == Panel::Rider { "fit.rider" } else { "equipment.fit" })),
            )
            .clicked()
        {
            self.open(cx, p == Panel::Rider);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if let Request::Open(id) = r {
            if ["fit", "rider-survey", "fit-rider-direct"].contains(&id.as_str()) {
                if ordinary_tools(cx.project.document()) {
                    self.open(cx, id != "fit");
                } else {
                    cx.fail(cx.t("special.catalog.active"));
                }
                return true;
            }
        }
        false
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t(if self.rider { "fit.riderTitle" } else { "equipment.fit" }))
            .id(egui::Id::new("components.fit"))
            .open(&mut open)
            .default_size([680., 650.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(720.).show(ui, |ui| self.content(ui, cx));
            });
        self.open &= open;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            match std::env::var("BIKECRAFT_COMPONENTS_STUDY").as_deref() {
                Ok("fit") => self.open(cx, false),
                Ok("rider-survey") => self.open(cx, true),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn fit_comparison_and_real_apply_button_are_atomic_and_undoable() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain", json!({}), None).unwrap();
        let mut fit = Fit::default();
        h.with(|cx| fit.open(cx, false));
        fit.target = "crank_length".into();
        let used = fit.used();
        assert!(!used.is_empty());
        for id in used {
            fit.values.insert(id, "165".into());
        }
        let before = h.project.document().clone();
        h.with(|cx| fit.compare(cx));
        assert_eq!(h.project.document(), &before);
        assert_eq!(fit.row().unwrap()["can_apply"], true);
        let label = h.tr.t("fit.apply");
        h.click(&label, |ui, cx| fit.content(ui, cx));
        assert_eq!(h.project.document()["drivetrain"]["crank_length_mm"], 165.);
        assert!(fit.result.is_some());
        assert!(fit.applied);
        h.project.undo().unwrap();
        assert_eq!(h.project.document(), &before);
        h.project.redo().unwrap();
        assert_eq!(h.project.document()["drivetrain"]["crank_length_mm"], 165.);
        h.evidence("fit-drivetrain", h.project.document());
    }
    #[test]
    fn missing_estimated_custom_and_rider_schemes_use_core_origins_and_validation() {
        let mut h = Harness::new();
        let mut fit = Fit::default();
        h.with(|cx| fit.open(cx, false));
        h.with(|cx| fit.compare(cx));
        assert_eq!(fit.row().unwrap()["can_apply"], false);
        assert!(!fit.row().unwrap()["missing"].as_array().unwrap().is_empty());
        let custom = json!({"version":1,"name":"Measured / estimated","inputs":[{"id":"height","label":"Height"},{"id":"leg","label":"Leg","estimate":{"from":"height","factor":0.5}}],"targets":{"saddle_height":{"distance":{"terms":{"leg":0.885}}}}});
        h.with(|cx| fit.load(cx, Some(custom))).unwrap();
        fit.values.insert("height".into(), "1800".into());
        h.with(|cx| fit.compare(cx));
        assert_eq!(fit.result.as_ref().unwrap()["readings"]["leg"]["basis"], "estimated");
        assert_eq!(fit.row().unwrap()["estimated"], json!(["leg"]));
        let old = fit.scheme.clone();
        assert!(h.with(|cx| fit.load(cx, Some(json!({})))).is_err());
        assert_eq!(fit.scheme, old);
        h.with(|cx| fit.open(cx, true));
        assert_eq!(fit.target, "rider_anatomy");
        assert_eq!(fit.preset, Some("rider"));
        h.with(|cx| fit.compare(cx));
        assert_eq!(fit.row().unwrap()["current_basis"], "example_rider");
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let output = h.frame(Vec::new(), |ui, cx| fit.content(ui, cx));
            assert!(Harness::texts(&output).iter().any(|(t, _)| t == &h.tr.t("fit.origins")));
        }
        h.evidence("fit-rider-origins", fit.result.as_ref().unwrap());
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn imported_schemes_enforce_size_json_and_target_scope_before_adoption() {
        let mut h = Harness::new();
        let mut fit = Fit::default();
        h.with(|cx| fit.open(cx, false));
        let before = fit.scheme.clone();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../build/desktop-components-round3/fit-import-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scheme.json");
        std::fs::write(&path, vec![b' '; 64_001]).unwrap();
        assert_eq!(h.with(|cx| fit.import(cx, &path)), Err(h.tr.t("fit.size")));
        assert_eq!(fit.scheme, before);
        std::fs::write(&path, b"{broken").unwrap();
        assert_eq!(h.with(|cx| fit.import(cx, &path)), Err(h.tr.t("fit.badJson")));
        assert_eq!(fit.scheme, before);
        std::fs::write(&path, serde_json::to_vec(&before).unwrap()).unwrap();
        h.with(|cx| fit.import(cx, &path)).unwrap();
        assert_eq!(fit.scheme, before);
        assert_eq!(fit.preset, None);
        h.with(|cx| fit.open(cx, true));
        assert_eq!(h.with(|cx| fit.import(cx, &path)), Err(h.tr.t("fit.noRiderTarget")));
        assert_eq!(fit.preset, Some("rider"));
    }
}
