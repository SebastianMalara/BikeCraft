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
    StrokeKind, Ui, Vec2,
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
    let t = theme::tokens(ui.ctx());
    if resp.has_focus() {
        // Dark chrome surfaces (app bar, file rail) need a high-contrast light focus ring.
        let ring = if ink == t.app_bar_text || ink == t.app_bar_dim || ink == t.file_rail_ink { ink } else { t.accent };
        ui.painter().rect_stroke(
            resp.rect.expand(2.0),
            CornerRadius::same(size::RADIUS_MD + 2),
            Stroke::new(2.0, ring),
            StrokeKind::Inside,
        );
    }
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
    text_button(ui, text, kind, enabled, None, size::CONTROL_HEIGHT)
}

/// A [`button`] that takes the whole width and wraps its text when that is wider than the column.
#[inline(never)]
pub fn fitted_button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    let width = ui.max_rect().width();
    let wide = (button_size(ui, text, None).x > width).then_some(width);
    text_button(ui, text, kind, enabled, wide, size::CONTROL_HEIGHT)
}

/// A full-width panel action that grows to fit wrapped text.
pub fn wide_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let width = ui.available_width();
    text_button(ui, text, Kind::Secondary, enabled, Some(width), size::CONTROL_HEIGHT)
}

/// [`wide_button`] at least [`size::BENCH_HEIGHT`] tall, for forms used at the bench.
pub fn bench_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let width = ui.available_width();
    text_button(ui, text, Kind::Secondary, enabled, Some(width), size::BENCH_HEIGHT)
}

pub fn touch_button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    let width = ui.max_rect().width();
    let wrap = (button_size(ui, text, None).x > width).then_some(width);
    text_button(ui, text, kind, enabled, wrap, size::BENCH_HEIGHT)
}

/// The text and size of a button, or of a full-width one when `wide` gives its width.
#[inline(never)]
fn button_layout(ui: &Ui, text: &str, wide: Option<f32>, least: f32) -> (std::sync::Arc<egui::Galley>, Vec2) {
    let wrap = wide.map_or(f32::INFINITY, |w| (w - 24.0).max(1.0));
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), theme::font_medium(size::FONT_BUTTON), Color32::PLACEHOLDER, wrap);
    job.halign = Align::Center;
    let g = ui.painter().layout_job(job);
    let size = wide.map_or(vec2((g.size().x + 24.0).max(64.0), least), |w| vec2(w, (g.size().y + 10.0).max(least)));
    (g, size)
}

/// The size [`button`] takes, or [`wide_button`] in `wide` points.
pub fn button_size(ui: &Ui, text: &str, wide: Option<f32>) -> Vec2 {
    button_layout(ui, text, wide, size::CONTROL_HEIGHT).1
}

/// A dialog's buttons, the main one first: label, kind, enabled.
pub type Actions<'a> = &'a [(&'a str, Kind, bool)];

/// The height of [`dialog_actions`] in `width` points, and whether each button takes its own row.
#[inline(never)]
pub fn actions_height(ui: &Ui, width: f32, actions: Actions) -> (f32, bool) {
    let gap = ui.spacing().item_spacing;
    let row: f32 = actions.iter().map(|a| button_size(ui, a.0, None).x + gap.x).sum();
    if row - gap.x <= width {
        return (size::CONTROL_HEIGHT, false);
    }
    (actions.iter().map(|a| button_size(ui, a.0, Some(width)).y + gap.y).sum::<f32>() - gap.y, true)
}

/// Draw a dialog's buttons from the right, or `stacked` one under the other. Returns the one clicked.
#[inline(never)]
pub fn dialog_actions(ui: &mut Ui, stacked: bool, actions: Actions, reason: Option<&str>) -> Option<usize> {
    let layout = if stacked { Layout::top_down(Align::Min) } else { Layout::right_to_left(Align::Center) };
    let mut clicked = None;
    // A row would otherwise take all the height left in the dialog.
    let height = if stacked { ui.available_height() } else { size::CONTROL_HEIGHT };
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        let wide = stacked.then_some(size.x);
        for (i, &(text, kind, enabled)) in actions.iter().enumerate() {
            let resp = text_button(ui, text, kind, enabled, wide, size::CONTROL_HEIGHT);
            if !enabled {
                if let Some(reason) = reason {
                    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_description(reason));
                }
            }
            if resp.clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

fn text_button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, wide: Option<f32>, least: f32) -> Response {
    let t = theme::tokens(ui.ctx());
    let (g, size) = button_layout(ui, text, wide, least);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let down = resp.is_pointer_button_down_on();
    let hovered = resp.hovered() && enabled;
    let (fill, stroke, ink) = match kind {
        Kind::Primary => {
            let (fill, ink) = t.primary_colors(hovered, down);
            (fill, Stroke::NONE, ink)
        }
        Kind::Secondary => (if hovered { t.hover } else { t.field }, Stroke::new(1.0, t.control_border), t.text),
        Kind::Quiet => (if hovered { t.hover } else { theme::NO_FILL }, Stroke::NONE, t.text),
    };
    let (fill, ink) = if enabled { (fill, ink) } else { (fill.gamma_multiply(0.5), ink.gamma_multiply(0.5)) };
    ui.painter().rect(rect, CornerRadius::same(size::RADIUS_MD), fill, stroke, StrokeKind::Inside);
    ui.painter().galley(pos2(rect.center().x, rect.center().y - g.size().y / 2.0), g, ink);
    focus_ring(ui, &resp, &t);
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Draw the same inset stroke for a focused widget, with the caller's geometry and ink.
#[inline(never)]
pub fn focus_outline(ui: &Ui, resp: &Response, rect: Rect, radius: u8, ink: Color32) {
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, CornerRadius::same(radius), Stroke::new(2.0, ink), StrokeKind::Inside);
    }
}

fn focus_ring(ui: &Ui, resp: &Response, t: &Tokens) {
    focus_outline(ui, resp, resp.rect.expand(2.0), size::RADIUS_MD + 2, t.accent);
}

/// Render a popup whose actions are handled in its contents.
#[inline(never)]
pub fn show_menu(popup: egui::Popup<'_>, contents: &mut dyn FnMut(&mut Ui)) -> bool {
    popup.show(contents).is_some()
}

/// Render scroll contents without instantiating the scroll container for each callback.
/// A control that takes the focus out of view scrolls into view, see [`reveal_focus`].
#[inline(never)]
pub fn scroll_body(ui: &mut Ui, scroll: egui::ScrollArea, contents: &mut dyn FnMut(&mut Ui)) {
    // A low body does without egui's own minimum, or the last row would end under its edge.
    scroll.animated(false).min_scrolled_height(0.0).show(ui, |ui| {
        contents(ui);
        reveal_focus(ui);
    });
}

/// [`scroll_body`] for the rows of the menu that `trigger` opened. The arrows, Home, End and
/// the page keys walk the rows, and the row they reach is whole before it shows as focused.
#[inline(never)]
pub fn scroll_menu(ui: &mut Ui, trigger: Id, scroll: egui::ScrollArea, contents: &mut dyn FnMut(&mut Ui)) {
    scroll_body(ui, scroll, &mut |ui| {
        menu_keys(ui, trigger);
        contents(ui);
    });
}

fn menu_keys(ui: &Ui, trigger: Id) {
    use egui::{Key, Modifiers};
    // The rows as the last pass drew them.
    let rows: Vec<(Id, Rect)> = ui.ctx().viewport(|v| {
        let rows = v.prev_pass.widgets.get_layer(ui.layer_id()).filter(|w| w.enabled && w.sense.is_focusable() && w.id != trigger);
        rows.map(|w| (w.id, w.rect)).collect()
    });
    let Some(focused) = ui.memory(|m| m.focused()) else { return };
    let current = rows.iter().position(|r| r.0 == focused);
    if rows.is_empty() || current.is_none() && focused != trigger {
        return;
    }
    let keys = [Key::ArrowDown, Key::ArrowUp, Key::Home, Key::End, Key::PageDown, Key::PageUp];
    let Some(key) = ui.input_mut(|i| keys.into_iter().find(|&key| i.consume_key(Modifiers::NONE, key))) else { return };
    let last = rows.len() - 1;
    // A point or two to spare: a row that shows whole is part of the page.
    let page = ui.clip_rect().height() + 2.0;
    let next = match (key, current) {
        (Key::End, _) | (Key::ArrowUp, None | Some(0)) => last,
        (Key::ArrowUp, Some(i)) => i - 1,
        (Key::ArrowDown, Some(i)) if i < last => i + 1,
        (Key::PageDown, Some(i)) => rows.iter().rposition(|r| r.1.bottom() <= rows[i].1.top() + page).unwrap_or(0).max((i + 1).min(last)),
        (Key::PageUp, Some(i)) => rows.iter().position(|r| r.1.top() >= rows[i].1.bottom() - page).unwrap_or(0).min(i.saturating_sub(1)),
        _ => 0,
    };
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        m.request_focus(rows[next].0);
    });
}

fn window_change_id() -> Id {
    Id::NULL.with("window-changed")
}

/// Call once at the start of each frame. egui places dialogs, menus and lists with the sizes
/// of the frame before, so after the window changes size or scale a few more frames are drawn.
pub fn follow_window(ctx: &egui::Context) {
    let id = window_change_id();
    // A change of scale changes the size in points too.
    let (window, now) = (ctx.content_rect(), ctx.cumulative_frame_nr());
    if ctx.data(|d| d.get_temp::<Rect>(id)).is_some_and(|old| old != window) {
        ctx.data_mut(|d| d.insert_temp(id, now + 3));
    }
    ctx.data_mut(|d| d.insert_temp(id, window));
    if now < ctx.data(|d| d.get_temp::<u64>(id)).unwrap_or(0) {
        ctx.request_repaint();
    }
}

/// What a panel holds is about to move by itself: for a few frames the control with the focus is
/// scrolled back into view, as after a window change.
pub fn content_moves(ctx: &egui::Context) {
    let until = ctx.cumulative_frame_nr() + 3;
    ctx.data_mut(|d| d.insert_temp(window_change_id(), until));
    ctx.request_repaint();
}

/// Call it last in a scroll area: the control that has just taken the focus, or holds it while the
/// window changes (a phone turns, its keyboard opens), scrolls into view, and egui draws the frame
/// again so that it never shows as focused while hidden.
#[inline(never)]
pub fn reveal_focus(ui: &Ui) {
    // A tap on a control at the edge must not move it from under the finger.
    if ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
        return;
    }
    let resized = ui.ctx().cumulative_frame_nr() < ui.data(|d| d.get_temp::<u64>(window_change_id())).unwrap_or(0);
    if let Some(r) = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).filter(|r| {
        (r.gained_focus() || resized)
            && r.layer_id == ui.layer_id()
            && ui.min_rect().contains(r.rect.center())
            && r.interact_rect.height() + 0.5 < r.rect.height()
    }) {
        reveal(ui, r.rect);
        ui.ctx().request_discard("Reveal the focused control");
    }
}

fn drawing_column_id() -> Id {
    Id::NULL.with("drawing-column")
}

/// Which opening of a panel the column belongs to.
fn drawing_opened_id() -> Id {
    Id::NULL.with("drawing-opened")
}

/// Where the column's content starts, for [`drawing_room`].
fn drawing_top_id() -> Id {
    Id::NULL.with("drawing-top")
}

/// The column the drawing of the panel in front has beside its fields, while it has one.
#[inline(never)]
pub fn drawing_column(ui: &Ui) -> Option<Rect> {
    ui.data(|d| d.get_temp::<Rect>(drawing_column_id())).filter(|r| r.is_positive())
}

/// Say where the drawing of the panel being drawn goes, see [`beside_fields`], and which opening
/// of a panel it is: each one starts with its drawing unscrolled.
pub fn set_drawing_column(ui: &Ui, column: Option<Rect>, opened: u64) {
    ui.data_mut(|d| {
        d.insert_temp(drawing_column_id(), column.unwrap_or(Rect::NOTHING));
        d.insert_temp(drawing_opened_id(), opened);
    });
}

/// Draw a panel's drawing: in its own column when it has one, else in line with the fields.
#[inline(never)]
pub fn beside_fields(ui: &mut Ui, draw: &mut dyn FnMut(&mut Ui)) {
    let Some(column) = drawing_column(ui) else { return draw(ui) };
    let mut left = ui.new_child(egui::UiBuilder::new().id_salt("drawing-column").max_rect(column).layout(Layout::top_down(Align::Min)));
    left.set_clip_rect(column.expand2(vec2(4.0, 0.0)));
    let opened = ui.data(|d| d.get_temp::<u64>(drawing_opened_id())).unwrap_or_default();
    let area = egui::ScrollArea::vertical().id_salt(("drawing-scroll", opened)).auto_shrink([false, false]);
    // One width with and without the bar: the height follows it, and could call the bar back.
    let width = column.width() - left.spacing().scroll.allocated_width();
    scroll_body(&mut left, area, &mut |ui| {
        let top = ui.cursor().top();
        ui.data_mut(|d| d.insert_temp(drawing_top_id(), top));
        ui.set_max_width(width);
        draw(ui);
    });
}

/// The height left in the drawing's column from here down, less a few points to spare.
#[inline(never)]
pub fn drawing_room(ui: &Ui) -> Option<f32> {
    let column = drawing_column(ui)?;
    let top = ui.data(|d| d.get_temp::<f32>(drawing_top_id()))?;
    Some(column.height() - (ui.cursor().top() - top) - 4.0)
}

/// A field beside the drawing that takes the focus gets its `letter` shown. The drawing scrolls
/// only if that letter is out of view, or the drawing itself has been scrolled away.
#[inline(never)]
pub fn show_letter(ui: &Ui, letter: Option<Id>, drawing: Rect) {
    let Some(column) = drawing_column(ui) else { return };
    let (last, now) = (Id::NULL.with("drawing-focus"), ui.memory(|m| m.focused()));
    // In a list open over the panel: the field it was opened from stays the last one.
    if now.and_then(|id| ui.ctx().read_response(id)).is_some_and(|r| r.layer_id != ui.layer_id()) {
        return;
    }
    let same = now == ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<Option<Id>>(last), now));
    // The drawing's own letters and chips stand in its column: egui scrolls to those.
    let field = now.and_then(|id| ui.ctx().read_response(id)).filter(|r| !column.x_range().contains(r.rect.center().x));
    if same || field.is_none() {
        return;
    }
    let view = ui.clip_rect();
    let letter = letter.and_then(|id| ui.ctx().read_response(id)).map(|r| r.rect);
    let least = drawing.height().min(72.0);
    if drawing.intersect(view).height() < least || letter.is_some_and(|l| !view.contains_rect(l)) {
        let bottom = letter.map_or(drawing.top(), |l| l.bottom()).max(drawing.top() + least);
        // A letter too far under the drawing for both takes the top of it out of view, never
        // its last `least` points.
        let top = drawing.top().max((bottom - view.height()).min(drawing.bottom() - least));
        let to = Rect::from_x_y_ranges(drawing.x_range(), top..=bottom.min(top + view.height()));
        ui.scroll_to_rect_animation(to, None, egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// What an open drop-down list remembers, under the id of its popup.
#[derive(Clone, Default)]
struct List {
    /// The frame it opened in: the key that opened it must not pick a row too.
    opened: u64,
    /// The chosen row, or the first one, has taken the focus.
    entered: bool,
    /// A pointer picked a row, and the focus goes back once egui is done with the release.
    leaving: bool,
    /// The last frame it was open or closing in: an older one is of a control that went away.
    seen: u64,
    /// The row to give the focus back to after the list was measured again.
    back: Option<Id>,
    filter: String,
}

/// Show `combo` and, while it is open, the rows that `rows` draws in its list ([`list_row`]).
///
/// The list stays inside the window: names that are too wide wrap, and its scroll bar shows
/// that it goes on. The focus starts on the chosen row; the arrows, Home, End and the page keys
/// walk the rows; Enter and Space pick one, the chosen one too. Picking a row and Escape close
/// only the list and give the focus back to the control. With `filter`, the hint of its box, the
/// typed text narrows the rows down: `rows` gets it in lower case.
#[inline(never)]
pub fn drop_down(
    ui: &mut Ui,
    combo: egui::ComboBox<'_>,
    filter: Option<&str>,
    rows: &mut dyn FnMut(&mut Ui, &str),
) -> egui::InnerResponse<Option<()>> {
    use egui::Key;
    let frame = ui.ctx().cumulative_frame_nr();
    // A list with a filter box stays open on a click inside: on a low window it leaves room for a
    // finger outside, to close it.
    let spare = if filter.is_some() { 104.0 } else { 32.0 };
    let height = (ui.ctx().content_rect().height() - spare).min(300.0);
    // A click in a list with a filter box does not close it: the box takes it. A picked row
    // closes the list itself ([`list_row`]).
    let combo = match filter {
        Some(_) => combo.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        None => combo,
    };
    let out = combo
        .height(f32::INFINITY)
        .popup_style(egui::style::StyleModifier::new(|style| {
            style.spacing.scroll = egui::style::ScrollStyle {
                bar_width: 6.0,
                floating_allocated_width: 8.0,
                foreground_color: true,
                dormant_handle_opacity: 0.72,
                fade: egui::style::ScrollFadeStyle { strength: 1.0, size: 20.0 },
                ..egui::style::ScrollStyle::thin()
            };
        }))
        .show_ui(ui, |ui| {
            let popup = ui.layer_id().id;
            let mut list = ui.data(|d| d.get_temp::<List>(popup)).unwrap_or(List { opened: frame, ..List::default() });
            // The first, invisible pass finds the width: the longest name's, or the window's.
            let measuring = ui.is_sizing_pass();
            if measuring {
                ui.set_max_width(ui.ctx().content_rect().width() - 40.0);
            }
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            let edit = popup.with("filter");
            let mut into_rows = false;
            if let Some(hint) = filter {
                // Typing narrows the list down wherever its focus is; a space picks the row.
                let typed = |e: &egui::Event| matches!(e, egui::Event::Text(t) if !t.trim().is_empty());
                if !ui.memory(|m| m.has_focus(edit)) && ui.input(|i| i.events.iter().any(typed)) {
                    ui.memory_mut(|m| m.request_focus(edit));
                }
                // It takes the width that the names give the list.
                let width = if measuring { 0.0 } else { f32::INFINITY };
                // Tab stays with the box, which hands it to the rows as Enter does; Shift+Tab leaves
                // the list for its control.
                let typing = ui.memory(|m| m.has_focus(edit));
                if typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::Tab)) {
                    ui.close();
                }
                let on = typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
                let field = egui::TextEdit::singleline(&mut list.filter).id(edit).hint_text(hint).desired_width(width).lock_focus(true);
                into_rows = ui.add(field).accessible_name(hint).lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) || on;
                ui.add_space(2.0);
            }
            let area = egui::ScrollArea::vertical().max_height(height - if filter.is_some() { 32.0 } else { 0.0 });
            // No key leaves the list for what is behind it: Tab closes it, and a row has no neighbour aside.
            let typing = ui.memory(|m| m.has_focus(edit));
            if !typing || ui.input(|i| i.modifiers.shift) {
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if !typing && ui.input(|i| i.key_pressed(Key::Tab)) {
                // From the first row, Shift+Tab goes back to the box.
                let first = || {
                    ui.ctx().viewport(|v| {
                        let mut rows = v.prev_pass.widgets.get_layer(ui.layer_id());
                        let row = rows.find(|w| w.enabled && w.id != edit && w.sense.is_focusable() && w.sense.senses_click());
                        row.map(|w| w.id)
                    })
                };
                let focused = ui.memory(|m| m.focused());
                if filter.is_some()
                    && focused.is_some()
                    && focused == first()
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::Tab))
                {
                    ui.memory_mut(|m| m.request_focus(edit));
                } else {
                    ui.close();
                }
            }
            scroll_body(ui, area, &mut |ui| {
                // Home and End move the cursor while the filter is being typed.
                if !(typing && ui.input(|i| i.key_pressed(Key::Home) || i.key_pressed(Key::End))) {
                    menu_keys(ui, edit);
                }
                rows(ui, &list.filter.to_lowercase());
                if measuring {
                    // Leave room for the scroll bar.
                    ui.set_min_width(ui.min_rect().width() + if ui.min_rect().height() > height - 32.0 { 9.0 } else { 1.0 });
                } else if into_rows || !list.entered {
                    let chosen =
                        ui.data_mut(|d| d.remove_temp::<Option<Id>>(Id::NULL.with("list-chosen"))).flatten().filter(|_| !into_rows);
                    let chosen = list.back.take().or(chosen);
                    let row = ui.ctx().viewport(|v| {
                        let mut rows = v.this_pass.widgets.get_layer(ui.layer_id());
                        let first = |w: &&egui::WidgetRect| w.enabled && w.id != edit && w.sense.is_focusable() && w.sense.senses_click();
                        rows.find(|w| chosen.map_or(first(w), |id| w.id == id)).map(|w| (w.id, w.rect))
                    });
                    if let Some((id, rect)) = row {
                        ui.memory_mut(|m| m.request_focus(id));
                        reveal(ui, rect);
                        list.entered = true;
                        ui.ctx().request_discard("Show the chosen option");
                    }
                }
            });
            // The list's bounds are where its rows show: a screen reader clips them by it.
            let shown = ui.min_rect().expand(2.0);
            let [x0, y0, x1, y1] = [shown.left(), shown.top(), shown.right(), shown.bottom()].map(f64::from);
            ui.ctx().accesskit_node_builder(popup, |n| n.set_bounds(egui::accesskit::Rect { x0, y0, x1, y1 }));
            list.seen = frame;
            ui.data_mut(|d| d.insert_temp(popup, list));
        });
    let popup = out.response.id.with("popup");
    let open = egui::Popup::is_id_open(ui.ctx(), popup);
    follow_control(ui, &out.response, popup, open);
    // In the frame the window changes (a phone turns), measure the list again: egui keeps its width.
    let changed = ui.ctx().cumulative_frame_nr() + 3 == ui.data(|d| d.get_temp::<u64>(window_change_id())).unwrap_or(0);
    if let Some(mut state) = egui::AreaState::load(ui.ctx(), popup).filter(|_| open && changed) {
        state.size = None;
        ui.ctx().memory_mut(|m| m.areas_mut().set_state(egui::LayerId::new(egui::Order::Foreground, popup), state));
        // The measuring pass draws the rows disabled, and a disabled row drops the focus.
        let row = focus_and_layer(ui).filter(|f| f.1 == popup);
        if let (Some((row, _)), Some(mut list)) = (row, ui.data(|d| d.get_temp::<List>(popup))) {
            (list.back, list.entered) = (Some(row), false);
            ui.data_mut(|d| d.insert_temp(popup, list));
        }
    }
    // The list has closed: the focus goes back to its control, unless a click elsewhere took it.
    if !open {
        if let Some(mut list) = ui.data(|d| d.get_temp::<List>(popup)) {
            let place = ui.memory(|m| m.area_rect(popup)).unwrap_or(Rect::NOTHING);
            let (busy, inside) = ui.input(|i| {
                let released = i.pointer.any_released();
                (released || i.pointer.any_down(), released && i.pointer.interact_pos().is_some_and(|at| place.contains(at)))
            });
            list.leaving |= inside;
            let current = frame <= list.seen + 2;
            list.seen = frame;
            if current && busy && list.leaving {
                ui.data_mut(|d| d.insert_temp(popup, list));
                ui.ctx().request_repaint();
            } else {
                // Nor if the focus is already on something else outside the list, such as a search field.
                let elsewhere = focus_and_layer(ui).is_some_and(|f| f.1 != popup);
                if current && !busy && !elsewhere {
                    out.response.request_focus();
                }
                ui.data_mut(|d| d.remove_temp::<List>(popup));
            }
        }
    }
    out
}

/// The control with the focus and the id of the layer it is on.
#[inline(never)]
fn focus_and_layer(ui: &Ui) -> Option<(Id, Id)> {
    let id = ui.memory(|m| m.focused())?;
    Some((id, ui.ctx().read_response(id)?.layer_id.id))
}

/// A new layout can give a control another id, and egui then drops its list: put the focus on
/// the control, found again as the same one in the order of drawing. Its id cannot serve, being
/// what changed. This assumes a panel draws the same lists in the same order at every size; a
/// window that does not calls [`leave_focus_to_window`]. One known exception: a phone has no
/// accessory view picker, and if that was open the list in its place takes the focus. Guarded by the app's
/// `a_panel_turned_while_open_goes_idle`.
fn follow_control(ui: &Ui, control: &Response, popup: Id, open: bool) {
    let (key, frame, pass) = (Id::NULL.with("list-owner"), ui.ctx().cumulative_frame_nr(), ui.ctx().cumulative_pass_nr());
    let nth = ui.data_mut(|d| {
        let seen = d.get_temp_mut_or_default::<(u64, usize)>(key.with("drawn"));
        *seen = if seen.0 == pass { (pass, seen.1 + 1) } else { (pass, 0) };
        seen.1
    });
    let owner = ui.data(|d| d.get_temp::<(usize, Id)>(key));
    if open {
        ui.data_mut(|d| d.insert_temp(key, (nth, popup)));
    } else if let Some((_, old)) = owner.filter(|&(n, _)| n == nth && !egui::Popup::is_any_open(ui.ctx())) {
        ui.data_mut(|d| d.remove::<(usize, Id)>(key));
        if old != popup && frame < ui.data(|d| d.get_temp::<u64>(window_change_id())).unwrap_or(0) {
            control.request_focus();
            ui.ctx().request_repaint();
        }
    }
}

/// For a window that hands the focus on itself after a new layout: the list just drawn is not
/// followed. Lists come and go there, so their order of drawing says nothing.
pub fn leave_focus_to_window(ui: &Ui) {
    ui.data_mut(|d| d.remove::<(usize, Id)>(Id::NULL.with("list-owner")));
}

/// Say that a row of a [`drop_down`] is an option, and which one is chosen. Picking it with
/// the pointer, a key or a screen reader closes the list.
pub fn list_row(row: &Response, chosen: bool) {
    row.ctx.accesskit_node_builder(row.id, |n| {
        n.set_role(egui::accesskit::Role::ListBoxOption);
        n.set_selected(chosen);
        n.clear_toggled();
    });
    if chosen {
        row.ctx.data_mut(|d| d.insert_temp(Id::NULL.with("list-chosen"), Some(row.id)));
    }
    let popup = row.layer_id.id;
    let opened = |d: &egui::util::IdTypeMap| d.get_temp::<List>(popup).map(|l| l.opened);
    if row.clicked() && row.ctx.data(opened).is_some_and(|at| at < row.ctx.cumulative_frame_nr()) {
        egui::Popup::close_id(&row.ctx, popup);
    }
}

/// Scroll to `rect` at once.
#[inline(never)]
pub fn reveal(ui: &Ui, rect: Rect) {
    ui.scroll_to_rect_animation(rect, Some(Align::Center), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

/// An uppercase section caption with a hairline (SolidCraft's form sections).
pub fn section(ui: &mut Ui, title: &str) {
    section_icon(ui, None, title);
}

/// [`section`] with an optional decorative icon before its text (the text stays).
pub fn section_icon(ui: &mut Ui, icon: Option<&str>, title: &str) {
    let t = theme::tokens(ui.ctx());
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if let Some(icon) = icon {
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            icons::paint(ui, r, icon, t.text_dim);
        }
        let heading = ui.add(
            egui::Label::new(RichText::new(title.to_uppercase()).font(theme::font_semibold(size::FONT_SMALL - 0.5)).color(t.text_dim))
                .wrap(),
        );
        ui.ctx().accesskit_node_builder(heading.id, |node| {
            node.set_role(egui::Role::Heading);
            node.set_level(3);
            node.set_label(title);
        });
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

/// Rows narrower than this put their label above the control instead of beside it.
// The inspector has 12 pt of padding on either side.
pub const STACK_BELOW: f32 = 300.0 - 24.0;

/// Where a label–control row puts its control, after [`row_label`] drew the label.
pub struct RowFrame {
    /// The control's place, one control height tall: beside the label's first
    /// line, or under the label on a narrow row. A control may grow below it.
    pub control: Rect,
    /// The label (an accessibility node the control can be `labelled_by`).
    pub label: Response,
    outer: Rect,
}

impl RowFrame {
    /// Close the row below its label and its control (whose bottom may be lower
    /// than [`Self::control`] when it grew).
    pub fn finish(self, ui: &mut Ui, control_bottom: f32) {
        let mut r = self.outer;
        r.max.y = r.max.y.max(control_bottom);
        ui.advance_cursor_after_rect(r);
    }
}

/// The label part of a label–control row: the optional letter badge (filled
/// when `focused`), then the label wrapped in its column of `label_width`, never
/// cut. The control keeps at least `control_min` and lines up with the label's
/// first line; below [`STACK_BELOW`] the label goes above the control. The row's
/// height depends on the label only, so it never jumps while typing.
pub fn row_label(ui: &mut Ui, id: Id, letter: Option<&str>, focused: bool, label: &str, label_width: f32, control_min: f32) -> RowFrame {
    let t = theme::tokens(ui.ctx());
    let row_h = size::ROW_HEIGHT;
    let area = ui.available_rect_before_wrap();
    let (left, right, top) = (area.left(), area.left() + ui.available_width(), area.top());
    // A checkbox always fits beside its caption.
    let stacked = right - left < STACK_BELOW && label_width.is_finite();
    let x = left + if letter.is_some() { 24.0 } else { 0.0 };
    let control_left = if stacked { x } else { (x + label_width + 6.0).min(right - control_min) };
    let wrap = if stacked { right - x } else { control_left - 6.0 - x };
    let g = ui.painter().layout(label.to_owned(), theme::font(size::FONT_LABEL), t.text, wrap.max(1.0));
    let first = g.rows.first().map_or(row_h, |r| r.height());
    // Side by side, the label's first line sits on the control's middle.
    let label_top = if stacked { top } else { top + (row_h - first) / 2.0 };
    let label_rect = Rect::from_min_size(pos2(x, label_top), vec2(wrap.max(1.0), g.size().y.max(first)));
    let control_top = if stacked { label_rect.bottom() + 2.0 } else { top };
    if let Some(l) = letter {
        let badge = Rect::from_center_size(pos2(left + 9.0, label_top + first / 2.0), vec2(18.0, 18.0));
        let (fill, ink) = t.badge_colors(focused);
        ui.painter().rect_filled(badge, CornerRadius::same(9), fill);
        ui.painter().text(badge.center(), Align2::CENTER_CENTER, l, theme::font_semibold(size::FONT_SMALL), ink);
    }
    let resp = ui.interact(label_rect, id.with("label"), Sense::hover());
    // A hover-only response has no accessibility node of its own: give it one, so
    // a control's `labelled_by` points at a real node (a dangling reference
    // panics inside accesskit when an accessibility client reads the window).
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    ui.painter().galley(label_rect.min, g, t.text);
    let control = Rect::from_min_max(pos2(control_left, control_top), pos2(right, control_top + row_h));
    let bottom = if stacked { control.bottom() } else { control.bottom().max(label_rect.bottom() + (row_h - first) / 2.0) };
    RowFrame { control, label: resp, outer: Rect::from_min_max(pos2(left, top), pos2(right, bottom)) }
}

/// A label–value row: label left, a field at least 96 pt wide with the unit inside
/// on the right.
pub fn number_row(ui: &mut Ui, id: Id, row: Row, text: &mut String) -> FieldOut {
    let Row { letter, label, unit, label_width, invalid } = row;
    let t = theme::tokens(ui.ctx());
    let focused = ui.memory(|m| m.has_focus(id));
    let frame = row_label(ui, id, letter, focused, label, label_width, 96.0);
    let field = frame.control.shrink2(vec2(0.0, 1.0));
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
    let response = child.add(edit).labelled_by(frame.label.id);
    if invalid {
        ui.ctx().accesskit_node_builder(response.id, |node| node.set_invalid(egui::accesskit::Invalid::True));
    }
    if response.gained_focus() {
        ui.scroll_to_rect(frame.outer, None);
    }
    let bottom = frame.control.bottom();
    frame.finish(ui, bottom);
    let committed = response.lost_focus();
    FieldOut { response, committed, focused }
}

/// `text` shortened with "…" to fit `width` (unchanged when it fits).
pub fn elide(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> String {
    let w = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), theme::TEXTURE_TINT).size().x;
    if w(text) <= width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() && w(&format!("{}…", chars.iter().collect::<String>())) > width {
        chars.pop();
    }
    format!("{}…", chars.iter().collect::<String>().trim_end())
}

/// A read-only label–value row (resulting values): the label wraps in the room
/// the value leaves (at least `label_width` while that leaves the value 40 %),
/// and a long value wraps too.
pub fn value_row(ui: &mut Ui, label: &str, value: &str, label_width: f32) {
    value_row_impl(ui, label, value, label_width, None, false, None);
}

pub fn value_row_below(ui: &mut Ui, label: &str, value: &str, below: Option<&str>, label_width: f32) {
    value_row_impl(ui, label, value, label_width, None, false, below);
}

pub fn lettered_value_row(ui: &mut Ui, id: Id, letter: &str, label: &str, value: &str, label_width: f32) {
    value_row_impl(ui, label, value, label_width, Some((id, letter)), false, None);
}

/// High-contrast readout with a touch-sized target for a linked dimension.
pub fn dimension_value_row(ui: &mut Ui, mark: Option<(Id, &str)>, label: &str, value: &str, label_width: f32) {
    value_row_impl(ui, label, value, label_width, mark, true, None);
}

/// [`dimension_value_row`] with an optional right-aligned second line inside the row.
pub fn dimension_value_row_below(
    ui: &mut Ui,
    mark: Option<(Id, &str)>,
    label: &str,
    value: &str,
    below: Option<&str>,
    label_width: f32,
) {
    value_row_impl(ui, label, value, label_width, mark, true, below);
}

fn value_row_impl(
    ui: &mut Ui,
    label: &str,
    value: &str,
    label_width: f32,
    mark: Option<(Id, &str)>,
    dimension: bool,
    below: Option<&str>,
) {
    let t = theme::tokens(ui.ctx());
    let indent = if mark.is_some() { 24.0 } else { 0.0 };
    let w = ui.available_width() - indent;
    let natural = ui.painter().layout_no_wrap(value.to_owned(), theme::font_medium(size::FONT_LABEL), t.text).size().x;
    let label_room = (w - natural - 10.0).max(label_width.min(w * 0.6)).max(1.0);
    let focused = mark.is_some_and(|(id, _)| ui.memory(|m| m.has_focus(id)));
    let label_ink = if focused || dimension { t.text } else { t.text_dim };
    let label_font = if focused { theme::font_medium(size::FONT_BODY) } else { theme::font(size::FONT_BODY) };
    let lg = ui.painter().layout(label.to_owned(), label_font, label_ink, label_room);
    let mut job =
        egui::text::LayoutJob::simple(value.to_owned(), theme::font_medium(size::FONT_LABEL), t.text, (w - label_room - 10.0).max(1.0));
    job.halign = Align::RIGHT;
    let vg = ui.painter().layout_job(job);
    let below_galley = below.map(|text| {
        let mut bjob =
            egui::text::LayoutJob::simple(text.to_owned(), theme::font(size::FONT_SMALL), Color32::PLACEHOLDER, (w + indent).max(1.0));
        bjob.halign = Align::RIGHT;
        ui.painter().layout_job(bjob)
    });
    let top_h = lg.size().y.max(vg.size().y);
    let below_h = below_galley.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let min_h = if dimension && mark.is_some() {
        32.0
    } else if mark.is_some() {
        24.0
    } else {
        22.0
    };
    let pad = if mark.is_some() { 8.0 } else { 6.0 };
    let (row, response) = ui.allocate_exact_size(vec2(w + indent, (top_h + below_h + pad).max(min_h)), Sense::hover());
    let mut hovered = response.hovered();
    if let Some((id, letter)) = mark {
        let response = ui.interact(row, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        hovered = response.hovered();
        if response.clicked() {
            response.request_focus();
        }
        response.widget_info(|| {
            let mut info = if value.is_empty() { format!("{letter} — {label}") } else { format!("{letter} — {label}: {value}") };
            if let Some(b) = below {
                info.push_str("; ");
                info.push_str(b);
            }
            egui::WidgetInfo::labeled(egui::Role::Button, true, info)
        });
        if focused {
            ui.painter().rect_filled(row, CornerRadius::same(size::RADIUS_SM), t.accent_soft);
        } else if hovered {
            ui.painter().rect_filled(row, CornerRadius::same(size::RADIUS_SM), t.hover);
        }
        let center = pos2(row.left() + 9.0, row.top() + 12.0);
        let (fill, ink) = t.badge_colors(focused);
        ui.painter().circle_filled(center, 9.0, fill);
        if focused {
            ui.painter().circle_stroke(center, 10.5, Stroke::new(1.5, t.accent));
        }
        ui.painter().text(center, Align2::CENTER_CENTER, letter, theme::font_semibold(size::FONT_SMALL), ink);
        focus_ring(ui, &response, &t);
    } else {
        response.widget_info(|| {
            let mut info = if value.is_empty() { label.to_owned() } else { format!("{label}: {value}") };
            if let Some(b) = below {
                info.push_str("; ");
                info.push_str(b);
            }
            egui::WidgetInfo::labeled(egui::Role::Label, true, info)
        });
    }
    let y = row.top() + if mark.is_some() { 4.0 } else { 3.0 };
    ui.painter().galley(pos2(row.left() + indent, y), lg, label_ink);
    ui.painter().galley(pos2(row.right(), y), vg, t.text);
    if let Some(bg) = below_galley {
        let below_ink = if focused || hovered { t.text } else { t.text_dim };
        ui.painter().galley(pos2(row.right(), y + top_h + 2.0), bg, below_ink);
    }
}

/// A segmented choice; returns true when the selection changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, id: Id, value: &mut T, options: &[(T, String)]) -> bool {
    let t = theme::tokens(ui.ctx());
    let widths: Vec<f32> = options.iter().map(|(_, l)| segment_width(ui, l)).collect();
    // Segments that do not fit side by side go on more lines.
    let room = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() } - 4.0;
    let (mut lines, mut line, mut total) = (1.0, 0.0, 0.0f32);
    for w in &widths {
        if line > 0.0 && line + w > room {
            (lines, line) = (lines + 1.0, 0.0);
        }
        line += w;
        total = total.max(line);
    }
    let line_h = size::CONTROL_HEIGHT - 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, line_h * lines) + Vec2::splat(4.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(size::RADIUS_MD), t.panel_header, Stroke::new(1.0, t.control_border), StrokeKind::Inside);
    let mut at = rect.min + Vec2::splat(2.0);
    let mut changed = false;
    for ((v, label), w) in options.iter().zip(widths) {
        if at.x + w > rect.right() {
            at = pos2(rect.left() + 2.0, at.y + line_h);
        }
        let seg = Rect::from_min_size(at, vec2(w, line_h));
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
        focus_ring(ui, &resp, &t);
        if resp.clicked() && !selected {
            *value = *v;
            changed = true;
        }
        at.x += w;
    }
    changed
}

/// The width [`segmented`] takes.
pub fn segmented_width<T>(ui: &Ui, options: &[(T, String)]) -> f32 {
    options.iter().map(|(_, l)| segment_width(ui, l)).sum::<f32>() + 4.0
}

fn segment_width(ui: &Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_owned(), theme::font_medium(size::FONT_LABEL), Color32::PLACEHOLDER).size().x + 22.0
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
