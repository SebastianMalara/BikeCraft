//! Studio body-profile transactions; anatomy is never inferred from body measurements.
use super::{analysis_ui as a, ordinary_tools, study_ui as s};
use crate::area::Cx;
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;
pub(super) const BODY: &[(&str, f64, f64)] = &[
    ("height_mm", 900., 2300.),
    ("inseam_mm", 450., 1100.),
    ("torso_mm", 350., 850.),
    ("arm_mm", 450., 950.),
    ("foot_mm", 150., 350.),
];
const AVATAR: &[(&str, f64)] =
    &[("thigh_mm", 450.), ("shank_mm", 430.), ("torso_mm", 490.), ("upper_arm_mm", 310.), ("forearm_mm", 295.)];
pub(super) fn with_profile(rider: &Value, body: Value, posture: &str) -> Value {
    let mut result = if rider.is_object() { rider.clone() } else { json!({"avatar_basis":"example"}) };
    let fields = result.as_object_mut().unwrap();
    fields.remove("body_measurements");
    fields.remove("posture_preference");
    if body.is_object() {
        fields.insert("body_measurements".into(), body);
    }
    if !posture.is_empty() {
        fields.insert("posture_preference".into(), json!(posture));
    }
    result
}
pub(super) fn with_avatar(rider: &Value, configuration: Value) -> Value {
    if configuration.is_null() {
        if rider["body_measurements"].is_null() && rider["posture_preference"].is_null() {
            return Value::Null;
        }
        return with_profile(
            &json!({"avatar_basis":"example"}),
            rider["body_measurements"].clone(),
            rider["posture_preference"].as_str().unwrap_or(""),
        );
    }
    let unchanged = AVATAR
        .iter()
        .all(|(key, example)| configuration[*key].as_f64() == Some(rider[*key].as_f64().unwrap_or(*example)));
    let example = !rider.is_object() || rider["avatar_basis"] == "example";
    let mut result = configuration;
    result["avatar_basis"] = json!(if example && unchanged { "example" } else { "entered" });
    if rider.is_object() && rider.get("avatar_basis").is_none() && unchanged {
        result.as_object_mut().unwrap().remove("avatar_basis");
    }
    for key in ["body_measurements", "posture_preference"] {
        if !rider[key].is_null() {
            result[key] = rider[key].clone();
        }
    }
    result
}
pub(super) fn notice(cx: &Cx) -> String {
    let rider = &cx.project.document()["rider"];
    cx.t(&format!(
        "riderProfile.avatar.{}",
        if !rider.is_object() { "none" } else { rider["avatar_basis"].as_str().unwrap_or("unknown") }
    ))
}
#[derive(Default)]
pub(super) struct Profile {
    values: BTreeMap<String, String>,
    provenance: String,
    posture: String,
    pub dirty: bool,
    document: Value,
    error: Option<String>,
    status: Option<&'static str>,
    generation: Option<u64>,
}
impl Profile {
    fn load(&mut self, cx: &Cx) {
        let rider = &cx.project.document()["rider"];
        self.values.clear();
        for (key, _, _) in BODY {
            self.values.insert(
                (*key).into(),
                rider["body_measurements"][*key].as_f64().map(|v| v.to_string()).unwrap_or_default(),
            );
        }
        self.provenance = rider["body_measurements"]["provenance"].as_str().unwrap_or("self_measured").into();
        self.posture = rider["posture_preference"].as_str().unwrap_or("").into();
        self.document = cx.project.document().clone();
        self.dirty = false;
        self.error = None;
        self.generation = Some(cx.project.generation());
    }
    fn body(&self) -> Result<Value, ()> {
        let mut body = serde_json::Map::new();
        for (key, min, max) in BODY {
            let text = self.values.get(*key).map_or("", String::as_str).trim();
            if text.is_empty() {
                continue;
            }
            let v = text.parse::<f64>().map_err(|_| ())?;
            if !(*min..=*max).contains(&v) {
                return Err(());
            }
            body.insert((*key).into(), json!(v));
        }
        if body.is_empty() {
            return Ok(Value::Null);
        }
        body.insert("protocol".into(), json!("bikecraft-body-v1"));
        body.insert("provenance".into(), json!(self.provenance));
        Ok(Value::Object(body))
    }
    fn save(&mut self, cx: &mut Cx) {
        let body = match self.body() {
            Ok(v) => v,
            Err(()) => {
                self.error = Some(cx.t("riderProfile.invalid"));
                return;
            }
        };
        let rider = &cx.project.document()["rider"];
        if !rider.is_object() && body.is_null() && self.posture.is_empty() {
            self.load(cx);
            return;
        }
        let config = with_profile(rider, body, &self.posture);
        match cx.project.edit("assembly.rider", json!({"configuration":config}), None) {
            Ok(()) => {
                self.load(cx);
                self.status = Some("riderProfile.saved");
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn panel(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.generation != Some(cx.project.generation()) || (!self.dirty && self.document != *cx.project.document())
        {
            self.load(cx);
        }
        ui.heading(cx.t("riderProfile.title"));
        ui.weak(cx.t("riderProfile.help"));
        ui.weak(cx.t("riderProfile.protocol"));
        let mut changed = false;
        ui.add_enabled_ui(ordinary_tools(cx.project.document()), |ui| {
            for (key, _, _) in BODY {
                changed |= s::input(
                    ui,
                    &cx.t(&format!("riderProfile.field.{key}")),
                    self.values.entry((*key).into()).or_default(),
                )
                .changed();
                ui.small(cx.t(&format!("riderProfile.method.{key}")));
            }
            changed |= a::select(
                ui,
                "components.rider.provenance",
                &cx.t("riderProfile.provenance"),
                &mut self.provenance,
                &["self_measured", "assisted", "fitter"].map(|id| (id, cx.t(&format!("riderProfile.provenance.{id}")))),
            );
            let mut options = vec![("", cx.t("riderProfile.posture.none"))];
            options.extend(
                ["aero", "sport", "endurance", "upright"].map(|id| (id, cx.t(&format!("bikeWizard.posture.{id}")))),
            );
            changed |=
                a::select(ui, "components.rider.posture", &cx.t("riderProfile.posture"), &mut self.posture, &options);
            ui.small(cx.t("riderProfile.postureHelp"));
            ui.label(notice(cx));
            if cx.project.document()["assembly_version"].is_null() {
                ui.weak(cx.t("riderProfile.frameNote"));
            }
            if changed {
                self.dirty = true;
                self.error = None;
                self.status = None;
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(self.dirty, egui::Button::new(cx.t("riderProfile.revert"))).clicked() {
                    self.load(cx);
                    self.status = Some("riderProfile.reverted");
                }
                if ui.add_enabled(self.dirty, egui::Button::new(cx.t("riderProfile.save"))).clicked() {
                    self.save(cx);
                }
            });
        });
        s::error(ui, &self.error);
        if let Some(key) = self.status {
            ui.label(cx.t(key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn real_profile_save_revert_validation_and_undo_never_derive_avatar_or_bike_geometry() {
        let mut h = Harness::new();
        let before = h.project.document().clone();
        let mut p = Profile::default();
        h.frame(Vec::new(), |ui, cx| p.panel(ui, cx));
        p.values.insert("height_mm".into(), "1800.123456789".into());
        p.posture = "upright".into();
        p.dirty = true;
        let label = h.tr.t("riderProfile.save");
        h.click(&label, |ui, cx| p.panel(ui, cx));
        assert!(!p.dirty);
        let rider = &h.project.document()["rider"];
        assert_eq!(rider["avatar_basis"], "example");
        assert_eq!(rider["torso_deg"], 40.);
        assert_eq!(rider["body_measurements"]["height_mm"], 1800.123456789);
        assert_eq!(rider["posture_preference"], "upright");
        h.project.undo().unwrap();
        assert_eq!(h.project.document(), &before);
        h.project.redo().unwrap();
        p.values.insert("height_mm".into(), "2301".into());
        p.dirty = true;
        h.with(|cx| p.save(cx));
        assert_eq!(p.error, Some(h.tr.t("riderProfile.invalid")));
        let saved = h.project.document().clone();
        let label = h.tr.t("riderProfile.revert");
        h.click(&label, |ui, cx| p.panel(ui, cx));
        assert!(!p.dirty);
        assert_eq!(&saved, h.project.document());
        h.evidence("rider-profile", &saved);
    }
    #[test]
    fn avatar_save_remove_and_legacy_basis_preserve_saved_profile_exactly() {
        let profile = json!({"protocol":"bikecraft-body-v1","provenance":"fitter","height_mm":1750});
        let rider = with_profile(&Value::Null, profile.clone(), "sport");
        let mut config =
            json!({"thigh_mm":450,"shank_mm":430,"torso_mm":490,"upper_arm_mm":310,"forearm_mm":295,"torso_deg":70});
        let example = with_avatar(&rider, config.clone());
        assert_eq!(example["avatar_basis"], "example");
        config["thigh_mm"] = json!(451);
        let entered = with_avatar(&rider, config.clone());
        assert_eq!(entered["avatar_basis"], "entered");
        assert_eq!(entered["body_measurements"], profile);
        assert_eq!(entered["posture_preference"], "sport");
        let removed = with_avatar(&entered, Value::Null);
        assert_eq!(removed["avatar_basis"], "example");
        assert_eq!(removed["body_measurements"], profile);
        let legacy = config.clone();
        assert!(with_avatar(&legacy, config).get("avatar_basis").is_none());
        assert!(with_avatar(&Value::Null, Value::Null).is_null());
    }
}
