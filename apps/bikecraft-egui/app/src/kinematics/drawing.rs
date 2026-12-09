use bikecraft_core::kinematics::{Body, InstantCentre, Point, Pose, Study, Sweep};
use bikecraft_ui_kit::theme;
use egui::{vec2, Align2, Painter, Pos2, Rect, Stroke, StrokeKind, Ui};

use super::{presets::point, Text};

pub(super) fn paint(ui: &Ui, rect: Rect, study: &Study, sweep: &Sweep, pose: &Pose, tyre: Option<f64>, tr: &Text) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter().with_clip_rect(rect);
    p.rect(rect, theme::size::RADIUS_MD, t.drawing.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);

    let tyre = tyre.filter(|r| r.is_finite() && *r > 0.0);
    let mut bounds = Bounds::default();
    for sample in &sweep.poses {
        for &point in sample.pivots.iter().chain(&sample.shock_eyes).chain(std::iter::once(&sample.axle)) {
            bounds.include(point);
        }
        if let Some(radius) = tyre {
            bounds.include(sample.axle + point(radius, radius));
            bounds.include(sample.axle - point(radius, radius));
        }
        if let Some(route) = &sample.drive {
            for span in &route.spans {
                bounds.include(span.start);
                bounds.include(span.end);
            }
        }
    }
    let area = rect.shrink2(vec2(32.0, 29.0));
    let extent = bounds.max - bounds.min;
    let scale = (f64::from(area.width()) / extent.x.max(1.0)).min(f64::from(area.height()) / extent.z.max(1.0));
    let centre = (bounds.min + bounds.max) * 0.5;
    let at = |q: Point| area.center() + vec2(((q.x - centre.x) * scale) as f32, ((centre.z - q.z) * scale) as f32);
    let bb = at(Point::default());
    let guide = Stroke::new(1.0, t.drawing.grid);
    p.hline(rect.left()..=rect.right(), bb.y, guide);
    p.vline(bb.x, rect.top()..=rect.bottom(), guide);

    if let Some(radius) = tyre {
        p.circle_stroke(at(pose.axle), (radius * scale) as f32, Stroke::new(1.2, t.drawing.wheel));
    }
    let centre_stroke = Stroke::new(1.3, t.drawing.dimension);
    let finite = |sample: &Pose| match sample.instant_centre {
        InstantCentre::Finite { point } => Some(at(point)),
        _ => None,
    };
    for samples in sweep.poses.windows(2) {
        if let (Some(a), Some(b)) = (finite(&samples[0]), finite(&samples[1])) {
            // An off-screen excursion between samples must not draw a chord
            // across the diagram (in particular near a parallel-link limit).
            if rect.contains(a) || rect.contains(b) {
                if let Some(span) = clip_segment(rect.shrink(3.0), a, b) {
                    p.line_segment(span, centre_stroke);
                }
            }
        }
    }

    let axle_trace = Stroke::new(1.8, t.accent);
    for pair in sweep.poses.windows(2) {
        p.line_segment([at(pair[0].axle), at(pair[1].axle)], axle_trace);
    }
    let pivots = &pose.pivots;
    let primary = Stroke::new(3.0, t.drawing.frame);
    let secondary = Stroke::new(3.0, t.drawing.frame_muted);
    let anchor = |body| match body {
        Body::Frame => None,
        Body::Driver => Some(pivots[0]),
        Body::Coupler => pivots.get(1).copied(),
        Body::Rocker => pivots.get(3).copied(),
    };
    if let [a, b, c, d] = pivots.as_slice() {
        p.line_segment([at(*d), at(*a)], Stroke::new(1.0, t.drawing.guide));
        p.line_segment([at(*a), at(*b)], primary);
        p.line_segment([at(*b), at(*c)], primary);
        p.line_segment([at(*c), at(*d)], secondary);
    }
    if let Some(base) = anchor(study.axle.body) {
        p.line_segment([at(base), at(pose.axle)], primary);
    }
    for (eye, attachment) in pose.shock_eyes.into_iter().zip(study.shock_eyes) {
        if let Some(base) = anchor(attachment.body) {
            p.line_segment([at(base), at(eye)], secondary);
        }
    }
    let [eye1, eye2] = pose.shock_eyes.map(at);
    p.line_segment([eye1, eye2], Stroke::new(2.0, t.drawing.selection));
    p.line_segment([eye1, eye1.lerp(eye2, 0.55)], Stroke::new(6.0, t.drawing.selection));
    for eye in [eye1, eye2] {
        p.circle(eye, 3.2, t.drawing.bg, Stroke::new(1.4, t.drawing.selection));
    }

    if let (Some(route), Some(drive)) = (&pose.drive, study.drive) {
        let style = Stroke::new(1.4, t.drawing.guide);
        for span in &route.spans {
            p.line_segment([at(span.start), at(span.end)], style);
        }
        if let (Some(idler), Some(centre), Some(wrap), Some(incoming)) =
            (drive.idler, route.idler_centre, route.idler_wrap_deg, route.spans.first())
        {
            let contact = incoming.end - centre;
            let start = contact.z.atan2(contact.x);
            let arc = (0..=24)
                .map(|i| {
                    let angle = start + wrap.to_radians() * f64::from(i) / 24.0;
                    at(centre + point(angle.cos(), angle.sin()) * idler.radius_mm)
                })
                .collect();
            p.add(egui::Shape::line(arc, style));
        }
    }

    p.circle_stroke(bb, 3.5, Stroke::new(1.1, t.drawing.guide));
    mark(&p, bb + vec2(7.0, 7.0), Align2::LEFT_TOP, "BB", t.text_dim);
    for (i, &pivot) in pivots.iter().enumerate() {
        let fixed = i == 0 || i == 3;
        let position = at(pivot);
        let style = Stroke::new(1.5, t.drawing.frame);
        if fixed {
            p.rect(Rect::from_center_size(position, vec2(7.0, 7.0)), 1_u8, t.drawing.bg, style, StrokeKind::Middle);
        } else {
            p.circle(position, 3.5, t.drawing.bg, style);
        }
        mark(&p, position + vec2(6.0, -5.0), Align2::LEFT_BOTTOM, ["A", "B", "C", "D"][i], t.text);
    }

    let first = at(sweep.poses[0].axle);
    let last = at(sweep.poses[sweep.poses.len() - 1].axle);
    for endpoint in [first, last] {
        p.circle(endpoint, 3.2, t.drawing.bg, axle_trace);
    }
    p.circle_filled(at(pose.axle), 4.7, t.accent);
    let caption = |pos, text| mark(&p, pos, Align2::LEFT_CENTER, text, t.text_dim);
    // When the endpoints nearly coincide, keep their names in separate lanes.
    caption(first + vec2(9.0, if first.y >= last.y { 7.0 } else { -8.0 }), tr("kinematics.top_out"));
    caption(last + vec2(9.0, if last.y <= first.y { -8.0 } else { 7.0 }), tr("kinematics.end_of_sweep"));

    let centre_style = Stroke::new(1.5, t.drawing.dimension);
    let inner = rect.shrink(18.0);
    match pose.instant_centre {
        InstantCentre::Finite { point } => {
            let q = at(point);
            if inner.contains(q) {
                p.circle_stroke(q, 6.0, centre_style);
                mark(&p, q + vec2(7.0, 6.0), Align2::LEFT_TOP, tr("kinematics.ic"), t.text_dim);
            } else if let Some([a, b]) = clip_segment(inner, at(pose.axle), q) {
                let direction = (b - a).normalized();
                p.arrow(b - direction * 13.0, direction * 13.0, centre_style);
                mark(&p, b - direction * 22.0, Align2::CENTER_CENTER, tr("kinematics.ic"), t.text_dim);
            }
        }
        InstantCentre::AtInfinity { direction } => {
            let direction = vec2(direction.x as f32, -direction.z as f32).normalized();
            for sign in [-1.0, 1.0] {
                let v = sign * direction;
                let tip = at(pose.axle) + 52.0 * v;
                if let Some([a, b]) = clip_segment(inner, at(pose.axle) + 17.0 * v, tip) {
                    p.arrow(a, b - a, centre_style);
                }
            }
            mark(&p, rect.left_top() + vec2(9.0, 8.0), Align2::LEFT_TOP, tr("kinematics.ic_infinity"), t.text_dim);
        }
        InstantCentre::Stationary => {}
    }

    let origin = rect.left_bottom() + vec2(16.0, -16.0);
    let style = Stroke::new(1.1, t.drawing.guide);
    p.arrow(origin, vec2(19.0, 0.0), style);
    p.arrow(origin, vec2(0.0, -19.0), style);
    mark(&p, origin + vec2(22.0, 0.0), Align2::LEFT_CENTER, "X", t.text_dim);
    mark(&p, origin + vec2(0.0, -21.0), Align2::CENTER_BOTTOM, "Z", t.text_dim);
}

fn mark(p: &Painter, position: Pos2, align: Align2, text: &str, colour: egui::Color32) {
    p.text(position, align, text, theme::font(11.0), colour);
}

#[derive(Default)]
struct Bounds {
    min: Point,
    max: Point,
}

impl Bounds {
    fn include(&mut self, q: Point) {
        self.min.x = self.min.x.min(q.x);
        self.min.z = self.min.z.min(q.z);
        self.max.x = self.max.x.max(q.x);
        self.max.z = self.max.z.max(q.z);
    }
}

/// Clip a centre segment before handing it to the painter.
fn clip_segment(rect: Rect, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let d = b - a;
    let mut enter: f32 = 0.0;
    let mut exit: f32 = 1.0;
    for (slope, distance) in [(-d.x, a.x - rect.left()), (d.x, rect.right() - a.x), (-d.y, a.y - rect.top()), (d.y, rect.bottom() - a.y)] {
        if slope < 0.0 {
            enter = enter.max(distance / slope);
        } else if slope > 0.0 {
            exit = exit.min(distance / slope);
        } else if distance < 0.0 {
            return None;
        }
    }
    (enter <= exit).then(|| [a + enter * d, a + exit * d])
}
