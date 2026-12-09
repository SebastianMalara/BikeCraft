//! The Disegno workspace's canvas (UI plan §3.2): the sheet on the desk. U4 package
//! P1 owns this file (paper, scale, title block, views); P2's notes and the
//! comparison overlay draw through the hooks P1 adds here. Package 0 moved the U3
//! placeholder out of `workspace.rs` unchanged: an A3 sheet with a title block and
//! the side view in it.
//!
//! The paper keeps its place when panels open (§3.7 rule 2); Fit view re-centres it.

use bikecraft_ui_kit::panels;
use bikecraft_ui_kit::theme::{self, size};
use egui::{pos2, vec2, Align2, CornerRadius, Rect, Stroke, StrokeKind, Ui};

use crate::app::{BikeCraftApp, Pick, ViewXf};
use crate::workspace::{navigate, paint_gradient, paint_raster};

/// Per project tab state of the Disegno workspace (`Doc::sheet`). P1 fills it
/// (current sheet, selection, cached sheet SVG per revision); what must survive a
/// save goes in the document through the core, as in Studio, not here.
#[derive(Clone, Debug, Default)]
pub struct State {}

/// Draw the Disegno canvas over `work`. `fit_area` is where Fit view puts the
/// paper; `covered` lists the panels and bars lying over the canvas.
pub fn show(app: &mut BikeCraftApp, ui: &mut Ui, work: Rect, fit_area: Rect, covered: &[Rect]) {
    let t = app.tokens;
    paint_gradient(ui, work, t.viewport_top, t.viewport_bottom);
    const A3: [f32; 4] = [0.0, 0.0, 420.0, 297.0];
    let canvas = navigate(app, ui, work, covered, 1);
    let xf = *app.doc_mut().views[1].get_or_insert_with(|| ViewXf::fit(A3, fit_area, work));
    let paper = xf.to_screen(work, A3);
    let d = t.drawing;
    let painter = ui.painter().with_clip_rect(work);
    painter.add(theme::card_shadow(&t).as_shape(paper, CornerRadius::same(2)));
    painter.rect(paper, CornerRadius::same(2), d.bg, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let s = paper.width() / 420.0;
    let frame = paper.shrink(10.0 * s);
    painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, d.frame_muted), StrokeKind::Inside);
    let block = Rect::from_min_max(pos2(frame.right() - 180.0 * s, frame.bottom() - 36.0 * s), frame.max);
    painter.rect_stroke(block, CornerRadius::ZERO, Stroke::new(1.0, d.frame_muted), StrokeKind::Inside);
    painter.text(
        block.left_center() + vec2(6.0 * s, 0.0),
        Align2::LEFT_CENTER,
        app.doc_name(),
        theme::font_semibold((9.0 * s).max(8.0)),
        d.frame,
    );
    let view = Rect::from_min_max(frame.min + vec2(12.0 * s, 12.0 * s), pos2(frame.right() - 12.0 * s, block.top() - 6.0 * s));
    let vb = app.doc().drawing.view_box;
    let sheet = panels::fit_drawing(view, vb[2], vb[3]);
    paint_raster(app, ui, sheet.intersect(work), sheet, vb);
    app.probe.sheet_view = Some(sheet);
    if app.pick_request().is_some() {
        pick(app, ui, &canvas, sheet, vb);
    }
    let note = Rect::from_min_size(pos2(paper.left(), paper.bottom() + 8.0), vec2(paper.width(), 18.0));
    painter.text(note.center_top(), Align2::CENTER_TOP, app.lang().t("sheet_body"), theme::font(size::FONT_CAPTION), t.text_dim);
    app.probe.sheet = Some(paper);
}

/// Nodes closer than this on screen are picked as datums instead of a point.
const DATUM_RADIUS: f32 = 10.0;

/// A panel asked for a point ([`BikeCraftApp::request_pick`]): crosshair over the
/// side view; a click answers with the nearest frame or component node within
/// [`DATUM_RADIUS`] (a datum) or the point in drawing millimetres (Studio's
/// `annotations.js` `pickView`). Esc cancels (the shell's Esc handling).
fn pick(app: &mut BikeCraftApp, ui: &Ui, canvas: &egui::Response, sheet: Rect, vb: [f32; 4]) {
    let t = app.tokens;
    let hint = app.lang().t("pick_point");
    let painter = ui.painter();
    let banner = painter.layout_no_wrap(hint.to_string(), theme::font_medium(size::FONT_SMALL), t.on_accent);
    let pill = Rect::from_center_size(pos2(sheet.center().x, sheet.top() + 14.0), banner.size() + vec2(20.0, 8.0));
    painter.rect_filled(pill, CornerRadius::same(size::RADIUS_LG), t.accent);
    painter.galley(pill.center() - banner.size() / 2.0, banner, t.on_accent);
    let hover = canvas.hover_pos().filter(|p| sheet.contains(*p));
    if hover.is_some() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    if !canvas.clicked() {
        return;
    }
    let Some(at) = canvas.interact_pointer_pos().filter(|p| sheet.contains(*p)) else { return };
    let to_screen =
        |xy: [f32; 2]| pos2(sheet.left() + (xy[0] - vb[0]) / vb[2] * sheet.width(), sheet.top() + (xy[1] - vb[1]) / vb[3] * sheet.height());
    let drawing = &app.doc().drawing;
    let nearest = drawing
        .nodes
        .iter()
        .chain(&drawing.component_nodes)
        .map(|n| (n.id.clone(), to_screen(n.xy).distance(at)))
        .filter(|(_, d)| *d <= DATUM_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let answer = match nearest {
        Some((id, _)) => Pick::Datum(id),
        None => Pick::Point([
            (vb[0] + (at.x - sheet.left()) / sheet.width() * vb[2]) as f64,
            (vb[1] + (at.y - sheet.top()) / sheet.height() * vb[3]) as f64,
        ]),
    };
    app.answer_pick(answer);
}
