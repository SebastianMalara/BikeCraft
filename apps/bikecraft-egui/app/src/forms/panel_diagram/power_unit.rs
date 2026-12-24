//! Saved motor/battery clearance envelopes on the side canvas.
//! This module and its strings load only when a project contains `studies.power_unit`.

use bikecraft_core::ground::GroundPose;
use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui};
use serde_json::Value;

use crate::{app::BikeCraftApp, forms::studi, i18n::Lang, settings::Units, workspace};

#[derive(Debug, PartialEq)]
struct Envelope {
    id: String,
    points: Vec<[f32; 2]>,
}

fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn half_hull(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut hull = Vec::new();
    for &point in points {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0 {
            hull.pop();
        }
        hull.push(point);
    }
    hull
}

fn hull(mut points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    // Explicit loops keep generic iterator shunts out of the startup call graph.
    for i in 1..points.len() {
        let mut j = i;
        while j > 0 {
            let a = points[j - 1];
            let b = points[j];
            if a[0] < b[0] || a[0] == b[0] && a[1] <= b[1] {
                break;
            }
            points.swap(j - 1, j);
            j -= 1;
        }
    }
    points.dedup();
    if points.len() <= 2 {
        return points;
    }
    let mut reversed = Vec::with_capacity(points.len());
    for point in points.iter().rev() {
        reversed.push(*point);
    }
    let mut lower = half_hull(&points);
    let mut upper = half_hull(&reversed);
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn vector(primitive: &Value, key: &str) -> Option<Vec<f64>> {
    let values = primitive[key].as_array()?;
    let mut result = Vec::with_capacity(values.len());
    for value in values {
        result.push(value.as_f64()?);
    }
    Some(result)
}

/// Project the core's oriented boxes into the same BB-origin, Y-down drawing
/// coordinates as the side SVG. The current scene supplies the ground pitch.
fn envelopes(report: &Value, pitch_deg: f64) -> Vec<Envelope> {
    let pose = GroundPose::from_pitch(pitch_deg.to_radians());
    let mut result = Vec::new();
    let Some(primitives) = report["primitives"].as_array() else { return result };
    for primitive in primitives {
        if primitive["kind"] != "oriented_box" {
            continue;
        }
        let (Some(center), Some(dimensions)) = (vector(primitive, "center_mm"), vector(primitive, "dimensions_mm")) else { continue };
        let axes = [vector(primitive, "x_axis"), vector(primitive, "y_axis"), vector(primitive, "z_axis")];
        let axes_valid = match &axes {
            [Some(x), Some(y), Some(z)] => x.len() == 3 && y.len() == 3 && z.len() == 3,
            _ => false,
        };
        if center.len() != 3 || dimensions.len() != 3 || !axes_valid {
            continue;
        }
        let mut points = Vec::with_capacity(8);
        for a in [-1.0, 1.0] {
            for b in [-1.0, 1.0] {
                for c in [-1.0, 1.0] {
                    let signs = [a, b, c];
                    let mut local = [0.0; 3];
                    for i in 0..3 {
                        local[i] = center[i];
                        for axis_index in 0..3 {
                            let axis = axes[axis_index].as_ref().unwrap();
                            local[i] += signs[axis_index] * dimensions[axis_index] * 0.5 * axis[i];
                        }
                    }
                    let [x, _, z] = pose.place(local);
                    points.push([x as f32, -z as f32]);
                }
            }
        }
        let points = hull(points);
        if points.len() >= 3 {
            result.push(Envelope { id: primitive["id"].as_str().unwrap_or("housing").to_owned(), points });
        }
    }
    result
}

fn report(app: &BikeCraftApp, ui: &Ui) -> Result<Value, String> {
    let key = Id::NULL.with(("power-unit-report", app.doc().id));
    if let Some((generation, result)) = ui.data(|data| data.get_temp::<(u64, Result<Value, String>)>(key)) {
        if generation == app.generation {
            return result;
        }
    }
    let result = match studi::saved_power(&app.doc().document) {
        Some(row) => {
            let mut payload = row.clone();
            payload["document"] = app.doc().document.clone();
            app.engine.query("project.power_unit", payload)
        }
        None => Err("missing saved power unit".to_owned()),
    };
    ui.data_mut(|data| data.insert_temp(key, (app.generation, result.clone())));
    result
}

#[inline(never)]
pub(in crate::forms) fn range(lang: Lang, units: Units, state: &str, lower: f64, upper: f64) -> String {
    let number = |value| lang.number(units.show(value), 1).replace('-', "−");
    let (lower, upper) = (number(lower), number(upper));
    lang.f("diagram.pu.range", &[("state", state), ("lower", &lower), ("upper", &upper), ("unit", units.suffix())])
}

#[cfg(test)]
fn luminance(color: egui::Color32) -> f64 {
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

#[cfg(test)]
fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The uniform factor of the side projection, measured on the envelope's own points.
fn projection_scale(draw: &[[f32; 2]], screen: &[Pos2]) -> Option<f32> {
    let mut far = 0.0f32;
    let mut pair = (0, 0);
    for i in 0..draw.len() {
        for j in (i + 1)..draw.len() {
            let d = (draw[i][0] - draw[j][0]).hypot(draw[i][1] - draw[j][1]);
            if d > far {
                far = d;
                pair = (i, j);
            }
        }
    }
    if far < 1e-3 {
        return None;
    }
    let span = screen[pair.0].distance(screen[pair.1]);
    (span > 1e-3).then_some(span / far)
}

/// Clearance of a disc centred at `p` inside the convex hull: the least signed
/// distance to the edge lines, positive inside.
fn hull_clearance(points: &[Pos2], p: Pos2) -> f32 {
    let mut area = 0.0f32;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        area += a.x * b.y - b.x * a.y;
    }
    let sign = if area >= 0.0 { 1.0f32 } else { -1.0f32 };
    let mut clearance = f32::INFINITY;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let edge = b - a;
        let len = edge.length();
        if len < 1e-3 {
            continue;
        }
        let cross = edge.x * (p.y - a.y) - edge.y * (p.x - a.x);
        clearance = clearance.min(sign * cross / len);
    }
    clearance
}

/// Where a marker sits: the hull centroid, or — when an editing handle painted on
/// top would cover it — the spot that keeps the marker inside the outline and clear
/// of every handle, preferring the whole halo inside, then the most clearance, then
/// the nearest to the centroid. `blocks` are the handle discs with their stroke and
/// a gap already grown into the radius; `reach` is the marker's visible half-extent,
/// `inner` the least clearance that keeps its colored shape inside, `halo` the one
/// that keeps the background halo inside too. Falls back to the centroid when no
/// spot satisfies both.
fn marker_spot(points: &[Pos2], blocks: &[(Pos2, f32)], reach: f32, inner: f32, halo: f32) -> Pos2 {
    let n = points.len() as f32;
    let centroid = pos2(points.iter().map(|p| p.x).sum::<f32>() / n, points.iter().map(|p| p.y).sum::<f32>() / n);
    let clear = |p: Pos2| blocks.iter().all(|(c, r)| p.distance(*c) >= *r + reach);
    if clear(centroid) {
        return centroid;
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for p in points {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let mut best: Option<(f32, Pos2)> = None;
    let mut y = min_y;
    while y <= max_y {
        let mut x = min_x;
        while x <= max_x {
            let p = pos2(x, y);
            if hull_clearance(points, p) >= inner && clear(p) {
                let score = (hull_clearance(points, p) >= halo) as u8 as f32 * 1e6
                    + blocks.iter().map(|(c, r)| p.distance(*c) - *r - reach).fold(f32::INFINITY, f32::min) * 10.0
                    - p.distance(centroid) * 0.001;
                if best.is_none_or(|(b, _)| score > b) {
                    best = Some((score, p));
                }
            }
            x += 1.5;
        }
        y += 1.5;
    }
    best.map(|(_, p)| p).unwrap_or(centroid)
}

/// Paint the saved envelopes and return their rectangles plus the legend's, so
/// standard readings can avoid them. AccessKit carries the same localized state.
#[inline(never)]
pub(in crate::forms) fn canvas(
    app: &mut BikeCraftApp,
    ui: &Ui,
    painter: &Painter,
    uncovered: Rect,
    project: &dyn Fn([f32; 2]) -> Pos2,
) -> Vec<Rect> {
    app.probe.power_unit.clear();
    app.probe.power_unit_legend = None;
    let report = match report(app, ui) {
        Ok(report) => report,
        Err(_) => return Vec::new(),
    };
    let mut pitch = app.doc().drawing.scene["metrics"]["pitch"].as_f64();
    if pitch.is_none() {
        pitch = report["frame_geometry"]["ground_pitch_deg"].as_f64();
    }
    let envelopes = envelopes(&report, pitch.unwrap_or(0.0));
    if envelopes.is_empty() {
        return Vec::new();
    }
    let lang = app.lang();
    let tokens = app.tokens;
    let font = theme::font(size::FONT_SMALL);
    // The node handles paint on top of the envelopes, so share their discs (grown by
    // the stroke and a gap) and keep every marker clear of them. The projection's
    // uniform scale is measured on the first envelope's own points.
    let mut blocks: Vec<(Pos2, f32)> = Vec::new();
    if let Some(first) = envelopes.first() {
        let projected: Vec<Pos2> = first.points.iter().map(|p| project(*p)).collect();
        if let Some(scale) = projection_scale(&first.points, &projected) {
            for h in workspace::handles(app, project, scale, workspace::touch_targets(ui)) {
                blocks.push((h.at, h.radius + 3.0));
            }
        }
    }
    let mut rectangles = Vec::new();
    let mut legend_keys = Vec::new();
    for envelope in envelopes {
        let motor = envelope.id == "housing";
        let color = if motor { tokens.accent } else { tokens.drawing.dimension };
        let mut points = Vec::with_capacity(envelope.points.len());
        for point in &envelope.points {
            points.push(project(*point));
        }
        let bounds = Rect::from_points(&points).expand(2.0);
        painter.add(Shape::convex_polygon(points.clone(), color.gamma_multiply(0.08), Stroke::NONE));
        let mut closed = points.clone();
        closed.push(points[0]);
        let (dash, gap) = if motor { (8.0, 4.0) } else { (2.0, 3.0) };
        // A background underlay keeps the ink at 3:1 where a dash crosses a frame tube.
        for shape in Shape::dashed_line(&closed, Stroke::new(5.6, tokens.drawing.bg), dash, gap) {
            painter.add(shape);
        }
        for shape in Shape::dashed_line(&closed, Stroke::new(1.6, color), dash, gap) {
            painter.add(shape);
        }
        // The marker sits inside its own envelope (the hull's centroid), not at a
        // bounding-box corner that a slanted outline leaves outside the shape, and
        // clear of the editing handles painted on top.
        let (reach, inner, halo) = if motor { (5.5, 4.5, 7.5) } else { (4.5, 4.0, 6.0) };
        let marker = marker_spot(&points, &blocks, reach, inner, halo);
        if motor {
            painter.rect_filled(Rect::from_center_size(marker, vec2(10.0, 10.0)), 0.0, tokens.drawing.bg);
            painter.rect_filled(Rect::from_center_size(marker, vec2(6.0, 6.0)), 0.0, color);
        } else {
            painter.circle_filled(marker, 5.5, tokens.drawing.bg);
            painter.circle_filled(marker, 3.5, color);
        }
        let (short, legend) =
            if motor { ("diagram.pu.motor", "diagram.pu.motorLegend") } else { ("diagram.pu.battery", "diagram.pu.batteryLegend") };
        legend_keys.push(legend);
        if bounds.width() > 72.0 && bounds.height() > 26.0 {
            let galley = painter.layout_no_wrap(lang.t(short).to_owned(), font.clone(), tokens.text);
            let label = Rect::from_center_size(pos2(bounds.center().x, bounds.bottom() - 12.0), galley.size() + vec2(8.0, 5.0));
            painter.rect_filled(label, 3.0, tokens.drawing.bg.gamma_multiply(0.88));
            painter.galley(label.center() - galley.size() * 0.5, galley, tokens.text);
        }
        let response = ui.interact(bounds, Id::NULL.with(("power-unit-envelope", &envelope.id)), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, lang.t(legend)));
        app.probe.power_unit.push(bounds);
        rectangles.push(bounds);
    }

    let mut text = String::new();
    for key in legend_keys {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(lang.t(key));
    }
    let width = (uncovered.width() - 16.0).clamp(80.0, 360.0);
    let galley = painter.layout(text.clone(), font, tokens.text, width);
    let legend = Rect::from_min_size(uncovered.min + vec2(8.0, 8.0), galley.size() + vec2(16.0, 12.0));
    painter.rect_filled(legend, 4.0, tokens.drawing.bg);
    painter.rect_stroke(legend, 4.0, Stroke::new(1.0, tokens.border), egui::StrokeKind::Inside);
    painter.galley(legend.min + vec2(8.0, 6.0), galley, tokens.text);
    let response = ui.interact(legend, Id::NULL.with("power-unit-legend"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text.clone()));
    app.probe.power_unit_legend = Some(legend);
    rectangles.push(legend);
    rectangles
}

#[cfg(test)]
mod tests {
    use super::*;
    use bikecraft_ui_kit::theme::{Accent, Tokens};
    use serde_json::json;

    #[test]
    fn projects_a_known_edge_at_nonzero_pitch_and_counts_battery() {
        let report = json!({"primitives": [{
            "id": "housing", "kind": "oriented_box", "center_mm": [10.0, 0.0, 20.0],
            "x_axis": [1.0, 0.0, 0.0], "y_axis": [0.0, 1.0, 0.0], "z_axis": [0.0, 0.0, 1.0],
            "dimensions_mm": [20.0, 10.0, 40.0]
        }]});
        let pitch = 30.0f64.to_radians();
        // The (+X, +Z) vertex is local (20, 40), not the box centre.
        let expected = [20.0 * pitch.cos() - 40.0 * pitch.sin(), 20.0 * pitch.sin() + 40.0 * pitch.cos()];
        let projected = envelopes(&report, 30.0);
        assert_eq!(projected.len(), 1);
        assert!(projected[0].points.iter().any(|point| {
            let expected = [expected[0] as f32, -expected[1] as f32];
            (point[0] - expected[0]).abs() < 0.001 && (point[1] - expected[1]).abs() < 0.001
        }));
        let mut battery = report.clone();
        battery["primitives"].as_array_mut().unwrap().push(json!({
            "id": "battery", "kind": "oriented_box", "center_mm": [10.0, 0.0, 20.0],
            "x_axis": [1.0, 0.0, 0.0], "y_axis": [0.0, 1.0, 0.0], "z_axis": [0.0, 0.0, 1.0],
            "dimensions_mm": [20.0, 10.0, 40.0]
        }));
        assert_eq!(envelopes(&battery, 30.0).len(), 2);
    }

    #[test]
    fn envelope_ink_and_legend_text_have_contrast_in_both_themes() {
        for dark in [false, true] {
            let tokens = Tokens::new(dark, Accent::Blue);
            assert!(contrast(tokens.accent, tokens.drawing.bg) >= 3.0, "accent, dark={dark}");
            assert!(contrast(tokens.drawing.dimension, tokens.drawing.bg) >= 3.0, "dimension, dark={dark}");
            assert!(contrast(tokens.text, tokens.drawing.bg) >= 4.5, "text, dark={dark}");
        }
    }

    #[test]
    fn formats_signed_ranges_and_units() {
        let text = range(Lang::It, Units::Millimetres, "Sovrapposti", -14.79, -14.29);
        assert!(text.replace('\u{a0}', " ").contains("da −14,8 a −14,3 mm"), "{text}");
        assert!(text.contains("\u{a0}mm"), "unit stays with the upper bound: {text}");
        let text = range(Lang::It, Units::Millimetres, "Luce", -2.25, 3.0);
        assert!(text.replace('\u{a0}', " ").contains("da −2,3 a 3 mm"), "{text}");
        let text = range(Lang::En, Units::Inches, "Clear", -25.4, 50.8);
        assert!(text.replace('\u{a0}', " ").contains("from −1 to 2 in"), "{text}");
    }

    #[test]
    fn marker_centroid_sits_inside_a_slanted_envelope() {
        // A battery box rotated 30° in the side plane: the bounding-box corner lies
        // outside the hull (the old marker spot), the hull centroid inside it.
        let (sin, cos) = 30.0f64.to_radians().sin_cos();
        let report = json!({"primitives": [{
            "id": "battery", "kind": "oriented_box", "center_mm": [0.0, 0.0, 0.0],
            "x_axis": [cos, 0.0, sin], "y_axis": [0.0, 1.0, 0.0], "z_axis": [-sin, 0.0, cos],
            "dimensions_mm": [120.0, 40.0, 30.0]
        }]});
        let envelopes = envelopes(&report, 0.0);
        assert_eq!(envelopes.len(), 1);
        let points = &envelopes[0].points;
        let inside = |p: [f32; 2]| {
            let mut sign = 0.0f32;
            (0..points.len()).all(|i| {
                let c = cross(points[i], points[(i + 1) % points.len()], p);
                if c.abs() <= 1e-3 {
                    return true;
                }
                if sign == 0.0 {
                    sign = c.signum();
                }
                c.signum() == sign
            })
        };
        let n = points.len() as f32;
        let centroid = [points.iter().map(|p| p[0]).sum::<f32>() / n, points.iter().map(|p| p[1]).sum::<f32>() / n];
        assert!(inside(centroid), "centroid {centroid:?} outside the hull");
        let min = points.iter().fold([f32::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        assert!(!inside([min[0] + 8.0, min[1] + 8.0]), "the old corner spot would sit outside the slanted outline");
    }

    #[test]
    fn marker_spot_keeps_the_centroid_when_no_handle_covers_it() {
        let points = [pos2(0.0, 0.0), pos2(40.0, 0.0), pos2(40.0, 24.0), pos2(0.0, 24.0)];
        assert_eq!(marker_spot(&points, &[], 5.5, 4.5, 7.5), pos2(20.0, 12.0));
        let far = [(pos2(100.0, 100.0), 7.5)];
        assert_eq!(marker_spot(&points, &far, 5.5, 4.5, 7.5), pos2(20.0, 12.0));
    }

    #[test]
    fn marker_spot_moves_clear_of_handles_inside_the_outline() {
        // A phone-sized housing envelope with the bottom-bracket handles near its
        // centroid, as the side view paints them on top of the marker.
        let points = [pos2(0.0, 0.0), pos2(34.0, 0.0), pos2(34.0, 22.0), pos2(0.0, 22.0)];
        let centroid = pos2(17.0, 11.0);
        let blocks = [(pos2(8.0, 5.0), 7.5), (pos2(4.0, 13.0), 7.5)];
        let spot = marker_spot(&points, &blocks, 5.5, 4.5, 7.5);
        assert!(spot != centroid, "the marker must move off the covered centroid");
        for (c, r) in &blocks {
            assert!(spot.distance(*c) >= *r + 5.5, "marker still under a handle: {spot:?} vs {c:?}");
        }
        assert!(hull_clearance(&points, spot) >= 7.5, "the whole halo must stay inside the outline: {spot:?}");
    }

    #[test]
    fn marker_spot_settles_for_the_colored_shape_when_the_halo_cannot_fit() {
        // One handle exactly on the centroid of a small envelope: the background halo
        // cannot both stay inside and clear it, but the colored square can.
        let points = [pos2(0.0, 0.0), pos2(33.0, 0.0), pos2(33.0, 20.0), pos2(0.0, 20.0)];
        let centroid = pos2(16.5, 10.0);
        let blocks = [(centroid, 7.0)];
        let spot = marker_spot(&points, &blocks, 5.5, 4.5, 7.5);
        assert!(spot != centroid, "the marker must move off the covered centroid");
        assert!(spot.distance(centroid) >= 7.0 + 5.5, "marker still under the handle: {spot:?}");
        assert!(hull_clearance(&points, spot) >= 4.5, "colored shape outside the outline: {spot:?}");
    }

    #[test]
    fn marker_spot_falls_back_to_the_centroid_when_no_spot_fits() {
        let points = [pos2(0.0, 0.0), pos2(6.0, 0.0), pos2(6.0, 6.0), pos2(0.0, 6.0)];
        let centroid = pos2(3.0, 3.0);
        let blocks = [(centroid, 20.0)];
        assert_eq!(marker_spot(&points, &blocks, 5.5, 4.5, 7.5), centroid);
    }

    #[test]
    fn every_visible_state_has_six_language_text() {
        for key in ["motor", "battery", "motorLegend", "batteryLegend", "intro", "repairMount", "unavailableMount", "range", "appliedEnvelopes"] {
            for lang in Lang::ALL {
                assert!(lang.has(&format!("diagram.pu.{key}")), "{key}: {}", lang.code());
            }
        }
    }
}
