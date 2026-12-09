//! Engine adapter: BikeCraft core -> plain vector primitives and editable values.
//!
//! Taken from the Phase 0 prototype adapter (`prototypes/gpui/adapter`) and extended
//! with geometry parameters, warnings, starters and the bikegeocalc import.
//!
//! The side drawing comes from `bikecraft-presentation` exactly as Studio gets
//! it (an SVG string plus structured data). `usvg` resolves it into absolute
//! paths with fills and strokes; text becomes filled outlines with the same
//! bundled DejaVu Sans the PDF export uses, so the result is identical on
//! macOS, Linux, Windows and the web. The UI layer only has to paint paths.

use std::sync::Arc;

use bikecraft_core::Resources;
use serde_json::{json, Value};
use usvg::tiny_skia_path::{PathSegment, Transform};

/// DejaVu Sans: the drawing's text face, also the UI's fallback for symbols. A subset
/// (`tools/subset-dejavu.sh`, 244 KB instead of 757 KB) of the PDF exporter's copy;
/// a test checks it still covers every character the app's texts use.
pub const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-subset.ttf");
const CATALOG: &str = include_str!("../../../../src/bikecraft/data/catalog.json");
/// Reference frame used by every prototype.
pub const SAMPLE_DOCUMENT: &str = include_str!("../../../../examples/albarda-m.json");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Debug)]
pub struct Stroke {
    pub color: Rgba,
    pub width: f32,
    pub cap: Cap,
    pub round_join: bool,
    pub dash: Vec<f32>,
}

/// One painted path in drawing units (millimetres, SVG y-down).
#[derive(Clone, Debug)]
pub struct Prim {
    pub segs: Vec<Seg>,
    pub fill: Option<Rgba>,
    pub even_odd: bool,
    pub stroke: Option<Stroke>,
}

/// A side dimension the user can scrub, placed in drawing units.
#[derive(Clone, Debug)]
pub struct Dimension {
    pub member: String,
    pub key: String,
    pub value: f64,
    pub anchor: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct Drawing {
    /// x, y, width, height of the SVG view box.
    pub view_box: [f32; 4],
    pub prims: Vec<Prim>,
    pub dimension: Option<Dimension>,
    pub reach: f64,
    /// Read-only figures shown next to the drawing: (key, value in mm or deg).
    pub metrics: Vec<(&'static str, f64)>,
    pub name: String,
    /// Geometry inputs as the engine normalised them (key -> value).
    pub geometry: Value,
    /// Findings of the project review (count shown in the bottom bar).
    pub warnings: Vec<String>,
    /// The drag handles the core draws (head tube top, rear axle): centre and radius
    /// in drawing units. Overlays such as the dimension pill keep clear of them.
    pub handles: Vec<([f32; 2], f32)>,
    pub solve_micros: u128,
    pub convert_micros: u128,
}

pub struct Engine {
    resources: Resources,
    options: usvg::Options<'static>,
}

impl Engine {
    pub fn new() -> Result<Self, String> {
        let catalog: Value = serde_json::from_str(CATALOG).map_err(|e| e.to_string())?;
        let resources = Resources::from_catalog(&catalog).map_err(|e| e.to_string())?;
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT.to_vec());
        db.set_sans_serif_family("DejaVu Sans");
        let options = usvg::Options { font_family: "DejaVu Sans".into(), fontdb: Arc::new(db), ..Default::default() };
        Ok(Self { resources, options })
    }

    pub fn sample_document() -> Value {
        serde_json::from_str(SAMPLE_DOCUMENT).expect("bundled sample document")
    }

    /// Solve and draw the side view in `language` ("it", "en", ...).
    pub fn side(&self, document: &Value, language: &str) -> Result<Drawing, String> {
        let t = now();
        let preview = bikecraft_presentation::preview_in_language(document, "side", &self.resources, Some(&json!(language)), None)
            .map_err(|e| e.message.clone())?;
        let solve_micros = elapsed_micros(t);
        let t = now();
        let svg = preview["svg"].as_str().ok_or("preview without svg")?;
        let tree = usvg::Tree::from_str(svg, &self.options).map_err(|e| e.to_string())?;
        let mut prims = Vec::new();
        collect(tree.root(), &mut prims);
        let view_box = view_box(svg).ok_or("svg without viewBox")?;
        // usvg maps the view box to (0, 0); move paths back to drawing units so
        // they share coordinates with the engine's structured data.
        let shift = |p: &mut [f32; 2]| {
            p[0] += view_box[0];
            p[1] += view_box[1];
        };
        for prim in &mut prims {
            for seg in &mut prim.segs {
                match seg {
                    Seg::Move(p) | Seg::Line(p) => shift(p),
                    Seg::Quad(c, p) => {
                        shift(c);
                        shift(p)
                    }
                    Seg::Cubic(c1, c2, p) => {
                        shift(c1);
                        shift(c2);
                        shift(p)
                    }
                    Seg::Close => {}
                }
            }
        }
        let convert_micros = elapsed_micros(t);
        Ok(Drawing {
            view_box,
            prims,
            dimension: top_tube_dimension(&preview),
            reach: preview["effective_geometry"]["reach"].as_f64().unwrap_or(f64::NAN),
            metrics: [
                "wheelbase_mm",
                "trail_mm",
                "bb_height_mm",
                "stack_mm",
                "reach_mm",
                "standover_mm",
                "effective_head_angle_deg",
                "effective_seat_angle_deg",
            ]
            .into_iter()
            .filter_map(|k| Some((k, preview["metrics"][k].as_f64()?)))
            .collect(),
            name: preview["effective_geometry"]["name"].as_str().unwrap_or("").to_string(),
            geometry: preview["document"]["geometry"].clone(),
            warnings: preview["project_review"]["findings"]
                .as_array()
                .map(|f| f.iter().map(|x| x["message"].as_str().unwrap_or("").to_string()).collect())
                .unwrap_or_default(),
            handles: handles(svg),
            solve_micros,
            convert_micros,
        })
    }

    /// The Studio dimension scrub: set one side dimension of one member and
    /// return the solved document (same engine call as `studio.side_dimension`).
    pub fn set_dimension(&self, document: &Value, dim: &Dimension, value: f64) -> Result<Value, String> {
        let input = json!({"document": document, "view": "side", "member": dim.member,
                           "dimension": dim.key, "value": value});
        let next = bikecraft_presentation::side_dimensions::change(&input, &self.resources).map_err(|e| e.message.clone())?;
        Ok(next["document"].clone())
    }

    /// Change geometry inputs (`key`, value) together and validate by solving once.
    /// The values go where the document keeps its geometry (a `geometry` object, a
    /// `frame.geometry` object, or flat at the top level).
    pub fn set_geometry(&self, document: &Value, changes: &[(&str, f64)]) -> Result<Value, String> {
        let mut next = document.clone();
        let target = if next.get("frame").is_some_and(Value::is_object) { &mut next["frame"] } else { &mut next };
        for (key, value) in changes {
            if !value.is_finite() {
                return Err(format!("{key}: not a number"));
            }
            if target.get("geometry").is_some_and(Value::is_object) {
                target["geometry"][*key] = json!(value);
            } else {
                target[*key] = json!(value);
            }
        }
        bikecraft_presentation::preview(&next, "side", &self.resources).map_err(|e| e.message.clone())?;
        Ok(next)
    }

    /// Starter projects (id, label, description) in `language`.
    pub fn starters(&self) -> Vec<(String, String, String)> {
        bikecraft_core::projects::presets(&self.resources)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
                (s("id"), s("label"), s("description"))
            })
            .collect()
    }

    /// A new project from a starter, titled in `language`.
    pub fn new_project(&self, preset: &str, language: &str) -> Result<Value, String> {
        bikecraft_core::projects::new_in(preset, None, language, &self.resources).map_err(|e| e.message.clone())
    }

    /// Import a bikegeocalc file (`kind` "file") or share link (`kind` "link").
    pub fn import_bikegeocalc(&self, kind: &str, source: &str) -> Result<Value, String> {
        let out = bikecraft_core::execute(
            &json!({"contract_version": 1, "operation": "import.bikegeocalc", "payload": {"kind": kind, "source": source}}),
            &self.resources,
        );
        if out["ok"] != json!(true) {
            return Err(out["errors"][0]["message"].as_str().unwrap_or("import failed").to_string());
        }
        let result = &out["result"];
        let doc = result.get("document").cloned().unwrap_or_else(|| result.clone());
        bikecraft_presentation::preview(&doc, "side", &self.resources).map_err(|e| e.message.clone())?;
        Ok(doc)
    }

    /// Check that `document` solves (used when opening a file).
    pub fn validate(&self, document: &Value) -> Result<(), String> {
        bikecraft_presentation::preview(document, "side", &self.resources).map(|_| ()).map_err(|e| e.message.clone())
    }
}

fn top_tube_dimension(preview: &Value) -> Option<Dimension> {
    let part = &preview["editable_parts"]["top_tube"];
    let side = &part["side"];
    let value = side["length"].as_f64()?;
    let points = side["points"].as_array()?;
    let p = |i: usize| -> Option<[f32; 2]> {
        let a = points.get(i)?.as_array()?;
        Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32])
    };
    let (a, b) = (p(0)?, p(points.len() - 1)?);
    Some(Dimension {
        member: "top_tube".into(),
        key: "length".into(),
        value,
        // Just above the tube, at its midpoint.
        anchor: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0 - 70.0],
    })
}

/// Circles marked `data-drag` in the core's SVG (`<circle cx cy r … data-drag="head"/>`).
fn handles(svg: &str) -> Vec<([f32; 2], f32)> {
    let attr = |tag: &str, name: &str| -> Option<f32> {
        let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        tag[start..].split('"').next()?.parse().ok()
    };
    svg.match_indices("data-drag=\"")
        .filter_map(|(at, _)| {
            let open = svg[..at].rfind('<')?;
            let tag = &svg[open..at];
            tag.starts_with("<circle").then_some(())?;
            Some(([attr(tag, "cx")?, attr(tag, "cy")?], attr(tag, "r")?))
        })
        .collect()
}

fn view_box(svg: &str) -> Option<[f32; 4]> {
    let start = svg.find("viewBox=\"")? + 9;
    let end = start + svg[start..].find('"')?;
    let v: Vec<f32> = svg[start..end].split_whitespace().filter_map(|s| s.parse().ok()).collect();
    (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
}

fn color(c: usvg::Color, opacity: f32) -> Rgba {
    Rgba { r: c.red as f32 / 255.0, g: c.green as f32 / 255.0, b: c.blue as f32 / 255.0, a: opacity }
}

fn collect(group: &usvg::Group, out: &mut Vec<Prim>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect(g, out),
            usvg::Node::Text(t) => collect(t.flattened(), out),
            usvg::Node::Path(p) => {
                if !p.is_visible() {
                    continue;
                }
                let opacity = group_opacity(p);
                let fill = p.fill().and_then(|f| match f.paint() {
                    usvg::Paint::Color(c) => Some(color(*c, f.opacity().get() * opacity)),
                    _ => None, // the background grid pattern is drawn by the UI
                });
                let even_odd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
                let stroke = p.stroke().and_then(|s| match s.paint() {
                    usvg::Paint::Color(c) => Some(Stroke {
                        color: color(*c, s.opacity().get() * opacity),
                        width: s.width().get() * scale(p.abs_transform()),
                        cap: match s.linecap() {
                            usvg::LineCap::Butt => Cap::Butt,
                            usvg::LineCap::Round => Cap::Round,
                            usvg::LineCap::Square => Cap::Square,
                        },
                        round_join: s.linejoin() == usvg::LineJoin::Round,
                        dash: s.dasharray().map(|d| d.to_vec()).unwrap_or_default(),
                    }),
                    _ => None,
                });
                if fill.is_none() && stroke.is_none() {
                    continue;
                }
                out.push(Prim { segs: segments(p.data(), p.abs_transform()), fill, even_odd, stroke });
            }
            usvg::Node::Image(_) => {}
        }
    }
}

fn group_opacity(_p: &usvg::Path) -> f32 {
    // The side view uses no group opacity below 1 (checked on the sample);
    // per-element opacity is already folded into fill/stroke opacity by usvg.
    1.0
}

fn scale(t: Transform) -> f32 {
    ((t.sx * t.sy - t.kx * t.ky).abs()).sqrt()
}

fn segments(path: &usvg::tiny_skia_path::Path, t: Transform) -> Vec<Seg> {
    let map = |p: usvg::tiny_skia_path::Point| {
        let mut q = p;
        t.map_point(&mut q);
        [q.x, q.y]
    };
    path.segments()
        .map(|s| match s {
            PathSegment::MoveTo(p) => Seg::Move(map(p)),
            PathSegment::LineTo(p) => Seg::Line(map(p)),
            PathSegment::QuadTo(c, p) => Seg::Quad(map(c), map(p)),
            PathSegment::CubicTo(c1, c2, p) => Seg::Cubic(map(c1), map(c2), map(p)),
            PathSegment::Close => Seg::Close,
        })
        .collect()
}

#[cfg(not(target_family = "wasm"))]
fn now() -> std::time::Instant {
    std::time::Instant::now()
}
#[cfg(not(target_family = "wasm"))]
fn elapsed_micros(t: std::time::Instant) -> u128 {
    t.elapsed().as_micros()
}
#[cfg(target_family = "wasm")]
fn now() -> f64 {
    crate::app::now_ms()
}
#[cfg(target_family = "wasm")]
fn elapsed_micros(t: f64) -> u128 {
    ((crate::app::now_ms() - t).max(0.0) * 1000.0) as u128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_subset_covers_every_text() {
        let face = ttf_parser::Face::parse(FONT, 0).unwrap();
        let texts = [
            include_str!("../assets/i18n/shell.json"),
            include_str!("../assets/i18n/studio.it.json"),
            include_str!("../assets/i18n/studio.en.json"),
            include_str!("../assets/i18n/studio.de.json"),
            include_str!("../assets/i18n/studio.es.json"),
            include_str!("../assets/i18n/studio.fr.json"),
            include_str!("../assets/i18n/studio.pt.json"),
            CATALOG,
            SAMPLE_DOCUMENT,
            "⌘⇧⌃⌥⌫⏎↔→←↑↓▸▾▴▲▼°±×⌀…–—•✓",
        ];
        let missing: std::collections::BTreeSet<char> =
            texts.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control() && face.glyph_index(*c).is_none()).collect();
        assert!(missing.is_empty(), "missing from DejaVuSans-subset.ttf: {missing:?}");
    }

    #[test]
    fn side_view_converts_and_scrubs() {
        let engine = Engine::new().unwrap();
        let doc = Engine::sample_document();
        let d = engine.side(&doc, "it").unwrap();
        assert!(d.prims.len() > 30, "{} prims", d.prims.len());
        assert_eq!(d.handles.len(), 2, "head and rear handles: {:?}", d.handles);
        let dim = d.dimension.clone().unwrap();
        let next = engine.set_dimension(&doc, &dim, dim.value + 10.0).unwrap();
        let d2 = engine.side(&next, "en").unwrap();
        let got = d2.dimension.unwrap().value;
        assert!((got - (dim.value + 10.0)).abs() < 0.01, "{got} vs {}", dim.value + 10.0);
        let next = engine.set_geometry(&doc, &[("reach", 390.0), ("stack", 610.0)]).unwrap();
        let d3 = engine.side(&next, "it").unwrap();
        assert!((d3.reach - 390.0).abs() < 0.01);
        assert!((d3.geometry["stack"].as_f64().unwrap() - 610.0).abs() < 0.01);
        assert!(engine.set_geometry(&doc, &[("head_angle", 20.0)]).is_err());
    }

    #[test]
    fn starters_and_new_projects() {
        let engine = Engine::new().unwrap();
        let starters = engine.starters();
        assert!(starters.iter().any(|s| s.0 == "road"), "{starters:?}");
        let doc = engine.new_project("gravel", "it").unwrap();
        let d = engine.side(&doc, "it").unwrap();
        assert_eq!(d.name, "Gravel");
        let next = engine.set_geometry(&doc, &[("reach", d.reach + 5.0)]).unwrap();
        assert!((engine.side(&next, "it").unwrap().reach - d.reach - 5.0).abs() < 0.01);
    }
}
