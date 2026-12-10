//! Editable metric linework from the canonical, noninteractive drawing.
use std::fmt::Write;
use usvg::tiny_skia_path::{Path, PathSegment, Point, Transform};
use usvg::{Group, Node};

const FLATNESS_MM: f64 = 0.025;
const MAX_VERTICES: usize = 250_000;
const LIMIT: &str = "Il disegno supera il limite di complessità DXF.";
type XY = [f64; 2];

pub fn encode(svg: &str, view: &str, revision: &str) -> Result<String, String> {
    if svg.len() > super::MAX_SHEET_BYTES {
        return Err(LIMIT.into());
    }
    if !matches!(view, "side" | "top" | "seat_plan" | "cockpit")
        || revision.len() != 64
        || !revision.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Vista o revisione DXF non valida.".into());
    }
    let mut svg = svg.replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
    let xml = roxmltree::Document::parse(&svg).map_err(|_| "Disegno SVG non valido.")?;
    let bounds: Vec<f64> = xml
        .root_element()
        .attribute("viewBox")
        .unwrap_or_default()
        .split_ascii_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| "Coordinate DXF non valide.")?;
    let [left, top, width, height]: [f64; 4] = bounds
        .try_into()
        .map_err(|_| "Coordinate DXF non valide.")?;
    if ![left, top, width, height].iter().all(|v| v.is_finite()) || width <= 0. || height <= 0. {
        return Err("Coordinate DXF non valide.".into());
    }
    if let Some(missing) = super::missing_glyph(&xml)? {
        return Err(super::glyph_error("DXF", missing));
    }
    // usvg keeps IDs when converting circles and polygons to paths, but
    // discards data attributes. Tag these paths before entering that conversion.
    let technical = xml
        .descendants()
        .any(|node| node.has_attribute("data-tube-outline"));
    let tube_paths: Vec<_> = xml
        .descendants()
        .filter(|_| technical)
        .filter_map(|node| {
            let kind = if node.has_attribute("data-tube-centerline") {
                "tube-axis"
            } else if node.has_attribute("data-tube-outline") {
                "tube-outline"
            } else {
                return None;
            };
            let start = node.range().start + 1 + node.tag_name().name().len();
            Some((start, kind))
        })
        .collect();
    let centerlines = tube_paths.iter().any(|&(_, kind)| kind == "tube-axis");
    let mut line_layers = std::collections::BTreeMap::new();
    for (index, (start, kind)) in tube_paths.into_iter().enumerate().rev() {
        let id = format!("bikecraft-{kind}-{index}");
        svg.insert_str(start, &format!(r#" id="{id}""#));
        line_layers.insert(
            id,
            if kind == "tube-axis" {
                "CENTERLINES"
            } else {
                "CONTOURS"
            },
        );
    }
    let tree = usvg::Tree::from_str(&svg, &super::svg_options()?)
        .map_err(|_| "Non è stato possibile leggere il disegno per il DXF.")?;
    if (f64::from(tree.size().width()) - width).abs() > 0.001
        || (f64::from(tree.size().height()) - height).abs() > 0.001
    {
        return Err("La vista DXF deve mantenere le dimensioni del modello.".into());
    }

    let mut writer = Writer {
        origin: [left, top],
        vertices: 0,
        line_layers,
        output: format!("999\nBikeCraft {view} / mm / 1:1 / revision {revision}\n"),
    };
    writer.output.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n9\n$MEASUREMENT\n70\n1\n0\nENDSEC\n");
    writer.output.push_str("0\nSECTION\n2\nTABLES\n");
    if centerlines {
        writer.output.push_str(concat!(
            "0\nTABLE\n2\nLTYPE\n5\n2\n330\n0\n100\nAcDbSymbolTable\n70\n1\n",
            "0\nLTYPE\n100\nAcDbSymbolTableRecord\n100\nAcDbLinetypeTableRecord\n",
            "2\nDASHDOT\n70\n0\n3\nTube centerline\n72\n65\n73\n4\n40\n21\n",
            "49\n11\n74\n0\n49\n-4\n74\n0\n49\n2\n74\n0\n49\n-4\n74\n0\n0\nENDTAB\n",
        ));
    }
    let layer_count = if centerlines { 5 } else { 4 };
    writeln!(
        writer.output,
        "0\nTABLE\n2\nLAYER\n5\n1\n330\n0\n100\nAcDbSymbolTable\n70\n{layer_count}"
    )
    .unwrap();
    for (layer, color) in [("0", 7), ("CONTOURS", 7), ("STROKES", 8), ("LABELS", 5)] {
        writeln!(writer.output, "0\nLAYER\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\n{layer}\n70\n0\n62\n{color}\n6\nCONTINUOUS").unwrap();
    }
    if centerlines {
        writer.output.push_str("0\nLAYER\n100\nAcDbSymbolTableRecord\n100\nAcDbLayerTableRecord\n2\nCENTERLINES\n70\n0\n62\n8\n6\nDASHDOT\n");
    }
    writer
        .output
        .push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    writer.group(tree.root(), Transform::identity(), false)?;
    writer.output.push_str("0\nENDSEC\n0\nEOF\n");
    Ok(writer.output)
}

struct Writer {
    origin: XY,
    vertices: usize,
    line_layers: std::collections::BTreeMap<String, &'static str>,
    output: String,
}

impl Writer {
    fn group(&mut self, group: &Group, transform: Transform, text: bool) -> Result<(), String> {
        if group.opacity().get() == 0. {
            return Ok(());
        }
        let transform = transform.pre_concat(group.transform());
        for node in group.children() {
            match node {
                Node::Group(group) => self.group(group, transform, text)?,
                Node::Text(text) => self.group(text.flattened(), transform, true)?,
                Node::Path(path) if path.is_visible() => {
                    if let Some(&layer) = self.line_layers.get(path.id()) {
                        self.path(path.data(), transform, layer)?;
                        continue;
                    }
                    let filled = path.fill().is_some_and(|fill| fill.opacity().get() > 0.);
                    if text || filled {
                        let layer = if text { "LABELS" } else { "CONTOURS" };
                        self.path(path.data(), transform, layer)?;
                    }
                    if let Some(stroke) = path.stroke().filter(|s| s.opacity().get() > 0.) {
                        if !text {
                            self.path(path.data(), transform, "STROKES")?;
                            if !filled {
                                let stroke = stroke.to_tiny_skia();
                                if let Some(outline) = path.data().stroke(&stroke, 8.) {
                                    self.path(&outline, transform, "CONTOURS")?;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn path(&mut self, path: &Path, transform: Transform, layer: &str) -> Result<(), String> {
        let origin = self.origin;
        let map = |mut point: Point| {
            transform.map_point(&mut point);
            [
                f64::from(point.x) + origin[0],
                -(f64::from(point.y) + origin[1]),
            ]
        };
        let mut points = Vec::new();
        let mut current = [0., 0.];
        let mut start = current;
        for segment in path.segments() {
            if points.is_empty()
                && matches!(
                    segment,
                    PathSegment::LineTo(_) | PathSegment::QuadTo(..) | PathSegment::CubicTo(..)
                )
            {
                points.push(current);
            }
            match segment {
                PathSegment::MoveTo(p) => {
                    self.polyline(&mut points, false, layer)?;
                    current = map(p);
                    start = current;
                    points.push(current);
                }
                PathSegment::LineTo(p) => {
                    current = map(p);
                    points.push(current);
                }
                PathSegment::QuadTo(control, end) => {
                    let control = map(control);
                    let end = map(end);
                    let c1 = toward_control(current, control);
                    let c2 = toward_control(end, control);
                    flatten(&mut points, [current, c1, c2, end], 0)?;
                    current = end;
                }
                PathSegment::CubicTo(a, b, end) => {
                    let end = map(end);
                    flatten(&mut points, [current, map(a), map(b), end], 0)?;
                    current = end;
                }
                PathSegment::Close => {
                    self.polyline(&mut points, true, layer)?;
                    current = start;
                }
            }
            if self.vertices + points.len() > MAX_VERTICES {
                return Err(LIMIT.into());
            }
        }
        self.polyline(&mut points, false, layer)
    }

    fn polyline(&mut self, points: &mut Vec<XY>, closed: bool, layer: &str) -> Result<(), String> {
        points.dedup();
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() >= 2 {
            self.vertices += points.len();
            if self.vertices > MAX_VERTICES || !points.iter().flatten().all(|v| v.is_finite()) {
                return Err(LIMIT.into());
            }
            let flags = u8::from(closed) | if layer == "CENTERLINES" { 128 } else { 0 };
            writeln!(
                self.output,
                "0\nLWPOLYLINE\n100\nAcDbEntity\n8\n{layer}\n100\nAcDbPolyline\n90\n{}\n70\n{flags}",
                points.len()
            )
            .unwrap();
            for [x, y] in points.iter() {
                writeln!(self.output, "10\n{x:.6}\n20\n{y:.6}").unwrap();
            }
        }
        points.clear();
        Ok(())
    }
}

fn toward_control(point: XY, control: XY) -> XY {
    std::array::from_fn(|i| point[i] + (control[i] - point[i]) * (2. / 3.))
}

fn midpoint(a: XY, b: XY) -> XY {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

fn distance_to_chord(p: XY, a: XY, b: XY) -> f64 {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let [px, py] = [p[0] - a[0], p[1] - a[1]];
    let squared = dx * dx + dy * dy;
    let fraction = if squared == 0. {
        0.
    } else {
        ((px * dx + py * dy) / squared).clamp(0., 1.)
    };
    (px - fraction * dx).hypot(py - fraction * dy)
}

fn flatten(points: &mut Vec<XY>, [a, b, c, d]: [XY; 4], depth: u8) -> Result<(), String> {
    if distance_to_chord(b, a, d).max(distance_to_chord(c, a, d)) <= FLATNESS_MM {
        points.push(d);
        return Ok(());
    }
    if depth == 16 || points.len() >= MAX_VERTICES {
        return Err(LIMIT.into());
    }
    let ab = midpoint(a, b);
    let bc = midpoint(b, c);
    let cd = midpoint(c, d);
    let abc = midpoint(ab, bc);
    let bcd = midpoint(bc, cd);
    let center = midpoint(abc, bcd);
    flatten(points, [a, ab, abc, center], depth + 1)?;
    flatten(points, [center, bcd, cd, d], depth + 1)
}
