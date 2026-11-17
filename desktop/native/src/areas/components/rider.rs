//! Native Ciclista panel and view: independent profile, explicit avatar study and pedal cycle.
use super::{
    analysis_ui::{self as a, Query, Scene},
    animation, controls, ordinary_tools,
    rider_mass::RiderMass,
    rider_profile::{self, Profile},
    study_ui as s,
};
use crate::area::{Area, Bar, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
const BODY: &[(&str, &str, f64, f64)] = &[
    ("thigh_mm", "fit.axis.thigh_mm", 100., 800.),
    ("shank_mm", "fit.axis.shank_mm", 100., 800.),
    ("torso_mm", "fit.axis.torso_mm", 120., 950.),
    ("upper_arm_mm", "fit.axis.upper_arm_mm", 80., 650.),
    ("forearm_mm", "fit.axis.forearm_mm", 80., 650.),
    ("hip_x_mm", "fit.axis.hip_x_mm", -150., 150.),
    ("hip_z_mm", "fit.axis.hip_z_mm", 0., 250.),
];
const FOOT: &[(&str, &str, f64, f64)] = &[
    ("ankle_from_heel_mm", "fit.axis.ankle_from_heel_mm", 0., 400.),
    ("ankle_above_sole_mm", "fit.axis.ankle_above_sole_mm", 0., 150.),
    ("nominal_foot_mm", "rider.nominal_foot_mm", 120., 400.),
    ("nominal_heel_to_pedal_mm", "rider.nominal_heel_to_pedal_mm", 1., 399.),
];
const PITCH: &[(&str, &str, f64, f64)] = &[
    ("phase_a_deg", "rider.phase_a_deg", 0., 359.999999),
    ("pitch_a_deg", "rider.pitch_a_deg", -45., 45.),
    ("phase_b_deg", "rider.phase_b_deg", 0., 359.999999),
    ("pitch_b_deg", "rider.pitch_b_deg", -45., 45.),
];
pub(super) struct Rider {
    open: bool,
    tab: u8,
    capture: bool,
    profile: Profile,
    mass: RiderMass,
    configuration: Value,
    motion: Value,
    variable: bool,
    phase: f64,
    report: Option<Value>,
    query: Query,
    initial: bool,
    has_components: bool,
    cycle_query: bool,
    ticket: u64,
    active: u64,
    due: Option<Instant>,
    frames: Option<Value>,
    index: usize,
    playing: Option<Instant>,
    play_index: usize,
    bounds: Option<[f64; 4]>,
    error: Option<String>,
    status: Option<&'static str>,
    gif: animation::Export,
    settings: animation::Settings,
    document_rider: Value,
    generation: Option<u64>,
}
impl Default for Rider {
    fn default() -> Self {
        Self {
            open: false,
            tab: 1,
            capture: false,
            profile: Profile::default(),
            mass: RiderMass::default(),
            configuration: Value::Null,
            motion: json!({"phase_a_deg":90,"pitch_a_deg":10,"phase_b_deg":270,"pitch_b_deg":-10}),
            variable: false,
            phase: 0.,
            report: None,
            query: Query::default(),
            initial: false,
            has_components: false,
            cycle_query: false,
            ticket: 0,
            active: 0,
            due: None,
            frames: None,
            index: 0,
            playing: None,
            play_index: 0,
            bounds: None,
            error: None,
            status: None,
            gif: animation::Export::default(),
            settings: animation::Settings::rider(),
            document_rider: Value::Null,
            generation: None,
        }
    }
}
impl Rider {
    fn open(&mut self, cx: &Cx) {
        self.open = true;
        self.refresh(cx);
    }
    fn refresh(&mut self, cx: &Cx) {
        self.configuration = Value::Null;
        self.report = None;
        self.frames = None;
        self.playing = None;
        self.bounds = None;
        self.due = None;
        self.error = None;
        self.status = None;
        self.query.discard();
        self.initial = true;
        self.has_components = false;
        self.cycle_query = false;
        self.document_rider = cx.project.document()["rider"].clone();
        self.generation = Some(cx.project.generation());
        self.ticket += 1;
        self.active = self.ticket;
        if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.accept(cx.project.query("project.rider", json!({"document":cx.project.document()})));
        } else {
            self.query.start(cx.egui, "project.rider", json!({"document":cx.project.document()}));
        }
    }
    fn schedule(&mut self) {
        self.playing = None;
        self.frames = None;
        self.bounds = None;
        self.report = None;
        self.error = None;
        self.status = None;
        self.ticket += 1;
        self.cycle_query = false;
        self.due = Some(Instant::now() + Duration::from_millis(100));
    }
    fn payload(&self, cx: &Cx, frames: bool) -> Value {
        let mut c = self.configuration.clone();
        c["foot_motion"] = if self.variable { self.motion.clone() } else { Value::Null };
        json!({"document":cx.project.document(),"configuration":c,"phase_deg":self.phase,"include_frames":frames})
    }
    fn accept(&mut self, result: Result<Value, String>) {
        match result {
            Err(e) => self.error = Some(e),
            Ok(r) => {
                self.has_components = r["status"] == "ready";
                if self.initial {
                    self.configuration = r["configuration"].clone();
                    self.phase = r["phase_deg"].as_f64().unwrap_or(0.);
                    self.variable = self.configuration["foot_motion"].is_object();
                    if self.variable {
                        self.motion = self.configuration["foot_motion"].clone();
                    }
                    self.initial = false;
                }
                if self.cycle_query && r["cycle"]["frames"].as_array().is_some_and(|frames| !frames.is_empty()) {
                    let frames = r["cycle"]["frames"].as_array().cloned().unwrap_or_default();
                    let mut all = Scene::default();
                    for frame in &frames {
                        let mut posed = r.clone();
                        posed["pose"]["left"] = frame["left"].clone();
                        posed["pose"]["right"] = frame["right"].clone();
                        all.marks.extend(scene(&posed).marks);
                    }
                    self.bounds = all.bounds();
                    self.frames = Some(r.clone());
                    self.index = 0;
                    self.play_index = 0;
                    self.playing = Some(Instant::now());
                }
                self.cycle_query = false;
                self.report = Some(r);
            }
        }
    }
    fn save(&mut self, cx: &mut Cx, remove: bool) {
        let config = if remove {
            Value::Null
        } else {
            self.report.as_ref().map(|r| r["configuration"].clone()).unwrap_or(Value::Null)
        };
        let config = rider_profile::with_avatar(&cx.project.document()["rider"], config);
        match cx.project.edit("assembly.rider", json!({"configuration":config}), None) {
            Ok(()) => {
                self.document_rider = cx.project.document()["rider"].clone();
                if let Some(r) = self.report.as_mut() {
                    r["saved"] = json!(!remove);
                }
                self.status = Some(if remove { "rider.removed" } else { "rider.saved" });
            }
            Err(e) => self.error = Some(e),
        }
    }
    fn advance(&mut self, ui: &egui::Ui) {
        let Some(data) = self.frames.as_ref() else {
            return;
        };
        let Some(frames) = data["cycle"]["frames"].as_array().filter(|frames| !frames.is_empty()) else {
            self.playing = None;
            return;
        };
        if let Some(start) = self.playing {
            let index = self.play_index + (start.elapsed().as_secs_f64() / 5. * frames.len() as f64) as usize;
            if index >= frames.len() {
                self.index = 0;
                self.playing = None;
            } else {
                self.index = index;
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
        }
        if let Some(r) = self.report.as_mut() {
            let f = &frames[self.index];
            r["phase_deg"] = f["phase_deg"].clone();
            r["pose"]["left"] = f["left"].clone();
            r["pose"]["right"] = f["right"].clone();
            self.phase = f["phase_deg"].as_f64().unwrap();
        }
    }
    fn study(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.heading(cx.t("rider.title"));
        ui.weak(cx.t("rider.help"));
        if self.configuration.is_null() && !self.query.busy() && self.generation.is_none() {
            self.refresh(cx);
        }
        if self.query.busy() || self.due.is_some() {
            ui.spinner();
            ui.label(cx.t(if self.initial { "rider.reading" } else { "analysis.calculatingPose" }));
        }
        s::error(ui, &self.error);
        if self.error.is_some() && ui.button(cx.t("analysis.retry")).clicked() {
            self.refresh(cx);
        }
        let exporting = self.gif.busy();

        let playing = self.playing.is_some();
        if let Some(r) = self.report.as_ref().filter(|r| r["status"] != "ready") {
            let parts = r["missing"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|id| cx.t(&format!("rider.part.{id}")))
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(s::text(cx, "rider.missing", &[("parts", parts)]));
        }
        if !self.configuration.is_null() && self.has_components {
            let mut changed = false;
            ui.add_enabled_ui(!exporting, |ui| {
                changed |= ui.add(egui::Slider::new(&mut self.phase, 0. ..=360.).text(cx.t("rider.phase"))).changed();
                let mut torso = self.configuration["torso_deg"].as_f64().unwrap_or(40.);
                if ui.add(egui::Slider::new(&mut torso, 0. ..=100.).text(cx.t("rider.torso"))).changed() {
                    self.configuration["torso_deg"] = json!(torso);
                    changed = true;
                }
                ui.collapsing(cx.t("rider.body"), |ui| {
                    changed |= fields(ui, cx, &mut self.configuration, BODY);
                });
                ui.collapsing(cx.t("rider.foot"), |ui| {
                    changed |= fields(ui, cx, &mut self.configuration, FOOT);
                    changed |= ui.checkbox(&mut self.variable, cx.t("rider.pitch")).changed();
                    ui.small(cx.t("rider.pitchHelp"));
                    if self.variable {
                        changed |= fields(ui, cx, &mut self.motion, PITCH);
                    }
                });
            });
            if changed {
                self.schedule();
            }
            self.advance(ui);
            if let Some(r) = self.report.clone() {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !exporting && !self.query.busy(),
                            egui::Button::new(cx.t(if playing { "rider.pause" } else { "rider.play" })),
                        )
                        .clicked()
                    {
                        if playing {
                            self.playing = None;
                        } else if self.frames.is_some() {
                            self.play_index = self.index;
                            self.playing = Some(Instant::now());
                        } else {
                            self.cycle_query = true;
                            self.active = self.ticket;
                            self.query.start(cx.egui, "project.rider", self.payload(cx, true));
                        }
                    }
                    if ui
                        .add_enabled(!exporting && !self.query.busy(), egui::Button::new(cx.t("rider.cycleExport")))
                        .clicked()
                    {
                        let payload = self.payload(cx, true);
                        match cx.project.query("project.rider", payload) {
                            Ok(mut data) => {
                                data["saved"] = r["saved"].clone();
                                cx.report(s::save_json(&data, "giro-pedalata.json"), None);
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }
                });
                scene(&r).draw(ui, self.bounds, 340.);
                ui.horizontal(|ui| {
                    ui.small(cx.t("rider.legendRight"));
                    ui.small(cx.t("rider.legendLeft"));
                });
                for (label, joint) in [
                    ("rider.kneeRight", &r["pose"]["right"]["knee"]),
                    ("rider.kneeLeft", &r["pose"]["left"]["knee"]),
                    ("rider.elbow", &r["pose"]["arm"]),
                ] {
                    let value = if joint["angle_deg"].is_number() {
                        format!("{}°", controls::compact(&joint["angle_deg"], cx.tr, 1))
                    } else {
                        format!(
                            "{}{}",
                            cx.t(&format!("rider.diagnosis.{}", joint["status"].as_str().unwrap_or("unreachable"))),
                            joint["reach_gap_mm"]
                                .as_f64()
                                .filter(|n| *n > 0.)
                                .map(|n| format!(" · {} mm", controls::compact(&json!(n), cx.tr, 1)))
                                .unwrap_or_default()
                        )
                    };
                    ui.label(format!("{} · {value}", cx.t(label)));
                }
                let summarize = |side: &str| {
                    let row = &r["cycle"][side];
                    let mut text = row["knee_range_deg"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|v| format!("{}°", controls::compact(v, cx.tr, 1)))
                                .collect::<Vec<_>>()
                                .join("–")
                        })
                        .unwrap_or_else(|| cx.t("rider.unreachable"));
                    if row["unreachable_samples"].as_u64().unwrap_or(0) > 0 {
                        text.push_str(" · ");
                        text.push_str(&s::text(
                            cx,
                            "rider.samples",
                            &[
                                ("missed", row["unreachable_samples"].to_string()),
                                ("total", r["cycle"]["samples_per_leg"].to_string()),
                            ],
                        ));
                    }
                    text
                };
                ui.label(s::text(
                    cx,
                    "rider.cycle",
                    &[
                        ("step", format!("{}°", controls::compact(&r["cycle"]["step_deg"], cx.tr, 1))),
                        ("right", summarize("right")),
                        ("left", summarize("left")),
                    ],
                ));
                if ["left", "right"].iter().any(|side| r["pose"][*side]["foot_basis"] == "nominal_foot") {
                    ui.weak(cx.t("rider.nominal"));
                }
                ui.label(if self.playing.is_some() {
                    cx.t("rider.playing")
                } else {
                    s::text(
                        cx,
                        "rider.phaseStatus",
                        &[
                            ("basis", cx.t(if r["saved"] == true { "rider.savedBasis" } else { "rider.studyBasis" })),
                            ("phase", format!("{}°", controls::compact(&r["phase_deg"], cx.tr, 1))),
                        ],
                    )
                });
                ui.collapsing(cx.t("rider.gif"), |ui| {
                    ui.weak(cx.t("rider.gifHelp"));
                    ui.add_enabled_ui(!exporting && !self.query.busy(), |ui| {
                        self.settings.controls(ui, cx, true);
                        if ui.button(cx.t("rider.gifDownload")).clicked() {
                            self.playing = None;
                            let mut payload = self.payload(cx, false);
                            payload.as_object_mut().unwrap().remove("include_frames");
                            payload["language"] = json!(cx.project.drawing_language());
                            self.gif.start(cx, true, payload, self.settings.clone());
                        }
                    });
                });
            }
            ui.horizontal(|ui| {
                let usable = self.report.as_ref().is_some_and(|r| r["status"] == "ready")
                    && !exporting
                    && !self.query.busy()
                    && self.playing.is_none();
                if ui.add_enabled(usable, egui::Button::new(cx.t("rider.save"))).clicked() {
                    self.save(cx, false);
                }
                if self.report.as_ref().is_some_and(|r| r["saved"] == true)
                    && ui
                        .add_enabled(
                            !exporting && !self.query.busy() && self.playing.is_none(),
                            egui::Button::new(cx.t("rider.remove")),
                        )
                        .clicked()
                {
                    self.save(cx, true);
                }
                if ui.add_enabled(usable, egui::Button::new(cx.t("rider.download"))).clicked() {
                    cx.report(s::save_json(self.report.as_ref().unwrap(), "studio-postura.json"), None);
                }
            });
        }
        if let Some(key) = self.status {
            ui.label(cx.t(key));
        }
        if exporting {
            ui.spinner();
            ui.label(cx.t("steering.gifEncoding"));
        }
        s::error(ui, &self.gif.error);
        if self.gif.ready {
            ui.label(cx.t("rider.gifReady"));
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.weak(cx.t("rider.panelHelp"));
        self.profile.panel(ui, cx);
        ui.horizontal(|ui| {
            for (key, id) in [("fit.rider", "rider-survey"), ("equipment.fit", "fit")] {
                if ui.button(cx.t(key)).clicked() {
                    cx.request(Request::Open(id.into()));
                }
            }
        });
        ui.separator();
        self.study(ui, cx);
        ui.separator();
        self.mass.panel(ui, cx);
    }
}
fn fields(ui: &mut egui::Ui, cx: &Cx, config: &mut Value, definitions: &[(&str, &str, f64, f64)]) -> bool {
    let mut changed = false;
    for (key, label, min, max) in definitions {
        let mut value = config[*key].as_f64().unwrap_or(0.);
        let title = s::text(
            cx,
            "rider.input",
            &[("label", cx.t(label)), ("unit", if key.ends_with("_mm") { "mm" } else { "°" }.into())],
        );
        if a::number(ui, &title, &mut value, *min..=*max) {
            config[*key] = json!(value);
            changed = true;
        }
    }
    changed
}
fn scene(r: &Value) -> Scene {
    let mut scene = Scene::default();
    let point = |p: &Value| a::point(p).map(|[x, z]| [x, -z]);
    for wheel in r["bicycle"]["wheels"].as_array().into_iter().flatten() {
        if let Some(p) = point(&wheel["center_xz_mm"]) {
            scene.circle(p, wheel["radius_mm"].as_f64().unwrap_or(0.), a::BIKE, false);
        }
    }
    for path in r["bicycle"]["paths_xz_mm"].as_array().into_iter().flatten() {
        scene.path(path.as_array().into_iter().flatten().filter_map(point).collect(), a::BIKE, 1.5);
    }
    let pose = &r["pose"];
    let hip = point(&pose["hip_xz_mm"]);
    let shoulder = point(&pose["shoulder_xz_mm"]);
    if let (Some(hip), Some(shoulder)) = (hip, shoulder) {
        scene.path(vec![hip, shoulder], a::BROWN, 3.);
        if let (Some(elbow), Some(hand)) = (point(&pose["arm"]["joint_xz_mm"]), point(&r["contacts"]["hand_xz_mm"])) {
            scene.path(vec![shoulder, elbow, hand], a::BROWN, 3.);
        }
        for side in ["left", "right"] {
            let leg = &pose[side];
            let color = if side == "left" { a::BLUE } else { a::RED };
            if let Some(p) = point(&leg["pedal_axis_xz_mm"]) {
                scene.path(vec![[0., 0.], p], a::BIKE, 2.);
            }
            if let (Some(knee), Some(ankle)) = (point(&leg["knee"]["joint_xz_mm"]), point(&leg["ankle_xz_mm"])) {
                if side == "left" {
                    scene.dashed(vec![hip, knee, ankle], color, 3.);
                } else {
                    scene.path(vec![hip, knee, ankle], color, 3.);
                }
            }
            if let (Some(heel), Some(toe)) = (point(&leg["heel_xz_mm"]), point(&leg["toe_xz_mm"])) {
                if side == "left" {
                    scene.dashed(vec![heel, toe], color, 3.);
                } else {
                    scene.path(vec![heel, toe], color, 3.);
                }
            }
            if let Some(p) = point(&leg["pedal_contact_xz_mm"]) {
                scene.circle(p, 9., a::BROWN, true);
            }
        }
        for p in [Some(hip), Some(shoulder), point(&r["contacts"]["saddle_xz_mm"]), point(&r["contacts"]["hand_xz_mm"])]
            .into_iter()
            .flatten()
        {
            scene.circle(p, 9., a::BROWN, true);
        }
    }
    scene
}
impl Area for Rider {
    fn id(&self) -> &'static str {
        "rider"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Rider]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.add_enabled_ui(ordinary_tools(cx.project.document()), |ui| {
            self.content(ui, cx);
        });
    }
    fn toolbar(&mut self, b: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if b == Bar::Drawing
            && ui.add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("rider.view"))).clicked()
        {
            self.tab = 1;
            self.open(cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if matches!(r,Request::Open(id)if ["rider","rider-profile","rider-view"].contains(&id.as_str())) {
            if ordinary_tools(cx.project.document()) {
                self.tab = if matches!(r,Request::Open(id)if id=="rider-profile") { 0 } else { 1 };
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
        let was_open = self.open;
        let mut open = self.open;
        egui::Window::new(cx.t("rider.panelTitle"))
            .id(egui::Id::new("components.rider"))
            .open(&mut open)
            .default_size([900., 720.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(740.).show(ui, |ui| {
                    ui.add_enabled_ui(ordinary_tools(cx.project.document()), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (tab, key) in [(0, "riderProfile.title"), (1, "rider.title"), (2, "rider.mass.title")] {
                                ui.selectable_value(&mut self.tab, tab, cx.t(key));
                            }
                        });
                        ui.separator();
                        match self.tab {
                            0 => self.profile.panel(ui, cx),
                            2 => self.mass.panel(ui, cx),
                            _ => self.study(ui, cx),
                        }
                        ui.horizontal_wrapped(|ui| {
                            for (key, id) in
                                [("fit.rider", "rider-survey"), ("equipment.fit", "fit"), ("rider.shoes", "shoe-left")]
                            {
                                if ui.button(cx.t(key)).clicked() {
                                    cx.request(Request::Open(id.into()));
                                }
                            }
                        });
                    });
                    if ui.button(cx.t("common.close")).clicked() {
                        self.open = false;
                    }
                });
            });
        self.open &= open;
        if was_open && !self.open {
            self.ticket += 1;
            self.query.discard();
            self.due = None;
            self.frames = None;
            self.playing = None;
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if let Ok(id) = std::env::var("BIKECRAFT_COMPONENTS_STUDY") {
                if ["rider", "rider-profile", "rider-mass"].contains(&id.as_str()) {
                    self.tab = if id == "rider-profile" {
                        0
                    } else if id == "rider-mass" {
                        2
                    } else {
                        1
                    };
                    self.open(cx);
                }
            }
        }
        if self.generation.is_some_and(|g| g != cx.project.generation())
            || (self.generation.is_some() && self.document_rider != cx.project.document()["rider"])
        {
            self.refresh(cx);
        }
        if let Some(r) = self.query.take() {
            if self.active == self.ticket {
                self.accept(r);
            }
        }
        if self.due.is_some_and(|t| t <= Instant::now()) && !self.query.busy() {
            self.due = None;
            self.active = self.ticket;
            self.query.start(cx.egui, "project.rider", self.payload(cx, false));
        }
        if self.due.is_some() {
            cx.egui.request_repaint_after(Duration::from_millis(100));
        }
        self.gif.poll("pedalata-bikecraft.gif");
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self { capture: true, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::{complete, wait, Harness};
    #[test]
    fn rider_drafts_save_cycle_play_pause_and_remove_preserve_profile_and_crank_phase() {
        let mut h = complete();
        h.project.edit("assembly.rider",json!({"configuration":{"avatar_basis":"example","body_measurements":{"protocol":"bikecraft-body-v1","provenance":"assisted","height_mm":1750},"posture_preference":"endurance"}}),None).unwrap();
        let mut rider = Rider::default();
        h.with(|cx| rider.open(cx));
        let result = wait(&mut rider.query);
        rider.accept(result);
        let before = h.project.document().clone();
        assert!(rider.has_components);
        rider.configuration["thigh_mm"] = json!(465.123456789);
        rider.phase = 42.;
        rider.variable = true;
        let payload = h.with(|cx| rider.payload(cx, false));
        rider.accept(h.project.query("project.rider", payload));
        assert_eq!(&before, h.project.document());
        let label = h.tr.t("rider.save");
        h.click(&label, |ui, cx| rider.study(ui, cx));
        let saved = h.project.document().clone();
        assert_eq!(saved["rider"]["avatar_basis"], "entered");
        assert_eq!(saved["rider"]["thigh_mm"], 465.123456789);
        assert_eq!(saved["rider"]["body_measurements"], before["rider"]["body_measurements"]);
        assert_eq!(saved["drivetrain"]["crank_phase_deg"], before["drivetrain"]["crank_phase_deg"]);
        h.project.undo().unwrap();
        assert_eq!(&before, h.project.document());
        h.project.redo().unwrap();
        let label = h.tr.t("rider.play");
        h.click(&label, |ui, cx| rider.study(ui, cx));
        assert!(rider.query.busy());
        let result = wait(&mut rider.query);
        rider.accept(result);
        assert_eq!(rider.frames.as_ref().unwrap()["cycle"]["frames"].as_array().unwrap().len(), 72);
        assert_eq!(rider.frames.as_ref().unwrap()["cycle"]["direction"], "decreasing_phase");
        assert!(rider.playing.is_some());
        let label = h.tr.t("rider.pause");
        h.click(&label, |ui, cx| rider.study(ui, cx));
        assert!(rider.playing.is_none());
        assert_eq!(&saved, h.project.document());
        h.evidence("rider-cycle", rider.frames.as_ref().unwrap());
        h.evidence("rider-bike", &saved);
        h.evidence("rider-report", rider.report.as_ref().unwrap());
        h.with(|cx| rider.save(cx, true));
        let removed = &h.project.document()["rider"];
        assert_eq!(removed["body_measurements"], saved["rider"]["body_measurements"]);
        assert_eq!(removed["avatar_basis"], "example");
        assert_eq!(removed["thigh_mm"], 450.);
        h.project.undo().unwrap();
        assert_eq!(&saved, h.project.document());
        h.with(|cx| rider.project_replaced(cx));
        assert!(!rider.open && rider.frames.is_none() && rider.configuration.is_null() && rider.report.is_none());
    }
    #[test]
    fn missing_components_are_named_and_ready_studies_render_in_six_languages() {
        let mut h = Harness::new();
        let mut rider = Rider::default();
        h.with(|cx| rider.open(cx));
        let result = wait(&mut rider.query);
        rider.accept(result);
        assert_eq!(rider.report.as_ref().unwrap()["status"], "missing_components");
        rider.cycle_query = true;
        rider.accept(Ok(rider.report.clone().unwrap()));
        assert!(rider.frames.is_none() && rider.playing.is_none() && !rider.cycle_query);
        let out = h.frame(Vec::new(), |ui, cx| rider.study(ui, cx));
        assert!(Harness::texts(&out).iter().any(|(t, _)| t.contains(&h.tr.t("rider.part.seating"))));
        h = complete();
        h.with(|cx| rider.open(cx));
        let result = wait(&mut rider.query);
        rider.accept(result);
        let before = h.project.document().clone();
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let out = h.frame(Vec::new(), |ui, cx| rider.study(ui, cx));
            for key in ["rider.help", "rider.body", "rider.foot", "rider.kneeRight", "rider.kneeLeft", "rider.elbow"] {
                assert!(Harness::texts(&out).iter().any(|(t, _)| t.contains(&h.tr.t(key))), "{lang} {key}");
            }
        }
        assert_eq!(&before, h.project.document());
    }
}
