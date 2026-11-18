//! Rear-triangle construction, selection and nominal study clearances.
use super::{
    construction as c,
    form::{self, Field},
    model::{format_number, Snapshot},
    rear_model::{self as m, Draft},
    tube_picking::{self, Outline},
};
use crate::{
    area::{Area, CanvasView, Cx, Panel, Request},
    drawing::{Renderer, ViewBox},
    i18n::I18n,
    project::View,
};
use eframe::egui;
use serde_json::{json, Value};
use std::collections::BTreeSet;

type Highlight = ((u64, u64, View, u32, usize), egui::TextureHandle);

pub struct Rear {
    selected: usize,
    stay: usize,
    draft: Option<Draft>,
    error: String,
    active: bool,
    open: bool,
    panel_visible: bool,
    overlay: bool,
    seen: Option<(u64, u64, View)>,
    outlines: Vec<Outline>,
    renderer: Option<Renderer>,
    texture: Option<((u64, u64, u32), egui::TextureHandle)>,
    highlight: Option<Highlight>,
    screenshot_checked: bool,
    reveal: BTreeSet<&'static str>,
}
impl Default for Rear {
    fn default() -> Self {
        Self {
            selected: 1,
            stay: 1,
            draft: None,
            error: String::new(),
            active: false,
            open: false,
            panel_visible: false,
            overlay: false,
            seen: None,
            outlines: Vec::new(),
            renderer: None,
            texture: None,
            highlight: None,
            screenshot_checked: false,
            reveal: BTreeSet::new(),
        }
    }
}
fn mm(tr: &I18n, value: &Value) -> String {
    value.as_f64().map_or("—".into(), |n| format!("{} mm", format_number(tr.language(), n, 0, 2, false)))
}
fn select_part(ui: &mut egui::Ui, tr: &I18n, selected: &mut usize, parts: &[&str], rear: &Value, label: &str) -> bool {
    ui.label(tr.t(label));
    let before = *selected;
    egui::ComboBox::from_id_salt(label).selected_text(m::label(parts[*selected], tr)).show_ui(ui, |ui| {
        for (index, role) in parts.iter().enumerate() {
            if role.ends_with("_bridge") && !rear["bridges"][role].is_object() {
                continue;
            }
            ui.selectable_value(selected, index, m::label(role, tr));
        }
    });
    before != *selected
}
fn target(row: &Value, tr: &I18n) -> String {
    let id = row["target_id"].as_str().unwrap_or_default();
    let index = |prefix: &str, suffix: &str| {
        id.strip_prefix(prefix)
            .and_then(|id| id.strip_suffix(suffix))
            .and_then(|id| id.parse::<usize>().ok())
            .map(|i| (i + 1).to_string())
    };
    match row["target_kind"].as_str().unwrap_or_default() {
        "tire" => tr.t("rear.target.tyre"),
        "chainring_pitch_proxy" => id.rsplit('_').next().and_then(|id| id.parse::<usize>().ok()).map_or_else(
            || tr.t("rear.target.ringsPitch"),
            |i| tr.f("rear.target.ringPitch", &[("index", &(i + 1).to_string())]),
        ),
        "sprocket_outer_envelope" => {
            if let Some(i) = index("chainring_", "_outer") {
                tr.f("rear.target.chainringOuter", &[("index", &i)])
            } else if let Some(i) = index("cog_", "_outer") {
                tr.f("rear.target.cogOuter", &[("index", &i)])
            } else {
                tr.t("rear.target.outer")
            }
        }
        "chainring_bolt_sweep" => index("chainring_", "_bolt_sweep")
            .map_or_else(|| tr.t("rear.target.bolts"), |i| tr.f("rear.target.ringBolts", &[("index", &i)])),
        "crank_proxy" | "crank_sweep" => tr.f(
            if row["target_kind"] == "crank_sweep" { "rear.target.full" } else { "rear.target.current" },
            &[(
                "part",
                &tr.t(if id.starts_with("cranks") {
                    "rear.target.cranks"
                } else if id.starts_with("crank_left") {
                    "rear.target.crankLeft"
                } else {
                    "rear.target.crankDrive"
                }),
            )],
        ),
        _ => id.into(),
    }
}
impl Rear {
    fn edit(&mut self, cx: &mut Cx) {
        if !m::allowed(cx.project) {
            return;
        }
        self.error.clear();
        self.reveal.clear();
        self.active = true;
        match Draft::load(cx.project) {
            Ok(draft) => {
                self.stay = if self.selected < 4 { self.selected } else { 1 };
                self.draft = Some(draft);
            }
            Err(error) => {
                self.error = m::error(&error, cx.project, cx.tr);
                cx.fail(&self.error);
            }
        }
    }
    fn selection(&mut self, ui: &mut egui::Ui, cx: &Cx) {
        let rear = &cx.project.preview()["rear_triangle"];
        let role = m::PARTS[self.selected];
        let bridge = &rear["bridges"][role];
        let stay = if bridge.is_object() { bridge } else { &rear["stays"][role] };
        let tr = cx.tr;
        let dimension = |key: &str, value: &Value| tr.f(key, &[("size", &mm(tr, value))]);
        if stay.is_object() {
            let mut summary = vec![
                dimension("rear.summary.length", &stay["length_mm"]),
                if stay["normal_diameter_mm"].is_number() {
                    tr.f(
                        "rear.summary.oval",
                        &[
                            ("diameter", &mm(tr, &stay["diameter_mm"])),
                            ("normal", &mm(tr, &stay["normal_diameter_mm"])),
                        ],
                    )
                } else {
                    dimension("rear.summary.diameter", &stay["diameter_mm"])
                },
                dimension("rear.summary.wall", &stay["wall_mm"]),
            ];
            if bridge.is_object() {
                summary.push(dimension("rear.summary.bridgeAxle", &bridge["axle_to_center_xz_mm"]));
            }
            if bridge["brake_hole"].is_object() {
                summary.push(dimension("rear.summary.hole", &bridge["brake_hole"]["diameter_mm"]));
                summary.push(dimension("rear.summary.holeFace", &bridge["brake_hole"]["axle_to_face_xz_mm"]));
            }
            if bridge["brake_hole"]["nut_recess"].is_object() {
                for (key, field) in [("rear.summary.nut", "diameter_mm"), ("rear.summary.depth", "depth_mm")] {
                    summary.push(dimension(key, &bridge["brake_hole"]["nut_recess"][field]));
                }
            }
            ui.label(summary.join(" · "));
            let envelope = &stay["continuous_envelope"];
            if envelope.is_object() {
                let mut text = tr.t(if envelope["status"] == "separated" {
                    "rear.envelope.separated"
                } else {
                    "rear.envelope.inconclusive"
                });
                if let Some(intervals) = envelope["intervals_mm"].as_array() {
                    let intervals = intervals
                        .iter()
                        .map(|p| format!("{}–{}", mm(tr, &p[0]), mm(tr, &p[1])))
                        .collect::<Vec<_>>()
                        .join(&tr.t("rear.envelope.and"));
                    text.push_str(&format!(" {}", tr.f("rear.envelope.review", &[("intervals", &intervals)])));
                }
                ui.weak(text);
            }
            let stations = &stay["self_intersection_witness"]["stations_mm"];
            if stay["self_intersection_status"] == "overlap"
                && stations.as_array().is_some_and(|s| s.len() == 2 && s.iter().all(Value::is_number))
            {
                ui.label(
                    tr.f("rear.wallOverlap", &[("first", &mm(tr, &stations[0])), ("second", &mm(tr, &stations[1]))]),
                );
            }
            let report = rear.get("clearance").unwrap_or(&cx.project.preview()["rear_clearance"]);
            let rows: Vec<_> =
                report["rows"].as_array().into_iter().flatten().filter(|row| row["stay_id"] == role).collect();
            if !rows.is_empty() {
                let response = egui::CollapsingHeader::new(tr.t("rear.clearance.title"))
                    .id_salt("rear-clearances")
                    .open(if self.reveal.contains("rear-clearances") { Some(true) } else { None })
                    .show(ui, |ui| {
                        ui.weak(tr.t("rear.clearance.help"));
                        for row in rows {
                            ui.strong(target(row, tr));
                            let state = match row["status"].as_str() {
                                Some("clear") => "rear.state.clear",
                                Some("overlap") => "rear.state.overlap",
                                Some("inconclusive") => "rear.state.inconclusive",
                                _ => "rear.state.unknown",
                            };
                            let interval = if row["lower_mm"].is_number() && row["upper_mm"].is_number() {
                                tr.f(
                                    "rear.clearance.interval",
                                    &[("lower", &mm(tr, &row["lower_mm"])), ("upper", &mm(tr, &row["upper_mm"]))],
                                )
                            } else {
                                String::new()
                            };
                            ui.label(format!("{}{interval}", tr.t(state)));
                            if let Some(point) = row["witness_center_mm"]
                                .as_array()
                                .filter(|p| p.len() == 3 && p.iter().all(Value::is_number))
                            {
                                let text = point
                                    .iter()
                                    .zip(["X", "Y", "Z"])
                                    .map(|(n, axis)| format!("{axis} {}", mm(tr, n)))
                                    .collect::<Vec<_>>()
                                    .join(" · ");
                                ui.weak(tr.f("rear.clearance.witness", &[("point", &text)]));
                            }
                        }
                    });
                if self.reveal.contains("rear-clearances") {
                    response
                        .header_response
                        .scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                    if ui.clip_rect().contains_rect(response.header_response.rect) {
                        response.header_response.request_focus();
                        self.reveal.remove("rear-clearances");
                    }
                }
            }
        } else {
            ui.label(dimension(
                "rear.summary.plane",
                &rear["dropouts"][if role == "dropout_left" { "left_reference_y_mm" } else { "drive_reference_y_mm" }],
            ));
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        self.panel_visible = true;
        let rear = &cx.project.preview()["rear_triangle"];
        let d = &rear["dropouts"];
        ui.strong(cx.t("rear.panel"));
        if rear.is_object() {
            ui.label(format!("{} · {}", cx.t("rear.referenceSpacing"), mm(cx.tr, &d["reference_spacing_mm"])));
            let mut summary = vec![
                if d["mode"] == "slider" {
                    cx.tr.f("rear.summary.slider", &[("size", &mm(cx.tr, &d["slider_position_mm"]))])
                } else {
                    cx.t("rear.summary.fixed")
                },
                if d["hub_seat_status"] == "unknown" {
                    cx.t("rear.hub.seatUnknown")
                } else {
                    cx.tr.f("rear.hub.declared", &[("size", &mm(cx.tr, &d["hub_seat_diameter_mm"]))])
                },
            ];
            if let Some(key) = match d["interface_check"]["axle_status"].as_str() {
                Some("unknown") => Some("rear.hub.axleUnknown"),
                Some("diameter_mismatch") => Some("rear.hub.axleMismatch"),
                Some("diameter_only") => Some("rear.hub.axleOnly"),
                _ => None,
            } {
                summary.push(cx.t(key));
            }
            let s = Snapshot::new(cx.project.preview(), cx.project.document());
            if d["mode"] == "slider" && s.constraints.frame_locked && s.constraints.is_locked("chainstay") {
                summary.push(cx.t("rear.summary.locked"));
            }
            ui.label(summary.join(" · "));
            let mut notes = Vec::new();
            for (side, key) in [("left", "rear.hub.gapLeft"), ("drive", "rear.hub.gapDrive")] {
                if c::num(&d["hub_seat_plane_gap_mm"], side, 0.0) > 0.0 {
                    notes.push(cx.tr.f(key, &[("size", &mm(cx.tr, &d["hub_seat_plane_gap_mm"][side]))]));
                }
            }
            if d["hub_seat_status"] == "unknown"
                && c::num(d, "old_mm", 0.0) / 2.0
                    > c::num(d, "left_reference_y_mm", 0.0).min(-c::num(d, "drive_reference_y_mm", 0.0))
            {
                notes.push(cx.t("rear.hub.verifyDepth"));
            }
            if !notes.is_empty()
                || (d["hub_seat_diameter_mm"].is_number() && d["interface_check"]["hub_seat_fit"] == "unknown")
            {
                notes.push(cx.t("rear.hub.verifyFit"));
                ui.weak(notes.join(" · "));
            }
            if self.selected >= 6 && !rear["bridges"][m::PARTS[self.selected]].is_object() {
                self.selected = 1;
            }
            if select_part(ui, cx.tr, &mut self.selected, &m::PARTS, rear, "rear.member") {
                self.active = true;
            }
            self.selection(ui, cx);
        } else {
            ui.label(cx.t("rear.summary.standard"));
        }
        let frame_locked = Snapshot::new(cx.project.preview(), cx.project.document()).constraints.frame_locked;
        let key = if !rear.is_object() {
            "rear.configure"
        } else if frame_locked && d["mode"] == "slider" {
            "rear.adjust"
        } else {
            "rear.edit"
        };
        if ui.add_enabled(m::allowed(cx.project), egui::Button::new(cx.t(key))).clicked() {
            self.edit(cx);
        }
        if cx.project.view() == View::Top
            && cx.project.preview()["rear_triangle"].is_object()
            && cx.project.preview()["svg"]
                .as_str()
                .is_some_and(|svg| svg.contains("data-seating=") || svg.contains("data-drivetrain="))
        {
            ui.checkbox(&mut self.overlay, cx.t("rear.planOverlay"));
        }
    }
    fn dialog(&mut self, cx: &mut Cx) {
        let Some(draft) = &mut self.draft else { return };
        let tr = cx.tr;
        let (mut apply, mut cancel) = (false, false);
        let response = egui::Modal::new(egui::Id::new("rear-triangle-editor")).show(cx.egui, |ui| {
            ui.set_width(640.0);
            ui.heading(tr.t("rear.dialog"));
            ui.label(tr.t("rear.context"));
            c::message(ui, &self.error);
            egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                let d = &mut draft.configuration["dropouts"];
                if !draft.position_only
                    && form::choice(
                        ui,
                        tr,
                        d,
                        "mode",
                        "rear.dropout.type",
                        &[("fixed", "rear.dropout.fixed"), ("slider", "rear.dropout.slider")],
                    )
                    && d["mode"] == "slider"
                {
                    draft.set_slider();
                }
                let d = &mut draft.configuration["dropouts"];
                if d["mode"] == "slider" {
                    form::fields(
                        ui,
                        tr,
                        d,
                        &[Field("slider_position_mm", "rear.slider.position", -100.0, 100.0, false)],
                    );
                    ui.weak(format!(
                        "{} {} {}",
                        tr.t(if draft.position_only { "rear.slider.locked" } else { "rear.slider.free" }),
                        tr.t("rear.slider.sign"),
                        tr.f(
                            "rear.slider.travel",
                            &[("min", &mm(tr, &d["slider_min_mm"])), ("max", &mm(tr, &d["slider_max_mm"]))]
                        )
                    ));
                }
                if draft.position_only {
                    return;
                }
                egui::CollapsingHeader::new(tr.t("rear.dropout.details"))
                    .open(self.reveal.remove("dropouts").then_some(true))
                    .default_open(draft.existing && self.selected == 4 || self.selected == 5)
                    .show(ui, |ui| {
                        ui.weak(tr.t("rear.dropout.help"));
                        form::fields(ui, tr, d, &m::DROP_FIELDS);
                        if d["mode"] == "slider" {
                            form::fields(ui, tr, d, &m::LIMITS);
                        }
                        egui::CollapsingHeader::new(tr.t("rear.dropout.hood"))
                            .open(self.reveal.remove("hoods").then_some(true))
                            .show(ui, |ui| {
                                ui.weak(tr.t("rear.dropout.hoodHelp"));
                                ui.weak(tr.t("rear.dropout.hoodScope"));
                                for (side, key) in [("left", "rear.dropout.left"), ("drive", "rear.dropout.drive")] {
                                    ui.push_id(side, |ui| {
                                        ui.strong(tr.t(key));
                                        envelope(ui, tr, &mut d["hoods"], side, false);
                                    });
                                }
                                if d["hoods"].as_object().is_some_and(|o| o.is_empty()) {
                                    d.as_object_mut().unwrap().remove("hoods");
                                }
                            });
                    });
                egui::CollapsingHeader::new(tr.t("rear.stay.details"))
                    .open(self.reveal.remove("stays").then_some(true))
                    .default_open(draft.existing && self.selected < 4)
                    .show(ui, |ui| {
                        let previous = self.stay;
                        if select_part(ui, tr, &mut self.stay, &m::STAYS, &Value::Null, "rear.stay.select")
                            && m::validate_stay(&draft.configuration["stays"][m::STAYS[previous]]).is_err()
                        {
                            self.stay = previous;
                            self.error = tr.t("geometry.invalid");
                        }
                        let role = m::STAYS[self.stay];
                        let stay = &mut draft.configuration["stays"][role];
                        form::fields(ui, tr, stay, &m::SIZE);
                        egui::CollapsingHeader::new(tr.t("rear.stay.flange"))
                            .open(self.reveal.remove("flange").then_some(true))
                            .show(ui, |ui| {
                                for key in ["rear.stay.flangeHelp", "rear.stay.flangeBlank", "rear.stay.flange3d"] {
                                    ui.weak(tr.t(key));
                                }
                                envelope(ui, tr, stay, "dropout_flange", true);
                            });
                        egui::CollapsingHeader::new(tr.t("rear.stay.offsets"))
                            .open(self.reveal.remove("offsets").then_some(true))
                            .show(ui, |ui| {
                                ui.weak(format!(
                                    "{} {}",
                                    tr.t(if role.starts_with("chain") {
                                        "rear.stay.chainStart"
                                    } else {
                                        "rear.stay.seatStart"
                                    }),
                                    tr.t("rear.stay.rearHelp")
                                ));
                                for (key, label) in
                                    [("start_offset_mm", "rear.stay.front"), ("end_offset_mm", "rear.stay.rear")]
                                {
                                    ui.strong(tr.t(label));
                                    for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(tr.f(
                                                "rear.field.attachmentOffset",
                                                &[("attachment", &tr.t(label)), ("axis", axis)],
                                            ));
                                            let mut n = stay[key][i].as_f64().unwrap_or(0.0);
                                            ui.add(egui::DragValue::new(&mut n).speed(0.1).max_decimals(10));
                                            stay[key][i] = json!(n);
                                        });
                                    }
                                }
                                form::toggle(ui, tr, stay, "end_on_dropout", "rear.stay.dropoutLink");
                                ui.weak(tr.t("rear.stay.dropoutLinkHelp"));
                            });
                        egui::CollapsingHeader::new(tr.t("rear.stay.bends"))
                            .open(self.reveal.remove("bends").then_some(true))
                            .show(ui, |ui| {
                                ui.weak(tr.t("rear.stay.bendsHelp"));
                                let mut bends = stay["bends"].as_array().cloned().unwrap_or_default();
                                let mut remove = None;
                                for (i, bend) in bends.iter_mut().enumerate() {
                                    ui.push_id(i, |ui| {
                                        ui.group(|ui| {
                                            ui.strong(tr.f("rear.stay.bend", &[("index", &(i + 1).to_string())]));
                                            let mut fraction = c::num(bend, "fraction", 0.0);
                                            c::percent(ui, tr, "rear.field.bendPosition", &mut fraction);
                                            bend["fraction"] = json!(fraction);
                                            form::fields(ui, tr, bend, &m::BEND);
                                            if ui
                                                .button(tr.t("rear.stay.remove"))
                                                .on_hover_text(
                                                    tr.f("rear.stay.removeBend", &[("index", &(i + 1).to_string())]),
                                                )
                                                .clicked()
                                            {
                                                remove = Some(i);
                                            }
                                        });
                                    });
                                }
                                if let Some(index) = remove {
                                    bends.remove(index);
                                }
                                stay["bends"] = json!(bends);
                            });
                        if ui
                            .add_enabled(
                                stay["bends"].as_array().is_none_or(|b| b.len() < 3),
                                egui::Button::new(tr.t("rear.stay.addBend")),
                            )
                            .clicked()
                        {
                            draft.add_bend(role);
                        }
                    });
                egui::CollapsingHeader::new(tr.t("rear.bridge.details"))
                    .open(self.reveal.remove("bridges").then_some(true))
                    .default_open(draft.existing && self.selected >= 6)
                    .show(ui, |ui| {
                        ui.weak(tr.t("rear.bridge.help"));
                        let nut = self.reveal.remove("nut");
                        for (role, bridge) in ["chain_bridge", "seat_bridge"].into_iter().zip(&mut draft.bridges) {
                            ui.push_id(role, |ui| bridge_ui(ui, tr, role, bridge, nut));
                        }
                    });
            });
            ui.horizontal(|ui| {
                cancel = ui.button(tr.t("common.cancel")).clicked();
                apply = ui.button(tr.t("rear.apply")).clicked();
            });
        });
        if apply {
            match draft.apply(cx.project) {
                Ok(()) => {
                    self.draft = None;
                    self.error.clear();
                    cx.notify(cx.t("rear.status.updated"));
                }
                Err(error) => {
                    if let Some((role, _)) = error.split_once(": ") {
                        if let Some(index) = m::STAYS.iter().position(|stay| *stay == role) {
                            self.stay = index;
                        }
                    }
                    if error.to_lowercase().contains("bridge") {self.reveal.insert("bridges");if error.contains("nut recess"){self.reveal.insert("nut");}}
                    else if error.ends_with("Declared dropout endpoint requires a fixed plate without a hub recess and an endpoint on the plate") {self.reveal.extend(["stays","offsets"]);}
                    else if error.contains("bend")||error.contains("stay")&&error.contains("radius") {self.reveal.extend(["stays","bends"]);}
                    else if error.contains("flange") {self.reveal.extend(["stays","flange"]);}
                    else if ["recess","plate","slot","hood"].iter().any(|word|error.contains(word)){self.reveal.insert("dropouts");if error.contains("hood"){self.reveal.insert("hoods");}}
                    self.error = m::error(&error, cx.project, tr);
                    cx.fail(&self.error);
                }
            }
        } else if cancel || c::cancelled(&response) {
            self.draft = None;
            if !self.error.is_empty() {
                cx.notify(cx.t("rear.status.unchanged"));
            }
            self.error.clear();
        }
    }
}

fn envelope(ui: &mut egui::Ui, tr: &I18n, parent: &mut Value, key: &str, flange: bool) {
    let mut enabled = parent[key].is_object();
    if ui.checkbox(&mut enabled, tr.t("rear.field.hoodDiameter")).changed() {
        if enabled {
            let cylinder = json!({"diameter_mm":null,"center_x_mm":null,"center_z_mm":null,"inward_limit_mm":null,"outward_limit_mm":null});
            parent[key] = if flange {
                json!({"cylinder":cylinder,"center_angle_deg":null,"sweep_deg":null,"wall_mm":null})
            } else {
                cylinder
            };
        } else if let Some(object) = parent.as_object_mut() {
            object.remove(key);
        }
    }
    if enabled {
        let value = &mut parent[key];
        if flange {
            form::fields(ui, tr, &mut value["cylinder"], &m::HOOD);
            form::fields(ui, tr, value, &m::FLANGE);
        } else {
            form::fields(ui, tr, value, &m::HOOD);
        }
    }
}
fn bridge_ui(ui: &mut egui::Ui, tr: &I18n, role: &str, bridge: &mut m::Bridge, reveal_nut: bool) {
    ui.checkbox(&mut bridge.enabled, m::label(role, tr));
    if !bridge.enabled {
        return;
    }
    let mut options = vec![("from_dropout_mm", "rear.bridge.along"), ("axle_to_center_xz_mm", "rear.bridge.axle")];
    if bridge.drill {
        options.push(("axle_to_hole_face_xz_mm", "rear.bridge.face"));
    } else if bridge.reference == "axle_to_hole_face_xz_mm" {
        bridge.reference = "axle_to_center_xz_mm".into();
    }
    let mut ref_value = json!({"reference":bridge.reference});
    form::choice(ui, tr, &mut ref_value, "reference", "rear.field.bridgeReference", &options);
    bridge.reference = ref_value["reference"].as_str().unwrap().into();
    let (key, label) = match bridge.reference.as_str() {
        "axle_to_center_xz_mm" => ("axle_to_center_xz_mm", "rear.field.axleCenter"),
        "axle_to_hole_face_xz_mm" => ("axle_to_hole_face_xz_mm", "rear.field.axleFace"),
        _ => ("from_dropout_mm", "rear.field.along"),
    };
    form::fields(ui, tr, &mut bridge.values, &[Field(key, label, 0.01, 1000.0, false)]);
    form::fields(ui, tr, &mut bridge.values, &m::BRIDGE_SIZE);
    egui::CollapsingHeader::new(tr.t(if bridge.oval { "rear.bridge.oval" } else { "rear.bridge.round" })).show(
        ui,
        |ui| {
            ui.checkbox(&mut bridge.oval, tr.t("rear.bridge.useOval"));
            if bridge.oval {
                form::fields(
                    ui,
                    tr,
                    &mut bridge.values,
                    &[Field("normal_diameter_mm", "rear.field.normalDiameter", 4.0, 60.0, false)],
                );
                ui.weak(tr.t("rear.bridge.profileHelp"));
            }
        },
    );
    egui::CollapsingHeader::new(tr.t(if bridge.drill { "rear.bridge.through" } else { "rear.bridge.drilling" }))
        .open(reveal_nut.then_some(true))
        .show(ui, |ui| {
            ui.checkbox(&mut bridge.drill, tr.t("rear.bridge.addHole"));
            if bridge.drill {
                form::fields(
                    ui,
                    tr,
                    &mut bridge.values,
                    &[Field("brake_hole_diameter_mm", "rear.field.holeDiameter", 1.0, 30.0, false)],
                );
                egui::CollapsingHeader::new(tr.t("rear.bridge.nutSeat")).open(reveal_nut.then_some(true)).show(
                    ui,
                    |ui| {
                        ui.checkbox(&mut bridge.nut, tr.t("rear.bridge.addNutSeat"));
                        if bridge.nut {
                            form::choice(
                                ui,
                                tr,
                                &mut bridge.values["brake_nut_recess"],
                                "side",
                                "rear.bridge.nutFace",
                                &[("negative", "rear.bridge.opposite"), ("positive", "rear.bridge.referenceSide")],
                            );
                            form::fields(ui, tr, &mut bridge.values["brake_nut_recess"], &m::NUT);
                            ui.weak(tr.t("rear.bridge.nutHelp"));
                        }
                    },
                );
            }
        });
    egui::CollapsingHeader::new(tr.t("rear.bridge.curvature")).show(ui, |ui| {
        ui.weak(tr.t("rear.bridge.curvatureHelp"));
        form::fields(ui, tr, &mut bridge.values, &m::BRIDGE_CURVE);
    });
}

impl Area for Rear {
    fn id(&self) -> &'static str {
        "rear-triangle"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Tubes]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        self.content(ui, cx);
    }
    fn poll(&mut self, cx: &mut Cx) {
        self.panel_visible = false;
        let now = (cx.project.generation(), cx.project.revision(), cx.project.view());
        if self.seen != Some(now) {
            self.outlines = tube_picking::outlines_for(
                cx.project.preview()["svg"].as_str().unwrap_or_default(),
                "data-rear-part",
                &m::PARTS,
            );
            self.seen = Some(now);
        }
        if !self.screenshot_checked && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_checked = true;
            match std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() {
                Ok("rear-triangle") => self.edit(cx),
                Ok("rear-plan") => {
                    let _ = cx.project.set_view(View::Top);
                    self.selected = 1;
                    self.active = true;
                    self.open = true;
                }
                _ => {}
            }
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        if self.open {
            let mut open = true;
            let context = cx.egui.clone();
            egui::Window::new(cx.t("rear.panel"))
                .id(egui::Id::new("rear-selection-inspector"))
                .open(&mut open)
                .default_width(440.0)
                .show(&context, |ui| {
                    egui::ScrollArea::vertical().max_height(640.0).show(ui, |ui| self.content(ui, cx));
                });
            self.open = open;
        }
        self.dialog(cx);
    }
    fn project_replaced(&mut self, _: &mut Cx) {
        *self = Self::default();
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        // Group 4 — reveal the exact review member and its nominal clearances.
        if let Request::OpenWith { id, payload } = request {
            if id == "rear-review" {
                if let Some(index) = payload["part"].as_str().and_then(|p| m::PARTS.iter().position(|part| *part == p))
                {
                    self.selected = index;
                    self.active = true;
                    self.panel_visible = true;
                    self.reveal.insert("rear-clearances");
                }
                return true;
            }
        }

        if matches!(request,Request::Open(id) if id=="rear-triangle") {
            self.edit(cx);
            true
        } else {
            false
        }
    }
    fn canvas(&mut self, canvas: &CanvasView, ui: &mut egui::Ui, cx: &mut Cx) {
        if !cx.project.preview()["rear_triangle"].is_object() {
            return;
        }
        if canvas.view == View::Top && !self.overlay {
            let source = cx.project.preview()["svg"].as_str().unwrap_or_default();
            if source.contains("data-seating=") || source.contains("data-drivetrain=") {
                if let Some(view) = ViewBox::parse(source) {
                    let width = (view.width * canvas.camera.scale(canvas.rect.size().into()) * ui.pixels_per_point())
                        .clamp(64.0, 4096.0) as u32;
                    let key = (cx.project.generation(), cx.project.revision(), width);
                    if self.texture.as_ref().is_none_or(|(prior, _)| *prior != key) {
                        let renderer = self.renderer.get_or_insert_with(Renderer::new);
                        if let Ok(raster) = renderer.render(&without_components(source), width) {
                            let image = egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels);
                            self.texture = Some((
                                key,
                                ui.ctx().load_texture("frame-rear-plan", image, egui::TextureOptions::LINEAR),
                            ));
                        }
                    }
                    if let Some((_, texture)) = &self.texture {
                        let top = canvas.to_screen((view.x as f64, -view.y as f64));
                        let size = egui::vec2(view.width, view.height) * canvas.camera.scale(canvas.rect.size().into());
                        ui.painter_at(canvas.rect).image(
                            texture.id(),
                            egui::Rect::from_min_size(top, size),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                }
            }
        }
        if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()).filter(|p| {
            canvas.rect.contains(*p)
                && ui.rect_contains_pointer(canvas.rect)
                && !(canvas.view == View::Side
                    && ["head_top", "rear_axle"].into_iter().filter_map(|name| cx.project.datum(name)).any(|point| {
                        egui::Rect::from_center_size(canvas.to_screen(point), egui::Vec2::splat(22.0)).contains(*p)
                    }))
        }) {
            let (x, y) = canvas.to_frame(pointer);
            let hovered =
                self.outlines.iter().rev().find(|p| p.contains(egui::pos2(x as f32, -y as f32))).map(|p| p.role);
            if ui.input(|i| i.pointer.primary_clicked()) {
                self.active = hovered.is_some();
                if let Some(role) = hovered {
                    self.selected = role;
                    self.open = true;
                }
            }
        }
        if self.active && (self.panel_visible || self.open) {
            let source = cx.project.preview()["svg"].as_str().unwrap_or_default();
            if let Some(view) = ViewBox::parse(source) {
                let width = (view.width * canvas.camera.scale(canvas.rect.size().into()) * ui.pixels_per_point())
                    .clamp(64.0, 4096.0) as u32;
                let key = (cx.project.generation(), cx.project.revision(), canvas.view, width, self.selected);
                if self.highlight.as_ref().is_none_or(|(prior, _)| *prior != key) {
                    self.highlight = None;
                    if let Some(svg) = selected_svg(source, m::PARTS[self.selected]) {
                        if let Ok(raster) = self.renderer.get_or_insert_with(Renderer::new).render(&svg, width) {
                            let image = egui::ColorImage::from_rgba_premultiplied(raster.size, &raster.pixels);
                            self.highlight = Some((
                                key,
                                ui.ctx().load_texture("rear-selection", image, egui::TextureOptions::LINEAR),
                            ));
                        }
                    }
                }
                if let Some((_, texture)) = &self.highlight {
                    ui.painter_at(canvas.rect).image(
                        texture.id(),
                        egui::Rect::from_min_size(
                            canvas.to_screen((view.x as f64, -view.y as f64)),
                            egui::vec2(view.width, view.height) * canvas.camera.scale(canvas.rect.size().into()),
                        ),
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
            }
        }
    }
}

// Keep the core's real silhouettes, holes and ancestor transforms. Studio
// recolours the direct path/rect children of the selected material group.
fn selected_svg(svg: &str, role: &str) -> Option<String> {
    let root_end = svg.find('>')?;
    let mut parents: Vec<String> = Vec::new();
    let mut selected = None;
    let mut result = svg[..=root_end].to_string();
    let marker = format!("data-rear-part=\"{role}\"");
    for part in svg[root_end + 1..].split('<').skip(1) {
        let end = part.find('>')?;
        let tag = &part[..=end];
        let open_group = tag.starts_with("g ") || tag == "g>";
        if selected.is_none() && open_group && tag.contains(&marker) {
            for parent in &parents {
                result.push_str(parent);
            }
            selected = Some(parents.len());
        }
        if let Some(depth) = selected {
            result.push('<');
            if parents.len() == depth + 1 && (tag.starts_with("path ") || tag.starts_with("rect ")) {
                if let Some(fill) = tag.find("fill=\"") {
                    let start = fill + 6;
                    let finish = start + tag[start..].find('"')?;
                    result.push_str(&tag[..start]);
                    result.push_str("#2864d9");
                    result.push_str(&tag[finish..]);
                } else {
                    let closing = if tag.ends_with("/>") { "/>" } else { ">" };
                    result.push_str(&tag[..tag.len() - closing.len()]);
                    result.push_str(" fill=\"#2864d9\"");
                    result.push_str(closing);
                }
            } else {
                result.push_str(tag);
            }
            result.push_str(&part[end + 1..]);
            if tag == "/g>" && parents.len() == depth + 1 {
                for _ in 0..depth {
                    result.push_str("</g>");
                }
                result.push_str("</svg>");
                return Some(result);
            }
        }
        if open_group {
            parents.push(format!("<{tag}"));
        }
        if tag == "/g>" {
            parents.pop();
        }
    }
    None
}

fn without_components(svg: &str) -> String {
    let mut result = String::new();
    let mut skip = 0;
    for (index, part) in svg.split('<').enumerate() {
        if index == 0 {
            result.push_str(part);
            continue;
        }
        if skip > 0 {
            if part.starts_with("g ") || part.starts_with("g>") {
                skip += 1;
            } else if part.starts_with("/g>") {
                skip -= 1;
            }
            continue;
        }
        let tag = part.split('>').next().unwrap_or_default();
        if part.starts_with("g ") && (tag.contains("data-seating=") || tag.contains("data-drivetrain=")) {
            skip = 1;
            continue;
        }
        result.push('<');
        result.push_str(part);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_plan_components_do_not_remove_rear_parts_or_change_material_queries() {
        let mut p = crate::project::road();
        m::Draft::load(&p).unwrap().apply(&mut p).unwrap();
        p.edit("assembly.seating", json!({}), None).unwrap();
        p.edit("assembly.drivetrain", json!({}), None).unwrap();
        p.set_view(View::Top).unwrap();
        let before = p.document().clone();
        let svg = p.preview()["svg"].as_str().unwrap();
        assert!(svg.contains("data-seating="));
        assert!(svg.contains("data-drivetrain="));
        let filtered = without_components(svg);
        assert!(!filtered.contains("data-seating="));
        assert!(!filtered.contains("data-drivetrain="));
        assert!(usvg::Tree::from_str(&filtered, &usvg::Options::default()).is_ok());
        for source in [svg, &filtered] {
            let outlines = tube_picking::outlines_for(source, "data-rear-part", &m::PARTS);
            for role in 0..4 {
                assert!(outlines.iter().any(|o| o.role == role), "{role}");
            }
        }
        let highlighted = selected_svg(svg, "chain_drive").unwrap();
        assert!(highlighted.contains("#2864d9"));
        assert!(!highlighted.contains("data-rear-part=\"chain_left\""));
        assert!(!highlighted.contains("bike-grid"));
        assert!(usvg::Tree::from_str(&highlighted, &usvg::Options::default()).is_ok());
        let material = tube_picking::outlines_for(&highlighted, "data-rear-part", &m::PARTS);
        assert!(material.iter().all(|o| o.role == 1));
        assert_eq!(p.document(), &before);
        assert!(p.preview()["rear_triangle"]["clearance"].is_object() || p.preview()["rear_clearance"].is_object());
    }
}
