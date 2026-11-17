//! Controls for a persisted tandem/long-john project. Ordinary project tools stay gated.
use super::{capabilities, jobs::Format};
use crate::area::{Cx, Pending, Request};
use crate::drawing::Renderer;
use eframe::egui;
use serde_json::{json, Value};

pub(super) enum Action {
    SolidCraft { document: Value, options: Value },
    Cad { document: Value, format: Format, destination: std::path::PathBuf },
}
enum Validation {
    Save,
    Import,
    Cad(Format, std::path::PathBuf),
}
#[derive(Default)]
pub(super) struct Family {
    pub open: bool,
    family: String,
    generation: u64,
    source_changed: bool,
    snapshot: Value,
    source: Value,
    imported: bool,
    bucket_wall: Option<f64>,
    plan: bool,
    configuration: Value,
    result: Value,
    draft_document: Value,
    dirty: bool,
    handlebar_deg: f64,
    error: String,
    renderer: Option<Renderer>,
    texture: Option<egui::TextureHandle>,
    validation: Pending<Result<(Validation, Value), String>>,
    actions: Vec<Action>,
}

impl Family {
    pub fn show(&mut self, cx: &mut Cx) {
        let family = cx.project.document()["special_frame"]["family"].as_str().unwrap_or_default().to_string();
        self.show_kind(cx, &family);
    }
    pub fn show_kind(&mut self, cx: &mut Cx, family: &str) {
        if !matches!(family, "tandem" | "long_john")
            || cx.project.document()["special_frame"]["family"].as_str().is_some_and(|active| active != family)
        {
            return;
        }
        super::handoff::clear_study(cx.egui, self.kind());
        self.family = family.into();
        self.snapshot = cx.project.document().clone();
        self.source = self.snapshot.clone();
        self.configuration = if self.snapshot["special_frame"]["family"] == family {
            self.snapshot["special_frame"]["configuration"].clone()
        } else {
            Value::Null
        };
        self.generation = cx.project.generation();
        self.source_changed = false;
        self.handlebar_deg = 0.;
        self.imported = false;
        self.bucket_wall = None;
        self.plan = family == "long_john";
        self.validation = Pending::default();
        self.actions.clear();
        self.result = Value::Null;
        self.open = true;
        self.error.clear();
        self.calculate(cx);
    }
    fn applicable(&self) -> bool {
        !self.imported && self.snapshot["special_frame"]["family"] == self.family
    }
    fn fresh(&self, cx: &Cx) -> bool {
        !self.dirty && !self.changed(cx) && self.result.is_object()
    }
    fn kind(&self) -> &str {
        if self.family == "tandem" {
            "tandem"
        } else {
            "bakfiets"
        }
    }
    fn changed(&self, cx: &Cx) -> bool {
        self.source_changed || self.generation != cx.project.generation() || self.source != *cx.project.document()
    }
    fn supported(&self, cx: &Cx) -> bool {
        self.fresh(cx)
            && self.snapshot["assembly_version"].is_null()
            && self.result["frame_connectivity"].is_object()
            && (self.family != "long_john" || self.result["state"] == "solved")
    }
    fn calculate(&mut self, cx: &mut Cx) {
        self.dirty = true;
        self.error.clear();
        self.texture = None;
        super::handoff::clear_study(cx.egui, self.kind());
        if self.changed(cx) {
            self.error = cx.t(&format!("{}.study.changed", self.kind()));
            return;
        }
        let mut payload = json!({"document":self.snapshot});
        if !self.configuration.is_null() {
            payload["configuration"] = self.configuration.clone();
        }
        if self.family == "long_john" {
            payload["handlebar_deg"] = json!(self.handlebar_deg);
        }
        let outcome = cx.project.query(&format!("project.{}", self.kind()), payload);
        match outcome {
            Ok(result) => {
                self.configuration = result["configuration"].clone();
                self.result = result;
                self.draft_document = Value::Null;
                self.dirty = false;
                // Applying remains a separate explicit core edit. Drawing uses the study result.
                super::handoff::publish_study(
                    cx.egui,
                    super::handoff::StudyDraft {
                        kind: self.kind().into(),
                        document: self.snapshot.clone(),
                        configuration: self.configuration.clone(),
                        result: self.result.clone(),
                        handlebar_deg: self.handlebar_deg,
                        bucket_wall_mm: self.bucket_wall,
                        source: self.source.clone(),
                        generation: self.generation,
                    },
                );
            }
            Err(_) => self.error = cx.t("special.failure"),
        }
    }
    fn apply_payload(&self, configuration: &Value) -> Value {
        let geometry = self.snapshot["geometry"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, value)| value.is_number())
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<serde_json::Map<_, _>>();
        json!({"document":self.snapshot,"family":self.family,"variant":self.snapshot["special_frame"]["variant"],
            "name":self.snapshot["geometry"]["name"],"geometry":geometry,"configuration":configuration})
    }
    fn apply(&mut self, cx: &mut Cx) {
        if !self.supported(cx) || !self.applicable() {
            return;
        }
        let outcome =
            cx.project.edit("project.special_frame.apply", self.apply_payload(&self.result["configuration"]), None);
        match outcome {
            Ok(()) => {
                cx.notify(cx.t("special.catalog.applied"));
                self.open = false;
            }
            Err(error) => {
                self.error = cx.t(&format!(
                    "{}.study.{}",
                    self.kind(),
                    if error.contains("non risponde") { "unavailable" } else { "invalid" }
                ))
            }
        }
    }
    fn validate(&mut self, action: Validation, cx: &mut Cx) {
        if !self.supported(cx) || self.validation.busy() {
            return;
        }
        let flags = capabilities::current(cx.egui);
        if !flags.study_documents {
            self.error = cx.t("topologyStudies.localOnly");
            return;
        }
        let client = match cx.host.client(cx.tr) {
            Ok(client) => client,
            Err(error) => {
                self.error = error;
                return;
            }
        };
        let route = format!("/api/{}-document", self.kind());
        let mut payload = json!({"document":self.snapshot,"configuration":self.result["configuration"]});
        if self.family == "long_john" {
            payload["handlebar_deg"] = json!(self.handlebar_deg);
            if let Some(wall) = self.bucket_wall {
                payload["bucket_wall_mm"] = json!(wall);
            }
        }
        self.validation
            .start(cx.egui, move || client.post(&route, &payload).map(|result| (action, result["study"].clone())));
    }
    pub fn poll(&mut self, cx: &mut Cx) -> Vec<Action> {
        if self.open && (self.changed(cx) || self.dirty) {
            self.source_changed |= self.changed(cx);
            super::handoff::clear_study(cx.egui, self.kind());
        }
        if let Some(outcome) = self.validation.take() {
            if self.changed(cx) || (self.dirty && !matches!(outcome, Ok((Validation::Import, _)))) {
                self.error = cx.t(&format!("{}.study.changed", self.kind()));
            } else {
                match outcome {
                    Ok((Validation::Import, study)) => {
                        self.snapshot = study["document"].clone();
                        self.configuration = study["configuration"].clone();
                        self.handlebar_deg = study["handlebar_deg"].as_f64().unwrap_or_default();
                        self.bucket_wall = study["bucket_wall_mm"].as_f64();
                        self.imported = true;
                        self.calculate(cx);
                    }
                    Ok((Validation::Save, study)) => {
                        if let Err(error) = super::files::save_json(
                            cx,
                            &study,
                            if self.family == "tandem" {
                                "bikecraft-tandem-study.json"
                            } else {
                                "bikecraft-cargo-study.json"
                            },
                        ) {
                            self.error = error;
                        }
                    }
                    Ok((Validation::Cad(format, destination), document)) => {
                        self.actions.push(Action::Cad { document, format, destination })
                    }
                    Err(error) => {
                        self.error = cx.t(&format!(
                            "{}.study.{}",
                            self.kind(),
                            if error.contains("non risponde") { "unavailable" } else { "invalid" }
                        ))
                    }
                }
            }
        }
        std::mem::take(&mut self.actions)
    }
    fn import_study(&mut self, cx: &mut Cx, study: Value) {
        if self.validation.busy() {
            return;
        }
        match cx.host.client(cx.tr) {
            Ok(client) => {
                let route = format!("/api/{}-document", self.kind());
                self.error.clear();
                self.validation.start(cx.egui, move || {
                    client.post(&route, &json!({"study":study})).map(|v| (Validation::Import, v["study"].clone()))
                });
            }
            Err(_) => self.error = cx.t(&format!("{}.study.unavailable", self.kind())),
        }
    }
    fn plot(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if !self.result.is_object() {
            return;
        }
        if self.family == "long_john" {
            let before = self.plan;
            let mut projection = if self.plan { "top".into() } else { "side".into() };
            super::preferences::choice(
                ui,
                cx,
                "bakfiets.view",
                &mut projection,
                &[("top", "bakfiets.top"), ("side", "bakfiets.side")],
            );
            self.plan = projection == "top";
            if before != self.plan {
                self.texture = None;
            }
        }
        if self.texture.is_none() {
            match super::study_plot::svg(self.kind(), &self.snapshot, &self.result, self.plan) {
                Ok(svg) => {
                    let renderer = self.renderer.get_or_insert_with(Renderer::new);
                    if let Ok(raster) = renderer.render(&svg, 1200) {
                        self.texture = Some(cx.egui.load_texture(
                            "family-study",
                            egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels),
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
                Err(key) => self.error = cx.t(&key),
            }
        }
        if let Some(texture) = &self.texture {
            let size = texture.size_vec2();
            ui.image((texture.id(), size * (ui.available_width() / size.x).min(250. / size.y).min(1.)));
        }
        ui.weak(cx.t(if self.family == "tandem" { "tandem.legend" } else { "bakfiets.legend" }));
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx, cad_busy: bool) {
        ui.label(cx.t(if self.family == "tandem" { "tandem.help" } else { "bakfiets.help" }));
        if self.applicable() {
            ui.label(cx.t("special.catalog.active"));
        }
        if self.changed(cx) {
            ui.colored_label(ui.visuals().error_fg_color, cx.t(&format!("{}.study.changed", self.kind())));
        }
        ui.add_enabled_ui(!self.validation.busy() && !self.changed(cx), |ui| {
            if self.family == "long_john" {
                ui.horizontal(|ui| {
                    ui.label(cx.t("bakfiets.angle"));
                    if ui.add(egui::DragValue::new(&mut self.handlebar_deg).range(-70.0..=70.0).speed(0.1)).changed() {
                        self.dirty = true;
                    }
                });
            }
            let groups = if self.family == "tandem" { TANDEM } else { BAKFIETS };
            for (label, fields) in groups {
                egui::CollapsingHeader::new(cx.t(label)).default_open(label.ends_with("title")).show(ui, |ui| {
                    egui::Grid::new(label).num_columns(2).show(ui, |ui| {
                        for (key, min, max, integer) in *fields {
                            let label = format!("special.{}.{key}", self.kind());
                            let mut value = self.configuration[*key].as_f64().unwrap_or(*min);
                            ui.label(cx.t(&label));
                            let input = ui.add(
                                egui::DragValue::new(&mut value)
                                    .range(*min..=*max)
                                    .speed(if *integer { 1.0 } else { 0.1 })
                                    .max_decimals(if *integer { 0 } else { 8 }),
                            );
                            if input.changed() {
                                self.configuration[*key] =
                                    if *integer { json!(value.round() as i64) } else { json!(value) };
                                self.dirty = true;
                                self.error.clear();
                            }
                            ui.end_row();
                        }
                    });
                });
            }
            if ui
                .button(cx.t(if self.family == "tandem" { "tandem.calculate" } else { "bakfiets.calculate" }))
                .clicked()
            {
                self.calculate(cx);
            }
        });
        self.plot(ui, cx);
        if !self.dirty && !self.changed(cx) && self.result.is_object() {
            let rows = if self.family == "tandem" {
                vec![("tandem.wheelbase", self.result["ground"]["wheelbase_mm"].as_f64(), "mm")]
            } else {
                vec![
                    ("bakfiets.forkAngle", self.result["pose"]["fork_deg"].as_f64(), "°"),
                    ("bakfiets.rod", self.result["tie_rod_length_mm"].as_f64(), "mm"),
                    ("bakfiets.wheelbase", self.result["neutral"]["wheelbase_ground_mm"].as_f64(), "mm"),
                ]
            };
            egui::Grid::new("active-family-metrics").show(ui, |ui| {
                for (label, value, unit) in rows {
                    ui.label(cx.t(label));
                    ui.label(value.map_or("—".into(), |v| {
                        format!(
                            "{} {unit}",
                            super::text::number(
                                if v.abs() < 1e-9 { 0. } else { v },
                                if self.family == "long_john" { 1 } else { 2 },
                                cx.tr.language()
                            )
                        )
                    }));
                    ui.end_row();
                }
            });
        }
        if self.fresh(cx) {
            if self.family == "tandem" {
                for (name, label) in [("timing", "tandem.timing"), ("final_drive", "tandem.drive")] {
                    let circuit = &self.result[name];
                    let state = circuit["state"].as_str().unwrap_or_default();
                    let key = if state == "solved" {
                        "special.numberMm"
                    } else if state == "misaligned" {
                        "special.tandem.misaligned"
                    } else {
                        "special.tandem.overlap"
                    };
                    let value = if state == "solved" {
                        circuit["ideal_loop_length_mm"].as_f64().unwrap_or_default()
                    } else {
                        circuit["chainline_offset_mm"].as_f64().unwrap_or_default().abs()
                    };
                    ui.label(format!(
                        "{}: {}",
                        cx.t(label),
                        cx.tr.f(key, &[("value", &super::text::number(value, 2, cx.tr.language()))])
                    ));
                }
                ui.label(format!(
                    "{}: {}",
                    cx.t("tandem.ratio"),
                    cx.tr.f(
                        "special.ratio",
                        &[(
                            "value",
                            &super::text::number(
                                self.result["timing"]["speed_ratio"].as_f64().unwrap_or_default(),
                                2,
                                cx.tr.language()
                            )
                        )]
                    )
                ));
            } else {
                ui.label(cx.t(&format!("special.bakfiets.{}", self.result["state"].as_str().unwrap_or_default())));
            }
        }
        if self.dirty {
            ui.label(cx.t("special.stale"));
        }
        let supported = self.supported(cx) && !self.validation.busy();
        if ui.add_enabled(self.fresh(cx) && !self.validation.busy(), egui::Button::new(cx.t("drawing.label"))).clicked()
        {
            cx.request(Request::OpenWith { id:"family-drawing".into(), payload:json!({"family":self.kind(),"document":self.snapshot,"configuration":self.configuration,"result":self.result,"handlebar_deg":self.handlebar_deg}) });
        }
        super::connectivity::show(
            ui,
            cx,
            self.kind(),
            &self.result["frame_connectivity"],
            self.dirty || self.changed(cx),
        );
        egui::CollapsingHeader::new(cx.t(&format!("{}.study.title", self.kind()))).show(ui, |ui| {
            ui.weak(cx.t(&format!("{}.study.help", self.kind())));
            ui.label(if self.imported {
                cx.tr.f(
                    &format!("{}.study.loaded", self.kind()),
                    &[("name", self.snapshot["geometry"]["name"].as_str().unwrap_or_default())],
                )
            } else {
                cx.t(&format!("{}.study.current", self.kind()))
            });
            if self.family == "long_john" {
                ui.weak(if let Some(wall) = self.bucket_wall {
                    cx.tr.f("bakfiets.study.bucket", &[("wall", &super::text::number(wall, 2, cx.tr.language()))])
                } else {
                    cx.t("bakfiets.study.noBucket")
                });
            }
            if ui
                .add_enabled(!self.validation.busy(), egui::Button::new(cx.t(&format!("{}.study.open", self.kind()))))
                .clicked()
            {
                if let Some(path) = super::files::open_json(cx) {
                    match super::files::read_limited(&path, 512_000)
                        .ok()
                        .and_then(|bytes| super::files::parse_json(&bytes).ok())
                    {
                        Some(study) => self.import_study(cx, study),
                        None => self.error = cx.t(&format!("{}.study.invalid", self.kind())),
                    }
                }
            }
        });
        if !self.snapshot["assembly_version"].is_null() {
            ui.weak(cx.t("special.buildFrameOnly"));
        }
        let flags = capabilities::current(cx.egui);
        ui.horizontal_wrapped(|ui| {
            if self.applicable()
                && ui.add_enabled(supported, egui::Button::new(cx.t("special.catalog.applyConfiguration"))).clicked()
            {
                self.apply(cx);
            }
            if ui
                .add_enabled(self.fresh(cx) && !self.validation.busy(), egui::Button::new(cx.t("special.export")))
                .clicked()
            {
                if let Err(error) =
                    super::files::save_json(cx, &self.result["configuration"], &format!("studio-{}.json", self.kind()))
                {
                    self.error = error;
                }
            }
            if ui
                .add_enabled(
                    supported && flags.study_documents,
                    egui::Button::new(cx.t(if self.family == "tandem" {
                        "tandem.study.save"
                    } else {
                        "bakfiets.study.save"
                    })),
                )
                .clicked()
            {
                self.validate(Validation::Save, cx);
            }
        });
        if !flags.study_documents {
            ui.weak(cx.t("topologyStudies.localOnly"));
        }
        if flags.cad {
            ui.separator();
            ui.label(cx.t(if self.family == "tandem" { "freecad.study.tandem" } else { "freecad.study.bakfiets" }));
            ui.add_enabled_ui(supported && flags.study_documents && !cad_busy, |ui| {
                if ui.button(cx.t("build.dialog.solidcraftAction")).clicked() {
                    let mut options = json!({"kind":self.kind(),"configuration":self.result["configuration"]});
                    if self.family == "long_john" {
                        options["handlebar_deg"] = self.result["handlebar_deg"].clone();
                        if let Some(wall) = self.bucket_wall {
                            options["bucket_wall_mm"] = json!(wall);
                        }
                    }
                    self.actions.push(Action::SolidCraft { document: self.snapshot.clone(), options });
                }
                ui.horizontal(|ui| {
                    for format in [Format::Fcstd, Format::Step] {
                        if ui.button(cx.t(format.label())).clicked() {
                            if let Some(path) = super::files::dialog(cx)
                                .set_file_name(format!("{}.{}", self.family, format.extension()))
                                .save_file()
                            {
                                self.validate(Validation::Cad(format, path), cx);
                            }
                        }
                    }
                });
            });
        }
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        if self.validation.busy() {
            ui.spinner();
            cx.egui.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
    pub fn windows(&mut self, cx: &mut Cx, cad_busy: bool) {
        if !self.open {
            return;
        }
        let mut open = true;
        let context = cx.egui.clone();
        egui::Window::new(cx.t(if self.family == "tandem" { "tandem.title" } else { "bakfiets.title" }))
            .id(egui::Id::new("active-family"))
            .default_width(720.0)
            .default_height(740.0)
            .open(&mut open)
            .collapsible(false)
            .show(&context, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(700.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.form(ui, cx, cad_busy));
            });
        self.open &= open;
        if !self.open {
            super::handoff::clear_study(cx.egui, self.kind());
            self.validation = Pending::default();
        }
    }
}
type Field = (&'static str, f64, f64, bool);
type Group = (&'static str, &'static [Field]);

const TANDEM: &[Group] = &[
    ("tandem.title", &[("boom_x_mm", 420.0, 1050.0, false), ("stoker_bb_z_mm", -120.0, 120.0, false)]),
    (
        "tandem.fit",
        &[
            ("stoker_seat_length_mm", 280.0, 700.0, false),
            ("stoker_seat_angle_deg", 60.0, 88.0, false),
            ("captain_saddle_rise_mm", 40.0, 350.0, false),
            ("stoker_saddle_rise_mm", 40.0, 350.0, false),
            ("stoker_bar_back_mm", 30.0, 400.0, false),
            ("stoker_bar_rise_mm", -180.0, 240.0, false),
        ],
    ),
    (
        "tandem.chains",
        &[
            ("timing_captain_teeth", 12.0, 100.0, true),
            ("timing_stoker_teeth", 12.0, 100.0, true),
            ("drive_ring_teeth", 12.0, 100.0, true),
            ("rear_cog_teeth", 9.0, 60.0, true),
            ("timing_captain_line_mm", 20.0, 95.0, false),
            ("timing_stoker_line_mm", 20.0, 95.0, false),
            ("drive_ring_line_mm", 20.0, 95.0, false),
            ("rear_cog_line_mm", 20.0, 95.0, false),
            ("chain_pitch_mm", 6.0, 25.4, false),
        ],
    ),
];

const BAKFIETS: &[Group] = &[
    ("bakfiets.title", &[("front_offset_x_mm", 300.0, 1300.0, false), ("front_offset_z_mm", -300.0, 200.0, false)]),
    (
        "bakfiets.details",
        &[
            ("front_head_angle_deg", 55.0, 90.0, false),
            ("front_head_length_mm", 50.0, 250.0, false),
            ("fork_length_mm", 170.0, 550.0, false),
            ("fork_offset_mm", 0.0, 100.0, false),
            ("front_tire_radius_mm", 170.0, 410.0, false),
            ("handlebar_arm_mm", 25.0, 150.0, false),
            ("fork_arm_mm", 25.0, 150.0, false),
            ("bucket_offset_x_mm", -150.0, 1200.0, false),
            ("bucket_offset_z_mm", -400.0, 250.0, false),
            ("bucket_length_mm", 200.0, 1200.0, false),
            ("bucket_width_mm", 200.0, 1000.0, false),
            ("bucket_height_mm", 50.0, 650.0, false),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::super::test_support::Harness;
    use super::*;
    fn active(h: &mut Harness, family: &str, variant: &str) {
        h.project.edit("project.special_frame.apply", json!({"family":family,"variant":variant}), None).unwrap();
    }
    #[test]
    fn persisted_family_configuration_is_drafted_applied_and_undone_for_all_variants() {
        let mut h = Harness::without_host();
        for family in ["tandem", "long_john"] {
            for variant in ["diamond", "step-through", "mixte", "branched"] {
                h.project = crate::project::road();
                active(&mut h, family, variant);
                let before = h.project.document().clone();
                let mut area = Family::default();
                h.cx(|cx| area.show(cx));
                assert!(area.error.is_empty(), "{}", area.error);
                assert!(h.cx(|cx| area.supported(cx)));
                assert_eq!(area.configuration, before["special_frame"]["configuration"]);
                let field = if family == "tandem" { "boom_x_mm" } else { "bucket_length_mm" };
                let value = area.configuration[field].as_f64().unwrap() + 10.;
                area.configuration[field] = json!(value);
                area.dirty = true;
                assert!(!h.cx(|cx| area.supported(cx)));
                h.cx(|cx| area.apply(cx));
                assert_eq!(h.project.document(), &before);
                h.cx(|cx| area.calculate(cx));
                assert!(area.error.is_empty(), "{}", area.error);
                assert_eq!(h.project.document(), &before);
                h.cx(|cx| area.apply(cx));
                assert!(!area.open);
                assert_eq!(h.project.document()["special_frame"]["configuration"][field], value);
                h.project.undo().unwrap();
                assert_eq!(h.project.document(), &before);
                h.project.redo().unwrap();
                let saved = h.project.document().clone();
                h.project.replace(saved.clone(), None).unwrap();
                h.cx(|cx| area.show(cx));
                assert_eq!(area.configuration, saved["special_frame"]["configuration"]);
                h.project.replace(saved, None).unwrap();
                assert!(!h.cx(|cx| area.supported(cx)), "Reopening an identical document invalidates old study state");
            }
        }
    }
    #[test]
    fn invalid_and_stale_studies_never_apply_or_request_cad() {
        let mut h = Harness::without_host();
        active(&mut h, "long_john", "diamond");
        let before = h.project.document().clone();
        let mut area = Family::default();
        h.cx(|cx| area.show(cx));
        area.configuration["fork_length_mm"] = json!(-1.);
        h.cx(|cx| area.calculate(cx));
        assert!(!area.error.is_empty());
        assert!(!h.cx(|cx| area.supported(cx)));
        h.cx(|cx| area.apply(cx));
        assert_eq!(h.project.document(), &before);
        h.cx(|cx| area.show(cx));
        h.project.edit("project.special_frame.apply", json!({"family":"long_john","variant":"mixte"}), None).unwrap();
        h.cx(|cx| {
            area.poll(cx);
        });
        assert!(!h.cx(|cx| area.supported(cx)));
        h.project.undo().unwrap();
        assert_eq!(h.project.document(), &before);
        assert!(!h.cx(|cx| area.supported(cx)), "A stale study cannot become current after Undo");
    }
    #[test]
    fn capabilities_gate_study_actions_but_leave_configuration_apply_available() {
        let mut h = Harness::without_host();
        active(&mut h, "tandem", "diamond");
        let mut area = Family::default();
        h.cx(|cx| area.show(cx));
        CapabilitiesForTest::store(&h.egui);
        h.cx(|cx| area.validate(Validation::Save, cx));
        assert!(!area.validation.busy());
        assert_eq!(area.error, h.tr.t("topologyStudies.localOnly"));
        assert!(h.cx(|cx| area.supported(cx)));
        h.cx(|cx| area.apply(cx));
        assert!(!area.open);
    }
    struct CapabilitiesForTest;
    impl CapabilitiesForTest {
        fn store(context: &egui::Context) {
            capabilities::Capabilities { cad: false, study_documents: false }.store(context);
        }
    }
}

#[cfg(test)]
mod host_tests {
    use super::super::test_support::Harness;
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    #[ignore = "Requires isolated folders, the current host, FreeCAD and OCP"]
    fn real_active_families_preflight_and_export_studies_without_editing_the_project() {
        let mut h = Harness::start();
        let client = h.host.client(&h.tr).unwrap();
        let destination = h.host.paths.as_ref().unwrap().data_dir.join("family-proof");
        std::fs::create_dir_all(&destination).unwrap();
        for kind in ["tandem", "long_john"] {
            h.project = crate::project::road();
            h.project.edit("project.special_frame.apply", json!({"family":kind,"variant":"diamond"}), None).unwrap();
            let snapshot = h.project.document().clone();
            let mut family = Family::default();
            h.cx(|cx| family.show(cx));
            assert!(family.error.is_empty(), "{}", family.error);
            for format in [Format::Fcstd, Format::Step] {
                let path = destination.join(format!("{kind}.{}", format.extension()));
                h.cx(|cx| family.validate(Validation::Cad(format, path.clone()), cx));
                let deadline = Instant::now() + Duration::from_secs(60);
                let mut actions = Vec::new();
                while family.validation.busy() {
                    actions.extend(h.cx(|cx| family.poll(cx)));
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(10));
                }
                assert!(family.error.is_empty(), "{}", family.error);
                let Action::Cad { document, .. } = actions.remove(0) else {
                    panic!("Expected a validated study");
                };
                assert_eq!(document["study_document_version"], 1);
                let (_, record) = super::super::jobs::export_cad(&client, format, &document, &path).unwrap();
                assert!(record["document_sha256"].is_string());
                let bytes = std::fs::read(path).unwrap();
                assert!(bytes.starts_with(if format == Format::Fcstd { b"PK" } else { b"ISO-10303-21;" }));
                assert_eq!(h.project.document(), &snapshot);
            }
        }
    }
}

#[cfg(test)]
mod import_tests {
    use super::super::test_support::Harness;
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    #[ignore = "Requires isolated desktop folders and current study-document host routes"]
    fn real_standalone_study_import_preserves_project_and_cargo_profile_and_rejects_stale_completion() {
        let mut h = Harness::start();
        let client = h.host.client(&h.tr).unwrap();
        let main = h.project.document().clone();
        for (kind, family) in [("tandem", "tandem"), ("bakfiets", "long_john")] {
            let source = h.project.engine().run("project.new", json!({"preset":"gravel"})).unwrap()["document"].take();
            let mut payload = json!({"document":source});
            if kind == "bakfiets" {
                payload["handlebar_deg"] = json!(12.);
            }
            let solved = h.project.query(&format!("project.{kind}"), payload.clone()).unwrap();
            payload["configuration"] = solved["configuration"].clone();
            if kind == "bakfiets" {
                payload["bucket_wall_mm"] = json!(4.);
            }
            let study = client.post(&format!("/api/{kind}-document"), &payload).unwrap()["study"].clone();
            let mut area = Family::default();
            h.cx(|cx| area.show_kind(cx, family));
            h.cx(|cx| area.import_study(cx, study.clone()));
            let wait = |h: &mut Harness, area: &mut Family| {
                let limit = Instant::now() + Duration::from_secs(30);
                while area.validation.busy() {
                    h.cx(|cx| {
                        area.poll(cx);
                    });
                    assert!(Instant::now() < limit);
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            wait(&mut h, &mut area);
            assert!(area.error.is_empty(), "{}", area.error);
            assert!(area.imported);
            assert!(!area.applicable());
            assert!(h.cx(|cx| area.supported(cx)));
            assert_eq!(h.project.document(), &main);
            let draft = super::super::handoff::study(&h.egui, kind).unwrap();
            assert_eq!(draft.document, source);
            assert!(draft.is_current(&main, h.project.generation()));
            if kind == "bakfiets" {
                assert_eq!(draft.handlebar_deg, 12.);
                assert_eq!(draft.bucket_wall_mm, Some(4.));
            }
            h.cx(|cx| area.apply(cx));
            assert_eq!(h.project.document(), &main);
            h.cx(|cx| area.import_study(cx, study));
            h.project.apply(json!({"name":"Changed"}), None).unwrap();
            wait(&mut h, &mut area);
            assert!(!area.error.is_empty());
            assert!(super::super::handoff::study(&h.egui, kind).is_none());
            h.project.undo().unwrap();
        }
    }
}
