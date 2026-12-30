use bikecraft_ui_kit::panels::{self, ParamsMode};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, CursorIcon, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2};

use crate::app::BikeCraftApp;

/// A narrower closed card leaves the move button out, so that its title has room; its
/// header can still be dragged.
pub(crate) const MOVE_BUTTON_WIDTH: f32 = 200.0;

pub(crate) fn controls(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, title: &str, wide: bool) {
    let Some(layout) = app.probe.layout else { return };
    let Some(dock) = layout.default_params else { return };
    if layout.forced_sheet {
        return;
    }
    let lang = app.lang();
    let t = app.tokens;
    let reserve = if wide { 66.0 } else { 98.0 };
    let button = Rect::from_min_size(pos2(rect.right() - reserve, rect.top() + 6.0), vec2(28.0, 28.0));
    let without = layout.params_mode == ParamsMode::Collapsed && rect.width() < MOVE_BUTTON_WIDTH;
    let grip = if without {
        ui.interact(Rect::NOTHING, ui.scope_id().with("card-no-grip"), Sense::hover())
    } else {
        widgets::icon_button_at(ui, button, "move-horizontal", lang.t("move_panel"), t.icon, t.hover)
    };
    if wide {
        focus_on_open(app, ui, &grip);
    } else {
        restore_focus(ui, &grip);
    }
    let header = Rect::from_min_max(rect.min, pos2(if without { rect.right() - 66.0 } else { button.left() }, rect.top() + panels::HEADER_HEIGHT));
    let drag = ui.interact(header, ui.scope_id().with("card-drag"), Sense::DRAG).on_hover_text(title);
    let collapsed = layout.params_mode == ParamsMode::Collapsed;
    let min_height = if collapsed { panels::HEADER_HEIGHT } else { layout.params_min_height };
    let min_height = min_height.min(rect.height());
    let inner = layout.work.shrink(panels::EDGE_GAP);
    let mut placed = rect;
    let mut reset = false;
    let mut announce = false;
    if let Some(delta) = drag_delta(ui, &drag, rect) {
        placed = delta.0.translate(delta.1);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if drag.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    if grip.has_focus() && !egui::Popup::is_any_open(ui.ctx()) {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(grip.id, egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() })
        });
        ui.input_mut(|input| {
            reset = input.consume_key(Modifiers::NONE, Key::Home);
            for (key, direction) in [
                (Key::ArrowLeft, vec2(-1.0, 0.0)),
                (Key::ArrowRight, vec2(1.0, 0.0)),
                (Key::ArrowUp, vec2(0.0, -1.0)),
                (Key::ArrowDown, vec2(0.0, 1.0)),
            ] {
                if input.consume_key(Modifiers::ALT, key) {
                    if !collapsed {
                        placed.max += direction * 16.0;
                    }
                } else if input.consume_key(Modifiers::SHIFT, key) {
                    placed = placed.translate(direction * 64.0);
                } else if input.consume_key(Modifiers::NONE, key) {
                    placed = placed.translate(direction * 16.0);
                }
            }
        });
        announce = placed != rect || reset;
    }
    let mut menu_picked = false;
    let menu_item = |ui: &mut Ui, text: &str| {
        let resp = ui.button(text);
        if resp.has_focus() {
            ui.painter().rect_stroke(
                resp.rect.expand(1.0),
                egui::CornerRadius::same(bikecraft_ui_kit::theme::size::RADIUS_MD),
                Stroke::new(2.0, t.accent),
                egui::StrokeKind::Inside,
            );
        }
        resp
    };
    egui::Popup::menu(&grip).show(|ui| {
        for (label, x) in [
            ("panel_dock_left", inner.left()),
            ("panel_dock_right", inner.right() - rect.width()),
            ("panel_centre", inner.center().x - rect.width() / 2.0),
        ] {
            if menu_item(ui, lang.t(label)).clicked() {
                placed = Rect::from_min_size(pos2(x, dock.top()), rect.size());
                announce = true;
                menu_picked = true;
                ui.close();
            }
        }
        if menu_item(ui, lang.t("panel_reset_position")).clicked() {
            reset = true;
            announce = true;
            menu_picked = true;
            ui.close();
        }
        if !collapsed {
            ui.separator();
            for (label, delta) in [
                ("panel_wider", vec2(16.0, 0.0)),
                ("panel_narrower", vec2(-16.0, 0.0)),
                ("panel_taller", vec2(0.0, 16.0)),
                ("panel_shorter", vec2(0.0, -16.0)),
            ] {
                if menu_item(ui, lang.t(label)).clicked() {
                    placed.max += delta;
                    announce = true;
                    menu_picked = true;
                    ui.close();
                }
            }
        }
    });

    if menu_picked {
        focus_after_pointer(ui, &grip);
    }
    apply_placement(app, ui, layout, rect, placed, min_height, wide, collapsed, reset, announce);
}

/// Horizontal inner padding `(left, right)` summing to `24 pt` (preserving exact `rect.width() - 24`
/// body width) while keeping full `24 pt` resize targets clear of body controls and footer buttons.
pub(crate) fn side_pads(layout: Option<panels::Layout>, rect: Rect, modal: bool) -> (f32, f32) {
    let Some(layout) = layout.filter(|l| !l.forced_sheet && !modal) else {
        return (12.0, 12.0);
    };
    let handle = panels::CARD_RESIZE_TARGET;
    let half = handle / 2.0;
    let left_short = (half - (rect.left() - layout.work.left())).max(0.0);
    let right_short = (half - (layout.work.right() - rect.right())).max(0.0);
    let left = (half + left_short - right_short).clamp(8.0, 16.0);
    (left, handle - left)
}

/// Interactive resize edges and corner grip; called after the body scroll area and before the footer
/// so the 24×24 viewport-clamped handles stay clear of body buttons, header buttons, and footer buttons.
pub(crate) fn resize_handles(app: &mut BikeCraftApp, ui: &Ui, rect: Rect, wide: bool) {
    let Some(layout) = app.probe.layout else { return };
    if layout.forced_sheet || layout.params_mode == ParamsMode::Collapsed {
        return;
    }
    let t = app.tokens;
    let inner = layout.work.shrink(panels::EDGE_GAP);
    let min_height = layout.params_min_height.min(rect.height());
    let handle = panels::CARD_RESIZE_TARGET;
    let (left_pad, right_pad) = side_pads(Some(layout), rect, false);
    let keep_in = |r: Rect| {
        let dx = (layout.work.left() - r.left()).max(0.0) - (r.right() - layout.work.right()).max(0.0);
        let dy = (layout.work.top() - r.top()).max(0.0) - (r.bottom() - layout.work.bottom()).max(0.0);
        r.translate(vec2(dx, dy))
    };
    let side_top = (rect.top() + panels::HEADER_HEIGHT).min(rect.bottom() - handle);
    let side_bottom = (rect.bottom() - handle).max(side_top);
    let left = keep_in(Rect::from_min_max(pos2(rect.left() + left_pad - handle, side_top), pos2(rect.left() + left_pad, side_bottom)));
    let right = keep_in(Rect::from_min_max(pos2(rect.right() - right_pad, side_top), pos2(rect.right() - right_pad + handle, side_bottom)));
    let bottom = keep_in(Rect::from_center_size(rect.center_bottom(), vec2((rect.width() - 2.0 * handle).max(0.0), handle)));
    let corner = keep_in(Rect::from_min_max(
        pos2(rect.right() - right_pad, rect.bottom() - handle / 2.0),
        pos2(rect.right() - right_pad + handle, rect.bottom() + handle / 2.0),
    ));
    let mut placed = rect;
    for (i, target) in [left, right, bottom, corner].into_iter().enumerate() {
        let response = ui.interact(target, ui.scope_id().with(("card-resize", i)), Sense::DRAG);
        let active = response.hovered() || response.dragged();
        // `text_dim` keeps >= 3:1 rasterized contrast on 1.5 pt diagonal strokes in both themes.
        let ink = if active { t.accent } else { t.text_dim };
        if active {
            ui.ctx().set_cursor_icon(match i {
                0 | 1 => CursorIcon::ResizeHorizontal,
                2 => CursorIcon::ResizeVertical,
                _ => CursorIcon::ResizeNwSe,
            });
        }
        if i == 3 {
            let corner = rect.max - vec2(4.0, 4.0);
            for len in [3.5, 6.5, 9.5] {
                ui.painter().line_segment([corner - vec2(len, 0.0), corner - vec2(0.0, len)], Stroke::new(1.5, ink));
            }
        } else if active {
            let centre = match i {
                0 => pos2(rect.left() + 2.5, rect.center().y),
                1 => pos2(rect.right() - 2.5, rect.center().y),
                _ => pos2(rect.center().x, rect.bottom() - 2.5),
            };
            let size = if i < 2 { vec2(3.0, 28.0) } else { vec2(28.0, 3.0) };
            ui.painter().rect_filled(Rect::from_center_size(centre, size), 1.5, ink);
        }
        if let Some((start, delta)) = drag_delta(ui, &response, rect) {
            placed = start;
            let width = panels::PARAMS.min.min(inner.width());
            let height = min_height.min(inner.height());
            if i == 0 {
                placed.min.x = (start.left() + delta.x).clamp(inner.left(), start.right() - width);
            }
            if i == 1 || i == 3 {
                placed.max.x = (start.right() + delta.x).clamp(start.left() + width, inner.right());
            }
            if i == 2 || i == 3 {
                placed.max.y = (start.bottom() + delta.y).clamp(start.top() + height, inner.bottom());
            }
            break;
        }
    }
    apply_placement(app, ui, layout, rect, placed, min_height, wide, false, false, false);
}

#[allow(clippy::too_many_arguments)]
fn apply_placement(
    app: &mut BikeCraftApp,
    ui: &Ui,
    layout: panels::Layout,
    rect: Rect,
    mut placed: Rect,
    min_height: f32,
    wide: bool,
    collapsed: bool,
    reset: bool,
    announce: bool,
) {
    if placed == rect && !reset {
        return;
    }
    let lang = app.lang();
    let mut prefs = app.prefs();
    placed = panels::card_rect(layout.work, placed.min, placed.size(), min_height);
    if reset {
        prefs.card_mut(wide).position = None;
        if !wide {
            prefs.params_inset = 0.0;
            prefs.params_drop = 0.0;
        }
    } else {
        let card = prefs.card_mut(wide);
        card.position = Some((placed.min - layout.work.min).into());
        if placed.size() != rect.size() && !collapsed {
            card.size = Some(placed.size().into());
        }
    }
    let session_id = super::card_session_id(app);
    ui.data_mut(|d| {
        if let Some((opened, _, opener)) = d.get_temp::<super::CardSession>(session_id) {
            d.insert_temp(session_id, (opened, false, opener));
        }
    });
    app.set_prefs(prefs);
    if announce && (reset || placed != rect) {
        if placed.size() == rect.size() || reset {
            app.announcements.status(lang.t("panel_moved"));
        } else {
            let width = format!("{:.0}", placed.width());
            let height = format!("{:.0}", placed.height());
            app.announcements.status(&lang.f("panel_resized", &[("width", &width), ("height", &height)]));
        }
    }
    ui.ctx().request_repaint();
}

pub(crate) fn focus_on_open(app: &BikeCraftApp, ui: &Ui, target: &egui::Response) {
    let opening = target.id.with("opened");
    if let Some(panel) = app.panel().filter(|p| ui.data(|d| d.get_temp::<u64>(opening)) != Some(p.opened)) {
        ui.data_mut(|d| d.insert_temp(opening, panel.opened));
        // A card that turns into a sheet leaves an open list's row alone.
        let listed = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)).map(|r| r.layer_id.id);
        if panel.focus.is_none() && !listed.is_some_and(|id| egui::Popup::is_id_open(ui.ctx(), id)) {
            focus_after_pointer(ui, target);
        }
    }
    restore_focus(ui, target);
}

fn restore_focus(ui: &Ui, target: &egui::Response) {
    if ui.data_mut(|data| data.remove_temp::<bool>(target.id.with("focus-on-idle"))).unwrap_or_default() {
        focus_after_pointer(ui, target);
    }
}

/// A release outside the target can clear egui focus during a second layout pass.
fn focus_after_pointer(ui: &Ui, target: &egui::Response) {
    if ui.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
        ui.data_mut(|data| data.insert_temp(target.id.with("focus-on-idle"), true));
        ui.ctx().request_repaint();
    } else {
        target.request_focus();
    }
}

/// Try again goes once its load starts. A panel that keeps its card when it
/// arrives opens nothing new, so Close takes the keyboard Try again had.
pub(crate) fn focus_after_retry(app: &BikeCraftApp, ui: &Ui, close: &egui::Response, form: Option<&crate::forms::Form>) {
    let Some(opened) = app.panel().map(|p| p.opened) else { return };
    let id = egui::Id::NULL.with(("retried", opened));
    if form.and_then(|form| form.deferred.as_ref()).is_some_and(|(failed, _)| *failed) {
        ui.data_mut(|d| d.insert_temp(id, true));
    } else if ui.data(|d| d.get_temp::<bool>(id)).is_some() {
        // A tube panel gives the keyboard back to its picker, the others to Close.
        if !form.is_some_and(|form| crate::form_ui::picking_tube(ui, opened, form)) {
            match form.and_then(|form| crate::form_ui::last_tube_picker(ui, opened, form)) {
                Some(picker) => ui.memory_mut(|m| m.request_focus(picker)),
                None => focus_after_pointer(ui, close),
            }
        }
        // A tap still on the screen: ask again once it is gone.
        if !ui.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            ui.data_mut(|d| d.remove_temp::<bool>(id));
        }
        ui.ctx().request_repaint();
    }
}

/// Keep the rectangle from pointer-down so each update tracks the full drag.
fn drag_delta(ui: &Ui, response: &egui::Response, rect: Rect) -> Option<(Rect, Vec2)> {
    if response.drag_started() {
        ui.data_mut(|d| d.insert_temp(response.id, rect));
    }
    let delta = response.total_drag_delta()?;
    Some((ui.data(|d| d.get_temp(response.id)).unwrap_or(rect), delta))
}
