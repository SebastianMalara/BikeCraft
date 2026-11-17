//! Native plotting and background core queries for the mounted-component studies.
use crate::{area::Pending, core::Engine};
use eframe::egui;
use serde_json::Value;
#[derive(Default)]
pub(super) struct Query {
    work: Pending<Result<Value, String>>,
}
impl Query {
    pub fn start(&mut self, ctx: &egui::Context, operation: &'static str, payload: Value) {
        self.work.start(ctx, move || Engine::new()?.run(operation, payload));
    }
    pub fn take(&mut self) -> Option<Result<Value, String>> {
        self.work.take()
    }
    pub fn busy(&self) -> bool {
        self.work.busy()
    }
    pub fn discard(&mut self) {
        self.work = Pending::default();
    }
}
#[derive(Clone)]
pub(super) enum Mark {
    Path(Vec<[f64; 2]>, egui::Color32, f32, bool),
    Dashed(Vec<[f64; 2]>, egui::Color32, f32),
    Circle([f64; 2], f64, egui::Color32, bool),
}
#[derive(Clone, Default)]
pub(super) struct Scene {
    pub marks: Vec<Mark>,
}
pub(super) fn point(v: &Value) -> Option<[f64; 2]> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}
impl Scene {
    pub fn path(&mut self, p: Vec<[f64; 2]>, color: egui::Color32, width: f32) {
        self.marks.push(Mark::Path(p, color, width, false));
    }
    pub fn dashed(&mut self, p: Vec<[f64; 2]>, color: egui::Color32, width: f32) {
        self.marks.push(Mark::Dashed(p, color, width));
    }
    pub fn polygon(&mut self, p: Vec<[f64; 2]>, color: egui::Color32) {
        if p.len() >= 3 {
            self.marks.push(Mark::Path(p, color, 1.5, true));
        }
    }
    pub fn circle(&mut self, p: [f64; 2], radius: f64, color: egui::Color32, fill: bool) {
        self.marks.push(Mark::Circle(p, radius, color, fill));
    }
    pub fn bounds(&self) -> Option<[f64; 4]> {
        let mut all = Vec::new();
        for mark in &self.marks {
            match mark {
                Mark::Path(p, ..) | Mark::Dashed(p, ..) => all.extend(p.iter().copied()),
                Mark::Circle([x, y], r, ..) => all.extend([[x - r, y - r], [x + r, y + r]]),
            }
        }
        if all.is_empty() {
            return None;
        }
        let x = all.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min) - 24.;
        let y = all.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min) - 24.;
        let right = all.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max) + 24.;
        let bottom = all.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max) + 24.;
        Some([x, y, right - x, bottom - y])
    }
    pub fn draw(&self, ui: &mut egui::Ui, bounds: Option<[f64; 4]>, height: f32) {
        let Some([x, y, w, h]) = bounds.or_else(|| self.bounds()) else {
            return;
        };
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width().min(900.), height), egui::Sense::hover());
        let scale = (rect.width() / w as f32).min(rect.height() / h as f32);
        let map =
            |p: [f64; 2]| rect.center() + egui::vec2((p[0] - x - w / 2.) as f32, (p[1] - y - h / 2.) as f32) * scale;
        let painter = ui.painter_at(rect);
        for mark in &self.marks {
            match mark {
                Mark::Path(p, c, width, closed) => {
                    if p.len() < 2 {
                        continue;
                    }
                    let p: Vec<_> = p.iter().map(|p| map(*p)).collect();
                    if *closed {
                        painter.add(egui::Shape::convex_polygon(
                            p,
                            c.gamma_multiply(0.12),
                            egui::Stroke::new(*width, *c),
                        ));
                    } else {
                        painter.add(egui::Shape::line(p, egui::Stroke::new(*width, *c)));
                    }
                }
                Mark::Dashed(points, color, width) => {
                    let mut offset = 0.;
                    for pair in points.windows(2) {
                        let start = map(pair[0]);
                        let end = map(pair[1]);
                        let length = start.distance(end);
                        if length <= f32::EPSILON {
                            continue;
                        }
                        let direction = (end - start) / length;
                        let mut t = 0.;
                        while t < length {
                            let phase = (offset + t) % 12.;
                            let step = (if phase < 7. { 7. - phase } else { 12. - phase }).max(0.001);
                            let end_t = (t + step).min(length);
                            if phase < 7. {
                                painter.line_segment(
                                    [start + direction * t, start + direction * end_t],
                                    egui::Stroke::new(*width, *color),
                                );
                            }
                            t = end_t;
                        }
                        offset += length;
                    }
                }
                Mark::Circle(p, r, c, fill) => {
                    let r = *r as f32 * scale;
                    if *fill {
                        painter.circle_filled(map(*p), r, *c);
                    } else {
                        painter.circle_stroke(map(*p), r, egui::Stroke::new(1.2, *c));
                    }
                }
            }
        }
    }
}
pub(super) const BIKE: egui::Color32 = egui::Color32::from_rgb(85, 117, 101);
pub(super) const BLUE: egui::Color32 = egui::Color32::from_rgb(45, 95, 160);
pub(super) const BROWN: egui::Color32 = egui::Color32::from_rgb(155, 100, 45);
pub(super) const RED: egui::Color32 = egui::Color32::from_rgb(170, 55, 45);
pub(super) fn select(ui: &mut egui::Ui, id: &str, label: &str, value: &mut String, options: &[(&str, String)]) -> bool {
    ui.label(label);
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(options.iter().find(|(id, _)| *id == value).map(|(_, v)| v.as_str()).unwrap_or(value))
        .show_ui(ui, |ui| {
            for (id, label) in options {
                let r = ui.selectable_value(value, (*id).into(), label);
                changed |= r.changed();
                if r.clicked() {
                    ui.close();
                }
            }
        });
    changed
}
pub(super) fn number(ui: &mut egui::Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>) -> bool {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        ui.add(egui::DragValue::new(value).range(range).speed(0.1).max_decimals(9)).labelled_by(label.id).changed()
    })
    .inner
}
