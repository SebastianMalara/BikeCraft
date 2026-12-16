use bikecraft_ui_kit::panels::{self, ParamsMode};
use bikecraft_ui_kit::widgets;
use egui::{pos2, vec2, CursorIcon, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2};

use crate::app::BikeCraftApp;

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
    let grip = widgets::icon_button_at(ui, button, "move-horizontal", lang.t("move_panel"), t.icon, t.hover);
    if wide {
        focus_on_open(app, ui, &grip);
    } else {
        restore_focus(ui, &grip);
    }
    let header = Rect::from_min_max(rect.min, pos2(button.left(), rect.top() + panels::HEADER_HEIGHT));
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

    if !collapsed {
        let handle = panels::CARD_RESIZE_TARGET;
        // The side and bottom handles borrow room outside the content.
        let left = Rect::from_center_size(rect.left_center(), vec2(handle, rect.height() - 2.0 * handle));
        let right = left.translate(vec2(rect.width(), 0.0));
        let bottom = Rect::from_center_size(rect.center_bottom(), vec2(rect.width() - 2.0 * handle, handle));
        let corner = Rect::from_center_size(rect.max, Vec2::splat(handle));
        for (i, target) in [left, right, bottom, corner].into_iter().enumerate() {
            let response = ui.interact(target, ui.scope_id().with(("card-resize", i)), Sense::DRAG);
            let active = response.hovered() || response.dragged();
            let ink = if active { t.accent } else { t.control_border };
            if active {
                ui.ctx().set_cursor_icon(match i {
                    0 | 1 => CursorIcon::ResizeHorizontal,
                    2 => CursorIcon::ResizeVertical,
                    _ => CursorIcon::ResizeNwSe,
                });
            }
            if i == 3 {
                let corner = rect.max - vec2(2.0, 2.0);
                for len in [4.0, 7.0, 10.0] {
                    ui.painter().line_segment([corner - vec2(len, 0.0), corner - vec2(0.0, len)], Stroke::new(1.5, ink));
                }
            } else {
                let centre = match i {
                    0 => rect.left_center(),
                    1 => rect.right_center(),
                    _ => rect.center_bottom(),
                };
                let size = if i < 2 { vec2(4.0, 28.0) } else { vec2(28.0, 4.0) };
                ui.painter().rect_filled(Rect::from_center_size(centre, size), 2.0, ink);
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
    egui::Popup::menu(&grip).show(|ui| {
        for (label, x) in [
            ("panel_dock_left", inner.left()),
            ("panel_dock_right", inner.right() - rect.width()),
            ("panel_centre", inner.center().x - rect.width() / 2.0),
        ] {
            if ui.button(lang.t(label)).clicked() {
                placed = Rect::from_min_size(pos2(x, dock.top()), rect.size());
                announce = true;
                menu_picked = true;
                ui.close();
            }
        }
        if ui.button(lang.t("panel_reset_position")).clicked() {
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
                if ui.button(lang.t(label)).clicked() {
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

    if placed == rect && !reset {
        return;
    }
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
        if panel.focus.is_none() {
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

/// Keep the rectangle from pointer-down so each update tracks the full drag.
fn drag_delta(ui: &Ui, response: &egui::Response, rect: Rect) -> Option<(Rect, Vec2)> {
    if response.drag_started() {
        ui.data_mut(|d| d.insert_temp(response.id, rect));
    }
    let delta = response.total_drag_delta()?;
    Some((ui.data(|d| d.get_temp(response.id)).unwrap_or(rect), delta))
}
