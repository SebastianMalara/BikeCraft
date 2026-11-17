//! Native topology presets, nominal members/joints, and the connectivity report.
use super::{
    construction::{self as c, member_label},
    topology_model::{self as m, Anchor, Draft, HOSTS, PRESETS, REFERENCES},
};
use crate::{
    area::{Area, Cx, Panel, Pending, Request},
    core::Engine,
    i18n::I18n,
};
use eframe::egui;
use serde_json::{json, Value};

#[derive(Default)]
pub struct Topology {
    draft: Option<Draft>,
    error: String,
    info: [bool; 4],
    report: Option<Value>,
    failure: bool,
    pending: Pending<Result<Value, String>>,
    seen: Option<(u64, u64)>,
    screenshot_opened: bool,
}

impl Topology {
    fn reset_report(&mut self) {
        self.report = None;
        self.failure = false;
        self.pending = Pending::default();
    }

    fn open(&mut self, cx: &Cx) {
        if !c::can_edit(cx, "topology") {
            return;
        }
        self.draft = Some(Draft::read(&cx.project.preview()["effective_geometry"]["topology"]));
        self.error.clear();
    }

    fn presets(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.strong(cx.t("topology.preset.group"));
        for (index, (id, key)) in PRESETS.iter().enumerate() {
            let reasons = m::blockers(cx.project.document(), id, cx.tr);
            let same = m::same(&cx.project.preview()["effective_geometry"]["topology"], &m::preset(id));
            let label = cx.t(&format!("topology.preset.{key}.label"));
            let description = cx.t(&format!("topology.preset.{key}.description"));
            let mut apply = false;
            let mut show = self.info[index];
            ui.horizontal(|ui| {
                let button = ui
                    .add_enabled(
                        c::can_edit(cx, "topology") && reasons.is_empty() && !same,
                        egui::Button::selectable(same, &label),
                    )
                    .on_hover_text(cx.t(&format!("topology.preset.{key}.apply")));
                apply = button.clicked();
                show |= button.hovered() || button.has_focus();
                let info = ui.small_button("i").on_hover_text(cx.tr.f("topology.preset.info", &[("name", &label)]));
                show |= info.hovered() || info.has_focus();
                if info.clicked() {
                    self.info[index] = !self.info[index];
                    show = self.info[index];
                }
            });
            if show {
                ui.weak(description);
            }
            if same && reasons.is_empty() {
                ui.weak(cx.t("topology.preset.current"));
            } else if !reasons.is_empty() {
                ui.weak(cx.tr.f("topology.preset.reason", &[("reason", &reasons.join(" "))]));
            }
            if apply {
                if let Err(error) = c::edit(cx, json!({"topology":m::preset(id)}), "topology.preset.applied") {
                    cx.fail(error);
                }
            }
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.info = [false; 4];
        }
        ui.weak(cx.t("topology.preset.touchHint"));
    }

    fn connectivity(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let section =
            egui::CollapsingHeader::new(cx.t("connectivity.title")).id_salt("frame-connectivity").show(ui, |ui| {
                ui.weak(cx.t("connectivity.scope"));
                let run = if self.failure { "connectivity.retry" } else { "connectivity.run" };
                if ui
                    .add_enabled(
                        !self.pending.busy() && cx.project.document().get("special_frame").is_none(),
                        egui::Button::new(cx.t(run)),
                    )
                    .clicked()
                {
                    let document = cx.project.document().clone();
                    self.report = None;
                    self.failure = false;
                    self.pending
                        .start(cx.egui, move || Engine::new()?.run("frame.connectivity", json!({"document":document})));
                }
                if self.pending.busy() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(cx.t("connectivity.working"));
                    });
                }
                if self.failure {
                    ui.colored_label(ui.visuals().error_fg_color, cx.t("connectivity.failed"));
                }
                if let Some(report) = &self.report {
                    ui.strong(cx.t("connectivity.result"));
                    if let Some(groups) = report["components"].as_array() {
                        for group in groups {
                            ui.group(|ui| {
                                for id in group.as_array().into_iter().flatten().filter_map(Value::as_str) {
                                    let proxy = report["members"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .find(|member| member["id"] == id)
                                        .and_then(|member| member["basis"].as_str())
                                        .is_some_and(|basis| basis.contains("proxy"));
                                    ui.label(format!(
                                        "• {}{}",
                                        member_label(id, cx.tr),
                                        if proxy { format!(" {}", cx.t("connectivity.proxy")) } else { String::new() }
                                    ));
                                }
                            });
                        }
                    }
                    ui.weak(cx.t("connectivity.datums"));
                    for anchor in report["anchors"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|anchor| anchor["host_kind"] == "abstract_datum")
                    {
                        ui.label(format!(
                            "{} → {}",
                            member_label(anchor["member"].as_str().unwrap_or_default(), cx.tr),
                            member_label(anchor["host"].as_str().unwrap_or_default(), cx.tr)
                        ));
                    }
                    let ids = report["non_material_proxies"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|entry| entry["id"].as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    if !ids.is_empty() {
                        ui.weak(cx.tr.f("connectivity.envelopes", &[("ids", &ids)]));
                    }
                }
            });
        if section.body_response.is_none() {
            self.reset_report();
        }
    }
}

impl Area for Topology {
    fn id(&self) -> &'static str {
        "topology"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Topology]
    }
    fn panel(&mut self, _panel: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        self.presets(ui, cx);
        ui.separator();
        let topology = &cx.project.preview()["effective_geometry"]["topology"];
        let count = topology["extra_tubes"].as_array().map_or(0, Vec::len);
        let mut state = cx.t(if topology["omit_top_tube"] == true { "topology.omitted" } else { "topology.present" });
        if topology["omit_down_tube"] == true {
            state.push_str(&format!(" · {}", cx.t("topology.downOmitted")));
        }
        let count = m::extra_count(cx.tr, count);
        ui.label(cx.tr.f("topology.summary", &[("state", &state), ("count", &count)]));
        if ui.add_enabled(c::can_edit(cx, "topology"), egui::Button::new(cx.t("topology.configure"))).clicked() {
            self.open(cx);
        }
        self.connectivity(ui, cx);
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.screenshot_opened && std::env::var_os("BIKECRAFT_NATIVE_SCREENSHOT").is_some() {
            self.screenshot_opened = true;
            if std::env::var("BIKECRAFT_NATIVE_FRAME_PANEL").as_deref() == Ok("topology") {
                self.open(cx);
            }
        }
        let now = (cx.project.generation(), cx.project.revision());
        if self.seen != Some(now) {
            self.reset_report();
            self.seen = Some(now);
        }
        if let Some(result) = self.pending.take() {
            match result {
                Ok(report) => self.report = Some(report),
                Err(error) => {
                    self.failure = true;
                    cx.fail(error);
                }
            }
        }
    }
    fn project_replaced(&mut self, _cx: &mut Cx) {
        self.draft = None;
        self.seen = None;
        self.reset_report();
    }
    fn handle(&mut self, request: &Request, cx: &mut Cx) -> bool {
        if matches!(request,Request::Open(id) if id=="topology") {
            self.open(cx);
            true
        } else {
            false
        }
    }
    fn windows(&mut self, cx: &mut Cx) {
        let Some(draft) = &mut self.draft else { return };
        let tr = cx.tr;
        let spec = cx.project.preview()["effective_geometry"].clone();
        let (mut cancel, mut apply) = (false, false);
        let response = egui::Modal::new(egui::Id::new("frame-topology-editor")).show(cx.egui, |ui| {
            ui.set_width(610.0);
            ui.heading(tr.t("topology.title"));
            ui.label(tr.t("topology.help"));
            egui::ScrollArea::vertical().max_height(490.0).show(ui, |ui| {
                ui.checkbox(&mut draft.omit_top, tr.t("topology.omit"));
                ui.checkbox(&mut draft.omit_down, tr.t("topology.omitDown"));
                if draft.omit_down {
                    ui.weak(tr.t("topology.downDatum"));
                }
                let options = host_choices(draft, &spec, tr);
                egui::CollapsingHeader::new(tr.t("topology.joints")).show(ui, |ui| {
                    ui.weak(tr.t("topology.jointsHelp"));
                    let mut remove = None;
                    for (index, joint) in draft.joints.iter_mut().enumerate() {
                        ui.push_id((&joint.id, "joint"), |ui| {
                            ui.group(|ui| {
                                ui.strong(tr.f("topology.jointChoice", &[("id", &joint.id)]));
                                let mut refs: Vec<_> = REFERENCES
                                    .iter()
                                    .map(|id| (id.to_string(), m::reference_label(id, tr), true))
                                    .collect();
                                refs.extend(
                                    options
                                        .iter()
                                        .filter(|(id, _, _)| id != "rear_axle" && !id.starts_with("joint:"))
                                        .map(|(id, label, on)| (format!("member:{id}"), label.clone(), *on)),
                                );
                                choose(ui, tr, "topology.jointReference", &mut joint.reference, &refs);
                                if joint.reference.starts_with("member:") {
                                    c::percent(ui, tr, "topology.jointHostPosition", &mut joint.fraction);
                                } else {
                                    for (axis, key) in
                                        ["topology.jointX", "topology.jointY", "topology.jointZ"].iter().enumerate()
                                    {
                                        c::number(ui, tr, key, &mut joint.position[axis]);
                                    }
                                }
                                if ui.button(tr.f("topology.removeJoint", &[("id", &joint.id)])).clicked() {
                                    remove = Some(index);
                                }
                            });
                        });
                    }
                    if let Some(index) = remove {
                        draft.joints.remove(index);
                    }
                    if ui.add_enabled(draft.joints.len() < 8, egui::Button::new(tr.t("topology.addJoint"))).clicked() {
                        draft.add_joint();
                    }
                });
                let mut remove = None;
                for (index, tube) in draft.tubes.iter_mut().enumerate() {
                    ui.push_id((&tube.id, "extra"), |ui| {
                        ui.group(|ui| {
                            ui.strong(tr.f("topology.tube", &[("id", &tube.id)]));
                            let available: Vec<_> =
                                options.iter().filter(|(id, _, _)| id != &tube.id).cloned().collect();
                            endpoint(ui, tr, &mut tube.start, true, &available);
                            endpoint(ui, tr, &mut tube.end, false, &available);
                            c::number(ui, tr, "tube.diameter", &mut tube.diameter_mm);
                            c::number(ui, tr, "tube.wall", &mut tube.wall_mm);
                            if ui.button(tr.f("topology.remove", &[("id", &tube.id)])).clicked() {
                                remove = Some(index);
                            }
                        });
                    });
                }
                if let Some(index) = remove {
                    draft.tubes.remove(index);
                }
                if ui.add_enabled(draft.tubes.len() < 8, egui::Button::new(tr.t("topology.add"))).clicked() {
                    draft.add_tube();
                }
                egui::CollapsingHeader::new(tr.t("topology.origin")).show(ui, |ui| {
                    ui.weak(tr.t("topology.originHelp"));
                });
                ui.weak(tr.t("topology.scope"));
            });
            c::message(ui, &self.error);
            ui.horizontal(|ui| {
                cancel = ui.button(tr.t("common.cancel")).clicked();
                apply = ui.button(tr.t("topology.apply")).clicked();
            });
        });
        if apply {
            match draft
                .value(&spec)
                .map_err(|key| tr.t(key))
                .and_then(|topology| c::edit(cx, json!({"topology":topology}), "topology.updated"))
            {
                Ok(()) => self.draft = None,
                Err(error) => self.error = error,
            }
        } else if cancel || c::cancelled(&response) {
            self.draft = None;
        }
    }
}

fn host_choices(draft: &Draft, spec: &Value, tr: &I18n) -> Vec<(String, String, bool)> {
    HOSTS
        .iter()
        .map(|host| {
            let label = match *host {
                "bb_shell" => tr.t("topology.bbShellAxis"),
                "rear_chain_left" => tr.t("topology.rearChainHost"),
                host if host.starts_with("rear_") && host != "rear_axle" => {
                    tr.f("topology.rearStayHost", &[("member", &tr.t(&format!("rear.part.{}", &host[5..])))])
                }
                "rear_axle" => tr.t("annotation.datum.rear_axle"),
                _ => tr.t(&format!("tube.role.{host}")),
            };
            (host.to_string(), label, draft.host_available(host, spec))
        })
        .chain(draft.tubes.iter().map(|tube| (tube.id.clone(), tr.f("topology.tube", &[("id", &tube.id)]), true)))
        .chain(
            draft
                .joints
                .iter()
                .map(|joint| (format!("joint:{}", joint.id), tr.f("topology.jointChoice", &[("id", &joint.id)]), true)),
        )
        .collect()
}

fn choose(ui: &mut egui::Ui, tr: &I18n, label: &str, selected: &mut String, choices: &[(String, String, bool)]) {
    ui.label(tr.t(label));
    let text = choices
        .iter()
        .find(|(id, _, _)| id == selected)
        .map(|(_, text, _)| text.clone())
        .unwrap_or_else(|| tr.f("topology.missingHost", &[("id", selected)]));
    egui::ComboBox::from_id_salt(label).selected_text(text).width(400.0).show_ui(ui, |ui| {
        for (id, text, on) in choices {
            if ui.add_enabled(*on, egui::Button::selectable(selected == id, text)).clicked() {
                *selected = id.clone();
            }
        }
    });
}

fn endpoint(ui: &mut egui::Ui, tr: &I18n, anchor: &mut Anchor, start: bool, choices: &[(String, String, bool)]) {
    choose(ui, tr, if start { "topology.startAnchor" } else { "topology.endAnchor" }, &mut anchor.tube, choices);
    if !anchor.tube.starts_with("joint:") {
        c::percent(ui, tr, if start { "topology.startPosition" } else { "topology.endPosition" }, &mut anchor.fraction);
    }
}
