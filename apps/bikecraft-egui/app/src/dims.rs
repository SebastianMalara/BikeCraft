//! Standard dimension readings on the side drawing: which readings exist, their
//! witness lines and where their labels go.
//!
//! A port of Studio's `standard-dimensions.js` (`standardReadings`,
//! `dimensionLine`, `drawStandards`): the same 16 readings, lanes, kinds and
//! collision search, in screen points instead of CSS pixels. The only change is
//! the canvas the labels must stay in: here it is the part of the canvas no
//! panel covers, so a panel never hides a reading.

use egui::{pos2, vec2, Pos2, Rect};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Horizontal,
    Vertical,
    Aligned,
    Angle,
}

/// One reading: `id`, its value (mm or degrees) and the two measured points in
/// drawing units (SVG, y down).
#[derive(Clone, Debug)]
pub struct Reading {
    pub id: &'static str,
    pub value: f64,
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub kind: Kind,
    /// Preferred distance of the dimension line from the measured points, in points.
    pub lane: f32,
}

/// (id, code on the drawing, message key of its full name), in Studio's order.
pub const LABELS: &[(&str, &str, &str)] = &[
    ("effective_top_tube", "ETT", "drawing.standardDimensions.virtualTop"),
    ("top_tube", "TT", "drawing.standardDimensions.topChord"),
    ("stack", "Stack", "geometry.field.stack"),
    ("reach", "Reach", "geometry.field.reach"),
    ("seat_length", "ST", "geometry.field.seat_length"),
    ("head_length", "HT", "geometry.field.head_length"),
    ("lower_headset_stack", "LHS", "geometry.field.lower_headset_stack"),
    ("fork_length", "A-C", "geometry.field.fork_length"),
    ("fork_offset", "Rake", "geometry.field.fork_offset"),
    ("bb_drop", "BBD", "geometry.field.bb_drop"),
    ("chainstay", "CS", "geometry.field.chainstay"),
    ("wheelbase", "WB", "drawing.standardDimensions.wheelbase"),
    ("front_center", "FC", "geometry.field.front_center"),
    ("trail", "Trail", "metrics.trail"),
    ("seat_angle", "SA", "geometry.field.seat_angle"),
    ("head_angle", "HA", "geometry.field.head_angle"),
];

pub fn code(id: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == id).map_or("?", |l| l.1)
}

pub fn message(id: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == id).map_or("", |l| l.2)
}

pub fn is_angle(id: &str) -> bool {
    id.ends_with("_angle")
}

/// The readings of a solved side preview (`standardReadings`). Readings without a
/// finite value or without both points are left out.
pub fn readings(preview: &Value) -> Vec<Reading> {
    let g = &preview["ground_controls"];
    let spec = &preview["effective_geometry"];
    let metrics = &preview["metrics"];
    let num = |v: &Value| v.as_f64().filter(|x| x.is_finite());
    let xy = |key: &str| -> Option<[f32; 2]> {
        let p = preview["ground_points"][key].as_array()?;
        Some([p.first()?.as_f64()? as f32, -(p.get(2)?.as_f64()? as f32)])
    };
    let row = |id, value: Option<f64>, a: Option<[f32; 2]>, b: Option<[f32; 2]>, kind, lane| {
        Some(Reading { id, value: value?, a: a?, b: b?, kind, lane })
    };
    if !preview["reference_frame_controls"].is_null() {
        // The old studies draw their own coordinates and only expose a wheelbase;
        // Studio reads the hubs from the SVG. Without them there is nothing to place.
        return Vec::new();
    }
    let (Some(bb), Some(head), Some(lower), Some(seat), Some(rear), Some(front), Some(crown)) =
        (xy("bb"), xy("head_top"), xy("head_bottom"), xy("seat_top"), xy("rear_axle"), xy("front_axle"), xy("fork_crown"))
    else {
        return Vec::new();
    };
    let chord = &preview["editable_parts"]["top_tube"]["side"];
    let chord_point = |i: usize| -> Option<[f32; 2]> {
        let p = chord["points"].get(i)?.as_array()?;
        Some([p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32])
    };
    let ground = num(&metrics["bb_height_mm"]);
    let trail = num(&metrics["trail_mm"]);
    let rake_length = (head[0] - lower[0]).hypot(head[1] - lower[1]);
    let offset = num(&spec["fork_offset"]);
    // The witness runs perpendicular to the steering axis, using the solved rake.
    let rake = offset.map(|o| {
        let o = o as f32;
        [front[0] - (lower[1] - head[1]) / rake_length * o, front[1] + (lower[0] - head[0]) / rake_length * o]
    });
    // JavaScript truthiness, as Studio's `Boolean(spec.front_cargo)`.
    let truthy = |v: &Value| match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    };
    let cargo = truthy(&spec["front_cargo"]);
    let tandem = truthy(&spec["tandem_variant"]);
    let fit = !(cargo || tandem);
    let ett = num(&g["effective_top_tube"]);
    use Kind::*;
    [
        row("wheelbase", num(&metrics["wheelbase"]), Some(rear), Some(front), Horizontal, 155.0),
        row("stack", num(&g["stack"]).filter(|_| fit), Some(bb), Some(head), Vertical, -115.0),
        row("reach", num(&g["reach"]).filter(|_| fit), Some(bb), Some(head), Horizontal, -62.0),
        row("bb_drop", num(&g["bb_drop"]), Some(bb), Some(rear), Vertical, 18.0),
        row("front_center", num(&g["front_center"]), Some(bb), Some(front), Horizontal, 48.0),
        row("chainstay", num(&spec["chainstay"]).filter(|_| !tandem), Some(rear), Some(bb), Aligned, 26.0),
        row("effective_top_tube", ett.filter(|_| fit), ett.map(|e| [head[0] - e as f32, head[1]]), Some(head), Horizontal, -38.0),
        row("top_tube", num(&chord["length"]).filter(|_| fit), chord_point(0), chord_point(1), Aligned, -32.0),
        row("seat_length", num(&spec["seat_length"]), Some(bb), Some(seat), Aligned, -93.0),
        row("head_length", num(&spec["head_length"]), Some(head), Some(lower), Aligned, -46.0),
        row("lower_headset_stack", num(&spec["lower_headset_stack"]), Some(lower), Some(crown), Aligned, -87.0),
        row("fork_length", num(&spec["fork_length"]), Some(crown), Some(front), Aligned, -52.0),
        row("fork_offset", offset, rake, Some(front), Aligned, 29.0),
        row(
            "trail",
            trail,
            ground.map(|g| [front[0], g as f32]),
            ground.zip(trail).map(|(g, t)| [front[0] + t as f32, g as f32]),
            Horizontal,
            -30.0,
        ),
        row("seat_angle", num(&g["seat_angle"]), Some(bb), Some(seat), Angle, -65.0),
        row("head_angle", num(&g["head_angle"]), Some(lower), Some(head), Angle, 78.0),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A reading with its line and label placed on screen.
#[derive(Clone, Debug)]
pub struct Placed {
    pub id: &'static str,
    pub value: f64,
    pub label: String,
    /// Label box (the text is centred in it).
    pub rect: Rect,
    /// Witness and dimension lines, ticks and the leader, as polylines.
    pub lines: Vec<Vec<Pos2>>,
}

/// Label size in points: Studio's 12 px semibold reading, 19 px tall.
pub const FONT: f32 = 12.0;
pub const HEIGHT: f32 = 19.0;

struct Witness {
    lines: Vec<Vec<Pos2>>,
    center: Pos2,
    connection: Pos2,
}

fn offset(p: Pos2, n: [f32; 2], amount: f32) -> Pos2 {
    pos2(p.x + n[0] * amount, p.y + n[1] * amount)
}

fn midpoint(a: Pos2, b: Pos2) -> Pos2 {
    pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

fn dimension_line(kind: Kind, a: Pos2, b: Pos2, distance: f32) -> Witness {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if kind == Kind::Angle {
        let radius = 26.0;
        let length = dx.hypot(dy).max(1e-6);
        let tip = pos2(a.x + dx / length * radius, a.y + dy / length * radius);
        let start = pos2(a.x - radius, a.y);
        // SVG arc with sweep 1 when the line rises (dy < 0): the short way round,
        // in the positive angle direction of y-down coordinates.
        let from = (start.y - a.y).atan2(start.x - a.x);
        let to = (tip.y - a.y).atan2(tip.x - a.x);
        let tau = std::f32::consts::TAU;
        let mut sweep = (to - from).rem_euclid(tau);
        if dy >= 0.0 {
            sweep -= tau;
        }
        let steps = 24;
        let arc = (0..=steps)
            .map(|i| {
                let t = from + sweep * i as f32 / steps as f32;
                pos2(a.x + radius * t.cos(), a.y + radius * t.sin())
            })
            .collect();
        return Witness { lines: vec![arc], center: pos2(a.x + distance, a.y - 22.0), connection: midpoint(start, tip) };
    }
    let (start, end, normal) = match kind {
        Kind::Horizontal => {
            let y = if distance < 0.0 { a.y.min(b.y) } else { a.y.max(b.y) } + distance;
            (pos2(a.x, y), pos2(b.x, y), [0.0, 1.0])
        }
        Kind::Vertical => {
            let x = if distance < 0.0 { a.x.min(b.x) } else { a.x.max(b.x) } + distance;
            (pos2(x, a.y), pos2(x, b.y), [1.0, 0.0])
        }
        _ => {
            let length = dx.hypot(dy).max(1e-6);
            let n = [-dy / length, dx / length];
            (offset(a, n, distance), offset(b, n, distance), n)
        }
    };
    let tick = |p: Pos2| vec![offset(p, normal, -3.0), offset(p, normal, 3.0)];
    Witness { lines: vec![vec![a, start, end, b], tick(start), tick(end)], center: midpoint(start, end), connection: midpoint(start, end) }
}

/// The label text of a reading: its code and value ("Stack 604.2", "HA 68.9°").
pub fn label(id: &str, value: f64) -> String {
    format!("{} {:.1}{}", code(id), value, if is_angle(id) { "°" } else { "" })
}

/// Place `rows` (`drawStandards`). `to_screen` maps drawing units to points;
/// labels stay inside `canvas` (5 pt margin) and clear of `blockers` and of each
/// other. `text_width` measures a label at [`FONT`]. A reading with no room at all
/// is left out, as in Studio.
pub fn place(
    rows: &[Reading],
    to_screen: impl Fn([f32; 2]) -> Pos2,
    canvas: Rect,
    mut blockers: Vec<Rect>,
    text_width: impl Fn(&str) -> f32,
    narrow: bool,
) -> Vec<Placed> {
    let overlaps = |a: &Rect, b: &Rect| a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y;
    let fit = |b: &Rect, blockers: &[Rect]| {
        b.min.x >= canvas.min.x + 5.0
            && b.min.y >= canvas.min.y + 5.0
            && b.max.x <= canvas.max.x - 5.0
            && b.max.y <= canvas.max.y - 5.0
            && blockers.iter().all(|o| !overlaps(b, o))
    };
    let mut out = Vec::new();
    for row in rows {
        let text = label(row.id, row.value);
        let width = text_width(&text).ceil() + 10.0;
        let box_at = |p: Pos2| Rect::from_center_size(p, vec2(width, HEIGHT));
        let (a, b) = (to_screen(row.a), to_screen(row.b));
        let lane = row.lane * if narrow { 0.45 } else { 1.0 };
        let mut distances = vec![lane];
        distances.extend([22.0, -22.0, 44.0, -44.0, 66.0, -66.0, 88.0, -88.0].map(|d| lane + d));
        distances.extend([-lane, -lane + 22.0, -lane - 22.0]);
        let mut found = None;
        'search: for &distance in &distances {
            let witness = dimension_line(row.kind, a, b, distance);
            for dx in [0.0, -35.0, 35.0, -75.0, 75.0] {
                let candidate = box_at(witness.center + vec2(dx, 0.0));
                if fit(&candidate, &blockers) {
                    found = Some((witness, candidate));
                    break 'search;
                }
            }
        }
        if found.is_none() {
            // A callout near its witness when the material fills every natural lane;
            // the leader still ties it to the measure.
            let witness = dimension_line(row.kind, a, b, lane);
            let (x, y) = (witness.center.x, witness.center.y);
            let (lo_x, hi_x) = (canvas.min.x + width / 2.0 + 6.0, canvas.max.x - width / 2.0 - 6.0);
            let (lo_y, hi_y) = (canvas.min.y + HEIGHT / 2.0 + 6.0, canvas.max.y - HEIGHT / 2.0 - 6.0);
            let clamp = |v: f32, lo: f32, hi: f32| v.min(hi).max(lo);
            let mut xs = vec![x, lo_x, hi_x];
            let mut ys = vec![y, lo_y, hi_y];
            for o in &blockers {
                xs.push(clamp(o.min.x - width / 2.0 - 1.0, lo_x, hi_x));
                xs.push(clamp(o.max.x + width / 2.0 + 1.0, lo_x, hi_x));
                ys.push(clamp(o.min.y - HEIGHT / 2.0 - 1.0, lo_y, hi_y));
                ys.push(clamp(o.max.y + HEIGHT / 2.0 + 1.0, lo_y, hi_y));
            }
            let mut best = f32::INFINITY;
            let mut chosen = None;
            for &px in &xs {
                for &py in &ys {
                    let gap = (px - x).powi(2) + (py - y).powi(2);
                    if gap >= best {
                        continue;
                    }
                    let candidate = box_at(pos2(px, py));
                    if fit(&candidate, &blockers) {
                        best = gap;
                        chosen = Some(candidate);
                    }
                }
            }
            match chosen {
                Some(c) => found = Some((witness, c)),
                None => continue,
            }
        }
        let (witness, rect) = found.expect("placed");
        blockers.push(rect.expand(4.0));
        let mut lines = witness.lines;
        let at = rect.center();
        if (at - witness.center).length() > 12.0 || row.kind == Kind::Angle {
            lines.push(vec![witness.connection, at]);
        }
        out.push(Placed { id: row.id, value: row.value, label: text, rect, lines });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(a: [f32; 2]) -> Pos2 {
        pos2(a[0] + 500.0, a[1] + 700.0)
    }

    fn sample() -> Value {
        let engine = crate::engine::Engine::new().unwrap();
        bikecraft_presentation::preview(&crate::engine::Engine::sample_document(), "side", engine.resources()).unwrap()
    }

    #[test]
    fn the_sample_has_all_sixteen_readings() {
        let rows = readings(&sample());
        let ids: Vec<&str> = rows.iter().map(|r| r.id).collect();
        assert_eq!(ids.len(), 16, "{ids:?}");
        let stack = rows.iter().find(|r| r.id == "stack").unwrap();
        // Ground stack (posed), as Studio shows it, not the frame's 600.
        assert!((stack.value - 604.19).abs() < 0.01, "{}", stack.value);
        assert_eq!(label("head_angle", 68.8656), "HA 68.9°");
    }

    #[test]
    fn labels_stay_in_the_canvas_and_apart() {
        let rows = readings(&sample());
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 900.0));
        let blockers = vec![Rect::from_center_size(square([375.0, -604.0]), vec2(20.0, 20.0))];
        let placed = place(&rows, square, canvas, blockers.clone(), |s| s.len() as f32 * 7.0, false);
        assert_eq!(placed.len(), 16);
        for (i, p) in placed.iter().enumerate() {
            assert!(canvas.shrink(5.0).contains_rect(p.rect), "{} {:?}", p.id, p.rect);
            assert!(!p.rect.intersects(blockers[0]), "{} covers the handle", p.id);
            for q in &placed[i + 1..] {
                assert!(!p.rect.intersects(q.rect), "{} and {} overlap", p.id, q.id);
            }
        }
        // A small canvas drops what does not fit instead of overlapping.
        let small = Rect::from_min_size(pos2(300.0, 200.0), vec2(500.0, 300.0));
        let placed = place(&rows, square, small, Vec::new(), |s| s.len() as f32 * 7.0, true);
        for (i, p) in placed.iter().enumerate() {
            assert!(small.contains_rect(p.rect));
            assert!(placed[i + 1..].iter().all(|q| !p.rect.intersects(q.rect)));
        }
    }
}
