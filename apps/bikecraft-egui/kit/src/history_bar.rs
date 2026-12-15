//! The bottom bar (Q86): history on the left (one chip per undo step, the current
//! step marked), key measurements and a warnings count on the right, opening upward
//! into the full tables.
//!
//! Chip look and the rollback marker follow SolidCraft's
//! `crates/ui-kit/src/history_bar.rs` (commit 2d0d3d4b, MIT OR Apache-2.0,
//! Copyright (c) 2026 SolidCraft contributors); reduced rewrite for egui 0.38.

use crate::icons;
use crate::theme::{self, size};
use egui::{pos2, vec2, Align2, CornerRadius, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui};

/// Collapsed height; the bar opens up to [`MAX_OPEN_SHARE`] of the work area.
pub const HEIGHT: f32 = 32.0;
/// The widest a history chip grows; longer names end in an ellipsis.
const MAX_CHIP: f32 = 240.0;
pub const MAX_OPEN_SHARE: f32 = 0.35;

pub struct Chip {
    pub label: String,
    pub icon: &'static str,
}

pub struct Bar<'a> {
    pub history_label: &'a str,
    pub chips: &'a [Chip],
    /// Index of the step the document is at (chips after it are redo steps).
    pub current: usize,
    pub measures: &'a [(String, String)],
    pub warnings: usize,
    pub warnings_label: &'a str,
    pub open: bool,
    pub open_label: &'a str,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    GoTo(usize),
    ToggleOpen,
    ProjectChecks,
}

pub fn show(ui: &mut Ui, bar: &Bar, rect: Rect) -> Vec<Action> {
    let t = theme::tokens(ui.ctx());
    let mut out = Vec::new();
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, t.toolbar);
    p.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, t.border));
    let cy = rect.top() + HEIGHT / 2.0;

    // Right: open/close toggle, warnings, measurements (laid out right to left).
    let mut right = rect.right() - 6.0;
    let toggle = Rect::from_min_max(pos2(right - 26.0, cy - 12.0), pos2(right, cy + 12.0));
    let resp = ui.interact(toggle, ui.scope_id().with("bar-toggle"), Sense::click()).on_hover_text(bar.open_label);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, bar.open, bar.open_label));
    if resp.hovered() {
        p.rect_filled(toggle, CornerRadius::same(size::RADIUS_MD), t.hover);
    }
    p.text(toggle.center(), Align2::CENTER_CENTER, if bar.open { "▾" } else { "▴" }, theme::font_semibold(13.0), t.icon);
    if resp.clicked() {
        out.push(Action::ToggleOpen);
    }
    right = toggle.left() - 8.0;
    let warn_color = if bar.warnings > 0 { t.warning } else { t.text_dim };
    let warn_text = format!("{} {}", bar.warnings, bar.warnings_label);
    let g = ui.painter().layout_no_wrap(warn_text.clone(), theme::font_medium(size::FONT_CAPTION), warn_color);
    let wr = Rect::from_min_max(pos2(right - g.size().x - 22.0, cy - 11.0), pos2(right, cy + 11.0));
    let summary = ui.interact(wr, ui.scope_id().with("bar-warnings"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    summary.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &warn_text));
    let fill = if summary.hovered() || summary.has_focus() { t.hover } else { theme::NO_FILL };
    p.rect(wr, CornerRadius::same(11), fill, Stroke::new(1.0, warn_color.gamma_multiply(0.6)), StrokeKind::Inside);
    icons::paint(ui, Rect::from_center_size(pos2(wr.left() + 11.0, cy), vec2(12.0, 12.0)), "triangle-alert", warn_color);
    p.galley(pos2(wr.left() + 19.0, cy - g.size().y / 2.0), g, warn_color);
    if summary.clicked() {
        out.push(Action::ProjectChecks);
    }
    right = wr.left() - 12.0;
    let mut measures_left = right;
    for (label, value) in bar.measures.iter().rev() {
        let gv = ui.painter().layout_no_wrap(value.clone(), theme::font_semibold(size::FONT_LABEL), t.text);
        let gl = ui.painter().layout_no_wrap(label.clone(), theme::font(size::FONT_CAPTION), t.text_dim);
        let w = gl.size().x + 5.0 + gv.size().x;
        if right - w < rect.left() + rect.width() * 0.4 {
            break; // the history keeps at least 40 % of the bar
        }
        p.galley(pos2(right - gv.size().x, cy - gv.size().y / 2.0), gv, t.text);
        p.galley(pos2(right - w, cy - gl.size().y / 2.0), gl, t.text_dim);
        right -= w + 14.0;
        measures_left = right;
    }
    p.vline(measures_left + 4.0, cy - 9.0..=cy + 9.0, Stroke::new(1.0, t.border));

    // Left: the history strip.
    let mut x = rect.left() + 8.0;
    icons::paint(ui, Rect::from_center_size(pos2(x + 7.0, cy), vec2(14.0, 14.0)), "history", t.text_dim);
    x += 18.0;
    let gl = ui.painter().layout_no_wrap(bar.history_label.to_owned(), theme::font_semibold(size::FONT_SMALL), t.text_dim);
    p.galley(pos2(x, cy - gl.size().y / 2.0), gl.clone(), t.text_dim);
    x += gl.size().x + 10.0;
    let strip = Rect::from_min_max(pos2(x, rect.top() + 4.0), pos2(measures_left - 4.0, rect.top() + HEIGHT - 4.0));
    // Show the newest chips that fit (the strip scrolls in later phases).
    let widths: Vec<f32> = bar
        .chips
        .iter()
        .map(|c| {
            (ui.painter().layout_no_wrap(c.label.clone(), theme::font_medium(size::FONT_CAPTION), t.text).size().x + 30.0).min(MAX_CHIP)
        })
        .collect();
    let mut first = 0;
    let total = |from: usize| widths[from..].iter().map(|w| w + 4.0).sum::<f32>();
    while first < widths.len() && total(first) > strip.width() {
        first += 1;
    }
    let mut cx = strip.left();
    for (i, (chip, w)) in bar.chips.iter().zip(&widths).enumerate().skip(first) {
        let r = Rect::from_min_size(pos2(cx, strip.top()), vec2(*w, strip.height()));
        let resp = ui.interact(r, ui.scope_id().with(("history-chip", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == bar.current, &chip.label));
        let undone = i > bar.current;
        let current = i == bar.current;
        let fill = if current {
            t.accent_soft
        } else if resp.hovered() {
            t.hover
        } else {
            t.panel
        };
        let ink = if undone { t.text_dim.gamma_multiply(0.8) } else { t.text };
        p.rect(
            r,
            CornerRadius::same(size::RADIUS_MD),
            fill,
            Stroke::new(1.0, if current { t.accent } else { t.border }),
            StrokeKind::Inside,
        );
        icons::paint(
            ui,
            Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(13.0, 13.0)),
            chip.icon,
            if undone { ink } else { t.icon },
        );
        // A long name ends in an ellipsis; its full text is on hover.
        let mut job = egui::text::LayoutJob::simple_singleline(chip.label.clone(), theme::font_medium(size::FONT_CAPTION), ink);
        job.wrap = egui::text::TextWrapping { max_width: *w - 30.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        let galley = ui.painter().layout_job(job);
        p.galley(pos2(r.left() + 23.0, r.center().y - galley.size().y / 2.0), galley, ink);
        let resp = resp.on_hover_text(&chip.label);
        if resp.clicked() {
            out.push(Action::GoTo(i));
        }
        cx += w + 4.0;
    }
    // The rollback marker after the current step.
    if bar.current + 1 < bar.chips.len() && bar.current >= first {
        let mx = strip.left() + widths[first..=bar.current].iter().map(|w| w + 4.0).sum::<f32>() - 2.0;
        p.vline(mx, strip.top() - 2.0..=strip.bottom() + 2.0, Stroke::new(2.0, t.accent));
    }
    out
}
