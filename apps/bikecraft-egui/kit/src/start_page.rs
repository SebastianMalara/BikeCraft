//! Start page parts (Q84, "as SolidCraft"): the blue left rail with its items,
//! the "New" tiles, recent-file rows and starter cards.
//!
//! Layout metrics and colours follow SolidCraft's `crates/ui-kit/src/start_page.rs`
//! and `file_view.rs` (commit 2d0d3d4b, MIT OR Apache-2.0, Copyright (c) 2026
//! SolidCraft contributors); reduced rewrite for egui 0.38.

use crate::icons;
use crate::theme::{self, size};
use egui::{pos2, vec2, Align2, CornerRadius, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, Ui};

/// One rail entry; a `None` label draws a separator.
pub fn rail_item(ui: &Ui, rect: Rect, icon: &str, label: &str, shortcut: &str, selected: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with(("rail", label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.bar_highlight(38));
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.file_rail_hover);
    }
    icons::paint(ui, Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(17.0, 17.0)), icon, t.file_rail_ink);
    let f = if selected { theme::font_semibold(size::FONT_BUTTON) } else { theme::font_medium(size::FONT_BUTTON) };
    let mut label_right = rect.right() - 8.0;
    if !shortcut.is_empty() {
        let g = ui.painter().layout_no_wrap(shortcut.to_owned(), theme::font(size::FONT_CAPTION), t.file_rail_ink.gamma_multiply(0.7));
        label_right = rect.right() - 10.0 - g.size().x - 8.0;
        p.galley(pos2(rect.right() - 10.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, t.file_rail_ink);
    }
    let shown = crate::widgets::elide(ui, label, f.clone(), label_right - rect.left() - 40.0);
    if shown != label {
        resp.clone().on_hover_text(label);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(size::RADIUS_MD), Stroke::new(2.0, t.file_rail_ink), StrokeKind::Inside);
    }
    p.text(pos2(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, shown, f, t.file_rail_ink);
    resp
}

/// A rail entry for the compact phone rail: icon above a distinct, readable short caption
/// (1–2 wrapped lines, no hover required); the full label names it for accessibility and hover.
pub fn rail_icon(ui: &Ui, rect: Rect, icon: &str, short_label: &str, full_label: &str, selected: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with(("rail", full_label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, full_label));
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.bar_highlight(38));
    } else if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.file_rail_hover);
    }
    if resp.has_focus() {
        p.rect_stroke(rect, CornerRadius::same(size::RADIUS_MD), Stroke::new(2.0, t.file_rail_ink), StrokeKind::Inside);
    }
    icons::paint(ui, Rect::from_center_size(pos2(rect.center().x, rect.top() + 14.0), vec2(16.0, 16.0)), icon, t.file_rail_ink);
    let mut job = egui::text::LayoutJob::simple(
        short_label.to_owned(),
        theme::font_medium(size::FONT_SMALL - 0.5),
        t.file_rail_ink,
        (rect.width() - 4.0).max(20.0),
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    let galley = ui.painter().layout_job(job);
    let text_top = (rect.top() + 25.0).min(rect.bottom() - galley.size().y - 2.0);
    p.galley(pos2(rect.center().x, text_top), galley, t.file_rail_ink);
    resp.on_hover_text(full_label)
}

pub fn rail_separator(ui: &Ui, y: f32, left: f32, right: f32) {
    let t = theme::tokens(ui.ctx());
    ui.painter().hline(left + 10.0..=right - 10.0, y, Stroke::new(1.0, t.file_rail_ink.gamma_multiply(0.22)));
}

/// A "New" tile: big icon, title and a one-line description. `primary` uses the accent well.
pub fn tile(ui: &Ui, rect: Rect, icon: &str, title: &str, subtitle: &str, primary: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with(("tile", title)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let (fill, border, ink) = if primary {
        (t.file_primary, t.file_primary_border, t.file_primary_ink)
    } else {
        (t.file_surface, if resp.hovered() { t.accent } else { t.file_border }, t.text)
    };
    let fill = if resp.hovered() && !primary { t.file_surface.lerp_to_gamma(t.hover, 0.5) } else { fill };
    let p = ui.painter();
    p.add(theme::card_shadow(&t).as_shape(rect, CornerRadius::same(size::RADIUS_LG)));
    p.rect(rect, CornerRadius::same(size::RADIUS_LG), fill, Stroke::new(1.0, border), StrokeKind::Inside);
    let well = Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - 22.0), vec2(44.0, 44.0));
    p.rect_filled(
        well,
        CornerRadius::same(size::RADIUS_LG),
        if primary { t.file_primary_border.gamma_multiply(0.18) } else { t.accent_soft },
    );
    icons::paint(ui, well.shrink(10.0), icon, if primary { t.file_primary_ink } else { t.accent });
    let tx = well.right() + 12.0;
    let width = rect.right() - tx - 10.0;
    let title_g = ui.painter().layout(title.to_owned(), theme::font_semibold(size::FONT_HEADING), ink, width);
    let sub_g = ui.painter().layout(subtitle.to_owned(), theme::font(size::FONT_BODY), t.text_dim, width);
    let h = title_g.size().y + 3.0 + sub_g.size().y;
    let top = rect.center().y - h / 2.0;
    let th = title_g.size().y;
    p.galley(pos2(tx, top), title_g, ink);
    p.with_clip_rect(rect.shrink(2.0)).galley(pos2(tx, top + th + 3.0), sub_g, t.text_dim);
    resp
}

/// A recent-file row: thumbnail placeholder, name and path, date and kind.
pub fn recent_row(ui: &Ui, rect: Rect, name: &str, path: &str, when: &str, kind: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let resp = ui.interact(rect, ui.scope_id().with(("recent", path)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(size::RADIUS_MD), t.hover);
    }
    let thumb = Rect::from_min_size(pos2(rect.left() + 8.0, rect.top() + 6.0), vec2(56.0, rect.height() - 12.0));
    p.rect(thumb, CornerRadius::same(size::RADIUS_SM), t.drawing.bg, Stroke::new(1.0, t.file_border), StrokeKind::Inside);
    icons::paint(ui, thumb.shrink(8.0), "bike", t.drawing.frame);
    let tx = thumb.right() + 12.0;
    let right_w = 220.0_f32.min(rect.width() * 0.35);
    let text_w = (rect.right() - right_w - tx).max(40.0);
    let name_g = ui.painter().layout_no_wrap(name.to_owned(), theme::font_semibold(size::FONT_LABEL), t.text);
    p.with_clip_rect(Rect::from_min_max(pos2(tx, rect.top()), pos2(tx + text_w, rect.bottom()))).galley(
        pos2(tx, rect.center().y - name_g.size().y - 1.0),
        name_g,
        t.text,
    );
    p.with_clip_rect(Rect::from_min_max(pos2(tx, rect.top()), pos2(tx + text_w, rect.bottom()))).text(
        pos2(tx, rect.center().y + 1.0),
        Align2::LEFT_TOP,
        path,
        theme::font(size::FONT_SMALL),
        t.text_dim,
    );
    p.text(pos2(rect.right() - 12.0, rect.center().y - 1.0), Align2::RIGHT_BOTTOM, when, theme::font(size::FONT_CAPTION), t.text_dim);
    p.text(pos2(rect.right() - 12.0, rect.center().y + 1.0), Align2::RIGHT_TOP, kind, theme::font(size::FONT_SMALL), t.file_dim);
    resp
}

/// A section title on the start page ("Nuovo", "Recenti", "Progetti di partenza").
pub fn section_title(ui: &Ui, at: egui::Pos2, text: &str) {
    let t = theme::tokens(ui.ctx());
    let rect = ui.painter().text(at, Align2::LEFT_TOP, text, theme::font_semibold(size::FONT_SUBTITLE), t.text);
    let heading = ui.interact(rect, ui.unique_id().with(("section", text)), Sense::hover());
    heading.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, text));
    ui.ctx().accesskit_node_builder(heading.id, |n| n.set_level(2));
}
