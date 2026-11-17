//! Ciclista's editor of the shared mass-properties rider loads. No parallel mass state.
use super::{analysis_ui as a, controls, study_ui as s};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct RiderMass {
    selected: String,
    draft: Option<Draft>,
    error: Option<String>,
}
struct Draft {
    id: Option<String>,
    values: BTreeMap<String, String>,
    basis: String,
    center: String,
    qualified: bool,
}
impl Draft {
    fn new(row: Option<&Value>) -> Self {
        let record = row.map(|r| &r["record"]).unwrap_or(&Value::Null);
        let mut values = BTreeMap::new();
        for (key, source) in [
            ("label", row.map(|r| r["label"].clone()).unwrap_or(Value::Null)),
            ("source", record["source"].clone()),
            ("quantity", record.get("quantity").cloned().unwrap_or(json!(1))),
            ("variant", record["variant"].clone()),
            ("mass", record["mass_g"].clone()),
            ("uncertainty", record["mass_uncertainty_g"].clone()),
            ("center-source", record["center_source"].clone()),
            ("material", record["material"]["name"].clone()),
            ("density", record["material"]["density_g_cm3"].clone()),
            ("density-uncertainty", record["material"]["density_uncertainty_g_cm3"].clone()),
            ("material-source", record["material"]["source"].clone()),
            ("volume", record["volume_mm3"].clone()),
            ("volume-uncertainty", record["volume_uncertainty_mm3"].clone()),
            ("volume-source", record["volume_source"].clone()),
        ] {
            values.insert(
                key.into(),
                source
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| source.as_f64().map(|v| v.to_string()).unwrap_or_default()),
            );
        }
        for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
            for (prefix, field) in [("center", "center_mm"), ("center-uncertainty", "center_uncertainty_mm")] {
                values.insert(
                    format!("{prefix}-{axis}"),
                    record[field][i].as_f64().map(|v| v.to_string()).unwrap_or_default(),
                );
            }
        }
        Self {
            id: row.and_then(|r| r["id"].as_str()).map(str::to_owned),
            values,
            basis: record["basis"].as_str().unwrap_or("declared").into(),
            center: record["center_basis"].as_str().unwrap_or("").into(),
            qualified: record["volume_basis"] == "qualified_physical",
        }
    }
    fn text(&self, key: &str, required: bool) -> Result<Value, ()> {
        let text = self.values.get(key).map_or("", String::as_str).trim();
        if text.is_empty() {
            if required {
                Err(())
            } else {
                Ok(Value::Null)
            }
        } else {
            Ok(json!(text))
        }
    }
    fn number(&self, key: &str, required: bool) -> Result<Value, ()> {
        let t = self.values.get(key).map_or("", String::as_str).trim();
        if t.is_empty() {
            return if required { Err(()) } else { Ok(Value::Null) };
        }
        let n = t.parse::<f64>().map_err(|_| ())?;
        if n.is_finite() {
            Ok(json!(n))
        } else {
            Err(())
        }
    }
    fn load(&self, id: String) -> Result<Value, &'static str> {
        let invalid = |_| "mass.invalid";
        let calculated = self.basis == "calculated";
        let quantity = self
            .values
            .get("quantity")
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| *n >= 1)
            .ok_or("mass.invalid")?;
        let mass = if calculated { Value::Null } else { self.number("mass", false).map_err(invalid)? };
        let source = self.text("source", calculated || mass.is_number()).map_err(invalid)?;
        let mut record = json!({"basis":self.basis,"source":if source.is_null(){json!("Da rilevare")}else{source},"quantity":quantity,"variant":self.text("variant",false).map_err(invalid)?,"mass_g":mass,"mass_uncertainty_g":if calculated{Value::Null}else{self.number("uncertainty",false).map_err(invalid)?},"center_basis":if self.center.is_empty(){Value::Null}else{json!(self.center)}});
        if !self.center.is_empty() {
            let mut center = Vec::new();
            let mut unc = Vec::new();
            let has_unc = ["x", "y", "z"].iter().any(|axis| {
                self.values.get(&format!("center-uncertainty-{axis}")).is_some_and(|s| !s.trim().is_empty())
            });
            for axis in ["x", "y", "z"] {
                center.push(self.number(&format!("center-{axis}"), true).map_err(invalid)?);
                if has_unc {
                    unc.push(self.number(&format!("center-uncertainty-{axis}"), true).map_err(invalid)?);
                }
            }
            record["center_mm"] = json!(center);
            record["center_source"] = self.text("center-source", true).map_err(invalid)?;
            if has_unc {
                record["center_uncertainty_mm"] = json!(unc);
            }
        }
        if calculated {
            if !self.qualified {
                return Err("mass.volumeRequired");
            }
            record["volume_basis"] = json!("qualified_physical");
            record["volume_mm3"] = self.number("volume", true).map_err(invalid)?;
            record["volume_source"] = self.text("volume-source", true).map_err(invalid)?;
            record["volume_uncertainty_mm3"] = self.number("volume-uncertainty", false).map_err(invalid)?;
            record["material"] = json!({"name":self.text("material",true).map_err(invalid)?,"density_g_cm3":self.number("density",true).map_err(invalid)?,"density_uncertainty_g_cm3":self.number("density-uncertainty",false).map_err(invalid)?,"source":self.text("material-source",true).map_err(invalid)?});
        }
        Ok(json!({"id":id,"label":self.text("label",true).map_err(invalid)?,"category":"rider","record":record}))
    }
    fn editor(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        for (key, label) in [("label", "mass.itemName"), ("source", "mass.source")] {
            s::input(ui, &cx.t(label), self.values.entry(key.into()).or_default());
        }
        a::select(
            ui,
            "components.rider.mass.basis",
            &cx.t("mass.basis"),
            &mut self.basis,
            &["measured", "declared", "calculated"].map(|id| (id, cx.t(&format!("mass.basis.{id}")))),
        );
        if self.basis != "calculated" {
            s::input(ui, &cx.t("mass.mass"), self.values.entry("mass".into()).or_default());
        }
        ui.weak(cx.t("mass.sourceHelp"));
        ui.collapsing(cx.t("mass.details"), |ui| {
            for (key, label) in [("quantity", "mass.quantity"), ("variant", "mass.variant")] {
                s::input(ui, &cx.t(label), self.values.entry(key.into()).or_default());
            }
            if self.basis != "calculated" {
                s::input(ui, &cx.t("mass.massUncertainty"), self.values.entry("uncertainty".into()).or_default());
            }
        });
        ui.collapsing(cx.t("mass.center"), |ui| {
            ui.weak(cx.t("mass.centerHelp"));
            let mut options = vec![("", cx.t("mass.state.missing"))];
            options.extend(["measured", "declared", "assumed"].map(|id| (id, cx.t(&format!("mass.basis.{id}")))));
            a::select(ui, "components.rider.mass.center", &cx.t("mass.centerBasis"), &mut self.center, &options);
            if !self.center.is_empty() {
                for (prefix, keyprefix) in [("center", "center"), ("center-uncertainty", "uncertainty")] {
                    for axis in ["x", "y", "z"] {
                        s::input(
                            ui,
                            &cx.t(&format!("mass.{keyprefix}{}", axis.to_uppercase())),
                            self.values.entry(format!("{prefix}-{axis}")).or_default(),
                        );
                    }
                }
                s::input(ui, &cx.t("mass.centerSource"), self.values.entry("center-source".into()).or_default());
            }
        });
        if self.basis == "calculated" {
            ui.collapsing(cx.t("mass.materialDetails"), |ui| {
                ui.weak(cx.t("mass.materialHelp"));
                for (key, label) in [
                    ("material", "mass.material"),
                    ("density", "mass.density"),
                    ("density-uncertainty", "mass.densityUncertainty"),
                    ("material-source", "mass.densitySource"),
                    ("volume", "mass.volume"),
                    ("volume-uncertainty", "mass.volumeUncertainty"),
                    ("volume-source", "mass.volumeSource"),
                ] {
                    s::input(ui, &cx.t(label), self.values.entry(key.into()).or_default());
                }
                ui.checkbox(&mut self.qualified, cx.t("mass.qualify"));
            });
        }
    }
}
impl RiderMass {
    fn commit(&mut self, cx: &mut Cx, loads: Value) {
        match cx.project.edit("assembly.mass_properties", json!({"changes":{"loads":loads}}), None) {
            Ok(()) => {
                self.error = None;
                self.draft = None;
            }
            Err(e) => self.error = Some(e),
        }
    }
    fn save(&mut self, cx: &mut Cx) {
        let Some(draft) = &self.draft else {
            return;
        };
        let id = draft.id.clone().unwrap_or_else(|| {
            format!(
                "load_native_rider_{}_{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
            )
        });
        let load = match draft.load(id.clone()) {
            Ok(v) => v,
            Err(key) => {
                self.error = Some(cx.t(key));
                return;
            }
        };
        let mut loads = cx.project.document()["mass_properties"]["loads"].as_array().cloned().unwrap_or_default();
        if let Some(old) = loads.iter_mut().find(|r| r["id"] == id) {
            if old["category"] != "rider" {
                self.error = Some(cx.t("mass.invalid"));
                return;
            }
            *old = load;
        } else {
            loads.push(load);
        }
        self.selected = id;
        self.commit(cx, json!(loads));
    }
    pub fn panel(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.heading(cx.t("rider.mass.title"));
        ui.weak(cx.t("rider.mass.help"));
        if !cx.project.document()["mass_properties"].is_object() {
            ui.label(cx.t("rider.mass.setup"));
            if ui.button(cx.t("mass.enable")).clicked() {
                let result = cx.project.edit("assembly.mass_properties", json!({}), None);
                cx.report(result, None);
            }
            return;
        }
        let report = &cx.project.preview()["mass_properties"];
        let group = &report["groups"]["rider"];
        let riders: Vec<_> =
            report["loads"].as_array().into_iter().flatten().filter(|r| r["category"] == "rider").cloned().collect();
        if riders.is_empty() {
            ui.label(cx.t("mass.noEntries"));
        } else if group["mass_g"].is_number() {
            ui.label(format!("{} kg", controls::fixed(&json!(group["mass_g"].as_f64().unwrap() / 1000.), cx.tr, 3)));
        } else {
            ui.label(s::text(
                cx,
                "mass.known",
                &[(
                    "mass",
                    format!(
                        "{} kg",
                        controls::fixed(&json!(group["known_mass_g"].as_f64().unwrap_or(0.) / 1000.), cx.tr, 3)
                    ),
                )],
            ));
            ui.label(cx.t("mass.unknownTotal"));
            for (key, value) in [
                (
                    "mass.missingCount",
                    group["missing_count"]
                        .as_u64()
                        .unwrap_or(0)
                        .saturating_sub(group["stale_count"].as_u64().unwrap_or(0)),
                ),
                ("mass.staleCount", group["stale_count"].as_u64().unwrap_or(0)),
            ] {
                if value > 0 {
                    ui.label(s::text(cx, key, &[("count", value.to_string())]));
                }
            }
        }
        if !riders.iter().any(|r| r["id"] == self.selected) {
            self.selected = riders.first().and_then(|r| r["id"].as_str()).unwrap_or("").into();
        }
        let selected = riders.iter().find(|r| r["id"] == self.selected);
        ui.label(cx.t("rider.mass.item"));
        egui::ComboBox::from_id_salt("components.rider.mass.item")
            .selected_text(selected.and_then(|r| r["label"].as_str()).unwrap_or(""))
            .show_ui(ui, |ui| {
                for row in &riders {
                    let status = if row["status"] == "current" && row["unit_mass_g"].is_null() {
                        "missing"
                    } else {
                        row["status"].as_str().unwrap_or("missing")
                    };
                    if ui
                        .selectable_value(
                            &mut self.selected,
                            row["id"].as_str().unwrap_or("").into(),
                            format!(
                                "{} · {}",
                                row["label"].as_str().unwrap_or(""),
                                cx.t(&format!("mass.state.{status}"))
                            ),
                        )
                        .clicked()
                    {
                        ui.close();
                    }
                }
            });
        let row = riders.iter().find(|r| r["id"] == self.selected);
        if let Some(row) = row {
            let record = &row["record"];
            ui.label(format!(
                "{} · {}",
                cx.t(&format!("mass.basis.{}", record["basis"].as_str().unwrap_or("declared"))),
                s::text(cx, "mass.perUnit", &[("grams", controls::fixed(&row["unit_mass_g"], cx.tr, 1))])
            ));
            if let Some(source) = record["source"].as_str() {
                ui.label(s::text(cx, "mass.sourceSummary", &[("source", source.into())]));
            }
        } else {
            ui.label(cx.t("rider.mass.empty"));
        }
        ui.horizontal(|ui| {
            if ui.button(cx.t("rider.mass.add")).clicked() {
                self.draft = Some(Draft::new(None));
                self.error = None;
            }
            if ui.add_enabled(row.is_some(), egui::Button::new(cx.t("mass.edit"))).clicked() {
                self.draft = Some(Draft::new(row));
                self.error = None;
            }
            if ui.add_enabled(row.is_some(), egui::Button::new(cx.t("mass.remove"))).clicked() {
                let loads = cx.project.document()["mass_properties"]["loads"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["id"] != self.selected)
                    .cloned()
                    .collect::<Vec<_>>();
                self.commit(cx, json!(loads));
            }
        });
        if let Some(draft) = self.draft.as_mut() {
            ui.separator();
            draft.editor(ui, cx);
            let mut save = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                save = ui.button(cx.t("mass.apply")).clicked();
                cancel = ui.button(cx.t("common.cancel")).clicked();
            });
            if save {
                self.save(cx);
            }
            if cancel {
                self.draft = None;
                self.error = None;
            }
        }
        s::error(ui, &self.error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::complete;
    #[test]
    fn native_rider_mass_editor_add_edit_cancel_remove_share_real_loads_and_undo() {
        let mut h = complete();
        let mut mass = RiderMass::default();
        let label = h.tr.t("mass.enable");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        assert!(h.project.document()["mass_properties"].is_object());
        h.project.edit("assembly.mass_properties",json!({"changes":{"loads":[{"id":"cargo-test","label":"Cargo","category":"cargo","record":{"basis":"declared","source":"Test","mass_g":5000}}]}}),None).unwrap();
        let label = h.tr.t("rider.mass.add");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        let draft = mass.draft.as_mut().unwrap();
        for (key, val) in
            [("label", "Rider test"), ("source", "Measured test"), ("mass", "70000"), ("uncertainty", "100")]
        {
            draft.values.insert(key.into(), val.into());
        }
        let label = h.tr.t("mass.apply");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        assert!(mass.error.is_none(), "{:?}", mass.error);
        let saved = h.project.document().clone();
        assert_eq!(saved["mass_properties"]["loads"].as_array().unwrap().len(), 2);
        assert_eq!(h.project.preview()["mass_properties"]["groups"]["rider"]["mass_g"], 70000.);
        h.evidence("rider-mass-bike", &saved);
        let label = h.tr.t("mass.edit");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        mass.draft.as_mut().unwrap().values.insert("mass".into(), "80000".into());
        let label = h.tr.t("common.cancel");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        assert_eq!(&saved, h.project.document());
        let label = h.tr.t("mass.remove");
        h.click(&label, |ui, cx| mass.panel(ui, cx));
        let loads = h.project.document()["mass_properties"]["loads"].as_array().unwrap();
        assert_eq!(loads.len(), 1);
        assert_eq!(loads[0]["id"], "cargo-test");
        h.project.undo().unwrap();
        assert_eq!(&saved, h.project.document());
    }
    #[test]
    fn calculated_rider_mass_requires_qualified_physical_evidence_and_complete_center_uncertainties() {
        let mut h = complete();
        let mut draft = Draft::new(None);
        draft.basis = "calculated".into();
        for (k, v) in [
            ("label", "Rider study"),
            ("source", "Independent evidence"),
            ("material", "Known material"),
            ("density", "1"),
            ("material-source", "Density evidence"),
            ("volume", "1000000"),
            ("volume-source", "Volume evidence"),
        ] {
            draft.values.insert(k.into(), v.into());
        }
        assert_eq!(draft.load("rider-calc".into()), Err("mass.volumeRequired"));
        draft.qualified = true;
        draft.center = "assumed".into();
        for (k, v) in [
            ("center-x", "-100"),
            ("center-y", "0"),
            ("center-z", "800"),
            ("center-source", "Study estimate"),
            ("center-uncertainty-x", "10"),
        ] {
            draft.values.insert(k.into(), v.into());
        }
        assert_eq!(draft.load("rider-calc".into()), Err("mass.invalid"));
        for axis in ["y", "z"] {
            draft.values.insert(format!("center-uncertainty-{axis}"), "10".into());
        }
        let load = draft.load("rider-calc".into()).unwrap();
        h.project.edit("assembly.mass_properties", json!({"changes":{"loads":[load]}}), None).unwrap();
        assert_eq!(h.project.preview()["mass_properties"]["groups"]["rider"]["mass_g"], 1000.);
    }
}
