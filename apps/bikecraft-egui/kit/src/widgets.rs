//! Small widgets in SolidCraft's dense form style: cards, icon buttons, footer
//! buttons, label–value rows with the unit inside the field, section captions and
//! a segmented choice.
//!
//! Metrics and look follow SolidCraft's `crates/ui-kit/src/{fields,layout,choice,actions,card}.rs`
//! (commit 2d0d3d4b, MIT OR Apache-2.0, Copyright (c) 2026 SolidCraft contributors);
//! the code is a reduced rewrite for egui 0.38.

use crate::icons;
use crate::theme::{self, size, Tokens};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui,
};

/// A floating card: panel fill, hairline border, soft shadow, 8 pt corners.
pub fn paint_card(ui: &Ui, rect: Rect, t: &Tokens) {
    let p = ui.painter();
    p.add(theme::card_shadow(t).as_shape(rect, CornerRadius::same(size::RADIUS_LG)));
    p.rect(rect, CornerRadius::same(size::RADIUS_LG), t.floating, Stroke::new(1.0, t.border), StrokeKind::Inside);
}

/// A quiet square icon button (no frame until hovered).
pub fn icon_button_at(ui: &Ui, rect: Rect, icon: &str, tooltip: &str, ink: Color32, hover: Color32) -> Response {
    icon_button_id(ui, ui.scope_id().with(("icon-button", icon, tooltip)), rect, icon, tooltip, ink, hover)
}

/// [`icon_button_at`] with its own id, for repeated buttons with the same icon and tooltip
/// (one per row of a list).
pub fn icon_button_id(ui: &Ui, id: egui::Id, rect: Rect, icon: &str, tooltip: &str, ink: Color32, hover: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    let resp = resp.on_hover_text(tooltip).on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, CornerRadius::same(size::RADIUS_MD), hover);
    }
    let s = (rect.height() * 0.56).round();
    icons::paint(ui, Rect::from_center_size(rect.center(), vec2(s, s)), icon, ink);
    resp
}

pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str, side: f32) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    icon_button_at(ui, rect, icon, tooltip, t.icon, t.hover)
}

/// The kinds of footer buttons (SolidCraft's Cancel · Apply · Done).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Quiet,
}

pub fn button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let g = ui.painter().layout_no_wrap(text.to_owned(), theme::font_medium(size::FONT_BUTTON), t.text);
    let w = (g.size().x + 24.0).max(64.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, size::CONTROL_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let down = resp.is_pointer_button_down_on();
    let hovered = resp.hovered() && enabled;
    let (fill, stroke, ink) = match kind {
        Kind::Primary => {
            let f = if down {
                t.accent.gamma_multiply(0.85)
            } else if hovered {
                t.accent.gamma_multiply(0.93)
            } else {
                t.accent
            };
            (f, Stroke::NONE, t.on_accent)
        }
        Kind::Secondary => (if hovered { t.hover } else { t.field }, Stroke::new(1.0, t.control_border), t.text),
        Kind::Quiet => (if hovered { t.hover } else { Color32::TRANSPARENT }, Stroke::NONE, t.text),
    };
    let (fill, ink) = if enabled { (fill, ink) } else { (fill.gamma_multiply(0.5), ink.gamma_multiply(0.5)) };
    ui.painter().rect(rect, CornerRadius::same(size::RADIUS_MD), fill, stroke, StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::font_medium(size::FONT_BUTTON), ink);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// An uppercase section caption with a hairline (SolidCraft's form sections).
pub fn section(ui: &mut Ui, title: &str) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title.to_uppercase()).font(theme::font_semibold(size::FONT_SMALL - 0.5)).color(t.text_dim));
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.left() + 4.0..=r.right(), r.center().y, Stroke::new(1.0, t.border));
    });
    ui.add_space(2.0);
}

/// What a numeric row reports back.
pub struct FieldOut {
    pub response: Response,
    /// Enter, Tab or leaving the field: apply the typed text.
    pub committed: bool,
    pub focused: bool,
}

/// What a [`number_row`] shows.
pub struct Row<'a> {
    /// The schematic letter shown before the label.
    pub letter: Option<&'a str>,
    pub label: &'a str,
    pub unit: &'a str,
    /// Width of the label column (96–120 pt in the parameter panel).
    pub label_width: f32,
    pub invalid: bool,
}

/// A label–value row: label left, a field at least 96 pt wide with the unit inside
/// on the right.
pub fn number_row(ui: &mut Ui, id: Id, row: Row, text: &mut String) -> FieldOut {
    let Row { letter, label, unit, label_width, invalid } = row;
    let t = theme::tokens(ui.ctx());
    let row_h = size::ROW_HEIGHT;
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
    let mut x = row.left();
    if let Some(l) = letter {
        let badge = Rect::from_center_size(pos2(x + 9.0, row.center().y), vec2(18.0, 18.0));
        let focused = ui.memory(|m| m.has_focus(id));
        let (fill, ink) = if focused { (t.accent, t.on_accent) } else { (t.accent_soft, t.accent) };
        ui.painter().rect_filled(badge, CornerRadius::same(9), fill);
        ui.painter().text(badge.center(), Align2::CENTER_CENTER, l, theme::font_semibold(size::FONT_SMALL), ink);
        x += 24.0;
    }
    // The field keeps at least 96 pt; the label gets the rest of its column.
    let field_left = (x + label_width + 6.0).min(row.right() - 96.0);
    let label_rect = Rect::from_min_max(pos2(x, row.top()), pos2(field_left - 6.0, row.bottom()));
    let label_resp = ui.interact(label_rect, id.with("label"), Sense::hover());
    // A hover-only response has no accessibility node of its own: give it one, so
    // the field's `labelled_by` below points at a real node (a dangling reference
    // panics inside accesskit when an accessibility client reads the window).
    label_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    let shown = elide(ui, label, theme::font(size::FONT_LABEL), label_rect.width());
    if shown != label {
        // Never truncated without a tooltip.
        label_resp.clone().on_hover_text(label);
    }
    ui.painter().text(label_rect.left_center(), Align2::LEFT_CENTER, shown, theme::font(size::FONT_LABEL), t.text);

    let field = Rect::from_min_max(pos2(field_left, row.top() + 1.0), pos2(row.right(), row.bottom() - 1.0));
    let focused = ui.memory(|m| m.has_focus(id));
    let border = if invalid {
        Stroke::new(1.5, t.error)
    } else if focused {
        Stroke::new(1.5, t.accent)
    } else {
        Stroke::new(1.0, t.control_border)
    };
    ui.painter().rect(field, CornerRadius::same(size::RADIUS_MD), t.field, border, StrokeKind::Inside);
    let unit_w = ui.painter().layout_no_wrap(unit.to_owned(), theme::font(size::FONT_CAPTION), t.text_dim).size().x;
    ui.painter().text(pos2(field.right() - 8.0, field.center().y), Align2::RIGHT_CENTER, unit, theme::font(size::FONT_CAPTION), t.text_dim);
    let edit_rect = Rect::from_min_max(pos2(field.left() + 6.0, field.top()), pos2(field.right() - 12.0 - unit_w, field.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect).layout(Layout::right_to_left(Align::Center)));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .font(theme::font_medium(size::FONT_LABEL))
        .align(Align2::RIGHT_CENTER)
        .desired_width(edit_rect.width());
    let response = child.add(edit).labelled_by(label_resp.id);
    let committed = response.lost_focus();
    FieldOut { response, committed, focused }
}

/// `text` shortened with "…" to fit `width` (unchanged when it fits).
pub fn elide(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> String {
    let w = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x;
    if w(text) <= width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() && w(&format!("{}…", chars.iter().collect::<String>())) > width {
        chars.pop();
    }
    format!("{}…", chars.iter().collect::<String>().trim_end())
}

/// A read-only label–value row (resulting values).
pub fn value_row(ui: &mut Ui, label: &str, value: &str, label_width: f32) {
    let t = theme::tokens(ui.ctx());
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let lr = Rect::from_min_max(row.min, pos2(row.left() + label_width, row.bottom()));
    ui.painter().with_clip_rect(lr).text(lr.left_center(), Align2::LEFT_CENTER, label, theme::font(size::FONT_BODY), t.text_dim);
    ui.painter().text(row.right_center(), Align2::RIGHT_CENTER, value, theme::font_medium(size::FONT_LABEL), t.text);
}

/// A segmented choice; returns true when the selection changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, id: Id, value: &mut T, options: &[(T, String)]) -> bool {
    let t = theme::tokens(ui.ctx());
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, l)| ui.painter().layout_no_wrap(l.clone(), theme::font_medium(size::FONT_LABEL), t.text).size().x + 22.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, size::CONTROL_HEIGHT), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(size::RADIUS_MD), t.panel_header, Stroke::new(1.0, t.control_border), StrokeKind::Inside);
    let mut x = rect.left() + 2.0;
    let mut changed = false;
    for ((v, label), w) in options.iter().zip(widths) {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(w, rect.height() - 4.0));
        let resp = ui.interact(seg, id.with(label), Sense::click());
        let selected = *v == *value;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
        if selected {
            ui.painter().rect(seg, CornerRadius::same(size::RADIUS_SM), t.field, Stroke::new(1.0, t.border), StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(seg, CornerRadius::same(size::RADIUS_SM), t.hover);
        }
        let f = if selected { theme::font_semibold(size::FONT_LABEL) } else { theme::font_medium(size::FONT_LABEL) };
        ui.painter().text(seg.center(), Align2::CENTER_CENTER, label, f, if selected { t.text } else { t.text_dim });
        if resp.clicked() && !selected {
            *value = *v;
            changed = true;
        }
        x += w;
    }
    changed
}

/// A settings row: label on the left, control on the right (SolidCraft's prefs rows).
/// A heading with a paragraph under it, full width (help text in Settings).
pub fn note_row(ui: &mut Ui, label: &str, body: &str) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(6.0);
    ui.label(RichText::new(label).font(theme::font_medium(size::FONT_LABEL)));
    ui.label(RichText::new(body).size(size::FONT_BODY).color(t.text_dim));
    ui.add_space(4.0);
}

pub fn setting_row(ui: &mut Ui, label: &str, hint: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let t = theme::tokens(ui.ctx());
    let text_w = ui.available_width() * 0.55;
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.vertical(|ui| {
            // The label and its hint wrap in the left part, so a long hint never runs under the control.
            ui.set_max_width(text_w);
            ui.add_space(2.0);
            ui.label(RichText::new(label).font(theme::font_medium(size::FONT_LABEL)));
            if let Some(h) = hint {
                ui.label(RichText::new(h).size(size::FONT_SMALL).color(t.text_dim));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
}
