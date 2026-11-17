//! Telescopic fork travel and the steering/compression product domain.
use super::{
    analysis_ui::{self as a, Query, Scene},
    controls, ordinary_tools,
    steering::clearance,
    study_ui as s,
};
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
pub(super) struct ForkTravel {
    open: bool,
    capture: bool,
    angle: f64,
    step: f64,
    tolerance: f64,
    from: f64,
    to: f64,
    angle_step: f64,
    travel_step: f64,
    domain_tolerance: f64,
    report: Option<Value>,
    domain: Option<Value>,
    query: Query,
    query_domain: bool,
    document: Value,
    report_document: Value,
    domain_document: Value,
    index: usize,
    playing: Option<Instant>,
    paused: bool,
    play_index: usize,
    error: Option<String>,
    domain_error: Option<String>,
    status: Option<&'static str>,
    fixed_ticket: u64,
    domain_ticket: u64,
    active_ticket: u64,
}
impl Default for ForkTravel {
    fn default() -> Self {
        Self {
            open: false,
            capture: false,
            angle: 0.,
            step: 5.,
            tolerance: 1.,
            from: -30.,
            to: 30.,
            angle_step: 15.,
            travel_step: 10.,
            domain_tolerance: 1.,
            report: None,
            domain: None,
            query: Query::default(),
            query_domain: false,
            document: Value::Null,
            report_document: Value::Null,
            domain_document: Value::Null,
            index: 0,
            playing: None,
            paused: false,
            play_index: 0,
            error: None,
            domain_error: None,
            status: None,
            fixed_ticket: 0,
            domain_ticket: 0,
            active_ticket: 0,
        }
    }
}
impl ForkTravel {
    fn available(cx: &Cx) -> bool {
        ordinary_tools(cx.project.document())
            && cx.project.document()["front_end"]["suspension"].is_object()
            && !missing_down(cx.project.document())
    }
    fn open(&mut self, cx: &Cx) {
        self.open = true;
        self.report = None;
        self.domain = None;
        self.domain_error = None;
        self.status = None;
        self.run(cx, false);
    }
    fn payload(&self, cx: &Cx, domain: bool) -> Result<Value, String> {
        if domain {
            if self.from >= self.to {
                return Err(cx.t("forkDomain.badRange"));
            }
            Ok(
                json!({"document":cx.project.document(),"from_deg":self.from,"to_deg":self.to,"max_step_deg":self.angle_step,"max_step_mm":self.travel_step,"tolerance_mm":self.domain_tolerance}),
            )
        } else {
            Ok(
                json!({"document":cx.project.document(),"max_step_mm":self.step,"tolerance_mm":self.tolerance,"steering_angle_deg":self.angle}),
            )
        }
    }
    fn run(&mut self, cx: &Cx, domain: bool) {
        if self.query.busy() {
            return;
        }
        self.playing = None;
        self.paused = false;
        self.error = None;
        self.query_domain = domain;
        self.active_ticket = if domain { self.domain_ticket } else { self.fixed_ticket };
        self.document = cx.project.document().clone();
        self.status = None;
        match self.payload(cx, domain) {
            Ok(payload) => {
                if domain {
                    self.domain = None;
                    self.domain_error = None;
                }
                let op = if domain { "project.fork_steering_envelope" } else { "project.fork_travel" };
                if std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
                    let result = cx.project.query(op, payload);
                    self.accept(cx, result);
                } else {
                    self.query.start(cx.egui, op, payload);
                }
            }
            Err(e) => {
                if domain {
                    self.domain_error = Some(e)
                } else {
                    self.error = Some(e)
                }
            }
        }
    }
    fn accept(&mut self, cx: &Cx, result: Result<Value, String>) {
        if self.active_ticket != if self.query_domain { self.domain_ticket } else { self.fixed_ticket } {
            return;
        }
        if self.document != *cx.project.document() {
            self.status = Some("forkDomain.projectChanged");
            return;
        }
        match result {
            Ok(r) => {
                if self.query_domain {
                    self.domain = Some(r);
                    self.domain_document = self.document.clone();
                } else {
                    let previous =
                        self.report.as_ref().and_then(|r| r["samples"][self.index]["compression_mm"].as_f64());
                    self.index = r["configured_sample_index"].as_u64().unwrap_or(0) as usize;
                    if let (Some(previous), Some(samples)) = (previous, r["samples"].as_array()) {
                        self.index = samples
                            .iter()
                            .enumerate()
                            .min_by(|(_, a), (_, b)| {
                                (a["compression_mm"].as_f64().unwrap() - previous)
                                    .abs()
                                    .total_cmp(&(b["compression_mm"].as_f64().unwrap() - previous).abs())
                            })
                            .map_or(self.index, |(i, _)| i);
                    }
                    self.report = Some(r);
                    self.report_document = self.document.clone();
                }
            }
            Err(e) => {
                if self.query_domain {
                    self.domain_error = Some(cx.t(if e.contains("exceeds 256 poses") {
                        "forkDomain.tooMany"
                    } else {
                        "forkDomain.failed"
                    }));
                } else {
                    self.error = Some(e);
                }
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        if self.report.is_some() && self.report_document != *cx.project.document() {
            self.playing = None;
            self.status = Some("forkDomain.projectChanged");
        }
        if self.domain.is_some() && self.domain_document != *cx.project.document() {
            self.domain = None;
            self.domain_error = Some(cx.t("forkDomain.projectChanged"));
        }
        ui.weak(cx.t("fork-travel.help"));
        if self.query.busy() {
            ui.spinner();
            ui.label(cx.t(if self.query_domain { "forkDomain.calculating" } else { "fork-travel.calculating" }));
        }
        if let Some(key) = self.status {
            ui.label(cx.t(key));
        }
        s::error(ui, &self.error);
        if let Some(r) = self.report.clone() {
            ui.label(s::text(
                cx,
                "fork-travel.complete",
                &[("count", r["samples"].as_array().map_or(0, Vec::len).to_string())],
            ));
            ui.label(s::text(
                cx,
                "fork-travel.steeringPose",
                &[("angle", controls::number(&r.get("steering_angle_deg").cloned().unwrap_or(json!(0)), cx.tr))],
            ));
            for (pair, row) in r["clearances"].as_object().into_iter().flatten() {
                ui.label(s::text(
                    cx,
                    "steering.poseRow",
                    &[("part", cx.t(&format!("steering.part.{pair}"))), ("range", clearance(cx, row))],
                ));
                if ui
                    .button(s::text(
                        cx,
                        "fork-travel.sample",
                        &[("compression", controls::number(&row["worst_sample_mm"], cx.tr))],
                    ))
                    .clicked()
                {
                    self.index = row["worst_sample_index"].as_u64().unwrap_or(0) as usize;
                    self.playing = None;
                    self.paused = false;
                }
            }
            let samples = r["samples"].as_array().unwrap();
            if let Some(start) = self.playing {
                let interval = (1.7 / (samples.len().saturating_sub(1).max(1)) as f64).max(0.032);
                let index = self.play_index + (start.elapsed().as_secs_f64() / interval) as usize;
                if index >= samples.len() - 1 {
                    self.index = samples.len() - 1;
                    self.playing = None;
                    self.paused = false;
                } else {
                    self.index = index;
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
            }
            self.index = self.index.min(samples.len() - 1);
            let sample = &samples[self.index];
            travel_scene(&r, sample).draw(ui, travel_bounds(&r), 280.);
            if r["down_tube"]["basis"] != "straight_ellipse" {
                ui.weak(cx.t("fork-travel.profile"));
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.index, 0..=samples.len() - 1)
                        .show_value(false)
                        .text(cx.t("fork-travel.slider")),
                )
                .changed()
            {
                self.playing = None;
                self.paused = false;
            }
            ui.label(s::text(
                cx,
                "fork-travel.position",
                &[
                    ("compression", controls::number(&samples[self.index]["compression_mm"], cx.tr)),
                    ("travel", controls::number(&r["travel_mm"], cx.tr)),
                ],
            ));
            if ui
                .button(cx.t(if self.playing.is_some() {
                    "fork-travel.pause"
                } else if self.paused {
                    "fork-travel.resume"
                } else {
                    "fork-travel.play"
                }))
                .clicked()
            {
                if self.playing.is_some() {
                    self.playing = None;
                    self.paused = true;
                } else {
                    if !self.paused {
                        self.index = 0;
                    }
                    self.play_index = self.index;
                    self.playing = Some(Instant::now());
                }
            }
            for (pair, row) in samples[self.index]["clearances"].as_object().into_iter().flatten() {
                ui.label(format!("{} · {}", cx.t(&format!("steering.part.{pair}")), clearance(cx, row)));
            }
        }
        ui.collapsing(cx.t("fork-travel.precision"), |ui| {
            let mut changed = a::number(ui, &cx.t("steering.angle"), &mut self.angle, -110. ..=110.);
            changed |= a::number(ui, &cx.t("fork-travel.step"), &mut self.step, 2.5..=25.);
            changed |= a::number(ui, &cx.t("fork-travel.tolerance"), &mut self.tolerance, 0.2..=5.);
            if changed {
                self.playing = None;
                self.fixed_ticket += 1;
                self.status = Some("forkDomain.changed");
            }
            if ui.add_enabled(!self.query.busy(), egui::Button::new(cx.t("fork-travel.run"))).clicked() {
                self.run(cx, false);
            }
        });
        ui.collapsing(cx.t("forkDomain.heading"), |ui| {
            ui.weak(cx.t("forkDomain.help"));
            let mut changed = false;
            for (key, value, min, max) in [
                ("forkDomain.from", &mut self.from, -110., 110.),
                ("forkDomain.to", &mut self.to, -110., 110.),
                ("forkDomain.angleStep", &mut self.angle_step, 5., 35.),
                ("forkDomain.travelStep", &mut self.travel_step, 2.5, 25.),
                ("fork-travel.tolerance", &mut self.domain_tolerance, 0.2, 5.),
            ] {
                changed |= a::number(ui, &cx.t(key), value, min..=max);
            }
            if changed {
                self.domain = None;
                self.domain_ticket += 1;
                self.domain_error = Some(cx.t("forkDomain.changed"));
            }
            if ui.add_enabled(!self.query.busy(), egui::Button::new(cx.t("forkDomain.run"))).clicked() {
                self.run(cx, true);
            }
            s::error(ui, &self.domain_error);
            if let Some(r) = &self.domain {
                ui.label(s::text(
                    cx,
                    "forkDomain.interval",
                    &[
                        ("from", controls::number(&r["from_deg"], cx.tr)),
                        ("to", controls::number(&r["to_deg"], cx.tr)),
                        ("travel", controls::number(&r["travel_mm"], cx.tr)),
                    ],
                ));
                for pair in ["tire_to_down_tube", "crown_to_tire"] {
                    ui.label(s::text(
                        cx,
                        "steering.poseRow",
                        &[("part", cx.t(&format!("steering.part.{pair}"))), ("range", clearance(cx, &r[pair]))],
                    ));
                }
                ui.label(s::text(
                    cx,
                    "forkDomain.worst",
                    &[
                        ("angle", controls::number(&r["tire_to_down_tube"]["worst_angle_deg"], cx.tr)),
                        ("compression", controls::number(&r["tire_to_down_tube"]["worst_compression_mm"], cx.tr)),
                    ],
                ));
                let count = r["angles"].as_array().map_or(0, Vec::len)
                    * r["compression_samples_mm"].as_array().map_or(0, Vec::len);
                ui.label(s::text(cx, "forkDomain.complete", &[("count", count.to_string())]));
            }
        });
        if self.error.is_some()
            && ui.add_enabled(!self.query.busy(), egui::Button::new(cx.t("analysis.retry"))).clicked()
        {
            self.run(cx, false);
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
}
fn missing_down(doc: &Value) -> bool {
    doc.get("frame").unwrap_or(doc)["geometry"]["topology"]["omit_down_tube"] == true
}
fn travel_scene(r: &Value, sample: &Value) -> Scene {
    let mut scene = Scene::default();
    let vertices = r["down_tube"]["vertices_mm"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some([p[0].as_f64()?, -p[2].as_f64()?]))
        .collect();
    scene.polygon(s::hull(vertices), a::BROWN);
    let axle = &sample["front_axle_mm"];
    if let (Some(x), Some(z)) = (axle[0].as_f64(), axle[2].as_f64()) {
        if r["tire_outline_offsets_mm"].is_array() {
            let vertices = r["tire_outline_offsets_mm"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some([x + p[0].as_f64()?, -z - p[2].as_f64()?]))
                .collect();
            scene.polygon(s::hull(vertices), a::BIKE);
        } else {
            scene.circle([x, -z], r["tire_radius_mm"].as_f64().unwrap_or(0.), a::BIKE, false);
        }
    }
    scene.path(
        sample["fork_path_mm"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some([p[0].as_f64()?, -p[2].as_f64()?]))
            .collect(),
        a::BLUE,
        3.,
    );
    for row in sample["clearances"].as_object().into_iter().flatten().map(|(_, r)| r) {
        let p = &row["witness_mm"];
        if let (Some(x), Some(z)) = (p[0].as_f64(), p[2].as_f64()) {
            scene.circle([x, -z], 7., a::RED, true);
        }
    }
    scene
}
fn travel_bounds(r: &Value) -> Option<[f64; 4]> {
    let mut scene = Scene::default();
    if let Some(samples) = r["samples"].as_array() {
        for sample in [samples.first()?, samples.last()?] {
            scene.marks.extend(travel_scene(r, sample).marks);
        }
    }
    scene.bounds()
}
impl Area for ForkTravel {
    fn id(&self) -> &'static str {
        "fork-travel"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Cockpit]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if !cx.project.document()["front_end"]["suspension"].is_object() {
            return;
        }
        if missing_down(cx.project.document()) {
            ui.weak(cx.t("topology.requiresDown"));
        }
        if ui.add_enabled(Self::available(cx), egui::Button::new(cx.t("fork-travel.title"))).clicked() {
            self.open(cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if matches!(r,Request::Open(id)if id=="fork-travel"||id=="fork-steering-envelope") {
            if Self::available(cx) {
                self.open(cx);
            } else {
                cx.fail(cx.t(if ordinary_tools(cx.project.document()) {
                    "topology.requiresDown"
                } else {
                    "special.catalog.active"
                }));
            }
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let mut open = self.open;
        egui::Window::new(cx.t("fork-travel.title"))
            .id(egui::Id::new("components.fork-travel"))
            .open(&mut open)
            .default_size([820., 710.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(720.).show(ui, |ui| self.content(ui, cx));
            });
        self.open &= open;
        if !self.open {
            self.query.discard();
            self.playing = None;
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if std::env::var("BIKECRAFT_COMPONENTS_STUDY").as_deref() == Ok("fork-travel") && Self::available(cx) {
                self.open(cx);
            }
        }
        if let Some(r) = self.query.take() {
            self.accept(cx, r);
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self { capture: true, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::{complete, wait, Harness};
    fn bike() -> Harness {
        let mut h = complete();
        h.project
            .edit(
                "project.geometry",
                json!({"front_end_changes":{"suspension":{"travel_mm":80,"compression_mm":20}}}),
                None,
            )
            .unwrap();
        h
    }
    #[test]
    fn travel_samples_worst_jump_and_playback_use_configured_compression_without_edits() {
        let mut h = bike();
        let before = h.project.document().clone();
        let mut study = ForkTravel { step: 25., tolerance: 5., ..Default::default() };
        h.with(|cx| study.open(cx));
        let r = wait(&mut study.query).unwrap();
        h.with(|cx| study.accept(cx, Ok(r)));
        let r = study.report.clone().unwrap();
        assert_eq!(r["samples"][study.index]["compression_mm"], 20.);
        assert_eq!(r["samples"][0]["compression_mm"], 0.);
        assert_eq!(r["samples"].as_array().unwrap().last().unwrap()["compression_mm"], 80.);
        let sample = r["clearances"]["tire_to_down_tube"]["worst_sample_mm"].clone();
        let label =
            h.with(|cx| s::text(cx, "fork-travel.sample", &[("compression", controls::number(&sample, cx.tr))]));
        h.click(&label, |ui, cx| study.content(ui, cx));
        assert_eq!(r["samples"][study.index]["compression_mm"], sample);
        let play = h.tr.t("fork-travel.play");
        h.click(&play, |ui, cx| study.content(ui, cx));
        assert!(study.playing.is_some());
        study.playing = Some(Instant::now() - Duration::from_secs(4));
        h.frame(Vec::new(), |ui, cx| study.content(ui, cx));
        assert!(study.playing.is_none());
        assert_eq!(study.index, r["samples"].as_array().unwrap().len() - 1);
        assert_eq!(&before, h.project.document());
        h.evidence("fork-travel-report", &r);
        h.evidence("suspension-bike", &before);
        h.with(|cx| study.project_replaced(cx));
        assert!(!study.open && !study.query.busy() && study.report.is_none() && study.domain.is_none());
    }
    #[test]
    fn domain_refuses_bad_ranges_and_large_grids_and_invalidates_stale_results() {
        let mut h = bike();
        let mut study = ForkTravel {
            step: 25.,
            travel_step: 25.,
            tolerance: 5.,
            domain_tolerance: 5.,
            from: -15.,
            to: 15.,
            ..Default::default()
        };
        h.with(|cx| study.run(cx, true));
        let r = wait(&mut study.query).unwrap();
        h.with(|cx| study.accept(cx, Ok(r)));
        assert!(study.domain.as_ref().unwrap()["tire_to_down_tube"]["lower_mm"].is_number());
        h.evidence("fork-domain-report", study.domain.as_ref().unwrap());
        study.from = 15.;
        assert_eq!(h.with(|cx| study.payload(cx, true)), Err(h.tr.t("forkDomain.badRange")));
        study.from = -110.;
        study.to = 110.;
        study.angle_step = 5.;
        study.travel_step = 2.5;
        h.with(|cx| study.run(cx, true));
        let error = wait(&mut study.query);
        assert!(error.as_ref().unwrap_err().contains("256 poses"));
        h.with(|cx| study.accept(cx, error));
        assert_eq!(study.domain_error, Some(h.tr.t("forkDomain.tooMany")));
        h.project.edit("assembly.brakes", json!({}), None).unwrap();
        h.frame(Vec::new(), |ui, cx| study.content(ui, cx));
        assert!(study.domain.is_none());
    }
}
