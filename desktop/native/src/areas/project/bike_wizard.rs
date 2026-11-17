//! Portable version 2 bike workflow. The host owns the catalogue, draft and confirmation.
use crate::area::{Area, Bar, Cx, Pending, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
enum Action {
    #[default]
    Update,
    Confirm,
    Export,
}
#[derive(Default)]
pub struct BikeWizard {
    open: bool,
    state: Value,
    answers: Value,
    numbers: BTreeMap<String, String>,
    longtail: BTreeMap<String, String>,
    original: Value,
    generation: u64,
    source_changed: bool,
    pending: Pending<Result<Value, Failure>>,
    action: Action,
    replacement: Option<Value>,
    error: String,
    focus: Option<String>,
    copied: bool,
}
/// Keep transport/server failures distinct from a rejected draft, as Studio does.
#[derive(Debug)]
struct Failure {
    key: &'static str,
    detail: String,
}
impl Failure {
    fn unavailable(detail: String) -> Self {
        Self { key: "wizard.unavailable", detail }
    }
    fn response(response: crate::service::Response) -> Result<Value, Self> {
        let value: Value =
            serde_json::from_slice(&response.body).map_err(|error| Self::unavailable(error.to_string()))?;
        if (200..300).contains(&response.status) {
            Ok(value)
        } else {
            Err(Self {
                key: if response.status >= 500 { "wizard.unavailable" } else { "wizard.invalid" },
                detail: value["error"].as_str().unwrap_or_default().into(),
            })
        }
    }
}
fn post(client: &crate::service::Client, ready: &crate::host::Ready, body: &Value) -> Result<Value, Failure> {
    let (token, _) = client.session().map_err(Failure::unavailable)?;
    let headers = [(ready.session_header.as_str(), ready.session_key.as_str()), ("X-BikeCraft-Token", token.as_str())];
    let body = body.to_string();
    let response = crate::service::request(
        ready.port,
        "POST",
        "/api/project-wizard",
        &headers,
        Some(body.as_bytes()),
        std::time::Duration::from_secs(120),
    )
    .map_err(Failure::unavailable)?;
    Failure::response(response)
}

type Field = (&'static str, f64, f64);
const BODY: &[Field] = &[
    ("height_mm", 900., 2300.),
    ("inseam_mm", 450., 1100.),
    ("torso_mm", 350., 850.),
    ("arm_mm", 450., 950.),
    ("foot_mm", 150., 350.),
];
const AVATAR: &[Field] = &[
    ("thigh_mm", 100., 800.),
    ("shank_mm", 100., 800.),
    ("torso_mm", 120., 950.),
    ("upper_arm_mm", 80., 650.),
    ("forearm_mm", 80., 650.),
];
pub(super) const GEOMETRY: &[Field] = &[
    ("reach", 300., 650.),
    ("stack", 450., 800.),
    ("head_angle", 60., 75.),
    ("chainstay", 400., 699.),
    ("bb_drop", -100., 150.),
    ("fork_length", 300., 600.),
    ("fork_offset", 0., 99.),
];
pub(super) const DECK: &[Field] = &[
    ("deck_front_from_axle_mm", -300., 900.),
    ("deck_length_mm", 200., 1500.),
    ("deck_width_mm", 80., 700.),
    ("deck_thickness_mm", 6., 100.),
    ("deck_top_from_axle_mm", 50., 700.),
    ("min_tire_clearance_mm", 0., 200.),
];
pub(super) const TIRES: &[Field] = &[("front_tire_height", 20., 80.), ("rear_tire_height", 20., 80.)];
pub(super) const LOAD: &[Field] = &[("load_height_mm", 0., 1500.), ("load_width_mm", 50., 700.)];
fn defaults() -> BTreeMap<String, String> {
    serde_json::from_value::<BTreeMap<String,Value>>(json!({"reach":480,"stack":650,"head_angle":68,"chainstay":650,"bb_drop":45,"fork_length":440,"fork_offset":45,"front_bsd":559,"rear_bsd":406,"front_tire_height":50,"rear_tire_height":50,"deck_front_from_axle_mm":515,"deck_length_mm":800,"deck_width_mm":150,"deck_thickness_mm":25,"deck_top_from_axle_mm":297,"min_tire_clearance_mm":10})).unwrap().into_iter().map(|(key,value)|(key,value.to_string())).collect()
}
fn number(text: &str, min: f64, max: f64, required: bool) -> Result<Value, &'static str> {
    if text.trim().is_empty() {
        return if required { Err("wizard.invalid") } else { Ok(Value::Null) };
    }
    let value: f64 = text.trim().parse().map_err(|_| "wizard.invalid")?;
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err("wizard.invalid");
    }
    Ok(json!(value))
}
fn input(ui: &mut egui::Ui, cx: &Cx, key: &str, label: &str, text: &mut String, focus: &mut Option<String>) {
    ui.label(cx.t(label));
    let response = ui.add(egui::TextEdit::singleline(text).id(egui::Id::new(("bike-field", key))).desired_width(115.0));
    if focus.as_deref() == Some(key) {
        response.request_focus();
        response.scroll_to_me(None);
        *focus = None;
    }
}
impl BikeWizard {
    fn changed(&self, cx: &Cx) -> bool {
        self.source_changed || self.generation != cx.project.generation() || self.original != *cx.project.document()
    }
    fn step(&self) -> &str {
        self.state["draft"]["step"].as_str().unwrap_or_default()
    }
    fn perform(&mut self, cx: &mut Cx, body: Value, action: Action) {
        if self.pending.busy() {
            return;
        }
        self.error.clear();
        self.action = action;
        match cx.host.client(cx.tr) {
            Ok(client) => {
                let crate::host::HostState::Ready(ready) = cx.host.state() else {
                    self.error = cx.t("wizard.unavailable");
                    return;
                };
                self.pending.start(cx.egui, move || post(&client, &ready, &body));
            }
            Err(error) => self.error = error,
        }
    }
    fn start(&mut self, cx: &mut Cx) {
        if self.pending.busy() {
            return;
        }
        self.open = true;
        self.state = Value::Null;
        self.original = cx.project.document().clone();
        self.generation = cx.project.generation();
        self.source_changed = false;
        self.longtail = defaults();
        self.replacement = None;
        self.copied = false;
        self.perform(cx, json!({"action":"start","version":2}), Action::Update);
    }
    fn accept(&mut self, state: Value) {
        self.answers = state["draft"]["answers"].clone();
        for (key, fallback) in [
            ("use", state["summary"]["use"].clone()),
            ("topology", state["summary"]["topology"].clone()),
            ("name", json!("")),
            ("wheel_format", json!("406")),
            ("body_provenance", json!("self_measured")),
            ("posture", json!("none")),
        ] {
            if self.answers[key].is_null() {
                self.answers[key] = fallback;
            }
        }
        self.numbers.clear();
        for (prefix, fields) in [("body_", BODY), ("", AVATAR)] {
            for (key, _, _) in fields {
                let key = format!("{prefix}{key}");
                self.numbers.insert(key.clone(), self.answers[&key].as_f64().map_or(String::new(), |v| v.to_string()));
            }
        }
        if let Some(values) = state["summary"]["longtail"]["inputs"].as_object() {
            self.longtail = values
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(key, value)| (key.clone(), value.to_string()))
                .collect();
        }
        if let Some(values) = self.answers["longtail"].as_object() {
            for (key, value) in values {
                if !value.is_null() {
                    self.longtail.insert(key.clone(), value.to_string());
                }
            }
        }
        self.state = state;
    }
    fn patch(&mut self) -> Result<Option<Value>, &'static str> {
        match self.step() {
            "use" => {
                let name = self.answers["name"].as_str().unwrap_or_default().trim();
                if name.chars().count() > 120 {
                    return Err("wizard.invalid");
                }
                let mut patch = json!({"use":self.answers["use"],"name":if name.is_empty(){Value::Null}else{json!(name)},"wheel_format":Value::Null,"longtail":Value::Null});
                if self.answers["use"] == "minivelo" {
                    patch["wheel_format"] = self.answers["wheel_format"].clone();
                }
                if self.answers["use"] == "longtail" {
                    let mut values = json!({});
                    for fields in [TIRES, DECK, GEOMETRY, LOAD] {
                        for (key, min, max) in fields {
                            match number(self.longtail.get(*key).map_or("", String::as_str), *min, *max, fields != LOAD)
                            {
                                Ok(value) => {
                                    if !value.is_null() {
                                        values[*key] = value;
                                    }
                                }
                                Err(key_error) => {
                                    self.focus = Some((*key).into());
                                    return Err(key_error);
                                }
                            }
                        }
                    }
                    for side in ["front_bsd", "rear_bsd"] {
                        values[side] = number(self.longtail.get(side).map_or("", String::as_str), 406., 622., true)?;
                    }
                    patch["longtail"] = values;
                }
                Ok(Some(patch))
            }
            "topology" => Ok(Some(
                json!({"topology":if self.answers["topology"]==self.state["summary"]["topology_default"] {Value::Null}else{self.answers["topology"].clone()}}),
            )),
            "rider" => {
                let mut patch = json!({});
                for (prefix, fields) in [("body_", BODY), ("", AVATAR)] {
                    for (key, min, max) in fields {
                        let key = format!("{prefix}{key}");
                        match number(self.numbers.get(&key).map_or("", String::as_str), *min, *max, false) {
                            Ok(value) => patch[&key] = value,
                            Err(error) => {
                                self.focus = Some(key);
                                return Err(error);
                            }
                        }
                    }
                }
                let count = AVATAR.iter().filter(|(key, _, _)| !patch[*key].is_null()).count();
                if count != 0 && count != AVATAR.len() {
                    self.focus =
                        AVATAR.iter().find(|(key, _, _)| patch[*key].is_null()).map(|(key, _, _)| (*key).into());
                    return Err("bikeWizard.riderIncomplete");
                }
                patch["body_provenance"] = if BODY.iter().any(|(key, _, _)| !patch[format!("body_{key}")].is_null()) {
                    self.answers["body_provenance"].clone()
                } else {
                    Value::Null
                };
                Ok(Some(patch))
            }
            "posture" => Ok(Some(
                json!({"posture":if self.answers["posture"]=="none"{Value::Null}else{self.answers["posture"].clone()}}),
            )),
            _ => Ok(None),
        }
    }
    fn update(&mut self, cx: &mut Cx, direction: &str, include: bool, action: Action) {
        let mut body = json!({"action":"update","draft":self.state["draft"],"move":direction});
        if include {
            match self.patch() {
                Ok(Some(patch)) => body["answers"] = patch,
                Ok(None) => {}
                Err(key) => {
                    self.error = cx.t(key);
                    return;
                }
            }
        }
        self.perform(cx, body, action);
    }
    fn confirm(&mut self, cx: &mut Cx) {
        if self.changed(cx) {
            self.error = cx.t("wizard.projectChanged");
            return;
        }
        self.perform(cx, json!({"action":"confirm","draft":self.state["draft"]}), Action::Confirm);
    }
    fn copy(&mut self) {
        let rider = &self.original["rider"];
        for (key, _, _) in BODY {
            self.numbers.insert(
                format!("body_{key}"),
                rider["body_measurements"][*key].as_f64().map_or(String::new(), |v| v.to_string()),
            );
        }
        self.answers["body_provenance"] =
            rider["body_measurements"]["provenance"].as_str().map_or(json!("self_measured"), |v| json!(v));
        if !rider["posture_preference"].is_null() {
            self.answers["posture"] = rider["posture_preference"].clone();
        }
        if rider.is_object() && rider["avatar_basis"] != "example" {
            for (key, _, _) in AVATAR {
                self.numbers.insert((*key).into(), rider[*key].as_f64().map_or(String::new(), |v| v.to_string()));
            }
        }
        self.copied = true;
    }
    fn longtail_form(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        ui.label(cx.t("bikeWizard.longtail.scope"));
        for (label, fields) in [
            ("longtail.wheels", TIRES),
            ("longtail.deck", DECK),
            ("longtail.geometry", GEOMETRY),
            ("longtail.load", LOAD),
        ] {
            egui::CollapsingHeader::new(cx.t(label)).default_open(true).show(ui, |ui| {
                if fields == TIRES {
                    for key in ["front_bsd", "rear_bsd"] {
                        let value = self.longtail.entry(key.into()).or_default();
                        super::preferences::choice(
                            ui,
                            cx,
                            &format!("longtail.field.{key}"),
                            value,
                            &[
                                ("406", "406 mm"),
                                ("451", "451 mm"),
                                ("507", "507 mm"),
                                ("559", "559 mm"),
                                ("584", "584 mm"),
                                ("622", "622 mm"),
                            ],
                        );
                    }
                }
                egui::Grid::new(label).num_columns(2).show(ui, |ui| {
                    for (key, _, _) in fields {
                        input(
                            ui,
                            cx,
                            key,
                            &format!("longtail.field.{key}"),
                            self.longtail.entry((*key).into()).or_default(),
                            &mut self.focus,
                        );
                        ui.end_row();
                    }
                });
            });
        }
    }
    fn uses(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        ui.label(cx.t("project.name"));
        let mut name = self.answers["name"].as_str().unwrap_or_default().to_string();
        ui.add(
            egui::TextEdit::singleline(&mut name)
                .char_limit(120)
                .hint_text(self.state["summary"]["name"].as_str().unwrap_or_default()),
        );
        self.answers["name"] = json!(name);
        let mut selected = self.answers["use"].as_str().unwrap_or_default().to_string();
        for (group, enabled) in [("uses", true), ("unavailable_uses", false)] {
            if let Some(uses) = self.state[group].as_array() {
                for value in uses {
                    if let Some(id) = value.as_str() {
                        let family = self.state["special_frames"]["families"]
                            .as_array()
                            .and_then(|fs| fs.iter().find(|f| f["id"] == id));
                        let label = family
                            .and_then(|f| f["label_key"].as_str())
                            .map_or_else(|| format!("bikeWizard.use.{id}"), str::to_string);
                        let help = family.and_then(|f| f["description_key"].as_str()).map_or_else(
                            || format!("bikeWizard.use.{id}{}", if enabled { "Hint" } else { "Unavailable" }),
                            str::to_string,
                        );
                        ui.add_enabled_ui(enabled, |ui| {
                            ui.radio_value(&mut selected, id.to_string(), cx.t(&label));
                            ui.weak(cx.t(&help));
                        });
                    }
                }
            }
        }
        self.answers["use"] = json!(selected);
        match selected.as_str() {
            "minivelo" => {
                let mut wheel = self.answers["wheel_format"].as_str().unwrap_or("406").to_string();
                super::preferences::choice(
                    ui,
                    cx,
                    "bikeWizard.wheelLegend",
                    &mut wheel,
                    &[("406", "bikeWizard.wheel.406"), ("451", "bikeWizard.wheel.451")],
                );
                self.answers["wheel_format"] = json!(wheel);
                ui.weak(cx.t("bikeWizard.miniveloNote"));
            }
            "longtail" => self.longtail_form(ui, cx),
            "tandem" | "long_john" => {
                ui.label(cx.t(&format!("bikeWizard.special.{selected}")));
            }
            _ => {}
        }
    }
    fn summary(&self, ui: &mut egui::Ui, cx: &Cx) {
        let s = &self.state["summary"];
        let topology = self.state["special_frames"]["variants"]
            .as_array()
            .and_then(|vs| vs.iter().find(|v| v["id"] == s["topology"]))
            .and_then(|v| v["label_key"].as_str())
            .unwrap_or_default();
        let mut rows = vec![
            ("project.name", s["name"].as_str().unwrap_or_default().into()),
            ("bikeWizard.summary.use", cx.t(&format!("bikeWizard.use.{}", s["use"].as_str().unwrap_or_default()))),
            ("project.initialGeometry", cx.t(&format!("preset.{}", s["preset"].as_str().unwrap_or_default()))),
            ("panel.topology", cx.t(topology)),
        ];
        for (key, field) in [
            ("wizard.frontBsd", "front_bsd_mm"),
            ("wizard.rearBsd", "rear_bsd_mm"),
            ("wizard.reach", "reach_mm"),
            ("wizard.stack", "stack_mm"),
        ] {
            rows.push((
                key,
                format!(
                    "{} mm",
                    super::text::number(
                        s[field].as_f64().unwrap_or_default(),
                        if field.ends_with("bsd_mm") { 0 } else { 1 },
                        cx.tr.language()
                    )
                ),
            ));
        }
        if s["minivelo"].is_object() {
            for (key, field) in
                [("metrics.bbHeight", "bb_height_mm"), ("bikeWizard.minivelo.clearance", "min_clearance_mm")]
            {
                rows.push((
                    key,
                    format!(
                        "{} mm",
                        super::text::number(s["minivelo"][field].as_f64().unwrap_or_default(), 1, cx.tr.language())
                    ),
                ));
            }
        }
        if s["longtail"].is_object() {
            rows.push((
                "bikeWizard.longtail.members",
                s["longtail"]["member_ids"].as_array().map_or(0, Vec::len).to_string(),
            ));
            rows.push((
                "longtail.metric.clearance",
                format!(
                    "{} mm",
                    super::text::number(
                        s["longtail"]["clearance_mm"].as_f64().unwrap_or_default(),
                        1,
                        cx.tr.language()
                    )
                ),
            ));
        }
        if let Some(study) = s["special_study"].as_str() {
            rows.push((
                "bikeWizard.summary.study",
                cx.t(if study == "tandem" { "special.tandem.entry" } else { "special.bakfiets.entry" }),
            ));
        } else {
            let body = &s["body_measurements"];
            rows.push((
                "bikeWizard.summary.body",
                if body.is_object() {
                    BODY.iter()
                        .filter_map(|(key, _, _)| {
                            body[*key]
                                .as_f64()
                                .map(|v| format!("{} {v:.0} mm", cx.t(&format!("riderProfile.field.{key}"))))
                        })
                        .chain(std::iter::once(cx.t(&format!(
                            "riderProfile.provenance.{}",
                            body["provenance"].as_str().unwrap_or_default()
                        ))))
                        .collect::<Vec<_>>()
                        .join(" · ")
                } else {
                    cx.t("bikeWizard.summary.none")
                },
            ));
            rows.push((
                "bikeWizard.summary.posture",
                cx.t(&s["posture_preference"]
                    .as_str()
                    .map_or("riderProfile.posture.none".into(), |id| format!("bikeWizard.posture.{id}"))),
            ));
            rows.push((
                "bikeWizard.summary.avatar",
                if s["avatar"].is_null() {
                    cx.t("bikeWizard.summary.none")
                } else if s["avatar_basis"] == "example" {
                    cx.t("riderProfile.avatar.example")
                } else {
                    AVATAR
                        .iter()
                        .map(|(key, _, _)| {
                            format!(
                                "{} {:.0} mm",
                                cx.t(&format!("fit.axis.{key}")),
                                s["avatar"][*key].as_f64().unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" · ")
                },
            ));
            rows.push((
                "bikeWizard.summary.document",
                cx.t(if s["rider_saved"] == true { "bikeWizard.summary.assembly" } else { "bikeWizard.summary.frame" }),
            ));
        }
        egui::Grid::new("bike-summary").striped(true).show(ui, |ui| {
            for (key, value) in rows {
                ui.label(cx.t(key));
                ui.label(value);
                ui.end_row();
            }
        });
        if s["use"] == "minivelo" {
            ui.label(cx.t("bikeWizard.miniveloNote"));
            ui.weak(cx.t("bikeWizard.review.minivelo"));
        }
        if let Some(study) = s["special_study"].as_str() {
            ui.label(cx.t(&format!("bikeWizard.review.{study}")));
        } else {
            ui.label(cx.t("bikeWizard.review.posture"));
        }
        if cx.project.is_modified() {
            ui.label(cx.t("project.discardNotice"));
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("bikeWizard.intro"));
        if self.state.is_null() {
            if ui.button(cx.t("wizard.retry")).clicked() {
                self.perform(cx, json!({"action":"start","version":2}), Action::Update);
            }
            return;
        }
        let step = self.step().to_string();
        let steps = self.state["steps"].as_array().cloned().unwrap_or_default();
        let position = steps.iter().position(|v| v == &step).unwrap_or_default() + 1;
        ui.heading(cx.tr.f(
            "bikeWizard.stepOf",
            &[
                ("n", &position.to_string()),
                ("total", &steps.len().to_string()),
                ("name", &cx.t(&format!("bikeWizard.step.{step}"))),
            ],
        ));
        match step.as_str() {
            "use" => self.uses(ui, cx),
            "topology" => {
                let mut topology = self.answers["topology"].as_str().unwrap_or_default().to_string();
                if let Some(variants) = self.state["special_frames"]["variants"].as_array() {
                    for v in variants {
                        ui.radio_value(
                            &mut topology,
                            v["id"].as_str().unwrap_or_default().into(),
                            cx.t(v["label_key"].as_str().unwrap_or_default()),
                        );
                    }
                }
                self.answers["topology"] = json!(topology);
                let default = self.state["special_frames"]["variants"]
                    .as_array()
                    .and_then(|vs| vs.iter().find(|v| v["id"] == self.state["summary"]["topology_default"]))
                    .and_then(|v| v["label_key"].as_str())
                    .unwrap_or_default();
                ui.label(cx.tr.f(
                    "bikeWizard.topologyDefault",
                    &[
                        (
                            "use",
                            &cx.t(&format!(
                                "bikeWizard.use.{}",
                                self.state["summary"]["use"].as_str().unwrap_or_default()
                            )),
                        ),
                        ("name", &cx.t(default)),
                    ],
                ));
                ui.weak(cx.t("special.catalog.variantHelp"));
            }
            "rider" => {
                ui.label(cx.t("bikeWizard.bodyHelp"));
                ui.weak(cx.t("riderProfile.protocol"));
                let rider = &self.original["rider"];
                let can_copy = rider.is_object()
                    && (rider["body_measurements"].is_object()
                        || rider["posture_preference"].is_string()
                        || rider["avatar_basis"] != "example");
                if can_copy {
                    if ui.button(cx.t("bikeWizard.copyProfile")).clicked() {
                        self.copy();
                    }
                    ui.weak(cx.t("bikeWizard.copyHelp"));
                }
                if self.copied {
                    ui.weak(cx.t("bikeWizard.copied"));
                }
                for (key, _, _) in BODY {
                    let id = format!("body_{key}");
                    ui.horizontal(|ui| {
                        input(
                            ui,
                            cx,
                            &id,
                            &format!("riderProfile.field.{key}"),
                            self.numbers.entry(id.clone()).or_default(),
                            &mut self.focus,
                        )
                    });
                    ui.weak(cx.t(&format!("riderProfile.method.{key}")));
                }
                let mut provenance = self.answers["body_provenance"].as_str().unwrap_or("self_measured").to_string();
                super::preferences::choice(
                    ui,
                    cx,
                    "riderProfile.provenance",
                    &mut provenance,
                    &[
                        ("self_measured", "riderProfile.provenance.self_measured"),
                        ("assisted", "riderProfile.provenance.assisted"),
                        ("fitter", "riderProfile.provenance.fitter"),
                    ],
                );
                self.answers["body_provenance"] = json!(provenance);
                // Open when validation focuses an incomplete avatar or copied values are present.
                let expand = self.focus.as_ref().is_some_and(|f| !f.starts_with("body_"))
                    || AVATAR.iter().any(|(key, _, _)| self.numbers.get(*key).is_some_and(|v| !v.is_empty()));
                egui::CollapsingHeader::new(cx.t("bikeWizard.avatarLegend"))
                    .open(if expand { Some(true) } else { None })
                    .show(ui, |ui| {
                        ui.weak(cx.t("bikeWizard.avatarHelp"));
                        egui::Grid::new("bike-avatar").num_columns(2).show(ui, |ui| {
                            for (key, _, _) in AVATAR {
                                input(
                                    ui,
                                    cx,
                                    key,
                                    &format!("fit.axis.{key}"),
                                    self.numbers.entry((*key).into()).or_default(),
                                    &mut self.focus,
                                );
                                ui.end_row();
                            }
                        });
                    });
            }
            "posture" => {
                ui.label(cx.t("bikeWizard.postureHelp"));
                let mut posture = self.answers["posture"].as_str().unwrap_or("none").to_string();
                for id in ["none", "aero", "sport", "endurance", "upright"] {
                    ui.radio_value(
                        &mut posture,
                        id.into(),
                        cx.t(&if id == "none" {
                            "riderProfile.posture.none".into()
                        } else {
                            format!("bikeWizard.posture.{id}")
                        }),
                    );
                    ui.weak(cx.t(&format!("bikeWizard.posture.{id}Hint")));
                }
                self.answers["posture"] = json!(posture);
            }
            "review" => self.summary(ui, cx),
            _ => {}
        }
        ui.horizontal(|ui| {
            if !self.state["previous_step"].is_null() && ui.button(cx.t("wizard.back")).clicked() {
                self.update(cx, "back", false, Action::Update);
            }
            if step == "review" {
                if ui.button(cx.t("bikeWizard.confirm")).clicked() {
                    self.confirm(cx);
                }
            } else if ui.button(cx.t("wizard.next")).clicked() {
                self.update(cx, "next", true, Action::Update);
            }
        });
        egui::CollapsingHeader::new(cx.t("wizard.draft")).show(ui, |ui| {
            ui.weak(cx.t("wizard.draftHelp"));
            if ui.button(cx.t("wizard.export")).clicked() {
                self.update(cx, "stay", true, Action::Export);
            }
            if ui.button(cx.t("wizard.import")).clicked() {
                if let Some(path) = super::files::open_json(cx) {
                    match super::files::read_limited(&path, 512_000)
                        .and_then(|b| super::files::parse_json(&b).map_err(|_| "wizard.invalidDraft"))
                    {
                        Ok(draft) if draft["wizard_version"] == 2 => {
                            self.perform(cx, json!({"action":"resume","draft":draft}), Action::Update)
                        }
                        _ => self.error = cx.t("wizard.invalidDraft"),
                    }
                }
            }
        });
    }
}
impl Area for BikeWizard {
    fn id(&self) -> &'static str {
        "bike-wizard"
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("bikeWizard.entry")).clicked() {
            self.start(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id)if id==self.id()) {
            self.start(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.open && self.changed(cx) {
            self.source_changed = true;
        }
        if let Some(result) = self.pending.take() {
            match result {
                Ok(result) => {
                    match self.action {
                        Action::Confirm => {
                            if self.changed(cx) {
                                self.error = cx.t("wizard.projectChanged");
                                return;
                            }
                            self.replacement = Some(result["document"].clone());
                            cx.request(Request::ReplaceProject {
                                unsaved: true,
                                document: result["document"].clone(),
                                message: Some(cx.t("project.created")),
                            });
                        }
                        Action::Export => {
                            if let Err(error) =
                                super::files::save_json(cx, &result["draft"], "bikecraft-bike-wizard-draft.json")
                            {
                                self.error = error;
                            }
                        }
                        _ => {}
                    }
                    self.accept(result);
                }
                Err(error) => {
                    if self.answers["use"] == "longtail" {
                        self.focus = Some(
                            if error.detail.contains("long-john")
                                || error.detail.contains("ahead of the bottom bracket")
                            {
                                "deck_front_from_axle_mm"
                            } else if error.detail.contains("thickness") {
                                "deck_thickness_mm"
                            } else {
                                "deck_top_from_axle_mm"
                            }
                            .into(),
                        );
                    }
                    self.error = cx.t(error.key);
                }
            }
        }
    }
    fn project_replaced(&mut self, cx: &mut Cx) {
        if self.replacement.as_ref() == Some(cx.project.document()) {
            self.replacement = None;
            self.open = false;
            if let Some(kind) = self.state["summary"]["special_study"].as_str() {
                cx.request(Request::Open(if kind == "long_john" { "bakfiets".into() } else { kind.into() }));
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let committing = self.pending.busy() && matches!(self.action, Action::Confirm);
        if !committing && cx.egui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
            self.pending = Pending::default();
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("bikeWizard.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .default_width(680.0)
            .default_height(740.0)
            .collapsible(false)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().max_height(670.0).auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_enabled_ui(!self.pending.busy(), |ui| self.form(ui, cx));
                    if self.pending.busy() {
                        ui.spinner();
                        cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    }
                    if ui.add_enabled(!committing, egui::Button::new(cx.t("common.cancel"))).clicked() {
                        self.open = false;
                    }
                });
            });
        if !committing {
            self.open &= open;
        }
        if !self.open {
            self.pending = Pending::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::Harness;
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    fn rejected_drafts_and_service_failures_have_distinct_studio_recovery_messages() {
        for (status, key) in [(422, "wizard.invalid"), (503, "wizard.unavailable")] {
            let error = Failure::response(crate::service::Response {
                status,
                body: br#"{"error":"long-john deck ahead of the bottom bracket"}"#.to_vec(),
            })
            .unwrap_err();
            assert_eq!(error.key, key);
            assert!(error.detail.contains("long-john"));
        }
        assert_eq!(
            Failure::response(crate::service::Response { status: 200, body: b"not JSON".to_vec() }).unwrap_err().key,
            "wizard.unavailable"
        );
    }
    fn state(step: &str) -> Value {
        json!({"draft":{"step":step,"answers":{}},"summary":{"use":"road","topology":"diamond","topology_default":"diamond"}})
    }
    #[test]
    fn fields_validate_without_inventing_body_avatar_or_posture() {
        let mut wizard = BikeWizard::default();
        wizard.accept(state("rider"));
        let patch = wizard.patch().unwrap().unwrap();
        assert!(patch.as_object().unwrap().values().all(Value::is_null));
        wizard.numbers.insert("body_height_mm".into(), "1800".into());
        let patch = wizard.patch().unwrap().unwrap();
        assert_eq!(patch["body_height_mm"], 1800.);
        assert_eq!(patch["body_provenance"], "self_measured");
        assert!(patch["thigh_mm"].is_null());
        wizard.numbers.insert("thigh_mm".into(), "450".into());
        assert_eq!(wizard.patch().unwrap_err(), "bikeWizard.riderIncomplete");
        assert_eq!(wizard.focus.as_deref(), Some("shank_mm"));
        for (key, min, max) in AVATAR {
            wizard.numbers.insert((*key).into(), ((min + max) / 2.).to_string());
        }
        assert!(wizard.patch().is_ok());
        for value in ["NaN", "inf", "-1", "bad", "2301"] {
            wizard.numbers.insert("body_height_mm".into(), value.into());
            assert!(wizard.patch().is_err());
        }
        wizard.accept(state("topology"));
        assert!(wizard.patch().unwrap().unwrap()["topology"].is_null());
        wizard.accept(state("posture"));
        assert!(wizard.patch().unwrap().unwrap()["posture"].is_null());
    }
    #[test]
    fn copying_profile_is_explicit_and_example_avatar_is_never_promoted_to_measurements() {
        let mut wizard = BikeWizard {
            original: json!({"rider":{"avatar_basis":"example","thigh_mm":450,"body_measurements":{"height_mm":1800,"provenance":"fitter"},"posture_preference":"endurance"}}),
            ..Default::default()
        };
        wizard.accept(state("rider"));
        assert!(wizard.patch().unwrap().unwrap()["body_height_mm"].is_null());
        wizard.copy();
        let patch = wizard.patch().unwrap().unwrap();
        assert_eq!(patch["body_height_mm"], 1800.);
        assert_eq!(patch["body_provenance"], "fitter");
        assert!(patch["thigh_mm"].is_null());
        assert_eq!(wizard.answers["posture"], "endurance");
    }
    #[test]
    fn longtail_fields_use_exact_wizard_limits_and_focus_the_invalid_field() {
        let mut wizard = BikeWizard { longtail: defaults(), ..Default::default() };
        wizard.accept(state("use"));
        wizard.answers["use"] = json!("longtail");
        let patch = wizard.patch().unwrap().unwrap();
        assert_eq!(patch["longtail"]["front_bsd"], 559.);
        assert!(patch["longtail"]["load_width_mm"].is_null());
        wizard.longtail.insert("deck_thickness_mm".into(), "5".into());
        assert!(wizard.patch().is_err());
        assert_eq!(wizard.focus.as_deref(), Some("deck_thickness_mm"));
        wizard.longtail.insert("deck_thickness_mm".into(), "6".into());
        assert!(wizard.patch().is_ok());
    }
    #[test]
    fn all_literal_form_and_dynamic_field_texts_exist_in_six_languages() {
        use crate::i18n::{I18n, LANGUAGES};
        let mut keys = Vec::new();
        for source in [
            include_str!("bike_wizard.rs"),
            include_str!("family.rs"),
            include_str!("beam.rs"),
            include_str!("longtail.rs"),
            include_str!("power.rs"),
            include_str!("share.rs"),
            include_str!("templates.rs"),
            include_str!("remote.rs"),
            include_str!("cad_preview.rs"),
            include_str!("connectivity.rs"),
        ] {
            for key in source.split("#[cfg(test)]").next().unwrap().split('"').skip(1).step_by(2) {
                if key.chars().next().is_some_and(char::is_alphabetic)
                    && key.contains('.')
                    && !key.contains(['{', ' ', '\n', '/', '\\'])
                    && !key.starts_with("project.")
                    && !key.starts_with("assembly.")
                    && !key.starts_with("component.")
                    && !["power.housingPreset", "power.batteryPreset"].contains(&key)
                    && !key.ends_with(".json")
                    && !key.ends_with(".rs")
                    && !key.ends_with(".solidcraft")
                    && !key.ends_with(".bikecraft-share")
                    && !key.ends_with(".svg")
                    && !key.ends_with(".step")
                    && !key.starts_with("bikecraft.")
                {
                    keys.push(key.to_string());
                }
            }
        }
        for fields in [BODY] {
            for (key, _, _) in fields {
                for prefix in ["riderProfile.field", "riderProfile.method"] {
                    keys.push(format!("{prefix}.{key}"));
                }
            }
        }
        for (key, _, _) in AVATAR {
            keys.push(format!("fit.axis.{key}"));
        }
        for fields in [TIRES, DECK, GEOMETRY, LOAD] {
            for (key, _, _) in fields {
                keys.push(format!("longtail.field.{key}"));
            }
        }
        for key in keys {
            assert!(I18n::has(&key), "Missing {key}");
            for (lang, _) in LANGUAGES {
                assert_ne!(I18n::new(lang).t(&key), key);
            }
        }
    }
    fn wait(h: &mut Harness, wizard: &mut BikeWizard) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while wizard.pending.busy() {
            h.cx(|cx| wizard.poll(cx));
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(wizard.error.is_empty(), "{}", wizard.error);
    }
    fn next(h: &mut Harness, wizard: &mut BikeWizard) {
        h.cx(|cx| wizard.update(cx, "next", true, Action::Update));
        wait(h, wizard);
    }
    fn replace(h: &mut Harness, wizard: &mut BikeWizard) {
        let Request::ReplaceProject { document, .. } = h.requests.remove(0) else {
            panic!("Expected guarded replacement");
        };
        h.project.replace(document, None).unwrap();
        h.cx(|cx| wizard.project_replaced(cx));
        assert!(!wizard.open);
    }
    #[test]
    #[ignore = "Requires isolated desktop folders and the current local host runtime"]
    fn real_bike_wizard_all_families_variants_minivelo_clearance_and_portable_longtail() {
        let mut h = Harness::start();
        let mut wizard = BikeWizard::default();
        for family in ["tandem", "long_john", "longtail"] {
            for variant in ["diamond", "step-through", "mixte", "branched"] {
                let before = h.project.document().clone();
                h.cx(|cx| wizard.start(cx));
                wait(&mut h, &mut wizard);
                wizard.answers["use"] = json!(family);
                wizard.answers["name"] = json!(format!("Native {family} {variant}"));
                next(&mut h, &mut wizard);
                assert_eq!(wizard.step(), "topology");
                wizard.answers["topology"] = json!(variant);
                next(&mut h, &mut wizard);
                while wizard.step() != "review" {
                    next(&mut h, &mut wizard);
                }
                assert_eq!(h.project.document(), &before);
                assert!(h.requests.is_empty());
                let draft = wizard.state["draft"].clone();
                h.cx(|cx| wizard.perform(cx, json!({"action":"resume","draft":draft}), Action::Update));
                wait(&mut h, &mut wizard);
                h.cx(|cx| wizard.confirm(cx));
                wait(&mut h, &mut wizard);
                replace(&mut h, &mut wizard);
                let saved = h.project.document().clone();
                let serialized = serde_json::to_vec(&saved).unwrap();
                h.project.replace(serde_json::from_slice(&serialized).unwrap(), None).unwrap();
                assert_eq!(h.project.document(), &saved);
                if family == "longtail" {
                    assert!(saved["special_frame"].is_null());
                    assert!(saved["geometry"]["longtail"].is_object());
                    assert!(h.requests.is_empty());
                    assert!(wizard.state["summary"]["longtail"]["member_ids"].as_array().unwrap().len() > 5);
                } else {
                    assert_eq!(saved["special_frame"]["family"], family);
                    assert_eq!(saved["special_frame"]["variant"], variant);
                    assert!(
                        matches!(h.requests.pop(),Some(Request::Open(id))if id==if family=="tandem"{"tandem"}else{"bakfiets"})
                    );
                }
            }
        }
        for wheel in ["406", "451"] {
            h.cx(|cx| wizard.start(cx));
            wait(&mut h, &mut wizard);
            wizard.answers["use"] = json!("minivelo");
            wizard.answers["wheel_format"] = json!(wheel);
            next(&mut h, &mut wizard);
            while wizard.step() != "review" {
                next(&mut h, &mut wizard);
            }
            assert!(wizard.state["summary"]["minivelo"]["min_clearance_mm"].as_f64().unwrap() >= 50.);
            assert_eq!(wizard.state["summary"]["front_bsd_mm"].as_f64().unwrap(), wheel.parse::<f64>().unwrap());
            h.cx(|cx| wizard.confirm(cx));
            wait(&mut h, &mut wizard);
            replace(&mut h, &mut wizard);
            assert!(h.project.document()["rider"].is_null());
        }
        h.cx(|cx| wizard.start(cx));
        wait(&mut h, &mut wizard);
        next(&mut h, &mut wizard);
        next(&mut h, &mut wizard);
        assert_eq!(wizard.step(), "rider");
        wizard.numbers.insert("body_height_mm".into(), "1810".into());
        next(&mut h, &mut wizard);
        wizard.answers["posture"] = json!("sport");
        next(&mut h, &mut wizard);
        assert_eq!(wizard.state["summary"]["avatar_basis"], "example");
        h.cx(|cx| wizard.confirm(cx));
        wait(&mut h, &mut wizard);
        replace(&mut h, &mut wizard);
        assert_eq!(h.project.document()["rider"]["body_measurements"]["height_mm"], 1810.);
        assert_eq!(h.project.document()["rider"]["posture_preference"], "sport");
        h.cx(|cx| wizard.start(cx));
        wait(&mut h, &mut wizard);
        while wizard.step() != "review" {
            next(&mut h, &mut wizard);
        }
        let before = h.project.document().clone();
        h.project.apply(json!({"name":"Changed during draft"}), None).unwrap();
        h.cx(|cx| wizard.confirm(cx));
        assert!(wizard.error.contains("changed"));
        assert!(h.requests.is_empty());
        assert_ne!(h.project.document(), &before);
    }
}
