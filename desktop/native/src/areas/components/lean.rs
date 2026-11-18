//! Studio lean study, using the core's analytic first contact and posed envelopes.
use super::{ordinary_tools, study_ui as s};
use crate::area::{Area, Bar, Cx, Panel, Request};
use eframe::egui;
use serde_json::{json, Value};

pub(super) struct Lean {
    open: bool,
    snapshot: Value,
    side: String,
    phase: String,
    angle: f64,
    result: Option<Value>,
    error: Option<String>,
    capture: bool,
}
impl Default for Lean {
    fn default() -> Self {
        Self {
            open: false,
            snapshot: Value::Null,
            side: "right".into(),
            phase: "lowest".into(),
            angle: 0.,
            result: None,
            error: None,
            capture: false,
        }
    }
}
impl Lean {
    fn solve(&mut self, cx: &Cx) {
        self.result = None;
        self.error = None;
        if !(0. ..=80.).contains(&self.angle) {
            self.error = Some(cx.t("lean.angleError"));
            return;
        }
        match cx.project.query(
            "project.lean",
            json!({"document":self.snapshot,"side":self.side,"phase":self.phase,"angle_deg":self.angle}),
        ) {
            Ok(r) => self.result = Some(r),
            Err(e) => self.error = Some(e),
        }
    }
    fn open(&mut self, cx: &Cx) {
        self.snapshot = cx.project.document().clone();
        self.angle = 0.;
        self.open = true;
        self.solve(cx);
    }
    fn content(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        ui.label(cx.t("lean.help"));
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(cx.t("lean.side"));
            changed |= egui::ComboBox::from_id_salt("lean.side")
                .selected_text(cx.t(&format!("lean.{}", self.side)))
                .show_ui(ui, |ui| {
                    let mut c = false;
                    for id in ["right", "left"] {
                        let response = ui.selectable_value(&mut self.side, id.into(), cx.t(&format!("lean.{id}")));
                        c |= response.changed();
                        if response.clicked() {
                            ui.close();
                        }
                    }
                    c
                })
                .inner
                .unwrap_or(false);
        });
        ui.horizontal(|ui| {
            ui.label(cx.t("lean.phase"));
            changed |= egui::ComboBox::from_id_salt("lean.phase")
                .selected_text(cx.t(&format!("lean.{}", self.phase)))
                .show_ui(ui, |ui| {
                    let mut c = false;
                    for id in ["lowest", "current"] {
                        let response = ui.selectable_value(&mut self.phase, id.into(), cx.t(&format!("lean.{id}")));
                        c |= response.changed();
                        if response.clicked() {
                            ui.close();
                        }
                    }
                    c
                })
                .inner
                .unwrap_or(false);
        });
        ui.horizontal(|ui| {
            let label = ui.label(cx.t("lean.angle"));
            changed |= ui
                .add(egui::DragValue::new(&mut self.angle).speed(0.1).range(0. ..=80.))
                .labelled_by(label.id)
                .changed();
        });
        changed |=
            ui.add(egui::Slider::new(&mut self.angle, 0. ..=80.).show_value(false).text(cx.t("lean.slider"))).changed();
        if changed {
            self.solve(cx);
        }
        s::error(ui, &self.error);
        if self.error.is_some() && ui.button(cx.t("analysis.retry")).clicked() {
            self.solve(cx);
        }
        if let Some(r) = self.result.clone() {
            plot(ui, &r);
            ui.weak(cx.t("lean.legend"));
            let contact = &r["first_contact"];
            if contact.is_object() {
                ui.label(s::text(
                    cx,
                    "lean.first",
                    &[
                        ("part", cx.t(&format!("lean.{}", contact["part"].as_str().unwrap_or("")))),
                        ("angle", super::controls::number(&contact["angle_deg"], cx.tr)),
                    ],
                ));
                if ui.button(cx.t("lean.jump")).clicked() {
                    self.angle = (contact["angle_deg"].as_f64().unwrap() * 1e6).round() / 1e6;
                    self.solve(cx);
                }
            } else if r["has_drivetrain"] == true {
                ui.label(s::text(cx, "lean.noContact", &[("limit", super::controls::number(&r["limit_deg"], cx.tr))]));
            }
            if r["has_drivetrain"] != true {
                ui.weak(cx.t("lean.missing"));
                if ui.button(cx.t("lean.drivetrain")).clicked() {
                    self.open = false;
                    cx.request(Request::Open("drivetrain".into()));
                }
            }
            ui.label(s::text(cx, "analysis.pose", &[("angle", super::controls::number(&r["angle_deg"], cx.tr))]));
            let rows = r["part_clearances_mm"].as_object();
            let below = rows.is_some_and(|rows| rows.values().any(|v| v.as_f64().unwrap_or(0.) < -0.001));
            let touching = rows.is_some_and(|rows| rows.values().any(|v| v.as_f64().unwrap_or(1.).abs() <= 0.001));
            if below {
                ui.colored_label(egui::Color32::RED, cx.t("lean.belowStatus"));
            } else if touching {
                ui.label(cx.t("lean.touching"));
            }
            egui::Grid::new("lean.clearances").show(ui, |ui| {
                ui.label(cx.t("lean.bb"));
                ui.label(s::unit(&r["bb_height_mm"], cx.tr, " mm"));
                ui.end_row();
                if let Some(rows) = rows {
                    for (id, v) in rows {
                        ui.label(cx.t(&format!("lean.{id}")));
                        let n = v.as_f64().unwrap_or(0.);
                        let val = if n.abs() < 0.001 { json!(0) } else { v.clone() };
                        ui.label(format!(
                            "{}{}",
                            s::unit(&val, cx.tr, " mm"),
                            if n < -0.001 { cx.t("lean.below") } else { String::new() }
                        ));
                        ui.end_row();
                    }
                }
            });
        }
        if ui.button(cx.t("common.close")).clicked() {
            self.open = false;
        }
    }
}
fn plot(ui: &mut egui::Ui, r: &Value) {
    let mut shapes = Vec::new();
    for group in ["tire_sections_yz_mm", "part_vertices_yz_mm"] {
        if let Some(rows) = r[group].as_object() {
            for (id, v) in rows {
                let points = v
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| Some([p[0].as_f64()?, -p[1].as_f64()?]))
                    .collect();
                shapes.push((id.clone(), s::hull(points)));
            }
        }
    }
    let all: Vec<_> = shapes.iter().flat_map(|(_, p)| p.iter()).collect();
    if all.is_empty() {
        return;
    }
    let left = all.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 18.;
    let right = all.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + 18.;
    let top = all.iter().map(|p| p[1]).fold(0., f64::min) - 14.;
    let bottom = all.iter().map(|p| p[1]).fold(0., f64::max) + 14.;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(720.), 280.), egui::Sense::hover());
    let scale = (rect.width() / (right - left) as f32).min(rect.height() / (bottom - top) as f32);
    let map = |p: [f64; 2]| {
        rect.center() + egui::vec2((p[0] - (left + right) / 2.) as f32, (p[1] - (top + bottom) / 2.) as f32) * scale
    };
    let painter = ui.painter_at(rect);
    for (id, points) in shapes {
        if points.len() < 3 {
            continue;
        }
        let color = if r["part_clearances_mm"][&id].as_f64().is_some_and(|v| v < -0.001) {
            egui::Color32::from_rgb(185, 55, 45)
        } else {
            egui::Color32::from_rgb(70, 112, 100)
        };
        painter.add(egui::Shape::convex_polygon(
            points.into_iter().map(map).collect(),
            color.gamma_multiply(0.12),
            egui::Stroke::new(1.5, color),
        ));
    }
    painter.line_segment([map([left, 0.]), map([right, 0.])], egui::Stroke::new(1., egui::Color32::GRAY));
    if let (Some(y), Some(z)) = (r["bb_point_yz_mm"][0].as_f64(), r["bb_point_yz_mm"][1].as_f64()) {
        painter.circle_filled(map([y, -z]), 3., egui::Color32::BLACK);
    }
}
impl Area for Lean {
    fn id(&self) -> &'static str {
        "lean"
    }
    fn panels(&self) -> &[Panel] {
        &[Panel::Drivetrain]
    }
    fn panel(&mut self, _: Panel, ui: &mut egui::Ui, cx: &mut Cx) {
        if ui.add_enabled(ordinary_tools(cx.project.document()), egui::Button::new(cx.t("lean.title"))).clicked() {
            self.open(cx);
        }
    }
    fn toolbar(&mut self, bar: Bar, ui: &mut egui::Ui, cx: &mut Cx) {
        if bar == Bar::Drawing {
            self.panel(Panel::Drivetrain, ui, cx);
        }
    }
    fn handle(&mut self, r: &Request, cx: &mut Cx) -> bool {
        if matches!(r,Request::Open(id)if id=="lean") {
            if ordinary_tools(cx.project.document()) {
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
        let mut open = self.open;
        egui::Window::new(cx.t("lean.title"))
            .id(egui::Id::new("components.lean"))
            .open(&mut open)
            .default_size([720., 650.])
            .show(cx.egui, |ui| {
                egui::ScrollArea::vertical().max_height(720.).show(ui, |ui| self.content(ui, cx));
            });
        self.open &= open;
    }
    fn poll(&mut self, cx: &mut Cx) {
        if !self.capture {
            self.capture = true;
            if std::env::var("BIKECRAFT_COMPONENTS_STUDY").as_deref() == Ok("lean") {
                self.open(cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::components::test_support::Harness;
    #[test]
    fn live_egui_jump_reaches_analytic_contact_without_editing_the_project() {
        let mut h = Harness::new();
        h.project.edit("assembly.drivetrain", json!({}), None).unwrap();
        let before = h.project.document().clone();
        let revision = h.project.revision();
        let mut lean = Lean::default();
        h.with(|cx| lean.open(cx));
        let angle = lean.result.as_ref().unwrap()["first_contact"]["angle_deg"].as_f64().unwrap();
        assert!(angle > 0. && angle < 80.);
        let label = h.tr.t("lean.jump");
        h.click(&label, |ui, cx| lean.content(ui, cx));
        assert!((lean.angle - angle).abs() < 1e-6);
        let r = lean.result.as_ref().unwrap();
        assert!(r["part_clearances_mm"].as_object().unwrap().values().any(|n| n.as_f64().unwrap().abs() < 0.001));
        assert_eq!(h.project.document(), &before);
        assert_eq!(h.project.revision(), revision);
        h.evidence("lean-contact", r);
        h.evidence("drivetrain", &before);
        for side in ["left", "right"] {
            for phase in ["lowest", "current"] {
                lean.side = side.into();
                lean.phase = phase.into();
                lean.angle = 15.;
                h.with(|cx| lean.solve(cx));
                assert_eq!(lean.result.as_ref().unwrap()["side"], side);
                assert!(lean.error.is_none());
            }
        }
        lean.angle = 81.;
        h.with(|cx| lean.solve(cx));
        assert!(lean.result.is_none());
        assert_eq!(lean.error, Some(h.tr.t("lean.angleError")));
    }
    #[test]
    fn bare_frame_and_convex_lean_plot_remain_available() {
        let mut h = Harness::new();
        let mut lean = Lean::default();
        h.with(|cx| lean.open(cx));
        assert_eq!(lean.result.as_ref().unwrap()["has_drivetrain"], false);
        let before = h.project.document().clone();
        for (lang, _) in crate::i18n::LANGUAGES {
            h.tr = crate::i18n::I18n::new(lang);
            let out = h.frame(Vec::new(), |ui, cx| lean.content(ui, cx));
            assert!(Harness::texts(&out).iter().any(|(t, _)| t == &h.tr.t("lean.missing")));
        }
        assert_eq!(before, *h.project.document());
        let hull = s::hull(vec![[0., 0.], [1., 0.], [0., 1.], [0.2, 0.2], [0., 0.]]);
        assert_eq!(hull.len(), 3);
    }
}
