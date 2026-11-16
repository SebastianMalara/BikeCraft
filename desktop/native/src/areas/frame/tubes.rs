//! Tube profiles, resolved section inspector and upper/lower seat sleeves.
use super::{
    construction::{self as c, num},
    model::{format_number, Snapshot},
    profile::{self, Draft, Section, Sleeve, KINDS, ROLES},
};
use crate::{
    area::{Area, Cx, Panel, Request},
    i18n::I18n,
};
use eframe::egui::{self, Color32, Stroke};
use serde_json::{json, Value};

pub struct Tubes {
    role: usize,
    stations: [usize; 3],
    profile: Option<(String, Draft, bool)>,
    sleeve: Option<(&'static str, Sleeve, bool)>,
    error: String,
    stock_open: bool,
    bends_open: bool,
    position_open: bool,
}
impl Default for Tubes {
    fn default() -> Self {
        Self {
            role: 0,
            stations: [0; 3],
            profile: None,
            sleeve: None,
            error: String::new(),
            stock_open: false,
            bends_open: false,
            position_open: false,
        }
    }
}

fn amount(tr: &I18n, value: f64) -> String {
    format_number(tr.language(), value, 0, 3, false)
}
fn length(tr: &I18n, value: f64) -> String {
    format!("{} mm", amount(tr, value))
}
fn minimum(tr: &I18n, value: f64) -> String {
    format!("{}{} mm", if value < 0.001 { "< " } else { "≈ " }, amount(tr, value.max(0.001)))
}

impl Tubes {
    fn open_profile(&mut self, cx: &Cx) {
        let role = ROLES[self.role];
        let spec = &cx.project.preview()["effective_geometry"];
        let existing = spec["tube_overrides"][role].is_object();
        let draft = if existing {
            Draft::read(&spec["tube_overrides"][role])
        } else {
            Draft::initial(role, spec, &cx.project.engine().resources().tubes)
        };
        self.profile = Some((role.into(), draft, existing));
        self.sleeve = None;
        self.error.clear();
        self.stock_open = false;
        self.bends_open = false;
    }
    fn open_sleeve(&mut self, key: &'static str, cx: &Cx) {
        let value = &cx.project.preview()["effective_geometry"][key];
        self.sleeve = Some((key, serde_json::from_value(value.clone()).unwrap_or_default(), value.is_object()));
        self.profile = None;
        self.error.clear();
        self.position_open = false;
    }
    fn sleeve_buttons(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        egui::CollapsingHeader::new(cx.t("sleeve.group")).id_salt("seat-sleeves").show(ui, |ui| {
            let s = Snapshot::new(cx.project.preview(), cx.project.document());
            for (key, side) in [("seat_sleeve", "Upper"), ("seat_sleeve_lower", "Lower")] {
                let resolved = &cx.project.preview()[key];
                let settings = &s.spec[key];
                if resolved.is_object() {
                    let mut diameters: Vec<f64> = resolved["bore_profile_mm"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|point| point[1].as_f64())
                        .map(|radius| 2.0 * (radius + num(resolved, "wall_mm", 0.0)))
                        .collect();
                    diameters.sort_by(f64::total_cmp);
                    if let (Some(first), Some(last)) = (diameters.first(), diameters.last()) {
                        let (a, b) = (amount(cx.tr, *first), amount(cx.tr, *last));
                        let diameter = if a == b { a } else { format!("{a}–{b}") };
                        ui.label(cx.tr.f(
                            "sleeve.summary",
                            &[
                                ("length", &amount(cx.tr, num(resolved, "length_mm", 0.0))),
                                ("diameter", &diameter),
                                ("gap", &amount(cx.tr, num(resolved, "rear_disk_gap_mm", 0.0))),
                            ],
                        ));
                    }
                }
                let label = cx.t(&format!("sleeve.{}{side}", if settings.is_object() { "edit" } else { "add" }));
                if ui.add_enabled(!s.constraints.frame_field_locked(key), egui::Button::new(label)).clicked() {
                    self.open_sleeve(key, cx);
                }
            }
        });
    }
    fn inspector(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        let tr = cx.tr;
        let role = ROLES[self.role];
        let tube = &cx.project.preview()["tubing"][role];
        let Some(samples) = tube["stations"].as_array().filter(|samples| !samples.is_empty()) else { return };
        egui::CollapsingHeader::new(cx.t("tube.section")).id_salt("tube-section-inspector").show(ui, |ui| {
            self.stations[self.role] = self.stations[self.role].min(samples.len() - 1);
            let index = &mut self.stations[self.role];
            let label = |i: usize| {
                tr.f(
                    if i == 0 {
                        "tube.stationStart"
                    } else if i == samples.len() - 1 {
                        "tube.stationEnd"
                    } else {
                        "tube.stationOption"
                    },
                    &[("index", &(i + 1).to_string()), ("length", &length(tr, num(&samples[i], "s_mm", 0.0)))],
                )
            };
            ui.label(tr.t("tube.sectionPosition"));
            egui::ComboBox::from_id_salt("tube-sample").selected_text(label(*index)).show_ui(ui, |ui| {
                for i in 0..samples.len() {
                    ui.selectable_value(index, i, label(i));
                }
            });
            let sample = &samples[*index];
            let section = &sample["section"];
            section_plot(ui, section);
            let dimensions = tr.f(
                if section["kind"] == "aero" { "tube.aeroDims" } else { "tube.sectionDims" },
                &[
                    ("width", &length(tr, num(section, "width_mm", 0.0))),
                    ("height", &length(tr, num(section, "height_mm", 0.0))),
                ],
            );
            ui.label(tr.f(
                "tube.sectionReport",
                &[
                    ("dimensions", &dimensions),
                    ("wall", &length(tr, num(section, "wall_mm", 0.0))),
                    ("station", &length(tr, num(sample, "stock_s_mm", 0.0))),
                ],
            ));
            if let Some(value) =
                section["minimum_wall_exact_mm"].as_f64().filter(|_| !tube["minimum_section_wall_exact_mm"].is_number())
            {
                ui.label(tr.f("tube.wallStation", &[("wall", &minimum(tr, value))]));
            }
            ui.label(tr.f(
                "tube.stockReport",
                &[
                    ("start", &length(tr, num(tube, "trim_start_mm", 0.0))),
                    ("end", &length(tr, num(tube, "trim_end_mm", 0.0).max(0.0))),
                ],
            ));
            let wall =
                tube["minimum_lateral_wall_mm"].as_f64().map(|v| ("tube.wallLateral", minimum(tr, v))).or_else(|| {
                    tube["minimum_section_wall_exact_mm"].as_f64().map(|v| ("tube.wallConstant", minimum(tr, v)))
                });
            if let Some((key, value)) = wall {
                ui.label(tr.f(key, &[("wall", &value)]));
            } else if let Some(bound) = tube["minimum_section_wall_bound_mm"].as_f64() {
                let value = if bound < 0.001 {
                    format!("< {}", length(tr, 0.001))
                } else {
                    length(tr, (bound * 1000.0).floor() / 1000.0)
                };
                ui.label(tr.f("tube.wallBound", &[("bound", &value)]));
            }
            if let Some(bound) = tube["minimum_lateral_wall_bound_mm"].as_f64() {
                let floor = (bound * 1000.0).floor();
                let value = if floor / 1000.0 > bound { (floor - 1.0) / 1000.0 } else { floor / 1000.0 };
                ui.label(tr.f("tube.wallLateralBound", &[("bound", &length(tr, value))]));
            }
        });
    }
    fn profile_dialog(&mut self, cx: &mut Cx) {
        let Some((role, draft, existing)) = &mut self.profile else { return };
        let tr = cx.tr;
        let (mut apply, mut reset, mut cancel) = (false, false, false);
        let response = egui::Modal::new(egui::Id::new("tube-profile-editor")).show(cx.egui, |ui| {
            ui.set_width(600.0);
            ui.heading(tr.f("tube.profileTitle", &[("role", &tr.t(&format!("tube.role.{role}")))]));
            ui.label(tr.t("tube.editorHelp"));
            egui::ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                ui.label(tr.t("tube.shape"));
                egui::ComboBox::from_id_salt("tube-kind")
                    .selected_text(tr.t(&format!("tube.kind.{}", draft.kind)))
                    .show_ui(ui, |ui| {
                        for kind in KINDS {
                            ui.selectable_value(&mut draft.kind, kind.into(), tr.t(&format!("tube.kind.{kind}")));
                        }
                    });
                if draft.kind == "aero" {
                    ui.weak(tr.t("tube.aeroNote"));
                }
                if !draft.uniform {
                    ui.weak(tr.t("tube.firstNote"));
                }
                section_fields(ui, tr, &draft.kind, &mut draft.sections[0]);
                egui::CollapsingHeader::new(tr.t("tube.stock"))
                    .open(Some(self.stock_open))
                    .show(ui, |ui| {
                        ui.weak(tr.t("tube.stockHelp"));
                        c::number(ui, tr, "tube.stockLength", &mut draft.stock);
                        c::number(ui, tr, "tube.trim", &mut draft.trim);
                        c::number(ui, tr, "tube.roll", &mut draft.roll);
                        ui.label(tr.t("tube.source"));
                        ui.text_edit_singleline(&mut draft.source);
                        ui.checkbox(&mut draft.reverse, tr.t("tube.reverse"));
                        ui.checkbox(&mut draft.uniform, tr.t("tube.uniform"));
                        if !draft.uniform {
                            let last = draft.sections.len() - 1;
                            let mut remove = None;
                            for index in 1..=last {
                                ui.push_id(("section", index), |ui| {
                                    ui.group(|ui| {
                                        ui.strong(if index == last {
                                            tr.t("tube.finalStation")
                                        } else {
                                            tr.f("tube.station", &[("index", &(index + 1).to_string())])
                                        });
                                        if index != last {
                                            c::number(ui, tr, "tube.stockPosition", &mut draft.sections[index].s);
                                        }
                                        section_fields(ui, tr, &draft.kind, &mut draft.sections[index]);
                                        if index != last && ui.button(tr.t("tube.remove")).clicked() {
                                            remove = Some(index);
                                        }
                                    });
                                });
                            }
                            if let Some(index) = remove {
                                draft.sections.remove(index);
                            }
                            if ui
                                .add_enabled(draft.sections.len() < 16, egui::Button::new(tr.t("tube.addStation")))
                                .clicked()
                            {
                                draft.add_section();
                            }
                        }
                    })
                    .header_response
                    .clicked()
                    .then(|| self.stock_open = !self.stock_open);
                egui::CollapsingHeader::new(tr.t("tube.bends"))
                    .open(Some(self.bends_open))
                    .show(ui, |ui| {
                        ui.weak(tr.f("tube.bendReference", &[("endpoints", &tr.t(&format!("tube.endpoints.{role}")))]));
                        let mut remove = None;
                        for (index, bend) in draft.bends.iter_mut().enumerate() {
                            ui.push_id(("bend", index), |ui| {
                                ui.group(|ui| {
                                    ui.strong(tr.f("tube.bend", &[("index", &(index + 1).to_string())]));
                                    c::percent(ui, tr, "tube.chordPosition", &mut bend.fraction);
                                    c::number(ui, tr, "tube.offset", &mut bend.offset_mm);
                                    c::number(ui, tr, "tube.radius", &mut bend.radius_mm);
                                    if ui.button(tr.t("tube.remove")).clicked() {
                                        remove = Some(index);
                                    }
                                });
                            });
                        }
                        if let Some(index) = remove {
                            draft.bends.remove(index);
                        }
                        if ui.add_enabled(draft.bends.len() < 3, egui::Button::new(tr.t("tube.addBend"))).clicked() {
                            draft.add_bend();
                        }
                    })
                    .header_response
                    .clicked()
                    .then(|| self.bends_open = !self.bends_open);
            });
            c::message(ui, &self.error);
            ui.horizontal(|ui| {
                if *existing {
                    reset = ui
                        .button(tr.t(if role == "seat_tube" { "tube.resetStandard" } else { "tube.resetCatalogue" }))
                        .clicked();
                }
                cancel = ui.button(tr.t("common.cancel")).clicked();
                apply = ui.button(tr.t("tube.apply")).clicked();
            });
        });
        if apply || reset {
            let value = if reset { Ok(None) } else { draft.value().map(Some).map_err(|key| tr.t(key)) };
            let result = value.and_then(|value| {
                let changes =
                    profile::override_changes(&cx.project.preview()["effective_geometry"], role, value.clone());
                let done = if !reset {
                    "tube.updated"
                } else if role == "seat_tube" {
                    "tube.standardRestored"
                } else {
                    "tube.catalogueRestored"
                };
                // Translate the two tube-specific failures before the shared geometry fallback.
                cx.project.edit("project.geometry", json!({"changes":changes}), None).map_err(|message| {
                    profile::error_key(&message, value.as_ref()).map_or_else(
                        || {
                            super::model::error_message(
                                &message,
                                &Snapshot::new(cx.project.preview(), cx.project.document()),
                                tr,
                            )
                        },
                        |key| tr.t(key),
                    )
                })?;
                cx.notify(tr.t(done));
                Ok(())
            });
            match result {
                Ok(()) => self.profile = None,
                Err(error) => {
                    self.bends_open = error == tr.t("tube.bendError")
                        || error.to_lowercase().contains("bend")
                        || error.to_lowercase().contains("fillet")
                        || error.to_lowercase().contains("self-intersect");
                    self.stock_open = !self.bends_open;
                    self.error = error;
                }
            }
        } else if cancel || c::cancelled(&response) {
            if !self.error.is_empty() {
                cx.notify("Profilo del tubo invariato.");
            }
            self.profile = None;
        }
    }
    fn sleeve_dialog(&mut self, cx: &mut Cx) {
        let Some((key, draft, existing)) = &mut self.sleeve else { return };
        let tr = cx.tr;
        let side = if *key == "seat_sleeve" { "Upper" } else { "Lower" };
        let (mut apply, mut remove, mut cancel) = (false, false, false);
        let response = egui::Modal::new(egui::Id::new("seat-sleeve-editor")).show(cx.egui, |ui| {
            ui.set_width(520.0);
            ui.heading(tr.t(&format!("sleeve.title{side}")));
            ui.label(tr.t(&format!("sleeve.help{side}")));
            c::number(ui, tr, "sleeve.length", &mut draft.length_mm);
            c::number(ui, tr, "sleeve.wall", &mut draft.wall_mm);
            egui::CollapsingHeader::new(tr.t("sleeve.position"))
                .open(Some(self.position_open))
                .show(ui, |ui| {
                    c::number(ui, tr, &format!("sleeve.datum{side}"), &mut draft.setback_mm);
                    c::number(ui, tr, "sleeve.gap", &mut draft.radial_gap_mm);
                })
                .header_response
                .clicked()
                .then(|| self.position_open = !self.position_open);
            c::message(ui, &self.error);
            ui.horizontal(|ui| {
                if *existing {
                    remove = ui.button(tr.t("sleeve.remove")).clicked();
                }
                cancel = ui.button(tr.t("common.cancel")).clicked();
                apply = ui.button(tr.t("sleeve.apply")).clicked();
            });
        });
        if apply || remove {
            let value = if remove { Ok(Value::Null) } else { draft.value().map_err(|key| tr.t(key)) };
            let result = value.and_then(|value| {
                cx.project
                    .edit("project.geometry", json!({"changes":{*key:value}}), None)
                    .map_err(|message| profile::error_key(&message, None).map_or(message, |key| tr.t(key)))
            });
            match result {
                Ok(()) => {
                    cx.notify(tr.t("sleeve.updated"));
                    self.sleeve = None;
                }
                Err(error) => {
                    self.position_open = true;
                    self.error = error;
                }
            }
        } else if cancel || c::cancelled(&response) {
            self.sleeve = None;
        }
    }
}

impl Area for Tubes {
    fn id(&self) -> &'static str {
        "tube-profiles"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        let tr = cx.tr;
        ui.separator();
        ui.strong(tr.t("tube.profiles"));
        ui.label(tr.t("tube.member"));
        let spec = &cx.project.preview()["effective_geometry"];
        let available = |role: &str| {
            !((role == "top_tube" && spec["topology"]["omit_top_tube"] == true)
                || (role == "down_tube" && spec["topology"]["omit_down_tube"] == true))
        };
        if !available(ROLES[self.role]) {
            self.role = if available("down_tube") { 1 } else { 2 };
        }
        egui::ComboBox::from_id_salt("profile-member")
            .selected_text(tr.t(&format!("tube.role.{}", ROLES[self.role])))
            .show_ui(ui, |ui| {
                for (index, role) in ROLES.iter().enumerate() {
                    if ui
                        .add_enabled(
                            available(role),
                            egui::Button::selectable(self.role == index, tr.t(&format!("tube.role.{role}"))),
                        )
                        .clicked()
                    {
                        self.role = index;
                    }
                }
            });
        let role = ROLES[self.role];
        let custom = &spec["tube_overrides"][role];
        let resolved = &cx.project.preview()["tubing"][role];
        let text = if custom.is_object() {
            tr.f(
                if resolved.is_object() { "tube.profileResolved" } else { "tube.profileCustom" },
                &[
                    (
                        "kind",
                        &tr.t(&format!("tube.kind.{}", custom["stations"][0]["kind"].as_str().unwrap_or("round"))),
                    ),
                    ("length", &length(tr, num(&resolved["path"], "length_mm", 0.0))),
                ],
            )
        } else if role == "seat_tube" {
            tr.t("tube.profileSeat")
        } else if let Some(code) = spec[role]["code"].as_str() {
            tr.f("tube.profileWithCode", &[("code", code)])
        } else {
            tr.t("tube.profileCatalogue")
        };
        ui.label(text);
        if resolved["continuous_envelope"].is_object() {
            ui.weak(tr.t(if resolved["continuous_envelope"]["status"] == "separated" {
                "tube.envelopeSeparated"
            } else {
                "tube.envelopeUncertain"
            }));
        }
        let s = Snapshot::new(cx.project.preview(), cx.project.document());
        let can_edit =
            !s.constraints.frame_field_locked("tube_overrides") && !s.constraints.is_locked("tube_overrides");
        if ui.add_enabled(can_edit, egui::Button::new(tr.t("tube.edit"))).clicked() {
            self.open_profile(cx);
        }
        if role == "seat_tube" {
            self.sleeve_buttons(ui, cx);
        }
        self.inspector(ui, cx);
    }
    fn windows(&mut self, cx: &mut Cx) {
        self.profile_dialog(cx);
        self.sleeve_dialog(cx);
    }
    fn project_replaced(&mut self, _cx: &mut Cx) {
        *self = Self::default();
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        match request {
            Request::Open(id) if id == "tube-profiles" => {
                self.open_profile(cx);
                true
            }
            Request::Open(id) if ["seat_sleeve", "seat_sleeve_lower"].contains(&id.as_str()) => {
                self.open_sleeve(if id == "seat_sleeve" { "seat_sleeve" } else { "seat_sleeve_lower" }, cx);
                true
            }
            _ => false,
        }
    }
}

fn section_fields(ui: &mut egui::Ui, tr: &I18n, kind: &str, section: &mut Section) {
    c::number(
        ui,
        tr,
        match kind {
            "round" => "tube.diameter",
            "aero" => "tube.rearDiameter",
            _ => "tube.width",
        },
        &mut section.width,
    );
    if kind != "round" {
        c::number(ui, tr, if kind == "aero" { "tube.chord" } else { "tube.height" }, &mut section.height);
    }
    c::number(ui, tr, "tube.wall", &mut section.wall);
    if kind == "rectangular" {
        c::number(ui, tr, "tube.cornerRadius", &mut section.corner);
    }
}

fn section_plot(ui: &mut egui::Ui, section: &Value) {
    let contours: [Vec<[f32; 2]>; 2] = ["outer", "inner"].map(|key| {
        section[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|point| Some([point[0].as_f64()? as f32, point[1].as_f64()? as f32]))
            .collect()
    });
    if contours[0].len() < 3 {
        return;
    }
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for point in &contours[0] {
        for axis in 0..2 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let size = (max[0] - min[0]).max(max[1] - min[1]);
    if size <= 0.0 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(300.0), 220.0), egui::Sense::hover());
    let scale = rect.width().min(rect.height()) / (size * 1.25);
    let centre = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    for (index, points) in contours.iter().enumerate() {
        let points: Vec<_> = points
            .iter()
            .map(|point| rect.center() + egui::vec2((point[0] - centre[0]) * scale, -(point[1] - centre[1]) * scale))
            .collect();
        if points.len() >= 3 {
            ui.painter().add(egui::Shape::convex_polygon(
                points,
                if index == 0 { Color32::from_rgb(57, 94, 77) } else { ui.visuals().panel_fill },
                Stroke::NONE,
            ));
        }
    }
}
