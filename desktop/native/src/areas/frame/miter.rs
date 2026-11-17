//! Miter study and physical 1:1 SVG/PDF/DXF templates, on the shared core.
use super::{
    construction as c, miter_model as m,
    study::{self, Query, Svg},
};
use crate::area::{Area, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub struct Miter {
    open: bool,
    joint: String,
    head_override: bool,
    head: [f64; 2],
    format: String,
    paper: String,
    query: Query,
    export: Query,
    payload: Value,
    export_status: String,
    selected: BTreeSet<String>,
    seen: Option<(u64, u64)>,
    svg: Svg,
    screenshot_checked: bool,
}
impl Default for Miter {
    fn default() -> Self {
        Self {
            open: false,
            joint: "top_head".into(),
            head_override: false,
            head: [52.0; 2],
            format: "svg".into(),
            paper: "a4".into(),
            query: Query::default(),
            export: Query::default(),
            payload: Value::Null,
            export_status: String::new(),
            selected: BTreeSet::new(),
            seen: None,
            svg: Svg::default(),
            screenshot_checked: false,
        }
    }
}
impl Miter {
    fn reset(&mut self) {
        self.query.clear();
        self.export.clear();
        self.payload = Value::Null;
        self.export_status.clear();
    }
    fn open(&mut self, cx: &Cx) {
        if !m::ordinary(cx.project) {
            return;
        }
        self.reset();
        self.open = true;
        self.head_override = false;
        self.selected.clear();
        let spec = &cx.project.preview()["effective_geometry"];
        let lower = c::num(spec, "head_od", 52.0);
        self.head = [lower, c::num(spec, "head_upper_od", lower)];
        let options = m::joints(cx.project.preview(), false);
        if !options.iter().any(|j| j.id == self.joint && j.enabled) {
            self.joint = options.iter().find(|j| j.enabled).map_or("", |j| j.id).into();
        }
        self.seen = Some((cx.project.generation(), cx.project.revision()));
    }
    fn calculate(&mut self, cx: &Cx) {
        self.reset();
        match m::payload(cx.project.document(), &self.joint, self.head_override.then_some(self.head), cx.tr.language())
        {
            Ok(payload) => {
                self.payload = payload.clone();
                self.query.start(cx, "frame.miter", payload);
            }
            Err(error) => self.query.error = error.into(),
        }
    }
    fn can_build(&self, cx: &Cx) -> bool {
        !self.head_override
            && !self.selected.is_empty()
            && !self.query.busy()
            && self.query.report.as_ref().is_some_and(m::accepted)
            && self.seen == Some((cx.project.generation(), cx.project.revision()))
            && self
                .selected
                .iter()
                .all(|id| m::joints(cx.project.preview(), false).iter().any(|j| j.id == id && j.buildable))
            && crate::areas::project::capabilities::current(cx.egui).cad
    }
    fn build(&mut self, cx: &mut Cx) {
        if self.can_build(cx) {
            cx.request(Request::BuildFrameWithMiters {
                document: cx.project.document().clone(),
                miter_joints: self.selected.iter().cloned().collect(),
            });
            self.open = false;
        }
    }
    fn save_svg(&mut self, cx: &mut Cx) {
        let Some(svg) = self.query.report.as_ref().and_then(|r| r["template_svg"].as_str()) else { return };
        match study::save(&format!("sgolatura-{}.svg", self.joint), svg.as_bytes()) {
            Ok(true) => self.export_status = cx.tr.f("miter.export.ready", &[("format", "SVG")]),
            Ok(false) => {}
            Err(error) => cx.fail(error),
        }
    }
}
impl Area for Miter {
    fn id(&self) -> &'static str {
        "miter"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.strong(cx.t("miter.entry.heading"));
        if ui.add_enabled(m::ordinary(cx.project), egui::Button::new(cx.t("miter.entry.open"))).clicked() {
            self.open(cx);
        }
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="miter") {
            self.open(cx);
            true
        } else {
            false
        }
    }
    fn poll(&mut self, cx: &mut Cx) {
        if self.open && self.seen != Some((cx.project.generation(), cx.project.revision())) {
            self.reset();
            self.seen = Some((cx.project.generation(), cx.project.revision()));
            if !m::ordinary(cx.project) {
                self.open = false;
            }
        }
        if self.query.poll() {
            if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("miter-build") {
                crate::smoke::proof_result(
                    &json!({"ok":self.query.report.as_ref().is_some_and(m::accepted),"error":self.query.error,"report":self.query.report}),
                );
            }
            if let Some(report) = &self.query.report {
                if m::accepted(report) {
                    if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("miter-build") {
                        crate::smoke::proof_result(&json!({"ok":true,"joint":report["joint"]}));
                    }
                    let selected = report["joint"].as_str().unwrap_or(&self.joint);
                    let lower = ["down_bb", "down_bb_seat"].contains(&selected);
                    if self.selected.is_empty()
                        || lower && self.selected.iter().any(|j| ["down_bb", "down_bb_seat"].contains(&j.as_str()))
                    {
                        m::select_build(&mut self.selected, selected, true);
                    }
                }
            }
        }
        if self.export.poll() {
            if let Some(report) = self.export.report.take() {
                let file = &report["template_export"];
                let outcome = file["content_base64"]
                    .as_str()
                    .ok_or("miter.export.unavailable")
                    .and_then(study::decode_file)
                    .map_err(|e| cx.t(e))
                    .and_then(|data| study::save(file["filename"].as_str().unwrap_or("sgolatura.pdf"), &data));
                match outcome {
                    Ok(true) => {
                        self.export_status = if file["pages"].as_u64().unwrap_or(1) > 1 {
                            cx.tr.f(
                                "miter.export.tiled",
                                &[
                                    ("pages", &study::number(cx.tr, &file["pages"])),
                                    ("overlap", &study::number(cx.tr, &file["overlap_mm"])),
                                ],
                            )
                        } else {
                            cx.tr.f("miter.export.ready", &[("format", &self.format.to_uppercase())])
                        };
                    }
                    Ok(false) => {}
                    Err(error) => self.export.error = error,
                }
            }
        }
        if !self.screenshot_checked
            && cx.egui.cumulative_frame_nr() > 2
            && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some()
        {
            self.screenshot_checked = true;
            if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").is_ok_and(|id| id == "miter" || id == "miter-build") {
                self.open(cx);
                self.calculate(cx);
            }
        }
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        self.open = false;
        self.reset();
    }
    fn windows(&mut self, cx: &mut Cx) {
        if !self.open {
            return;
        }
        let mut close = false;
        let mut calculate = false;
        let mut download = false;
        let mut changed = false;
        let tr = cx.tr;
        let options = m::joints(cx.project.preview(), false);
        let current = options.iter().find(|j| j.id == self.joint);
        let curved = current.is_some_and(|j| j.curved);
        let response = egui::Modal::new(egui::Id::new("frame-miter-study")).show(cx.egui, |ui| {
            ui.set_width(740.0);
            ui.heading(tr.t("miter.title"));
            ui.label(tr.t("miter.help"));
            egui::ScrollArea::vertical().max_height(620.0).show(ui, |ui| {
                ui.label(tr.t("miter.joint"));
                egui::ComboBox::from_id_salt("miter-joint")
                    .selected_text(egui::RichText::new(tr.t(&format!("miter.joint.{}", self.joint))).monospace())
                    .show_ui(ui, |ui| {
                        for joint in &options {
                            if !joint.visible {
                                continue;
                            }
                            if ui
                                .add_enabled(
                                    joint.enabled,
                                    egui::Button::selectable(
                                        joint.id == self.joint,
                                        egui::RichText::new(tr.t(&format!("miter.joint.{}", joint.id))).monospace(),
                                    ),
                                )
                                .clicked()
                                && self.joint != joint.id
                            {
                                self.joint = joint.id.into();
                                changed = true;
                            }
                        }
                    });
                if !cx.project.preview()["rear_triangle"].is_object() {
                    ui.weak(tr.t("miter.rearHint"));
                } else if options.iter().any(|j| j.id.ends_with("_dropout") && !j.enabled) {
                    ui.weak(tr.t("miter.hoodHint"));
                }
                if self.joint.ends_with("_dropout") {
                    ui.weak(tr.t(if current.is_some_and(|j| j.flange) {
                        if current.is_some_and(|j| j.buildable) {
                            "miter.hood.sector"
                        } else {
                            "miter.hood.thickness"
                        }
                    } else {
                        "miter.hood.cylinder"
                    }));
                }
                if self.joint.ends_with("_head") {
                    egui::CollapsingHeader::new(tr.t("miter.head.options"))
                        .open((self.query.error == "miter.error.headRange").then_some(true))
                        .show(ui, |ui| {
                            changed |= ui.checkbox(&mut self.head_override, tr.t("miter.head.override")).changed();
                            ui.add_enabled_ui(self.head_override, |ui| {
                                for (index, key) in ["miter.head.lower", "miter.head.upper"].into_iter().enumerate() {
                                    let before = self.head[index];
                                    c::number(ui, tr, key, &mut self.head[index]);
                                    changed |= before != self.head[index];
                                }
                            });
                            ui.weak(tr.t("miter.head.optionsHelp"));
                        });
                }
                calculate = ui
                    .add_enabled(
                        !self.query.busy() && current.is_some_and(|j| j.enabled),
                        egui::Button::new(tr.t(if curved { "miter.compute.cut" } else { "miter.compute.template" })),
                    )
                    .clicked();
                if self.query.busy() {
                    ui.spinner();
                    ui.label(tr.t("miter.status.calculating"));
                }
                if !self.query.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, m::failure(&self.query.error, tr));
                }
                if !changed {
                    if let Some(report) = &self.query.report {
                        ui.label(tr.t(m::status(report, &self.joint)));
                        if m::accepted(report) {
                            ui.strong(tr.t(if curved { "miter.preview.curvedTitle" } else { "miter.preview.title" }));
                            ui.label(m::measurements(
                                report,
                                &self.joint,
                                self.payload["head_diameters_mm"].is_array(),
                                tr,
                            ));
                            if let Some(svg) = report["template_svg"].as_str() {
                                if let Err(error) = self.svg.show(ui, svg) {
                                    ui.colored_label(ui.visuals().error_fg_color, error);
                                }
                            }
                            if report["head_setup"].is_object() {
                                egui::CollapsingHeader::new(tr.t("miter.head.precut")).show(ui, |ui| {
                                    let (a, b) = m::head_edges(report, tr);
                                    ui.label(a);
                                    ui.label(b);
                                });
                            }
                            if !curved {
                                ui.label(tr.t("miter.export.format"));
                                let before = (&self.format, &self.paper);
                                let previous = (before.0.clone(), before.1.clone());
                                egui::ComboBox::from_id_salt("miter-export-format")
                                    .selected_text(tr.t(&format!("miter.export.{}", self.format)))
                                    .show_ui(ui, |ui| {
                                        for format in ["svg", "pdf", "dxf"] {
                                            ui.selectable_value(
                                                &mut self.format,
                                                format.into(),
                                                tr.t(&format!("miter.export.{format}")),
                                            );
                                        }
                                    });
                                if self.format == "pdf" {
                                    ui.label(tr.t("miter.export.paper"));
                                    egui::ComboBox::from_id_salt("miter-paper")
                                        .selected_text(self.paper.to_uppercase())
                                        .show_ui(ui, |ui| {
                                            for (id, label) in [("a4", "A4"), ("a3", "A3"), ("letter", "Letter")] {
                                                ui.selectable_value(&mut self.paper, id.into(), label);
                                            }
                                        });
                                }
                                if previous != (self.format.clone(), self.paper.clone()) {
                                    self.export.clear();
                                    self.export_status.clear();
                                }
                                ui.weak(tr.t(&format!("miter.export.{}Help", self.format)));
                                if self.export.busy() {
                                    ui.spinner();
                                    ui.label(tr.t("miter.export.preparing"));
                                }
                                ui.label(&self.export_status);
                                if !self.export.error.is_empty() {
                                    ui.colored_label(ui.visuals().error_fg_color, m::failure(&self.export.error, tr));
                                }
                                download = ui
                                    .add_enabled(
                                        !self.export.busy(),
                                        egui::Button::new(
                                            tr.f("miter.export.download", &[("format", &self.format.to_uppercase())]),
                                        ),
                                    )
                                    .clicked();
                            }
                        }
                    }
                }
                let explicit = self
                    .query
                    .report
                    .as_ref()
                    .is_some_and(|r| r["target"]["diameter_basis"] == "explicit_analysis_input");
                if !explicit && !current.is_some_and(|j| j.id.ends_with("_dropout") && !j.buildable) {
                    egui::CollapsingHeader::new(tr.t("miter.build.options"))
                        .default_open(std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("miter-build"))
                        .show(ui, |ui| {
                            ui.weak(tr.t("miter.build.help"));
                            ui.strong(tr.t("miter.build.selection"));
                            for joint in &options {
                                if !joint.buildable && (!joint.id.starts_with("top_") && !joint.id.starts_with("down_"))
                                {
                                    continue;
                                }
                                let mut on = self.selected.contains(joint.id);
                                if ui
                                    .add_enabled(
                                        joint.buildable,
                                        egui::Checkbox::new(
                                            &mut on,
                                            egui::RichText::new(tr.t(&format!("miter.joint.{}", joint.id))).monospace(),
                                        ),
                                    )
                                    .changed()
                                {
                                    m::select_build(&mut self.selected, joint.id, on);
                                }
                            }
                            ui.weak(tr.t("miter.build.lowerHint"));
                            if ui
                                .add_enabled(self.can_build(cx), egui::Button::new(tr.t("miter.build.start")))
                                .clicked()
                            {
                                self.build(cx);
                                close = true;
                            }
                            if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("miter-build") {
                                ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                            }
                        });
                }
            });
            close |= ui.button(tr.t("common.close")).clicked();
        });
        if changed {
            self.reset();
        }
        if calculate {
            self.calculate(cx);
        }
        if download {
            if self.format == "svg" {
                self.save_svg(cx);
            } else {
                let mut payload = self.payload.clone();
                payload["template_format"] = json!(self.format);
                if self.format == "pdf" {
                    payload["paper"] = json!(self.paper);
                }
                self.export_status.clear();
                self.export.start(cx, "frame.miter", payload);
            }
        }
        if close || c::cancelled(&response) {
            self.open = false;
            self.reset();
        }
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn selected_miters_emit_an_immutable_build_snapshot_and_refuse_analysis_stale_or_omitted_inputs() {
        let mut h = crate::areas::project::test_support::Harness::without_host();
        let mut area = Miter::default();
        h.cx(|cx| area.open(cx));
        area.query.report = Some(
            h.project.query("frame.miter", m::payload(h.project.document(), "top_head", None, "en").unwrap()).unwrap(),
        );
        area.selected.insert("top_head".into());
        let document = h.project.document().clone();
        h.cx(|cx| area.build(cx));
        assert_eq!(
            h.requests.pop(),
            Some(Request::BuildFrameWithMiters { document: document.clone(), miter_joints: vec!["top_head".into()] })
        );
        assert_eq!(h.project.document(), &document);
        area.head_override = true;
        assert!(!h.cx(|cx| area.can_build(cx)));
        area.head_override = false;
        h.project.apply(json!({"reach":390.}), None).unwrap();
        assert!(!h.cx(|cx| area.can_build(cx)));
        h.cx(|cx| area.open(cx));
        area.selected.insert("seat_left_dropout".into());
        assert!(!h.cx(|cx| area.can_build(cx)));
    }
}
