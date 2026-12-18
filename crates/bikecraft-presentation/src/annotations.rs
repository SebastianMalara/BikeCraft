//! Resolve and render the side-view annotation layer using the same geometry as the board.
use super::{
    export_variant::{estimate_text_box, TextItem},
    sheet::Style,
    svg_tree::{self, Rect},
};
use bikecraft_core::annotations::{Anchor, Annotation, Datum, Kind};
use serde_json::{json, Map, Value};
use std::fmt::Write;

type Point = [f64; 2];
const EPS: f64 = 1e-8;
const FONT: f64 = 24.;

#[derive(Default)]
pub struct Layer {
    pub svg: String,
    pub data: Value,
    bounds: Option<[f64; 4]>,
    style: Style,
    labels: Vec<Label>,
    strokes: Vec<[Point; 2]>,
}

impl Layer {
    pub(super) fn new(style: Style) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }

    pub(super) fn include(&mut self, [x, y]: Point) {
        let bounds = self.bounds.get_or_insert([x, y, x, y]);
        bounds[0] = bounds[0].min(x);
        bounds[1] = bounds[1].min(y);
        bounds[2] = bounds[2].max(x);
        bounds[3] = bounds[3].max(y);
    }

    pub fn extend_viewbox(&self, [x, y, w, h]: [f64; 4]) -> [f64; 4] {
        if let Some([left, top, right, bottom]) = self.bounds {
            let x0 = x.min(left - 24.);
            let y0 = y.min(top - 24.);
            [
                x0,
                y0,
                (x + w).max(right + 24.) - x0,
                (y + h).max(bottom + 24.) - y0,
            ]
        } else {
            [x, y, w, h]
        }
    }

    fn line(&mut self, a: Point, b: Point) {
        if self.style.technical {
            self.strokes.push([a, b]);
        }
        self.include(a);
        self.include(b);
        write!(
            self.svg,
            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}"/>"#,
            a[0], a[1], b[0], b[1]
        )
        .unwrap();
    }

    fn label(&mut self, at: Point, anchor: Point, text: &str, leader: bool) {
        if self.style.technical {
            self.labels.push(Label {
                index: self.svg.len(),
                at,
                anchor,
                text: text.into(),
                leader,
            });
        } else {
            self.draw_label(at, text);
        }
    }

    fn draw_label(&mut self, [x, y]: Point, text: &str) {
        let font = self.style.font(FONT);
        let halo = self.style.scale.map_or(5., |scale| 0.45 * f64::from(scale));
        let rect = if self.style.technical {
            label_box([x, y], text, font, Some("middle"))
        } else {
            let half = font * text.chars().count() as f64 / 2.;
            Rect {
                left: x - half,
                right: x + half,
                top: y - font,
                bottom: y + 6.,
            }
        };
        self.include([rect.left, rect.top]);
        self.include([rect.right, rect.bottom]);
        write!(self.svg, r##"<text x="{x:.3}" y="{y:.3}" text-anchor="middle" font-family="system-ui" font-size="{font}" fill="#123c36" stroke="#f7faf6" stroke-width="{halo}" paint-order="stroke">{}</text>"##, super::esc(text)).unwrap();
    }

    pub(super) fn builder_note(&mut self, id: &str, a: Point, text: &str) {
        self.builder_group(id);
        let end = add(a, [0., -55.]);
        self.label(add(end, [0., -10.]), a, text, true);
        self.svg.push_str("</g>");
    }

    pub(super) fn builder_dimension(
        &mut self,
        id: &str,
        a: Point,
        b: Point,
        offset: f64,
        text: &str,
    ) {
        self.builder_group(id);
        let [dx, dy] = unit(sub(b, a));
        let shift = scale([dy, -dx], offset);
        let (start, end) = (add(a, shift), add(b, shift));
        self.linear(a, b, start, end);
        let anchor = scale(add(start, end), 0.5);
        self.label(add(anchor, [0., -self.label_offset()]), anchor, text, false);
        self.svg.push_str("</g>");
    }

    fn label_offset(&self) -> f64 {
        if self.style.technical {
            self.style.font(FONT) * 0.78
        } else {
            12.
        }
    }

    fn builder_group(&mut self, id: &str) {
        write!(
            self.svg,
            r##"<g data-builder-reading="{}" fill="none" stroke="#24665f" stroke-width="2">"##,
            super::esc(id)
        )
        .unwrap();
    }

    fn linear(&mut self, a: Point, b: Point, start: Point, end: Point) {
        self.line(a, start);
        self.line(b, end);
        self.line(start, end);
        let direction = unit(sub(end, start));
        let tick = [
            5. * (direction[0] + direction[1]),
            5. * (direction[1] - direction[0]),
        ];
        for point in [start, end] {
            self.line(sub(point, tick), add(point, tick));
        }
    }

    fn arc(&mut self, vertex: Point, a: Point, b: Point, radius: f64, angle: f64) -> Point {
        let start = add(vertex, scale(a, radius));
        let end = add(vertex, scale(b, radius));
        self.line(vertex, start);
        self.line(vertex, end);
        self.include(sub(vertex, [radius, radius]));
        self.include(add(vertex, [radius, radius]));
        let sweep = u8::from(angle >= 0.);
        write!(
            self.svg,
            r#"<path d="M{:.3} {:.3} A{radius:.3} {radius:.3} 0 0 {sweep} {:.3} {:.3}"/>"#,
            start[0], start[1], end[0], end[1]
        )
        .unwrap();
        let bearing = a[1].atan2(a[0]);
        if self.style.technical {
            let mut last = start;
            for step in 1..=16 {
                let t = bearing + angle * f64::from(step) / 16.;
                let next = add(vertex, scale([t.cos(), t.sin()], radius));
                self.strokes.push([last, next]);
                last = next;
            }
        }
        let mid = bearing + angle / 2.;
        add(vertex, scale([mid.cos(), mid.sin()], radius))
    }

    /// Place all text after the geometry and all dimension strokes are known.
    /// Keep each label and its leader inside its original annotation group.
    pub(super) fn finish(&mut self, markup: &str, viewbox: [f64; 4]) {
        if self.labels.is_empty() {
            return;
        }
        let viewbox = self.extend_viewbox(viewbox);
        let mut geometry = obstacles(markup);
        geometry.extend(
            self.labels.iter().map(|label| {
                Obstacle::Box(expand(Rect::around([label.anchor]).expect("anchor"), 2.))
            }),
        );
        let svg = std::mem::take(&mut self.svg);
        let mut strokes = std::mem::take(&mut self.strokes);
        let mut occupied = Vec::new();
        let mut last = 0;
        let font = self.style.font(FONT);
        let gap = font * 0.28;
        for label in std::mem::take(&mut self.labels) {
            self.svg.push_str(&svg[last..label.index]);
            last = label.index;
            let (at, rect, leader) =
                place_label(&label, font, gap, viewbox, &geometry, &occupied, &strokes);
            if let Some(leader) = leader {
                for [a, b] in leader_segments(leader, &occupied) {
                    self.line(a, b);
                    strokes.push([a, b]);
                }
            }
            self.draw_label(at, &label.text);
            occupied.push(rect);
        }
        self.svg.push_str(&svg[last..]);
    }
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Point, s: f64) -> Point {
    [a[0] * s, a[1] * s]
}
fn len(a: Point) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: Point) -> Point {
    scale(a, 1. / len(a))
}

fn points(geometry: &Value, assembly: Option<&Value>) -> Map<String, Value> {
    let assembly = assembly.unwrap_or(&Value::Null);
    Datum::ALL
        .into_iter()
        .filter_map(|datum| {
            let id = datum.id();
            let point = match datum {
                Datum::TopSeatJoint if geometry["tubes"]["top_tube"].is_object() => {
                    &geometry["tubes"]["top_tube"]["start"]
                }
                Datum::HandlebarCenter => &assembly["front_end"]["datums"][id],
                Datum::SaddleReference => &assembly["seating"]["datums"][id],
                _ => &geometry["points"][id],
            };
            Some((id.into(), json!([point[0].as_f64()?, point[2].as_f64()?])))
        })
        .collect()
}

fn render_row(layer: &mut Layer, row: &Annotation, datums: &Map<String, Value>) -> Value {
    let mut anchors = Vec::with_capacity(row.anchors.len());
    let mut missing = Vec::new();
    for anchor in &row.anchors {
        match anchor {
            Anchor::Datum { datum } => {
                if let Some(p) = datums.get(datum.id()) {
                    anchors.push([super::n(&p[0]), -super::n(&p[1])]);
                } else {
                    missing.push(datum.id());
                }
            }
            Anchor::Point { x_mm, z_mm } => anchors.push([*x_mm, -*z_mm]),
        }
    }
    if !missing.is_empty() {
        return json!({"id":row.id,"status":"missing_datum","missing_datums":missing});
    }
    let a = anchors[0];
    let d = row.offset_mm;
    let (value, units, label_at, leader_from) = match row.kind {
        Kind::Note => {
            let offset = if layer.style.technical && d.abs() <= EPS {
                55.
            } else {
                d
            };
            let end = add(a, [0., -offset]);
            if !layer.style.technical && d.abs() > EPS {
                layer.line(a, end);
            }
            (None, "", add(end, [0., -10.]), a)
        }
        Kind::Aligned | Kind::Horizontal | Kind::Vertical => {
            let b = anchors[1];
            let delta = sub(b, a);
            let center = scale(add(a, b), 0.5);
            let (value, start, end) = match row.kind {
                Kind::Horizontal => (delta[0].abs(), [a[0], center[1] - d], [b[0], center[1] - d]),
                Kind::Vertical => (delta[1].abs(), [center[0] + d, a[1]], [center[0] + d, b[1]]),
                _ if len(delta) > EPS => {
                    let u = unit(delta);
                    let offset = scale([u[1], -u[0]], d);
                    (len(delta), add(a, offset), add(b, offset))
                }
                _ => (0., a, a),
            };
            if value <= EPS {
                return json!({"id":row.id,"status":"degenerate"});
            }
            layer.linear(a, b, start, end);
            let mid = scale(add(start, end), 0.5);
            let above = layer.label_offset();
            (Some(value), "mm", add(mid, [0., -above]), mid)
        }
        Kind::Angle | Kind::Inclination => {
            let (vertex, first, second) = if row.kind == Kind::Angle {
                (anchors[1], sub(a, anchors[1]), sub(anchors[2], anchors[1]))
            } else {
                (a, [1., 0.], sub(anchors[1], a))
            };
            if len(first).min(len(second)) <= EPS {
                return json!({"id":row.id,"status":"degenerate"});
            }
            let (u, v) = (unit(first), unit(second));
            let angle = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
            let degrees = if row.kind == Kind::Angle {
                angle.to_degrees().abs()
            } else {
                -angle.to_degrees()
            };
            let mid = layer.arc(vertex, u, v, d, angle);
            let bearing = u[1].atan2(u[0]) + angle / 2.;
            let at = add(mid, scale([bearing.cos(), bearing.sin()], 20.));
            (
                Some(if degrees.abs() < EPS { 0. } else { degrees }),
                "°",
                at,
                mid,
            )
        }
    };
    let value_label = value.map(|n| {
        if units == "mm" {
            layer.style.length(
                n,
                if !layer.style.legacy_dxf_text && row.id.starts_with("standard-") {
                    1
                } else {
                    2
                },
            )
        } else if layer.style.legacy_dxf_text {
            let text = format!("{n:.2} {units}");
            if matches!(
                layer.style.language,
                super::Language::De | super::Language::Es
            ) {
                text.replace('.', ",")
            } else {
                text
            }
        } else {
            let decimals = if row.id == "standard-seat-angle" {
                1
            } else {
                2
            };
            let value =
                super::standard_dimensions::number(n, decimals, layer.style.language.code());
            format!("{value}{units}")
        }
    });
    let label = if layer.style.technical && row.id == "standard-front-center" {
        super::standard_dimensions::text("geometry.field.front_center", layer.style.language.code())
    } else {
        row.label.trim()
    };
    let text = match (label, value_label) {
        ("", Some(v)) => v,
        (label, Some(v)) => format!("{label} · {v}"),
        (label, None) => label.to_owned(),
    };
    layer.label(label_at, leader_from, &text, row.kind == Kind::Note);
    json!({"id":row.id,"status":"resolved","value":value,"unit":if units.is_empty(){None}else{Some(units)}})
}

pub fn build(
    rows: &[Annotation],
    geometry: &Value,
    assembly: Option<&Value>,
    style: Style,
) -> Layer {
    let datums = points(geometry, assembly);
    let mut layer = Layer::new(style);
    let mut results = Vec::new();
    if !rows.is_empty() {
        let (label, attrs) = super::drawing_copy(
            style,
            [
                "Quote e note",
                "Dimensions and notes",
                "Maße und Notizen",
                "Cotas y notas",
                "Cotes et notes",
                "Cotas e notas",
            ],
            "aria",
        );
        write!(layer.svg, r##"<g data-drawing-annotations="true" fill="none" stroke="#24665f" stroke-width="2" aria-label="{label}"{attrs}>"##).unwrap();
        for row in rows {
            let start = layer.svg.len();
            write!(layer.svg, r#"<g data-annotation="{}">"#, row.id).unwrap();
            let result = render_row(&mut layer, row, &datums);
            if result["status"] == "resolved" {
                layer.svg.push_str("</g>");
            } else {
                layer.svg.truncate(start);
            }
            results.push(result);
        }
        layer.svg.push_str("</g>");
    }
    layer.data = json!({"datums":datums,"annotations":results});
    layer
}

struct Label {
    index: usize,
    at: Point,
    anchor: Point,
    text: String,
    leader: bool,
}

enum Obstacle {
    Box(Rect),
    Ring {
        center: Point,
        radius: f64,
        stroke: f64,
    },
}

impl Obstacle {
    fn overlaps(&self, rect: Rect) -> bool {
        match *self {
            Self::Box(b) => {
                rect.left < b.right
                    && rect.right > b.left
                    && rect.top < b.bottom
                    && rect.bottom > b.top
            }
            Self::Ring {
                center,
                radius,
                stroke,
            } => {
                let close = distance(center, nearest(rect, center));
                let far = rect
                    .corners()
                    .into_iter()
                    .map(|corner| distance(center, corner))
                    .fold(0., f64::max);
                close < radius + stroke && far > radius - stroke
            }
        }
    }
}

fn label_box(at: Point, text: &str, font: f64, anchor: Option<&str>) -> Rect {
    let measured = estimate_text_box(&TextItem {
        text: text.into(),
        x: None,
        y: None,
        font_size: Some(font),
        anchor: anchor.map(str::to_owned),
        at,
        scale: 1.,
    });
    // Allow room for the halo and slight differences between the sheet fonts.
    expand(measured, font * 0.14)
}

fn expand(r: Rect, gap: f64) -> Rect {
    Rect {
        left: r.left - gap,
        top: r.top - gap,
        right: r.right + gap,
        bottom: r.bottom + gap,
    }
}

fn obstacles(markup: &str) -> Vec<Obstacle> {
    let Ok(svg) = svg_tree::parse(&format!("<svg>{markup}</svg>")) else {
        return Vec::new();
    };
    svg.select_str("path, polyline, polygon, rect, circle, ellipse, line, text")
        .into_iter()
        .filter(|path| svg_tree::displayed(&svg, path))
        .filter_map(|path| {
            let el = svg.at(&path);
            let num = |key| el.get(key).and_then(|v| v.parse::<f64>().ok());
            let matrix = svg_tree::user_matrix(&svg, &path);
            let stroke = num("stroke-width").unwrap_or(1.5) / 2. + 2.;
            if el.name == "text" {
                let font = path
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, _)| svg.at(&path[..=i]).get("font-size")?.parse().ok())
                    .unwrap_or(13.);
                let at = [num("x").unwrap_or(0.), num("y").unwrap_or(0.)];
                return Some(Obstacle::Box(
                    label_box(at, &el.text(), font, el.get("text-anchor")).mapped(matrix),
                ));
            }
            if el.name == "circle" && el.get("fill") == Some("none") {
                let center = svg_tree::apply(matrix, [num("cx")?, num("cy")?]);
                return Some(Obstacle::Ring {
                    center,
                    radius: num("r")? * matrix[0].hypot(matrix[1]),
                    stroke,
                });
            }
            Some(Obstacle::Box(expand(
                svg_tree::object_box(el)?.mapped(matrix),
                stroke,
            )))
        })
        .collect()
}

fn distance(a: Point, b: Point) -> f64 {
    len(sub(a, b))
}

fn nearest(r: Rect, [x, y]: Point) -> Point {
    [x.clamp(r.left, r.right), y.clamp(r.top, r.bottom)]
}

/// Intersect the leader or witness segment with the box using the parameter
/// interval where the segment lies inside each of the box's two axis ranges.
fn segment_interval([a, b]: [Point; 2], r: Rect) -> Option<[f64; 2]> {
    let mut lo: f64 = 0.;
    let mut hi: f64 = 1.;
    for (i, min, max) in [(0, r.left, r.right), (1, r.top, r.bottom)] {
        let d = b[i] - a[i];
        if d.abs() <= EPS {
            if a[i] < min || a[i] > max {
                return None;
            }
            continue;
        }
        let t1 = (min - a[i]) / d;
        let t2 = (max - a[i]) / d;
        lo = lo.max(t1.min(t2));
        hi = hi.min(t1.max(t2));
    }
    (lo <= hi).then_some([lo, hi])
}

/// Interrupt a leader where it passes an earlier label, keeping the visible
/// portions aligned with the same datum and callout.
fn leader_segments(line: [Point; 2], occupied: &[Rect]) -> Vec<[Point; 2]> {
    let [a, b] = line;
    let mut covered: Vec<_> = occupied
        .iter()
        .filter_map(|&r| segment_interval(line, r))
        .collect();
    covered.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let delta = sub(b, a);
    let at = |t| add(a, scale(delta, t));
    let mut cursor: f64 = 0.;
    let mut visible = Vec::new();
    for [lo, hi] in covered.into_iter().chain([[1., 1.]]) {
        if lo > cursor + EPS {
            visible.push([at(cursor), at(lo)]);
        }
        cursor = cursor.max(hi);
    }
    visible
}

fn place_label(
    label: &Label,
    font: f64,
    gap: f64,
    [x, y, w, h]: [f64; 4],
    geometry: &[Obstacle],
    occupied: &[Rect],
    strokes: &[[Point; 2]],
) -> (Point, Rect, Option<[Point; 2]>) {
    let footprint = expand(label_box([0., 0.], &label.text, font, Some("middle")), gap);
    let at_rect = |[x, y]: Point| Rect {
        left: x + footprint.left,
        right: x + footprint.right,
        top: y + footprint.top,
        bottom: y + footprint.bottom,
    };
    let fits = |at, inside, direct| {
        let rect = at_rect(at);
        if inside && (rect.left < x || rect.right > x + w || rect.top < y || rect.bottom > y + h) {
            return None;
        }
        if geometry.iter().any(|o| o.overlaps(rect))
            || occupied
                .iter()
                .copied()
                .any(|r| Obstacle::Box(r).overlaps(rect))
            || strokes
                .iter()
                .copied()
                .any(|s| segment_interval(s, rect).is_some())
        {
            return None;
        }
        let leader = (label.leader || distance(at, label.at) > font * 0.5)
            .then(|| [label.anchor, nearest(rect, label.anchor)]);
        if direct
            && leader.is_some_and(|s| {
                occupied
                    .iter()
                    .copied()
                    .any(|r| segment_interval(s, r).is_some())
            })
        {
            return None;
        }
        Some((at, rect, leader))
    };
    if let Some(placed) = fits(label.at, true, true) {
        return placed;
    }
    // Search nearby positions in order of distance. Keep labels inside the
    // drawing's existing extents when possible to preserve the paper scale.
    let mut candidates = Vec::new();
    for row in -8..=8 {
        for col in -12..=12 {
            let delta = [f64::from(col) * font * 2.0, f64::from(row) * font * 1.7];
            candidates.push((len(delta), add(label.at, delta)));
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(placed) = candidates
        .into_iter()
        .find_map(|(_, at)| fits(at, true, true))
    {
        return placed;
    }
    // Dense drawings get lanes above and below the geometry. Keep their labels
    // in a few columns so Auto scale can fit a sheet with all readings enabled.
    let center = x + w / 2.;
    let left = label.at[0].clamp(center - font * 20., center + font * 20.);
    let columns = [left, center, center - font * 20., center + font * 20.];
    let mut distance = font * 2.3;
    loop {
        for label_y in [y - distance, y + h + distance] {
            for label_x in columns {
                if let Some(placed) = fits([label_x, label_y], false, false) {
                    return placed;
                }
            }
        }
        distance += font * 2.3;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_offset_notes_use_leaders_and_find_distinct_clear_text_positions() {
        let mut style = Style::default();
        style.technical = true;
        style.scale = Some(5);
        let rows = bikecraft_core::annotations::read(&json!([
            {"id":"first", "kind":"note", "label":"Check weld", "anchors":[{"kind":"datum","datum":"bb"}],"offset_mm":0},
            {"id":"second","kind":"note", "label":"Check shell","anchors":[{"kind":"datum","datum":"bb"}],"offset_mm":0},
            {"id":"height","kind":"vertical","label":"Height","anchors":[{"kind":"datum","datum":"bb"},{"kind":"point","x_mm":0,"z_mm":150}],"offset_mm":120}
        ])).unwrap();
        let geometry = json!({"points":{"bb":[0,0,0]}});
        let mut layer = build(&rows, &geometry, None, style);
        let markup = r#"<rect x="-45" y="-180" width="90" height="210"/>"#;
        let obstacles = obstacles(markup);
        layer.finish(markup, [-250., -220., 500., 450.]);
        let xml = roxmltree::Document::parse(&layer.svg).unwrap();
        let mut placed = Vec::new();
        for row in rows {
            let group = xml
                .descendants()
                .find(|node| node.attribute("data-annotation") == Some(&row.id))
                .unwrap();
            let text = group
                .children()
                .find(|node| node.has_tag_name("text"))
                .unwrap();
            let coord = |id| text.attribute(id).unwrap().parse().unwrap();
            let rect = label_box(
                [coord("x"), coord("y")],
                text.text().unwrap(),
                style.font(FONT),
                Some("middle"),
            );
            assert!(obstacles.iter().all(|blocker| !blocker.overlaps(rect)));
            assert!(placed
                .iter()
                .all(|box_| !Obstacle::Box(*box_).overlaps(rect)));
            if row.kind == Kind::Note {
                let leader = group
                    .children()
                    .find(|node| node.has_tag_name("line"))
                    .expect("note leader");
                assert_eq!(leader.attribute("x1"), Some("0.000"));
                assert_eq!(leader.attribute("y1").unwrap().parse::<f64>().unwrap(), 0.);
            }
            placed.push(rect);
        }
    }
}
