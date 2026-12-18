use std::ops::RangeInclusive;

use bikecraft_core::kinematics::{Pose, Sweep};
use bikecraft_ui_kit::theme;
use egui::{pos2, vec2, Align2, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use super::Text;
use crate::i18n::Lang;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Curve {
    Axle,
    Leverage,
    Drive,
}

impl Curve {
    fn name(self) -> &'static str {
        match self {
            Self::Axle => "kinematics.axle_path",
            Self::Leverage => "kinematics.leverage_plot",
            Self::Drive => "kinematics.drive_plot",
        }
    }

    fn x(self, pose: &Pose) -> f64 {
        match self {
            Self::Axle => pose.axle_shift_mm.x,
            _ => pose.axle_shift_mm.z,
        }
    }

    fn y(self, pose: &Pose) -> Option<f64> {
        match self {
            Self::Axle => Some(pose.axle_shift_mm.z),
            Self::Leverage => pose.leverage_ratio,
            Self::Drive => pose.drive.as_ref().and_then(|route| route.growth_mm),
        }
    }

    fn axis_labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Axle => ("kinematics.shift_mm", "kinematics.travel_mm"),
            Self::Leverage => ("kinematics.travel_mm", "kinematics.ratio_units"),
            Self::Drive => ("kinematics.travel_mm", "kinematics.growth_mm"),
        }
    }
}

pub(super) struct Plot {
    curve: Curve,
    response: Response,
    graph: Rect,
    x: RangeInclusive<f64>,
    y: RangeInclusive<f64>,
}

pub(super) fn allocate(ui: &mut Ui, tr: &Text, sweep: &Sweep, drive: bool) -> Vec<Plot> {
    ui.add_space(6.0);
    let curves = [Curve::Axle, Curve::Leverage, Curve::Drive];
    let curves = &curves[..if drive { 3 } else { 2 }];
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let count = (((width + gap) / (218.0 + gap)) as usize).clamp(1, curves.len());
    let column_width = (width - gap * (count - 1) as f32) / count as f32;
    let mut plots = Vec::new();
    for row in curves.chunks(count) {
        ui.horizontal_top(|ui| {
            for &curve in row {
                ui.push_id(curve.name(), |ui| {
                    ui.allocate_ui_with_layout(vec2(column_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(column_width);
                        let title = ui.strong(tr(curve.name()));
                        let (_rect, response) = ui.allocate_exact_size(vec2(column_width, 139.0), Sense::CLICK | Sense::DRAG);
                        let response = response.labelled_by(title.id).on_hover_text(tr("kinematics.scrub_plot"));
                        let graph = Rect::from_min_max(response.rect.min + vec2(57.0, 22.0), response.rect.max - vec2(16.0, 34.0));
                        let x = bounds(sweep.poses.iter().map(|pose| curve.x(pose)));
                        let y = bounds(sweep.poses.iter().filter_map(|pose| curve.y(pose)));
                        plots.push(Plot { curve, response, graph, x, y });
                    });
                });
            }
        });
    }
    plots
}

impl Plot {
    fn x_pos(&self, x: f64) -> f32 {
        self.graph.left() + fraction(&self.x, x) * self.graph.width()
    }

    fn point(&self, pose: &Pose) -> Option<Pos2> {
        self.curve.y(pose).map(|y| pos2(self.x_pos(self.curve.x(pose)), self.graph.bottom() - fraction(&self.y, y) * self.graph.height()))
    }

    pub(super) fn scrub(&self, sweep: &Sweep) -> Option<usize> {
        let pointer = self.response.interact_pointer_pos()?;
        if !(self.response.clicked() || self.response.dragged()) {
            return None;
        }
        let use_curve = self.curve == Curve::Axle || !sweep.sampled_wheel_travel_increasing;
        let distance = |pose: &Pose| {
            let x = self.x_pos(self.curve.x(pose));
            if use_curve {
                let sample = self.point(pose).unwrap_or(pos2(x, self.graph.bottom()));
                sample.distance_sq(pointer)
            } else {
                (x - pointer.x).abs()
            }
        };
        sweep.poses.iter().enumerate().min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b))).map(|(index, _)| index)
    }

    pub(super) fn paint(&self, ui: &Ui, sweep: &Sweep, index: usize, lang: Lang, tr: &Text) {
        let t = theme::tokens(ui.ctx());
        let rect = self.response.rect;
        let p = ui.painter().with_clip_rect(rect);
        p.rect(rect, theme::size::RADIUS_MD, t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
        let text = |q, align, text: &str| p.text(q, align, text, theme::font(10.0), t.text_dim);
        let (x_label, y_label) = self.curve.axis_labels();
        text(pos2(self.graph.center().x, rect.bottom() - 5.0), Align2::CENTER_BOTTOM, tr(x_label));
        text(rect.left_top() + vec2(8.0, 5.0), Align2::LEFT_TOP, tr(y_label));
        let style = Stroke::new(1.0, t.drawing.grid);
        let has_y = sweep.poses.iter().any(|pose| self.curve.y(pose).is_some());
        for i in 0..=2 {
            let fraction = i as f32 / 2.0;
            let x = egui::lerp(self.graph.x_range(), fraction);
            let y = egui::lerp(self.graph.y_range(), 1.0 - fraction);
            p.vline(x, self.graph.top()..=self.graph.bottom(), style);
            // The last tick ends at the graph's right margin, inside the panel.
            let (at, align) = if i == 2 { (rect.right() - 4.0, Align2::RIGHT_TOP) } else { (x, Align2::CENTER_TOP) };
            text(pos2(at, self.graph.bottom() + 3.0), align, &tick(lang, at_fraction(&self.x, fraction)));
            if has_y {
                p.hline(self.graph.left()..=self.graph.right(), y, style);
                text(pos2(self.graph.left() - 5.0, y), Align2::RIGHT_CENTER, &tick(lang, at_fraction(&self.y, fraction)));
            }
        }
        let curve = Stroke::new(1.8, t.accent);
        let mut previous = None;
        for pose in &sweep.poses {
            let point = self.point(pose);
            if let Some(q) = point {
                if let Some(a) = previous {
                    p.line_segment([a, q], curve);
                } else {
                    p.circle_filled(q, 1.6, t.accent);
                }
            }
            previous = point;
        }
        let pose = &sweep.poses[index];
        let x = self.x_pos(self.curve.x(pose));
        p.vline(x, self.graph.top()..=self.graph.bottom(), Stroke::new(1.0, t.drawing.guide));
        if let Some(point) = self.point(pose) {
            p.circle(point, 4.3, t.drawing.bg, Stroke::new(1.8, t.accent));
        } else {
            text(pos2(x, self.graph.bottom() - 4.0), Align2::CENTER_BOTTOM, "—");
        }
    }
}

fn fraction(bounds: &RangeInclusive<f64>, value: f64) -> f32 {
    ((value - bounds.start()) / (bounds.end() - bounds.start())) as f32
}

fn at_fraction(bounds: &RangeInclusive<f64>, fraction: f32) -> f64 {
    bounds.start() + f64::from(fraction) * (bounds.end() - bounds.start())
}

fn bounds(values: impl Iterator<Item = f64>) -> RangeInclusive<f64> {
    let (min, max) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), value| (min.min(value), max.max(value)));
    if !min.is_finite() {
        return -1.0..=1.0;
    }
    let padding = (0.08 * (max - min)).max(0.1);
    // Padding never crosses zero: travel sampled from 0 starts its axis at 0.
    let start = if min >= 0.0 { (min - padding).max(0.0) } else { min - padding };
    let end = if max <= 0.0 { (max + padding).min(0.0) } else { max + padding };
    start..=end
}

fn tick(lang: Lang, value: f64) -> String {
    if value.abs() >= 10_000.0 {
        let exponent = value.abs().log10().floor() as i32;
        let mantissa = value / 10_f64.powi(exponent);
        format!("{}e{exponent}", lang.number(mantissa, 1))
    } else {
        lang.number(value, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::bounds;

    #[test]
    fn padding_keeps_a_zero_based_axis_at_zero() {
        let travel = bounds([0.0, 70.0, 162.0].into_iter());
        assert_eq!(*travel.start(), 0.0);
        assert!(*travel.end() > 162.0);
        let shift = bounds([-12.0, -3.0, 0.0].into_iter());
        assert_eq!(*shift.end(), 0.0);
        assert!(*shift.start() < -12.0);
        let ratio = bounds([2.7, 2.95].into_iter());
        assert!(*ratio.start() < 2.7 && *ratio.end() > 2.95);
    }
}
