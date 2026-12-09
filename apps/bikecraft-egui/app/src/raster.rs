//! (From the Phase 0 egui prototype, `prototypes/egui/src/raster.rs`.)
//!
//! Paints the adapter's drawing primitives into a pixmap with tiny-skia.
//!
//! Why a CPU rasteriser instead of epaint meshes: epaint only fills convex
//! polygons and has no round/square line caps, and eframe's web runner has no
//! MSAA, so a mesh route would look different (aliased) in the browser.
//! tiny-skia gives exact SVG semantics (even-odd/non-zero fills, caps, joins,
//! dashes) with analytic anti-aliasing, identical on macOS, Linux, Windows and
//! wasm. The pixmap is uploaded as one texture and drawn by egui.

use crate::engine::{Cap, Drawing, Prim, Seg};
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

/// One path ready to paint: built once per drawing, re-used at every size.
pub struct Prepared {
    path: Path,
    fill: Option<(Color, FillRule)>,
    stroke: Option<(Color, Stroke)>,
}

fn color(c: crate::engine::Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a).unwrap_or(Color::BLACK)
}

/// The full-view background rectangle is painted as the sheet itself.
fn is_background(prim: &Prim, view_box: [f32; 4]) -> bool {
    let [x, y, w, h] = view_box;
    let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
    for s in &prim.segs {
        if let Seg::Move(p) | Seg::Line(p) = s {
            for i in 0..2 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
    }
    (min[0] - x).abs() < 0.5 && (min[1] - y).abs() < 0.5 && (max[0] - x - w).abs() < 0.5 && (max[1] - y - h).abs() < 0.5
}

pub fn prepare(drawing: &Drawing) -> Vec<Prepared> {
    drawing
        .prims
        .iter()
        .filter_map(|prim| {
            let mut b = PathBuilder::new();
            for seg in &prim.segs {
                match *seg {
                    Seg::Move(p) => b.move_to(p[0], p[1]),
                    Seg::Line(p) => b.line_to(p[0], p[1]),
                    Seg::Quad(c, p) => b.quad_to(c[0], c[1], p[0], p[1]),
                    Seg::Cubic(c1, c2, p) => b.cubic_to(c1[0], c1[1], c2[0], c2[1], p[0], p[1]),
                    Seg::Close => b.close(),
                }
            }
            let path = b.finish()?;
            let fill = prim
                .fill
                .filter(|_| !is_background(prim, drawing.view_box))
                .map(|c| (color(c), if prim.even_odd { FillRule::EvenOdd } else { FillRule::Winding }));
            let stroke = prim.stroke.as_ref().map(|s| {
                let mut st = Stroke {
                    width: s.width,
                    miter_limit: 4.0,
                    line_cap: match s.cap {
                        Cap::Butt => LineCap::Butt,
                        Cap::Round => LineCap::Round,
                        Cap::Square => LineCap::Square,
                    },
                    line_join: if s.round_join { LineJoin::Round } else { LineJoin::Miter },
                    dash: None,
                };
                if !s.dash.is_empty() {
                    let mut d = s.dash.clone();
                    if d.len() % 2 == 1 {
                        d.extend_from_within(..);
                    }
                    st.dash = StrokeDash::new(d, 0.0);
                }
                (color(s.color), st)
            });
            (fill.is_some() || stroke.is_some()).then_some(Prepared { path, fill, stroke })
        })
        .collect()
}

/// Render the sheet (paper colour, 25 mm grid, all paths) at `w` x `h` pixels.
/// `device_px` is the size of one logical point in pixels (for the 1 pt grid).
pub fn render(prims: &[Prepared], view_box: [f32; 4], w: u32, h: u32, device_px: f32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    pm.fill(Color::from_rgba8(0xf7, 0xfa, 0xf6, 255));
    let [x, y, vw, vh] = view_box;
    let sx = w as f32 / vw;
    let sy = h as f32 / vh;
    let to_px = Transform::from_row(sx, 0.0, 0.0, sy, -x * sx, -y * sy);

    // The SVG grid pattern, as 25 mm lines (one logical point wide).
    let gw = device_px.round().max(1.0);
    let half = if gw % 2.0 == 1.0 { 0.5 } else { 0.0 };
    let mut grid = PathBuilder::new();
    let mut gx = (x / 25.0).ceil() * 25.0;
    while gx < x + vw {
        let px = ((gx - x) * sx).round() + half;
        grid.move_to(px, 0.0);
        grid.line_to(px, h as f32);
        gx += 25.0;
    }
    let mut gy = (y / 25.0).ceil() * 25.0;
    while gy < y + vh {
        let py = ((gy - y) * sy).round() + half;
        grid.move_to(0.0, py);
        grid.line_to(w as f32, py);
        gy += 25.0;
    }
    if let Some(g) = grid.finish() {
        let mut paint = Paint::default();
        paint.set_color_rgba8(0xdc, 0xe6, 0xdc, 255);
        paint.anti_alias = false;
        let stroke = Stroke { width: gw, ..Stroke::default() };
        pm.stroke_path(&g, &paint, &stroke, Transform::identity(), None);
    }

    let min_width = 0.6 * device_px / sx.min(sy);
    for p in prims {
        if let Some((c, rule)) = p.fill {
            let mut paint = Paint::default();
            paint.set_color(c);
            paint.anti_alias = true;
            pm.fill_path(&p.path, &paint, rule, to_px, None);
        }
        if let Some((c, stroke)) = &p.stroke {
            let mut paint = Paint::default();
            paint.set_color(c.to_owned());
            paint.anti_alias = true;
            let mut s = stroke.clone();
            s.width = s.width.max(min_width);
            pm.stroke_path(&p.path, &paint, &s, to_px, None);
        }
    }
    Some(pm)
}
