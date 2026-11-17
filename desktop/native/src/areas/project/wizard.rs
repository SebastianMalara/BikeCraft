//! The portable version 1 new-project wizard. Drafts never edit the open project.
use crate::area::{Area, Bar, Cx, Pending, Request};
use eframe::egui;
use serde_json::{json, Value};

#[derive(Clone, Copy)]
enum Action {
    Update,
    Export,
    Confirm,
    Resume,
    Start,
}

pub struct Wizard {
    open: bool,
    state: Option<Value>,
    original: Value,
    generation: u64,
    pending: Pending<Result<Value, String>>,
    action: Action,
    answers: Value,
    reach: String,
    stack: String,
    error: String,
}

impl Default for Wizard {
    fn default() -> Self {
        Self {
            open: false,
            state: None,
            original: Value::Null,
            generation: 0,
            pending: Pending::default(),
            action: Action::Start,
            answers: json!({}),
            reach: String::new(),
            stack: String::new(),
            error: String::new(),
        }
    }
}

fn optional_number(text: &str) -> Result<Value, &'static str> {
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    let number: f64 = text.trim().parse().map_err(|_| "wizard.invalid")?;
    if !number.is_finite() || number <= 0.0 {
        return Err("wizard.invalid");
    }
    Ok(json!(number))
}

impl Wizard {
    fn start(&mut self, cx: &mut Cx) {
        if self.pending.busy() {
            return;
        }
        self.open = true;
        self.state = None;
        self.original = cx.project.document().clone();
        self.generation = cx.project.generation();
        self.perform(cx, json!({"action":"start"}), Action::Start);
    }
    fn perform(&mut self, cx: &mut Cx, body: Value, action: Action) {
        self.error.clear();
        match cx.host.client(cx.tr) {
            Ok(client) => {
                self.action = action;
                self.pending.start(cx.egui, move || client.post("/api/project-wizard", &body));
            }
            Err(error) => self.error = error,
        }
    }
    fn changed(&self, cx: &Cx) -> bool {
        cx.project.generation() != self.generation || cx.project.document() != &self.original
    }
    fn step(&self) -> &str {
        self.state.as_ref().and_then(|s| s["draft"]["step"].as_str()).unwrap_or_default()
    }
    fn patch(&self) -> Result<Option<Value>, &'static str> {
        Ok(match self.step() {
            "preset" => {
                let name = self.answers["name"].as_str().unwrap_or_default().trim();
                if name.chars().count() > 120 {
                    return Err("wizard.invalid");
                }
                Some(
                    json!({"preset":self.answers["preset"],"name": if name.is_empty() { Value::Null } else { json!(name) }}),
                )
            }
            "wheels" => Some(json!({"wheel_format":self.answers["wheel_format"]})),
            "geometry" => {
                let reach = optional_number(&self.reach)?;
                let stack = optional_number(&self.stack)?;
                if reach.as_f64().is_some_and(|v| !(100.0..=700.0).contains(&v))
                    || stack.as_f64().is_some_and(|v| !(200.0..=1000.0).contains(&v))
                {
                    return Err("wizard.invalid");
                }
                Some(json!({"reach_mm":reach,"stack_mm":stack}))
            }
            _ => None,
        })
    }
    fn update(&mut self, cx: &mut Cx, direction: &str, include_answers: bool, action: Action) {
        let Some(state) = &self.state else {
            return;
        };
        let mut body = json!({"action":"update","draft":state["draft"],"move":direction});
        if include_answers {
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
    fn accept_state(&mut self, state: Value) {
        self.answers = state["draft"]["answers"].clone();
        let summary = &state["summary"];
        if self.answers["preset"].is_null() {
            self.answers["preset"] = summary["preset"].clone();
        }
        if self.answers["name"].is_null() {
            self.answers["name"] = json!("");
        }
        if self.answers["wheel_format"].is_null() {
            self.answers["wheel_format"] = json!("preset");
        }
        self.reach = self.answers["reach_mm"].as_f64().map_or(String::new(), |v| v.to_string());
        self.stack = self.answers["stack_mm"].as_f64().map_or(String::new(), |v| v.to_string());
        self.state = Some(state);
    }
    fn import_draft(&mut self, cx: &mut Cx) {
        if let Some(path) = super::files::open_json(cx) {
            let draft =
                super::files::read_limited(&path, 512_000).ok().and_then(|bytes| super::files::parse_json(&bytes).ok());
            match draft {
                Some(draft) if draft["wizard_version"] == 1 => {
                    self.perform(cx, json!({"action":"resume","draft":draft}), Action::Resume)
                }
                _ => self.error = cx.t("wizard.invalidDraft"),
            }
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("wizard.intro"));
        if self.state.is_none() {
            if ui.button(cx.t("wizard.retry")).clicked() {
                self.perform(cx, json!({"action":"start"}), Action::Start);
            }
            if ui.button(cx.t("wizard.import")).clicked() {
                self.import_draft(cx);
            }
            return;
        }
        let step = self.step().to_string();
        ui.heading(cx.t(&format!("wizard.step.{step}")));
        match step.as_str() {
            "preset" => {
                ui.label(cx.t("project.name"));
                let mut name = self.answers["name"].as_str().unwrap_or_default().to_string();
                let hint = self.state.as_ref().unwrap()["summary"]["name"].as_str().unwrap_or_default();
                ui.add(egui::TextEdit::singleline(&mut name).char_limit(120).hint_text(hint));
                self.answers["name"] = json!(name);
                let mut preset = self.answers["preset"].as_str().unwrap_or("blank").to_string();
                let presets = cx.project.presets();
                let labels = presets.iter().map(|(id, _)| (id.as_str(), format!("preset.{id}"))).collect::<Vec<_>>();
                let choices = labels.iter().map(|(id, label)| (*id, label.as_str())).collect::<Vec<_>>();
                super::preferences::choice(ui, cx, "project.initialGeometry", &mut preset, &choices);
                self.answers["preset"] = json!(preset);
            }
            "wheels" => {
                let mut wheel = self.answers["wheel_format"].as_str().unwrap_or("preset").to_string();
                super::preferences::choice(
                    ui,
                    cx,
                    "wizard.wheels",
                    &mut wheel,
                    &[
                        ("preset", "wizard.presetWheels"),
                        ("700c", "700C · 622 mm"),
                        ("650b", "650B · 584 mm"),
                        ("26", "26″ · 559 mm"),
                    ],
                );
                self.answers["wheel_format"] = json!(wheel);
            }
            "geometry" => {
                ui.weak(cx.t("wizard.geometryHelp"));
                let summary = &self.state.as_ref().unwrap()["summary"];
                for (key, text) in [("reach", &mut self.reach), ("stack", &mut self.stack)] {
                    ui.horizontal(|ui| {
                        ui.label(cx.t(&format!("wizard.{key}")));
                        ui.add(
                            egui::TextEdit::singleline(text)
                                .hint_text(summary[format!("{key}_mm")].to_string())
                                .desired_width(110.0),
                        );
                    });
                }
            }
            "review" => {
                let summary = &self.state.as_ref().unwrap()["summary"];
                egui::Grid::new("wizard-summary").striped(true).show(ui, |ui| {
                    for (key, value) in [
                        ("project.name", summary["name"].as_str().unwrap_or_default().to_string()),
                        (
                            "project.initialGeometry",
                            cx.t(&format!("preset.{}", summary["preset"].as_str().unwrap_or_default())),
                        ),
                        ("wizard.frontBsd", format!("{} mm", summary["front_bsd_mm"])),
                        ("wizard.rearBsd", format!("{} mm", summary["rear_bsd_mm"])),
                        ("wizard.reach", summary["reach_mm"].to_string()),
                        ("wizard.stack", summary["stack_mm"].to_string()),
                    ] {
                        ui.label(cx.t(key));
                        ui.label(value);
                        ui.end_row();
                    }
                });
                if cx.project.is_modified() {
                    ui.label(cx.t("project.discardNotice"));
                }
            }
            _ => {}
        }
        ui.horizontal(|ui| {
            if !self.state.as_ref().unwrap()["previous_step"].is_null() && ui.button(cx.t("wizard.back")).clicked() {
                self.update(cx, "back", false, Action::Update);
            }
            if step != "review" {
                if ui.button(cx.t("wizard.skip")).clicked() {
                    self.update(cx, "next", false, Action::Update);
                }
                if ui.button(cx.t("wizard.next")).clicked() {
                    self.update(cx, "next", true, Action::Update);
                }
            } else if ui.button(cx.t("wizard.confirm")).clicked() {
                if self.changed(cx) {
                    self.error = cx.t("wizard.projectChanged");
                } else {
                    self.perform(
                        cx,
                        json!({"action":"confirm","draft":self.state.as_ref().unwrap()["draft"]}),
                        Action::Confirm,
                    );
                }
            }
        });
        egui::CollapsingHeader::new(cx.t("wizard.draft")).show(ui, |ui| {
            ui.weak(cx.t("wizard.draftHelp"));
            if ui.button(cx.t("wizard.export")).clicked() {
                self.update(cx, "stay", true, Action::Export);
            }
            if ui.button(cx.t("wizard.import")).clicked() {
                self.import_draft(cx);
            }
        });
    }
}

impl Area for Wizard {
    fn id(&self) -> &'static str {
        "project-wizard"
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Project && ui.button(cx.t("wizard.start")).clicked() {
            self.start(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request, Request::Open(id) if id == self.id()) {
            self.start(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if let Some(result) = self.pending.take() {
            match result {
                Ok(result) => {
                    match self.action {
                        Action::Confirm => {
                            if self.changed(cx) {
                                self.error = cx.t("wizard.projectChanged");
                                return;
                            }
                            cx.request(Request::ReplaceProject {
                                unsaved: true,
                                document: result["document"].clone(),
                                message: Some(cx.t("project.created")),
                            });
                        }
                        Action::Export => {
                            if let Err(error) =
                                super::files::save_json(cx, &result["draft"], "bikecraft-wizard-draft.json")
                            {
                                self.error = error;
                            }
                        }
                        _ => {}
                    }
                    self.accept_state(result);
                }
                Err(_) => {
                    self.error = cx.t(if matches!(self.action, Action::Resume) {
                        "wizard.invalidDraft"
                    } else {
                        "wizard.invalid"
                    })
                }
            }
        }
    }
    fn project_replaced(&mut self, _cx: &mut Cx) {
        // A replacement initiated by this wizard closes it. An unrelated edit
        // keeps it open so confirmation can explain that the source changed.
        if matches!(self.action, Action::Confirm) && self.open {
            self.open = false;
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        if cx.egui.input(|input| input.key_pressed(egui::Key::Escape))
            && (!matches!(self.action, Action::Confirm) || !self.pending.busy())
        {
            self.open = false;
            return;
        }
        let context = cx.egui.clone();
        let mut open = true;
        egui::Window::new(cx.t("wizard.title"))
            .id(egui::Id::new(self.id()))
            .open(&mut open)
            .collapsible(false)
            .default_width(600.0)
            .show(&context, |ui| {
                egui::ScrollArea::vertical().max_height(620.0).show(ui, |ui| {
                    ui.add_enabled_ui(!self.pending.busy(), |ui| self.form(ui, cx));
                    if self.pending.busy() {
                        ui.spinner();
                        cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                    }
                    if ui
                        .add_enabled(
                            !matches!(self.action, Action::Confirm) || !self.pending.busy(),
                            egui::Button::new(cx.t("common.cancel")),
                        )
                        .clicked()
                    {
                        self.open = false;
                    }
                });
            });
        if !matches!(self.action, Action::Confirm) || !self.pending.busy() {
            self.open &= open;
        }
        if !self.open {
            self.pending = Pending::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_geometry_uses_proposed_values_and_invalid_numbers_are_refused() {
        assert_eq!(optional_number("  ").unwrap(), Value::Null);
        assert_eq!(optional_number("385.5").unwrap(), json!(385.5));
        for value in ["NaN", "inf", "-1", "0", "bad"] {
            assert!(optional_number(value).is_err(), "{value}");
        }
    }
    #[test]
    fn navigation_sends_only_fields_from_current_step_and_preserves_blanks() {
        let mut wizard = Wizard::default();
        wizard.accept_state(json!({"draft":{"step":"preset","answers":{}},"summary":{"preset":"road","name":"Road"}}));
        assert_eq!(wizard.patch().unwrap().unwrap(), json!({"preset":"road","name":null}));
        wizard.accept_state(json!({"draft":{"step":"geometry","answers":{"reach_mm":390.0}},"summary":{}}));
        assert_eq!(wizard.patch().unwrap().unwrap(), json!({"reach_mm":390.0,"stack_mm":null}));
    }

    #[test]
    #[ignore = "Requires the staged desktop runtime and isolated desktop folders"]
    fn real_wizard_resumes_draft_and_only_replaces_on_confirm() {
        use std::time::{Duration, Instant};
        let mut h = crate::areas::project::test_support::Harness::start();
        let before = h.project.document().clone();
        let mut wizard = Wizard::default();
        h.cx(|cx| wizard.start(cx));
        let wait = |h: &mut crate::areas::project::test_support::Harness, wizard: &mut Wizard| {
            let deadline = Instant::now() + Duration::from_secs(30);
            while wizard.pending.busy() {
                h.cx(|cx| wizard.poll(cx));
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(wizard.error.is_empty(), "{}", wizard.error);
        };
        wait(&mut h, &mut wizard);
        wizard.answers["preset"] = json!("gravel");
        wizard.answers["name"] = json!("Native draft test");
        h.cx(|cx| wizard.update(cx, "next", true, Action::Update));
        wait(&mut h, &mut wizard);
        assert_eq!(wizard.step(), "wheels");
        wizard.answers["wheel_format"] = json!("650b");
        h.cx(|cx| wizard.update(cx, "next", true, Action::Update));
        wait(&mut h, &mut wizard);
        wizard.reach = "400".into();
        wizard.stack = "580".into();
        h.cx(|cx| wizard.update(cx, "next", true, Action::Update));
        wait(&mut h, &mut wizard);
        assert_eq!(wizard.step(), "review");
        assert_eq!(h.project.document(), &before);
        assert!(h.requests.is_empty());
        let draft = wizard.state.as_ref().unwrap()["draft"].clone();
        h.cx(|cx| wizard.perform(cx, json!({"action":"resume","draft":draft}), Action::Resume));
        wait(&mut h, &mut wizard);
        h.cx(|cx| wizard.perform(cx, json!({"action":"confirm","draft":draft}), Action::Confirm));
        wait(&mut h, &mut wizard);
        let request = h.requests.pop().unwrap();
        if let Request::ReplaceProject { document, .. } = request {
            h.project.replace(document, None).unwrap();
        } else {
            panic!("Expected replacement request");
        }
        assert_eq!(h.project.name(), "Native draft test");
        assert_eq!(h.project.value("reach"), Some(400.0));
        assert_eq!(h.project.value("front_bsd"), Some(584.0));
    }
}
