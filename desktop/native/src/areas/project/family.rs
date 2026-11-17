//! Controls for a persisted tandem/long-john project. Ordinary project tools stay gated.
use super::{capabilities, jobs::Format};
use crate::area::{Cx, Pending};
use crate::drawing::Renderer;
use eframe::egui;
use serde_json::{json, Value};

pub(super) enum Action {
    SolidCraft { document: Value, options: Value },
    Cad { document: Value, format: Format, destination: std::path::PathBuf },
}
enum Validation {
    Save,
    Cad(Format, std::path::PathBuf),
}
#[derive(Default)]
pub(super) struct Family {
    pub open: bool,
    family: String,
    generation: u64,
    source_changed: bool,
    snapshot: Value,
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
        let family = cx.project.document()["special_frame"]["family"].as_str().unwrap_or_default();
        if !matches!(family, "tandem" | "long_john") {
            return;
        }
        self.family = family.into();
        self.snapshot = cx.project.document().clone();
        self.configuration = self.snapshot["special_frame"]["configuration"].clone();
        self.generation = cx.project.generation();
        self.source_changed = false;
        self.handlebar_deg = 0.0;
        self.open = true;
        self.error.clear();
        self.calculate(cx);
    }
    fn kind(&self) -> &str {
        if self.family == "tandem" {
            "tandem"
        } else {
            "bakfiets"
        }
    }
    fn changed(&self, cx: &Cx) -> bool {
        self.source_changed || self.generation != cx.project.generation() || self.snapshot != *cx.project.document()
    }
    fn supported(&self, cx: &Cx) -> bool {
        !self.dirty
            && !self.changed(cx)
            && self.result["frame_connectivity"].is_object()
            && !self.draft_document.is_null()
    }
    fn calculate(&mut self, cx: &mut Cx) {
        self.dirty = true;
        self.error.clear();
        self.texture = None;
        if self.changed(cx) {
            self.error = cx.t("tandem.study.changed");
            return;
        }
        let mut payload = json!({"document":self.snapshot,"configuration":self.configuration});
        if self.family == "long_john" {
            payload["handlebar_deg"] = json!(self.handlebar_deg);
        }
        let outcome = cx.project.query(&format!("project.{}", self.kind()), payload).and_then(|result| {
            if !result["frame_connectivity"].is_object() || (self.family == "long_john" && result["state"] != "solved")
            {
                return Err(cx.t("tandem.study.invalid"));
            }
            let payload = self.apply_payload(&result["configuration"]);
            let document = cx.project.query("project.special_frame.apply", payload)?["document"].take();
            Ok((result, document))
        });
        match outcome {
            Ok((result, document)) => {
                self.configuration = result["configuration"].clone();
                self.result = result;
                self.draft_document = document;
                self.dirty = false;
            }
            Err(error) => self.error = error,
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
        if !self.supported(cx) {
            return;
        }
        let outcome =
            cx.project.edit("project.special_frame.apply", self.apply_payload(&self.result["configuration"]), None);
        match outcome {
            Ok(()) => {
                cx.notify(cx.t("special.catalog.applied"));
                self.open = false;
            }
            Err(error) => self.error = error,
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
        }
        self.validation
            .start(cx.egui, move || client.post(&route, &payload).map(|result| (action, result["study"].clone())));
    }
    pub fn poll(&mut self, cx: &mut Cx) -> Vec<Action> {
        if self.open && self.changed(cx) {
            self.source_changed = true;
        }
        if let Some(outcome) = self.validation.take() {
            if self.changed(cx) || self.dirty {
                self.error = cx.t("tandem.study.changed");
            } else {
                match outcome {
                    Ok((Validation::Save, study)) => {
                        if let Err(error) =
                            super::files::save_json(cx, &study, &format!("bikecraft-{}-study.json", self.kind()))
                        {
                            self.error = error;
                        }
                    }
                    Ok((Validation::Cad(format, destination), document)) => {
                        self.actions.push(Action::Cad { document, format, destination })
                    }
                    Err(error) => self.error = error,
                }
            }
        }
        std::mem::take(&mut self.actions)
    }
    fn plot(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.draft_document.is_null() {
            return;
        }
        if self.texture.is_none() {
            let svg = cx.project.engine().preview(&self.draft_document, "side", cx.tr.language());
            if let Ok(preview) = svg {
                if let Some(svg) = preview["svg"].as_str() {
                    let renderer = self.renderer.get_or_insert_with(Renderer::new);
                    if let Ok(raster) = renderer.render(svg, 1200) {
                        self.texture = Some(cx.egui.load_texture(
                            "active-family-study",
                            egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels),
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
        if let Some(texture) = &self.texture {
            let size = texture.size_vec2();
            ui.image((texture.id(), size * (ui.available_width() / size.x).min(250.0 / size.y).min(1.0)));
        }
    }
    fn form(&mut self, ui: &mut egui::Ui, cx: &mut Cx, cad_busy: bool) {
        ui.label(cx.t(if self.family == "tandem" { "tandem.help" } else { "bakfiets.help" }));
        ui.label(cx.t("special.catalog.active"));
        if self.changed(cx) {
            ui.colored_label(ui.visuals().error_fg_color, cx.t("tandem.study.changed"));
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
                vec![
                    ("tandem.wheelbase", self.result["ground"]["wheelbase_mm"].as_f64(), "mm"),
                    ("tandem.ratio", self.result["timing"]["speed_ratio"].as_f64(), ""),
                    ("tandem.timing", self.result["timing"]["ideal_loop_length_mm"].as_f64(), "mm"),
                    ("tandem.drive", self.result["final_drive"]["ideal_loop_length_mm"].as_f64(), "mm"),
                ]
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
                    ui.label(
                        value.map_or("—".into(), |v| {
                            format!("{} {unit}", super::text::number(v, 2, cx.tr.language()))
                        }),
                    );
                    ui.end_row();
                }
            });
        }
        if self.dirty {
            ui.label(cx.t("special.stale"));
        }
        let supported = self.supported(cx) && !self.validation.busy();
        if self.result["frame_connectivity"].is_object() {
            egui::CollapsingHeader::new(cx.t("special.connectivity.title")).show(ui, |ui| {
                ui.weak(cx.t(if self.family == "tandem" {
                    "tandem.connectivity.help"
                } else {
                    "bakfiets.connectivity.help"
                }));
                if !self.dirty && !self.changed(cx) {
                    if let Some(members) = self.result["frame_connectivity"]["members"].as_object() {
                        for (member, anchors) in members {
                            let label = |id: &str| cx.t(&format!("{}.connectivity.{id}", self.kind()));
                            let ends = anchors
                                .as_array()
                                .map(|a| a.iter().filter_map(Value::as_str).map(label).collect::<Vec<_>>().join(" → "))
                                .unwrap_or_default();
                            ui.label(format!("{}: {ends}", label(member)));
                        }
                    }
                }
            });
        }
        let flags = capabilities::current(cx.egui);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(supported, egui::Button::new(cx.t("special.catalog.applyConfiguration"))).clicked() {
                self.apply(cx);
            }
            if ui.add_enabled(supported, egui::Button::new(cx.t("special.export"))).clicked() {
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
                    }
                    self.actions.push(Action::SolidCraft { document: self.snapshot.clone(), options });
                }
                ui.horizontal(|ui| {
                    for format in [Format::Fcstd, Format::Step] {
                        if ui.button(cx.t(format.label())).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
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
