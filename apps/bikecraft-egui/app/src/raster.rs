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
//!
//! Colours: the core paints its SVG with Studio's fixed green-grey palette. On
//! screen the default colours follow the theme's drawing tokens ([`themed`]).
//! Project paint and decal colours keep their own RGB values in both themes.
//! Exports (PDF, SVG) are produced by the core and keep white paper.

use crate::engine::{Cap, Drawing, Prim, Rgba, Seg};
use bikecraft_ui_kit::theme::DrawingTokens;
use egui::Color32;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

/// One path ready to paint: built once per drawing, re-used at every size and theme.
/// Colours stay as the core wrote them and are themed at render time.
pub struct Prepared {
    path: Path,
    legacy: bool,
    fill: Option<(Rgba, FillRule)>,
    stroke: Option<(Rgba, Stroke)>,
}

fn skia(c: Color32, alpha: f32) -> Color {
    Color::from_rgba8(c.r(), c.g(), c.b(), (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The theme colour for one of the core's colours, keeping its opacity.
pub fn themed(c: Rgba, d: &DrawingTokens) -> Color {
    let rgb = [c.r, c.g, c.b].map(|channel| (channel * 255.0).round() as u8);
    skia(bikecraft_ui_kit::theme::drawing_ink(rgb, d), c.a)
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
                .map(|c| (c, if prim.even_odd { FillRule::EvenOdd } else { FillRule::Winding }));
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
                (s.color, st)
            });
            (fill.is_some() || stroke.is_some()).then_some(Prepared { path, legacy: prim.legacy, fill, stroke })
        })
        .collect()
}

/// Render the sheet (paper colour, 25 mm grid, all paths) at `w` x `h` pixels in the
/// theme's drawing colours. `device_px` is the size of one logical point in pixels
/// (for the 1 pt grid). `hide_legacy`: leave out the core's BB-drop dimension
/// (the standard readings show it).
pub fn render(
    prims: &[Prepared],
    view_box: [f32; 4],
    w: u32,
    h: u32,
    device_px: f32,
    colors: &DrawingTokens,
    hide_legacy: bool,
) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    pm.fill(skia(colors.bg, 1.0));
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
        paint.set_color(skia(colors.grid, 1.0));
        paint.anti_alias = false;
        let stroke = Stroke { width: gw, ..Stroke::default() };
        pm.stroke_path(&g, &paint, &stroke, Transform::identity(), None);
    }

    let min_width = 0.6 * device_px / sx.min(sy);
    for p in prims.iter().filter(|p| !(hide_legacy && p.legacy)) {
        if let Some((c, rule)) = p.fill {
            let mut paint = Paint::default();
            paint.set_color(themed(c, colors));
            paint.anti_alias = true;
            pm.fill_path(&p.path, &paint, rule, to_px, None);
        }
        if let Some((c, stroke)) = &p.stroke {
            let mut paint = Paint::default();
            paint.set_color(themed(*c, colors));
            paint.anti_alias = true;
            let mut s = stroke.clone();
            s.width = s.width.max(min_width);
            pm.stroke_path(&p.path, &paint, &s, to_px, None);
        }
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use bikecraft_ui_kit::theme::Tokens;

    #[test]
    fn project_canvas_ignores_authored_paint_and_decals() {
        let engine = Engine::new().unwrap();
        let appearance = serde_json::json!({
            "base": "#eb3b47",
            "colors": { "bb_shell": "#edf3ef", "fork": "#f8fff9" },
            "marks": [
                { "id": "test-vector", "tube": "seat_tube", "station_pct": 50, "offset_mm": 0,
                  "size_mm": 35, "rotation_deg": 0, "color": "#38b4e8",
                  "art": { "kind": "vector", "polygons": [[[-0.4,-0.4], [0.4,-0.4], [0,0.4]]] } },
                { "id": "test-text", "tube": "down_tube", "station_pct": 50, "offset_mm": 0,
                  "size_mm": 35, "rotation_deg": 0, "color": "#d08328",
                  "art": { "kind": "text", "text": "BikeCraft" } }
            ]
        });
        let applied = engine
            .query("project.appearance", serde_json::json!({"document": Engine::sample_document(), "appearance": appearance}))
            .unwrap();
        let drawing = engine.side(&applied["document"], "en").unwrap();
        let unpainted = engine.side(&Engine::sample_document(), "en").unwrap();
        assert_eq!(drawing.view_box, unpainted.view_box);
        let rendered =
            |drawing, tokens: Tokens| render(&prepare(drawing), drawing.view_box, 640, 480, 1.0, &tokens.drawing, false).unwrap().take();
        for tokens in [Tokens::light(), Tokens::dark()] {
            assert_eq!(rendered(&drawing, tokens), rendered(&unpainted, tokens));
        }
    }

    /// Every colour the side view paints maps to a neutral or accent theme colour, in both themes.
    #[test]
    fn side_view_has_no_studio_green_left() {
        let engine = Engine::new().unwrap();
        let d = engine.side(&Engine::sample_document(), "it").unwrap();
        for tokens in [Tokens::light(), Tokens::dark()] {
            let t = tokens.drawing;
            let allowed = [
                t.bg,
                bikecraft_ui_kit::theme::drawing_ink([237, 243, 239], &t),
                t.frame,
                t.frame_muted,
                t.dimension,
                t.guide,
                t.wheel,
                t.centerline,
                t.handle,
            ];
            for p in &d.prims {
                for c in p.fill.iter().chain(p.stroke.iter().map(|s| &s.color)) {
                    let got = themed(*c, &t).to_color_u8();
                    assert!(
                        allowed.iter().any(|a| a.r() == got.red() && a.g() == got.green() && a.b() == got.blue()),
                        "{c:?} has no role (got {got:?})"
                    );
                }
            }
            // 20 px between grid lines, so the paper shows between them.
            let (w, h) = ((d.view_box[2] / 25.0 * 20.0) as u32, (d.view_box[3] / 25.0 * 20.0) as u32);
            let pm = render(&prepare(&d), d.view_box, w, h, 1.0, &t, true).unwrap();
            let mut counts = std::collections::HashMap::new();
            for px in pm.pixels() {
                *counts.entry((px.red(), px.green(), px.blue())).or_insert(0usize) += 1;
            }
            let most = counts.into_iter().max_by_key(|(_, n)| *n).unwrap().0;
            assert_eq!(most, (t.bg.r(), t.bg.g(), t.bg.b()), "the sheet follows the theme");
        }
    }
}
