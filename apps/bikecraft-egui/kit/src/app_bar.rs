//! The document tabs of the application bar: a Start tab, one tab per open project
//! (name, unsaved mark, close ×), a "+" and, when they no longer fit, a » list.
//!
//! The fitting rule ([`tab_layout`]: tabs share the room down to [`MIN_TAB`], then a
//! window of tabs around the selected one stays and the rest go in the » list) and the
//! tab metrics are adapted from SolidCraft's `crates/ui-kit/src/app_bar.rs` (commit
//! 2d0d3d4b, MIT OR Apache-2.0, Copyright (c) 2026 SolidCraft contributors). Changed:
//! no views inside tabs, no renaming, no drag to reorder, no pop-out; drawn for a dark
//! bar in both themes.

use crate::theme::{self, size, Tokens};
use crate::{icons, widgets};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Id, PointerButton, Rect, Sense, Ui};

pub const MIN_TAB: f32 = 90.0;
pub const MAX_TAB: f32 = 220.0;
pub const MORE_BUTTON: f32 = 26.0;
pub const NEW_TAB: f32 = 30.0;
pub const TAB_HEIGHT: f32 = 28.0;
const TAB_GAP: f32 = 2.0;
/// Below this strip width (phones) the Start tab shows only its icon, so a
/// project tab keeps room for its name.
pub const NARROW_STRIP: f32 = 300.0;
/// Below this strip width (phones), Home and "+" use compact >= 24 pt targets.
const COMPACT_STRIP: f32 = 220.0;
const COMPACT_HOME: f32 = 28.0;
const COMPACT_NEW: f32 = 26.0;
const COMPACT_GAP: f32 = 3.0;
const MIN_OVERFLOW_TAB: f32 = 80.0;

pub fn minimum_strip_width(projects: usize, picker_only: bool) -> f32 {
    let project_width = if projects == 0 {
        0.0
    } else if picker_only {
        MORE_BUTTON + TAB_GAP
    } else if projects == 1 {
        MIN_TAB + TAB_GAP
    } else {
        MIN_OVERFLOW_TAB + TAB_GAP + MORE_BUTTON + TAB_GAP
    };
    COMPACT_HOME + COMPACT_GAP + project_width + COMPACT_NEW + 2.0
}

/// Which tabs the strip shows in `room` points: (first, how many, tab width). Tabs share
/// the room up to [`MAX_TAB`] and shrink to [`MIN_TAB`]; past that a window of tabs
/// around `selected` is shown and the others go in the » list.
pub fn tab_layout(n: usize, selected: usize, room: f32) -> (usize, usize, f32) {
    if n == 0 {
        return (0, 0, MIN_TAB);
    }
    let each = (room - TAB_GAP * n as f32) / n as f32;
    if each >= MIN_TAB {
        return (0, n, each.min(MAX_TAB));
    }
    let tabs_room = room - MORE_BUTTON - TAB_GAP;
    let fit = ((tabs_room / (MIN_TAB + TAB_GAP)).floor() as usize).min(n - 1);
    if fit == 0 && (n == 1 || tabs_room < MIN_OVERFLOW_TAB + TAB_GAP) {
        return (0, 0, 0.0);
    }
    let fit = fit.max(1);
    let first = selected.min(n - 1).saturating_sub(fit - 1).min(n - fit);
    let width = if fit == 1 { (tabs_room - TAB_GAP).min(MAX_TAB) } else { MIN_TAB };
    (first, fit, width)
}

pub struct DocTab<'a> {
    pub name: &'a str,
    pub dirty: bool,
    /// Stable id (egui ids survive reordering and closing).
    pub id: u64,
}

pub struct Labels<'a> {
    pub home: &'a str,
    pub new: &'a str,
    pub close: &'a str,
    pub unsaved: &'a str,
    pub more: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Home,
    Select(usize),
    Close(usize),
    New,
}

pub struct Strip<'a> {
    pub tabs: &'a [DocTab<'a>],
    /// The selected project tab; `None` when the Start page is showing.
    pub selected: Option<usize>,
    /// Keep a single picker when the toolbar cannot fit any individual project tab.
    pub picker_only: bool,
    pub labels: Labels<'a>,
}

/// What [`show`] drew, for tests and the ergonomic checks.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub home: Rect,
    pub tabs: Vec<Rect>,
    /// The » button when some tabs are in its list.
    pub more: Option<Rect>,
    pub new: Rect,
    pub active_close: Option<egui::Response>,
}

fn unsaved_label<'a>(tab: &DocTab<'a>, unsaved: &str) -> std::borrow::Cow<'a, str> {
    if tab.dirty {
        format!("{} · {unsaved}", tab.name).into()
    } else {
        tab.name.into()
    }
}

fn tab_fill(t: &Tokens, selected: bool, hovered: bool) -> Option<Color32> {
    if selected {
        Some(t.bar_highlight(if t.dark { 26 } else { 34 }))
    } else if hovered {
        Some(t.bar_highlight(14))
    } else {
        None
    }
}

/// Draw the strip in `rect` (the part of the app bar it may use) and return the clicks.
pub fn show(ui: &mut Ui, strip: &Strip, rect: Rect) -> (Vec<TabAction>, Drawn) {
    let t = theme::tokens(ui.ctx());
    let mut out = Vec::new();
    let mut drawn = Drawn { home: Rect::NOTHING, tabs: Vec::new(), more: None, new: Rect::NOTHING, active_close: None };
    let cy = rect.center().y;
    let font = theme::font_medium(size::FONT_BUTTON);
    let font_sel = theme::font_semibold(size::FONT_BUTTON);

    let trigger = Id::NULL.with("app-tab-more");
    let popup_id = trigger.with("projects");
    let mut focus = crate::focus::Responsive::new(ui, trigger.with("layout-focus"));
    let return_id = trigger.with("return-focus");
    let frame = ui.ctx().cumulative_frame_nr();
    let home_id = Id::NULL.with("app-tab-home");
    // Start tab: icon and label (only the icon on a narrow strip).
    let home_on = strip.selected.is_none();
    let narrow = rect.width() < NARROW_STRIP;
    let compact = rect.width() < COMPACT_STRIP;
    let hg =
        ui.painter().layout_no_wrap(strip.labels.home.to_owned(), if home_on { font_sel.clone() } else { font.clone() }, t.app_bar_text);
    let home_w = if compact {
        COMPACT_HOME
    } else if narrow {
        34.0
    } else {
        hg.size().x + 40.0
    };
    let home = Rect::from_min_size(pos2(rect.left(), cy - TAB_HEIGHT / 2.0), vec2(home_w, TAB_HEIGHT));
    let resp = ui.interact(home, home_id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, home_on, strip.labels.home));
    if let Some(fill) = tab_fill(&t, home_on, resp.hovered()) {
        ui.painter().rect_filled(home, CornerRadius::same(size::RADIUS_MD), fill);
    }
    let ink = if home_on { t.app_bar_text } else { t.app_bar_dim };
    let home_icon_x = if narrow { home.center().x } else { home.left() + 17.0 };
    icons::paint(ui, Rect::from_center_size(pos2(home_icon_x, cy), vec2(15.0, 15.0)), "house", ink);
    let resp = if narrow {
        resp.on_hover_text(strip.labels.home)
    } else {
        ui.painter().galley(pos2(home.left() + 30.0, cy - hg.size().y / 2.0), hg, ink);
        resp
    };
    widgets::focus_outline(ui, &resp, home.expand(1.0), size::RADIUS_MD, t.app_bar_text);
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        out.push(TabAction::Home);
    }
    drawn.home = home;

    // Project tabs.
    let gap = if compact { COMPACT_GAP } else { 4.0 };
    let new_side = COMPACT_NEW;
    let x0 = home.right() + gap;
    let room = (rect.right() - x0 - new_side - 2.0).max(0.0);
    let n = strip.tabs.len();
    let sel = strip.selected.unwrap_or(0);
    // Each tab fits its name while all of them fit; otherwise they share the room.
    let natural: Vec<f32> = strip
        .tabs
        .iter()
        .map(|tb| {
            let label = if tb.dirty { format!("{}  •", tb.name) } else { tb.name.to_owned() };
            (ui.painter().layout_no_wrap(label, font_sel.clone(), t.app_bar_text).size().x + 48.0).clamp(MIN_TAB, MAX_TAB)
        })
        .collect();
    let fit_all = natural.iter().sum::<f32>() + TAB_GAP * n as f32 <= room;
    let (first, shown, w) = if strip.picker_only {
        (0, 0, 0.0)
    } else if fit_all {
        (0, n, MIN_TAB)
    } else {
        tab_layout(n, sel, room)
    };
    // A pointer release or a pending-changes dialog can still clear focus on the selection frame.
    let restore = ui.data(|d| d.get_temp::<u64>(return_id)).is_some_and(|closed| {
        closed != frame && !ui.input(|i| i.pointer.any_released()) && ui.memory(|m| m.is_above_modal_layer(ui.layer_id()))
    });
    let selected_tab = strip.selected.filter(|i| (first..first + shown).contains(i)).map(|i| Id::NULL.with(("app-tab", strip.tabs[i].id)));
    if restore {
        let target = if shown < n { trigger } else { selected_tab.unwrap_or(home_id) };
        ui.data_mut(|d| d.remove_temp::<u64>(return_id));
        ui.memory_mut(|m| m.request_focus(target));
    }
    let mut x = x0;
    for i in first..first + shown {
        let tb = &strip.tabs[i];
        let width = if fit_all { natural[i] } else { w };
        let r = Rect::from_min_size(pos2(x, cy - TAB_HEIGHT / 2.0), vec2(width, TAB_HEIGHT));
        x += width + TAB_GAP;
        drawn.tabs.push(r);
        let selected = strip.selected == Some(i);
        let close = Rect::from_center_size(pos2(r.right() - 14.0, cy), vec2(24.0, 24.0));
        let face = Rect::from_min_max(r.min, pos2(close.left() - 1.0, r.bottom()));
        let resp = ui.interact(face, Id::NULL.with(("app-tab", tb.id)), Sense::click());
        focus.control(&resp);
        let tip = unsaved_label(tb, strip.labels.unsaved);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, &tip));
        if let Some(fill) = tab_fill(&t, selected, resp.hovered()) {
            ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), fill);
        }
        if selected {
            // The accent underline marks the project the work area shows.
            let line = Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 2.0), pos2(r.right() - 8.0, r.bottom()));
            ui.painter().rect_filled(line, CornerRadius::same(1), t.accent);
        }
        widgets::focus_outline(ui, &resp, r.expand(1.0), size::RADIUS_MD, t.app_bar_text);
        let ink = if selected { t.app_bar_text } else { t.app_bar_dim };
        // Name, elided to the room left of the 24x24 × and the unsaved mark.
        let left_pad = if compact { 8.0 } else { 12.0 };
        let mark_w = if tb.dirty { 12.0 } else { 0.0 };
        let text_room = (r.width() - left_pad - 28.0 - mark_w).max(10.0);
        let f = if selected { font_sel.clone() } else { font.clone() };
        let name = crate::widgets::elide(ui, tb.name, f.clone(), text_room);
        let g = ui.painter().layout_no_wrap(name.clone(), f, ink);
        let gw = g.size().x;
        ui.painter().galley(pos2(r.left() + left_pad, cy - g.size().y / 2.0), g, ink);
        if tb.dirty {
            ui.painter().circle_filled(pos2(r.left() + left_pad + gw + 6.0, cy), 3.0, ink);
        }
        let cresp = ui.interact(close, Id::NULL.with(("app-tab-close", tb.id)), Sense::click());
        if selected {
            drawn.active_close = Some(cresp.clone());
        } else {
            focus.control(&cresp);
        }
        cresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", strip.labels.close, tb.name)));
        if selected || resp.hovered() || cresp.hovered() || cresp.has_focus() {
            if cresp.hovered() {
                ui.painter().rect_filled(close, CornerRadius::same(size::RADIUS_SM), t.bar_highlight(30));
            }
            icons::paint(ui, Rect::from_center_size(close.center(), vec2(12.0, 12.0)), "x", ink);
        }
        widgets::focus_outline(ui, &cresp, close, size::RADIUS_SM, t.app_bar_text);
        let cresp = cresp.on_hover_text(strip.labels.close).on_hover_cursor(CursorIcon::PointingHand);
        let resp = if name != tb.name || tb.dirty { resp.on_hover_text(tip) } else { resp };
        if cresp.clicked() || resp.clicked_by(PointerButton::Middle) {
            out.push(TabAction::Close(i));
        } else if resp.clicked() {
            out.push(TabAction::Select(i));
        }
    }
    // » list of every project when some do not fit.
    if shown < n {
        let more_w = MORE_BUTTON;
        let more = Rect::from_center_size(pos2(x + more_w / 2.0, cy), vec2(more_w, TAB_HEIGHT));
        x += more_w + TAB_GAP;
        let resp = ui.interact(more, trigger, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        focus.control(&resp);
        let dirty = strip.selected.and_then(|i| strip.tabs.get(i)).filter(|tab| tab.dirty);
        let hidden_dirty = dirty.or_else(|| strip.tabs.iter().find(|tab| tab.dirty));
        let name = hidden_dirty.map(|tab| format!("{} · {} · {}", strip.labels.more, tab.name, strip.labels.unsaved));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.as_deref().unwrap_or(strip.labels.more)));
        if resp.hovered() {
            ui.painter().rect_filled(more, CornerRadius::same(size::RADIUS_MD), t.bar_highlight(14));
        }
        widgets::focus_outline(ui, &resp, more.expand(1.0), size::RADIUS_MD, t.app_bar_text);
        ui.painter().text(
            more.center() - vec2(if hidden_dirty.is_some() { 2.5 } else { 0.0 }, 0.0),
            Align2::CENTER_CENTER,
            format!("»{}", n - shown),
            theme::font_semibold(size::FONT_SMALL),
            t.app_bar_dim,
        );
        if hidden_dirty.is_some() {
            let mark = more.right_center() - vec2(3.0, 0.0);
            let painter = ui.painter();
            if dirty.is_some() {
                painter.circle_filled(mark, 2.0, t.app_bar_text);
            } else {
                painter.circle_stroke(mark, 2.0, egui::Stroke::new(1.0, t.app_bar_text));
            }
        }
        let resp = resp.on_hover_text(name.as_deref().unwrap_or(strip.labels.more));
        let screen = ui.ctx().content_rect();
        let max_w = (screen.width() - 24.0).clamp(200.0, 320.0);
        let max_h = (screen.height() - more.bottom() - 24.0).clamp(140.0, 360.0);
        let open = widgets::show_menu(egui::Popup::menu(&resp).id(popup_id), &mut |ui| {
            ui.set_min_width(220.0_f32.min(max_w));
            ui.set_max_width(max_w);
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.close();
                ui.memory_mut(|m| m.request_focus(trigger));
            }
            let scroll = egui::ScrollArea::vertical().id_salt("app-tab-more-scroll").max_height(max_h).auto_shrink([false, true]);
            widgets::scroll_menu(ui, trigger, scroll, &mut |ui| {
                let row_w = ui.available_width().max(180.0);
                for (i, tb) in strip.tabs.iter().enumerate() {
                    let active = strip.selected == Some(i);
                    let mut label = tb.name.to_owned();
                    if tb.dirty {
                        label.push_str("  •");
                    }
                    let font = if active { font_sel.clone() } else { font.clone() };
                    let galley = ui.painter().layout(label.clone(), font, t.text, (row_w - 30.0).max(80.0));
                    let row_h = (galley.size().y + 12.0).max(32.0);
                    let (rr, item) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
                    focus.item(&item, Id::NULL.with(("app-tab", tb.id)));
                    let a11y_label = unsaved_label(tb, strip.labels.unsaved);
                    item.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, &a11y_label));
                    if active || item.hovered() || item.has_focus() {
                        ui.painter().rect_filled(rr, CornerRadius::same(size::RADIUS_MD), if active { t.accent_soft } else { t.hover });
                    }
                    if active {
                        icons::paint(ui, Rect::from_center_size(pos2(rr.left() + 12.0, rr.center().y), vec2(14.0, 14.0)), "check", t.text);
                    }
                    ui.painter().galley(pos2(rr.left() + 26.0, rr.center().y - galley.size().y / 2.0), galley, t.text);
                    if item.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        out.push(TabAction::Select(i));
                        ui.close();
                        ui.data_mut(|d| d.insert_temp(return_id, frame));
                        ui.ctx().request_repaint();
                        ui.memory_mut(|m| m.request_focus(trigger));
                    }
                }
            });
        });
        if open && egui::Popup::is_id_open(ui.ctx(), popup_id) {
            if resp.clicked() {
                resp.request_focus();
                focus.control(&resp);
            }
            focus.popup(popup_id);
        }
        ui.ctx().accesskit_node_builder(resp.id, |n| n.set_expanded(open));
        drawn.more = Some(more);
    }
    // + : a new project (opens Start).
    let new = Rect::from_center_size(pos2(x + new_side / 2.0 + 2.0, cy), vec2(new_side, new_side));
    if crate::widgets::icon_button_at(ui, new, "plus", strip.labels.new, t.app_bar_dim, t.bar_highlight(22)).clicked() {
        out.push(TabAction::New);
    }
    drawn.new = new;
    let anchor = selected_tab.unwrap_or(if shown < n { trigger } else { home_id });
    focus.finish(ui, Some(anchor), rect, compact, false);
    (out, drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_returns_to_selected_tab_when_overflow_disappears() {
        let tabs = [DocTab { name: "First", dirty: false, id: 1 }, DocTab { name: "Second", dirty: false, id: 2 }];
        let strip = Strip {
            tabs: &tabs,
            selected: Some(1),
            picker_only: false,
            labels: Labels { home: "Home", new: "New", close: "Close", unsaved: "Unsaved", more: "Open projects" },
        };
        let trigger = Id::NULL.with("app-tab-more");
        let ctx = egui::Context::default();
        let first = Id::NULL.with(("app-tab", tabs[0].id));
        let selected = Id::NULL.with(("app-tab", tabs[1].id));
        for (index, width) in [180.0, 700.0, 700.0, 180.0, 700.0, 180.0].into_iter().enumerate() {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                if index == 0 || index == 2 {
                    ui.memory_mut(|m| m.request_focus(if index == 0 { trigger } else { first }));
                }
                show(ui, &strip, Rect::from_min_size(ui.min_rect().min, vec2(width, 40.0)));
                let expected = match index {
                    0 => trigger,
                    2 => first,
                    _ => selected,
                };
                assert_eq!(ui.memory(|m| m.focused()), Some(expected), "frame {index}, width {width}");
            })
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn tabs_share_then_window_around_the_selected() {
        assert_eq!(tab_layout(3, 0, 1000.0), (0, 3, MAX_TAB));
        let (first, shown, w) = tab_layout(5, 4, 500.0);
        assert_eq!((first, shown), (0, 5));
        assert!((MIN_TAB..MAX_TAB).contains(&w));
        let (first, shown, w) = tab_layout(10, 9, 500.0);
        assert_eq!(w, MIN_TAB);
        assert!(shown < 10 && first + shown == 10, "{first} {shown}");
        let (first, shown, _) = tab_layout(10, 0, 500.0);
        assert_eq!(first, 0);
        assert!(shown >= 1);
        assert_eq!(tab_layout(0, 0, 500.0).1, 0);
        // Never more than the room (once it holds one tab and the » button).
        for n in 1..20 {
            for room in [MIN_TAB + MORE_BUTTON, 300.0, 700.0, 1500.0] {
                let (_, shown, w) = tab_layout(n, n / 2, room);
                let used = shown as f32 * (w + TAB_GAP) + if shown < n { MORE_BUTTON } else { 0.0 };
                assert!(used <= room.max(MIN_TAB) + TAB_GAP + 0.5, "n {n} room {room}: {used}");
            }
        }
        // Phone 390 px multi-tab strip (130 pt room for tabs + overflow): active tab stays >= 80 pt.
        let (first, shown, w) = tab_layout(2, 1, 130.0);
        assert_eq!((first, shown), (1, 1));
        assert!(w >= 80.0 && w + TAB_GAP + MORE_BUTTON <= 130.5, "phone multi-tab width {w}");
    }
}
