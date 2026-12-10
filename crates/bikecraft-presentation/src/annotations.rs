//! Resolve and render the side-view annotation layer using the same geometry as the board.
use super::sheet::Style;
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
}

impl Layer {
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
        self.include(a);
        self.include(b);
        write!(
            self.svg,
            r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}"/>"#,
            a[0], a[1], b[0], b[1]
        )
        .unwrap();
    }

    fn label(&mut self, [x, y]: Point, text: &str) {
        let font = self.style.font(FONT);
        let halo = self.style.scale.map_or(5., |scale| 0.45 * f64::from(scale));
        let half = font * text.chars().count() as f64 / 2.;
        self.include([x - half, y - font]);
        self.include([x + half, y + 6.]);
        write!(self.svg, r##"<text x="{x:.3}" y="{y:.3}" text-anchor="middle" font-family="system-ui" font-size="{font}" fill="#123c36" stroke="#f7faf6" stroke-width="{halo}" paint-order="stroke">{}</text>"##, super::esc(text)).unwrap();
    }

    pub(super) fn builder_note(&mut self, id: &str, a: Point, text: &str) {
        self.builder_group(id);
        let end = add(a, [0., -55.]);
        self.line(a, end);
        self.label(add(end, [0., -10.]), text);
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
        self.label(add(scale(add(start, end), 0.5), [0., -12.]), text);
        self.svg.push_str("</g>");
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
        let mid = a[1].atan2(a[0]) + angle / 2.;
        add(vertex, scale([mid.cos(), mid.sin()], radius + 20.))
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
    let (value, units, label_at) = match row.kind {
        Kind::Note => {
            let end = add(a, [0., -d]);
            if d.abs() > EPS {
                layer.line(a, end);
            }
            (None, "", add(end, [0., -10.]))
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
            (
                Some(value),
                "mm",
                add(scale(add(start, end), 0.5), [0., -12.]),
            )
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
            (
                Some(if degrees.abs() < EPS { 0. } else { degrees }),
                "°",
                layer.arc(vertex, u, v, d, angle),
            )
        }
    };
    let value_label = value.map(|n| {
        if units == "mm" {
            layer.style.length(n, 2)
        } else {
            let value = super::standard_dimensions::number(n, 2, layer.style.language.code());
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
    layer.label(label_at, &text);
    json!({"id":row.id,"status":"resolved","value":value,"unit":if units.is_empty(){None}else{Some(units)}})
}

pub fn build(
    rows: &[Annotation],
    geometry: &Value,
    assembly: Option<&Value>,
    style: Style,
) -> Layer {
    let datums = points(geometry, assembly);
    let mut layer = Layer {
        style,
        ..Layer::default()
    };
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
