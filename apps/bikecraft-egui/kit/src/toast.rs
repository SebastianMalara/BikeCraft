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
        Lead::Error => t.error,
    }
}

/// Paint the column in `free` (bottom-right anchored) on the tooltip layer; returns the
/// index of the clicked toast and whether its action was clicked.
pub fn column(ui: &Ui, free: Rect, items: &[Item], close_label: &str, mut pause: impl FnMut(usize)) -> Option<(usize, bool)> {
    let t = theme::tokens(ui.ctx());
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::NULL.with("toasts"));
    let painter = ui.ctx().layer_painter(layer);
    let width = WIDTH.min(free.width() - 16.0).max(160.0);
    let mut bottom = free.bottom();
    let mut closed = None;
    for (i, item) in items.iter().enumerate().rev() {
        let font = theme::font_medium(size::FONT_LABEL);
        let action = item.action.map(|label| painter.layout_no_wrap(label.to_owned(), font.clone(), t.accent));
        let action_w = action.as_ref().map_or(0.0, |g| g.size().x + 16.0);
        let galley = painter.layout(item.text.to_owned(), font, t.text, width - 62.0 - action_w);
        let h = (galley.size().y + 18.0).max(38.0);
        let r = Rect::from_min_max(pos2(free.right() - width, bottom - h), pos2(free.right(), bottom));
        bottom = r.top() - GAP;
        painter.add(theme::card_shadow(&t).as_shape(r, CornerRadius::same(size::RADIUS_LG)));
        let border = if item.lead == Lead::Error { t.error } else { t.border };
        painter.rect(r, CornerRadius::same(size::RADIUS_LG), t.panel, Stroke::new(1.0, border), StrokeKind::Inside);
        let dot = pos2(r.left() + 14.0, r.top() + 9.0 + galley.size().y.min(18.0) / 2.0);
        painter.circle_filled(dot, 3.5, lead_colour(&t, item.lead));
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
            let at = rect.center() - action.size() / 2.0;
            painter.galley(at, action, t.accent);
            if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                closed = Some((i, true));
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
        painter.add(egui::Shape::line(countdown_arc(c, 9.0, item.left), Stroke::new(1.5, t.text_dim.gamma_multiply(0.6))));
        let s = 3.5;
        painter.line_segment([c + vec2(-s, -s), c + vec2(s, s)], Stroke::new(1.4, t.text_dim));
        painter.line_segment([c + vec2(s, -s), c + vec2(-s, s)], Stroke::new(1.4, t.text_dim));
        if resp.clicked() {
            closed = Some((i, false));
        }
        if bottom < free.top() {
            break;
        }
    }
    closed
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
}
