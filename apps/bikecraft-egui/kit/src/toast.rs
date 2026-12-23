//! Toasts: short feedback (saved, opened, errors) in a column at the bottom right of
//! the free part of the window, newest at the bottom. Each card is [`WIDTH`] wide, led
//! by a dot (green for done, the accent for information, red for an error), with a
//! close × whose ring shrinks over the time the toast has left.
//!
//! Layout and the countdown ring follow SolidCraft's `crates/ui-kit/src/toast.rs`
//! (commit 2d0d3d4b, MIT OR Apache-2.0, Copyright (c) 2026 SolidCraft contributors).
//! Changed: no spinner or centre placement. Painted with egui 0.38.

use crate::theme::{self, size, Tokens};
use egui::{pos2, vec2, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};

pub const WIDTH: f32 = 360.0;
const GAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    Info,
    Done,
    Warning,
    Error,
}

pub struct Item<'a> {
    pub text: &'a str,
    pub action: Option<&'a str>,
    pub lead: Lead,
    /// Share of the toast's time still left, 1 → 0.
    pub left: f32,
}

/// The points of the countdown ring: a full circle at `left` = 1, nothing at 0.
pub fn countdown_arc(centre: Pos2, radius: f32, left: f32) -> Vec<Pos2> {
    let segments = 32;
    let n = (segments as f32 * left.clamp(0.0, 1.0)).ceil() as usize;
    (0..=n)
        .map(|i| {
            let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * left * i as f32 / segments as f32;
            centre + vec2(angle.cos(), angle.sin()) * radius
        })
        .collect()
}

fn lead_colour(t: &Tokens, lead: Lead) -> egui::Color32 {
    match lead {
        Lead::Info => t.accent,
        Lead::Done => t.success,
        Lead::Warning => t.warning,
        Lead::Error => t.error,
    }
}

fn paint_lead(painter: &egui::Painter, t: &Tokens, lead: Lead, at: Pos2) {
    let ink = lead_colour(t, lead);
    if lead == Lead::Warning {
        painter.text(at, egui::Align2::CENTER_CENTER, "⚠", theme::font(size::FONT_SMALL), ink);
    } else {
        painter.circle_filled(at, 3.5, ink);
    }
}

/// Result of painting a budgeted toast column.
#[derive(Debug, Default)]
pub struct ColumnOut {
    /// `(index, action_clicked)` if a toast was dismissed or its action triggered.
    pub closed: Option<(usize, bool)>,
    /// Final painted rectangles of every displayed toast.
    pub rects: Vec<Rect>,
    /// Indices into `items` that were actually painted (others remain queued/paused).
    pub shown: Vec<usize>,
}

/// Width a toast column uses inside `free`, clamped so it never leaves `free`.
pub fn column_width(free: Rect) -> f32 {
    let avail = free.width().max(0.0);
    WIDTH.min(avail).max(160.0_f32.min(avail))
}

/// Measure one toast's height at `width` before painting.
pub fn measure_height(ui: &Ui, width: f32, item: &Item) -> f32 {
    let t = theme::tokens(ui.ctx());
    let font = theme::font_medium(size::FONT_LABEL);
    let action_w = item.action.map_or(0.0, |label| ui.painter().layout_no_wrap(label.to_owned(), font.clone(), t.text).size().x + 16.0);
    let wrap = (width - 62.0 - action_w).max(40.0);
    let galley = ui.painter().layout(item.text.to_owned(), font, t.text, wrap);
    (galley.size().y + 18.0).max(38.0)
}

/// Paint the column in `free` (bottom-right anchored) on the tooltip layer; returns the
/// index of the clicked toast and whether its action was clicked.
pub fn column(ui: &Ui, free: Rect, items: &[Item], close_label: &str, pause: impl FnMut(usize)) -> Option<(usize, bool)> {
    let order: Vec<usize> = (0..items.len()).rev().collect();
    column_ordered(ui, free, items, &order, close_label, pause).closed
}

/// Paint toasts in `order` (first element placed at the bottom of `free`), checking each
/// toast's exact height against `free.height()` BEFORE painting it. Any items that do not
/// fit are omitted from `shown` so the caller can keep them queued and paused.
pub fn column_ordered(ui: &Ui, free: Rect, items: &[Item], order: &[usize], close_label: &str, mut pause: impl FnMut(usize)) -> ColumnOut {
    let mut out = ColumnOut::default();
    if items.is_empty() || free.width() < 120.0 || free.height() < 38.0 {
        return out;
    }
    let t = theme::tokens(ui.ctx());
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::NULL.with("toasts"));
    let painter = ui.ctx().layer_painter(layer);
    let width = column_width(free);
    // Pre-paint height budget: decide the exact fitted set before painting anything.
    let mut bottom = free.bottom();
    let mut planned: Vec<(usize, Rect)> = Vec::new();
    for &i in order {
        let Some(item) = items.get(i) else { continue };
        let h = measure_height(ui, width, item);
        if bottom - h < free.top() {
            continue;
        }
        let r = Rect::from_min_max(pos2(free.right() - width, bottom - h), pos2(free.right(), bottom));
        planned.push((i, r));
        bottom = r.top() - GAP;
    }
    for (i, r) in planned {
        let item = &items[i];
        let font = theme::font_medium(size::FONT_LABEL);
        let action = item.action.map(|label| painter.layout_no_wrap(label.to_owned(), font.clone(), t.text));
        let action_w = action.as_ref().map_or(0.0, |g| g.size().x + 16.0);
        let galley = painter.layout(item.text.to_owned(), font, t.text, (width - 62.0 - action_w).max(40.0));
        out.rects.push(r);
        out.shown.push(i);
        painter.add(theme::card_shadow(&t).as_shape(r, CornerRadius::same(size::RADIUS_LG)));
        let border = if matches!(item.lead, Lead::Warning | Lead::Error) { lead_colour(&t, item.lead) } else { t.border };
        painter.rect(r, CornerRadius::same(size::RADIUS_LG), t.panel, Stroke::new(1.0, border), StrokeKind::Inside);
        let dot = pos2(r.left() + 14.0, r.top() + 9.0 + galley.size().y.min(18.0) / 2.0);
        paint_lead(&painter, &t, item.lead, dot);
        painter.galley(pos2(r.left() + 28.0, r.top() + 9.0), galley, t.text);
        // Keep ids stable as older notifications above this one expire.
        let id = Id::NULL.with(("toast", item.text));
        let body = ui.interact(r, id, Sense::hover());
        body.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, item.text));
        let mut paused = body.contains_pointer();
        if let Some((label, action)) = item.action.zip(action) {
            let rect = Rect::from_min_size(pos2(r.right() - 34.0 - action_w, r.top() + 4.0), vec2(action_w, 30.0));
            let response = ui.interact(rect, id.with("action"), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            ui.ctx().accesskit_node_builder(response.id, |n| n.set_description(item.text));
            paused |= response.has_focus();
            if response.hovered() || response.has_focus() {
                painter.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.hover);
            }
            if response.has_focus() {
                painter.rect_stroke(rect, CornerRadius::same(size::RADIUS_MD), Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
            let at = rect.center() - action.size() / 2.0;
            painter.galley(at, action, t.text);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                out.closed = Some((i, true));
            }
        }
        // × with the countdown ring.
        let c = pos2(r.right() - 18.0, r.top() + 19.0);
        let close = Rect::from_center_size(c, vec2(24.0, 24.0));
        let resp = ui.interact(close, id.with("close"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, close_label));
        if paused || resp.has_focus() {
            pause(i);
        }
        if resp.hovered() {
            painter.circle_filled(c, 10.0, t.hover);
        }
        if resp.has_focus() {
            painter.rect_stroke(close, CornerRadius::same(12), Stroke::new(2.0, t.accent), StrokeKind::Inside);
        }
        painter.add(egui::Shape::line(countdown_arc(c, 9.0, item.left), Stroke::new(1.5, t.text_dim.gamma_multiply(0.6))));
        let s = 3.5;
        painter.line_segment([c + vec2(-s, -s), c + vec2(s, s)], Stroke::new(1.4, t.text_dim));
        painter.line_segment([c + vec2(s, -s), c + vec2(-s, s)], Stroke::new(1.4, t.text_dim));
        if resp.clicked() {
            out.closed = Some((i, false));
        }
    }
    out
}

/// Paint a single compact inline fallback toast inside `bar_rect` (the always-below-panels
/// status bar strip) when no floating canvas zone is unobstructed and no modal blocks input.
pub fn inline_bar(ui: &Ui, bar_rect: Rect, item: &Item, close_label: &str) -> (Option<bool>, Rect) {
    let t = theme::tokens(ui.ctx());
    let r = bar_rect.shrink2(vec2(4.0, 2.0));
    let border = if matches!(item.lead, Lead::Warning | Lead::Error) { lead_colour(&t, item.lead) } else { t.accent };
    let mut result = None;
    egui::Area::new(Id::NULL.with("toast-fallback")).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.set_min_size(r.size());
        ui.set_max_size(r.size());
        let painter = ui.painter();
        painter.rect(r, CornerRadius::same(size::RADIUS_MD), t.panel, Stroke::new(1.5, border), StrokeKind::Inside);
        let cy = r.center().y;
        paint_lead(painter, &t, item.lead, pos2(r.left() + 12.0, cy));
        let id = Id::NULL.with(("toast-inline", item.text));
        let close = Rect::from_center_size(pos2(r.right() - 14.0, cy), vec2(24.0, 24.0));
        let mut text_right = close.left() - 6.0;
        if let Some(label) = item.action {
            let font = theme::font_semibold(size::FONT_CAPTION);
            let g = painter.layout_no_wrap(label.to_owned(), font, t.accent);
            let aw = (g.size().x + 14.0).max(48.0);
            let arect = Rect::from_min_max(pos2(text_right - aw, cy - 12.0), pos2(text_right, cy + 12.0));
            let aresp = ui.interact(arect, id.with("action"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            aresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if aresp.hovered() || aresp.has_focus() {
                painter.rect_filled(arect, CornerRadius::same(size::RADIUS_SM), t.hover);
            }
            if aresp.has_focus() {
                painter.rect_stroke(arect, CornerRadius::same(size::RADIUS_SM), Stroke::new(2.0, t.accent), StrokeKind::Inside);
            }
            painter.galley(arect.center() - g.size() / 2.0, g, t.text);
            if aresp.clicked() {
                result = Some(true);
            }
            text_right = arect.left() - 6.0;
        }
        let cresp = ui.interact(close, id.with("close"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        cresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, close_label));
        if cresp.hovered() {
            painter.circle_filled(close.center(), 10.0, t.hover);
        }
        if cresp.has_focus() {
            painter.rect_stroke(close, CornerRadius::same(12), Stroke::new(2.0, t.accent), StrokeKind::Inside);
        }
        let s = 3.5;
        painter.line_segment([close.center() + vec2(-s, -s), close.center() + vec2(s, s)], Stroke::new(1.4, t.text_dim));
        painter.line_segment([close.center() + vec2(s, -s), close.center() + vec2(-s, s)], Stroke::new(1.4, t.text_dim));
        if cresp.clicked() {
            result = Some(false);
        }
        let text_w = (text_right - (r.left() + 22.0)).max(20.0);
        let shown = crate::widgets::elide(ui, item.text, theme::font_medium(size::FONT_CAPTION), text_w);
        let tg = painter.layout_no_wrap(shown, theme::font_medium(size::FONT_CAPTION), t.text);
        painter.galley(pos2(r.left() + 22.0, cy - tg.size().y / 2.0), tg, t.text);
    });
    (result, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_shrinks_with_time() {
        let c = pos2(0.0, 0.0);
        assert!(countdown_arc(c, 9.0, 1.0).len() > countdown_arc(c, 9.0, 0.5).len());
        assert_eq!(countdown_arc(c, 9.0, 0.0).len(), 1);
        let p = countdown_arc(c, 9.0, 1.0)[0];
        assert!((p.y + 9.0).abs() < 1e-4, "starts at the top");
    }

    #[test]
    fn column_width_never_exceeds_free_rect() {
        for avail in [120.0, 180.0, 300.0, 500.0] {
            let free = Rect::from_min_size(pos2(10.0, 10.0), vec2(avail, 200.0));
            let w = column_width(free);
            assert!(w <= avail + 1e-4 && w <= WIDTH, "avail {avail} -> w {w}");
        }
    }
}
