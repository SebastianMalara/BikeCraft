//! The document tabs of the application bar: a Start tab, one tab per open project
//! (name, unsaved mark, close ×), a "+" and, when they no longer fit, a » list.
//!
//! The fitting rule ([`tab_layout`]: tabs share the room down to [`MIN_TAB`], then a
//! window of tabs around the selected one stays and the rest go in the » list) and the
//! tab metrics are adapted from SolidCraft's `crates/ui-kit/src/app_bar.rs` (commit
//! 2d0d3d4b, MIT OR Apache-2.0, Copyright (c) 2026 SolidCraft contributors). Changed:
//! no views inside tabs, no renaming, no drag to reorder, no pop-out; drawn for a dark
//! bar in both themes.

use crate::icons;
use crate::theme::{self, size, Tokens};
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

/// Which tabs the strip shows in `room` points: (first, how many, tab width). Tabs share
/// the room up to [`MAX_TAB`] and shrink to [`MIN_TAB`]; past that a window of tabs
/// around `selected` is shown and the others go in the » list.
pub fn tab_layout(n: usize, selected: usize, room: f32) -> (usize, usize, f32) {
    if n == 0 {
        return (0, 0, MIN_TAB);
    }
    let avail = room.max(MIN_TAB);
    let each = (avail - TAB_GAP * (n - 1) as f32) / n as f32;
    if each >= MIN_TAB {
        return (0, n, each.min(MAX_TAB));
    }
    // Leave room for the » button.
    let fit = (((avail - MORE_BUTTON) / (MIN_TAB + TAB_GAP)).floor() as usize).clamp(1, n);
    let first = selected.min(n - 1).saturating_sub(fit - 1).min(n - fit);
    let width = if fit == 1 && n > 1 { (avail - MORE_BUTTON - TAB_GAP).clamp(80.0_f32.min(avail), MAX_TAB) } else { MIN_TAB };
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
    let mut drawn = Drawn { home: Rect::NOTHING, tabs: Vec::new(), more: None, new: Rect::NOTHING };
    let cy = rect.center().y;
    let font = theme::font_medium(size::FONT_BUTTON);
    let font_sel = theme::font_semibold(size::FONT_BUTTON);

    // Start tab: icon and label (only the icon on a narrow strip).
    let home_on = strip.selected.is_none();
    let narrow = rect.width() < NARROW_STRIP;
    let compact = rect.width() < COMPACT_STRIP;
    let hg =
        ui.painter().layout_no_wrap(strip.labels.home.to_owned(), if home_on { font_sel.clone() } else { font.clone() }, t.app_bar_text);
    let home_w = if compact {
        28.0
    } else if narrow {
        34.0
    } else {
        hg.size().x + 40.0
    };
    let home = Rect::from_min_size(pos2(rect.left(), cy - TAB_HEIGHT / 2.0), vec2(home_w, TAB_HEIGHT));
    let resp = ui.interact(home, Id::NULL.with("app-tab-home"), Sense::click());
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
    if resp.has_focus() {
        ui.painter().rect_stroke(
            home.expand(1.0),
            CornerRadius::same(size::RADIUS_MD),
            egui::Stroke::new(2.0, t.app_bar_text),
            egui::StrokeKind::Inside,
        );
    }
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        out.push(TabAction::Home);
    }
    drawn.home = home;

    // Project tabs.
    let gap = if compact { 3.0 } else { 4.0 };
    let new_w = if compact { 26.0 } else { NEW_TAB };
    let x0 = home.right() + gap;
    let room = (rect.right() - x0 - new_w - gap).max(0.0);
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
    let fit_all = natural.iter().sum::<f32>() + TAB_GAP * n.saturating_sub(1) as f32 <= room;
    let (first, shown, w) = tab_layout(n, sel, room);
    let mut x = x0;
    for i in first..first + shown {
        let tb = &strip.tabs[i];
        let width = if fit_all { natural[i] } else { w };
        let r = Rect::from_min_size(pos2(x, cy - TAB_HEIGHT / 2.0), vec2(width, TAB_HEIGHT));
        x += width + TAB_GAP;
        drawn.tabs.push(r);
        let selected = strip.selected == Some(i);
        let resp = ui.interact(r, Id::NULL.with(("app-tab", tb.id)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, tb.name));
        if let Some(fill) = tab_fill(&t, selected, resp.hovered()) {
            ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), fill);
        }
        if selected {
            // The accent underline marks the project the work area shows.
            let line = Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 2.0), pos2(r.right() - 8.0, r.bottom()));
            ui.painter().rect_filled(line, CornerRadius::same(1), t.accent);
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(
                r.expand(1.0),
                CornerRadius::same(size::RADIUS_MD),
                egui::Stroke::new(2.0, t.app_bar_text),
                egui::StrokeKind::Inside,
            );
        }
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
        let close = Rect::from_center_size(pos2(r.right() - 14.0, cy), vec2(24.0, 24.0));
        let cresp = ui.interact(close, Id::NULL.with(("app-tab-close", tb.id)), Sense::click());
        cresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {}", strip.labels.close, tb.name)));
        if selected || resp.hovered() || cresp.hovered() || cresp.has_focus() {
            if cresp.hovered() {
                ui.painter().rect_filled(close, CornerRadius::same(size::RADIUS_SM), t.bar_highlight(30));
            }
            icons::paint(ui, Rect::from_center_size(close.center(), vec2(12.0, 12.0)), "x", ink);
        }
        if cresp.has_focus() {
            ui.painter().rect_stroke(
                close,
                CornerRadius::same(size::RADIUS_SM),
                egui::Stroke::new(2.0, t.app_bar_text),
                egui::StrokeKind::Inside,
            );
        }
        let cresp = cresp.on_hover_text(strip.labels.close).on_hover_cursor(CursorIcon::PointingHand);
        let mut tip = tb.name.to_owned();
        if tb.dirty {
            tip = format!("{tip} · {}", strip.labels.unsaved);
        }
        let resp = if name != tb.name || tb.dirty { resp.on_hover_text(tip) } else { resp };
        if cresp.clicked() || resp.clicked_by(PointerButton::Middle) {
            out.push(TabAction::Close(i));
        } else if resp.clicked() {
            out.push(TabAction::Select(i));
        }
    }
    // » list of every project when some do not fit.
    if shown < n {
        let more_w = MORE_BUTTON.max(26.0);
        let more = Rect::from_center_size(pos2(x + more_w / 2.0, cy), vec2(more_w, TAB_HEIGHT));
        x += more_w + TAB_GAP;
        let resp = ui.interact(more, Id::NULL.with("app-tab-more"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, strip.labels.more));
        if resp.hovered() {
            ui.painter().rect_filled(more, CornerRadius::same(size::RADIUS_MD), t.bar_highlight(14));
        }
        if resp.has_focus() {
            ui.painter().rect_stroke(
                more.expand(1.0),
                CornerRadius::same(size::RADIUS_MD),
                egui::Stroke::new(2.0, t.app_bar_text),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            more.center(),
            Align2::CENTER_CENTER,
            format!("»{}", n - shown),
            theme::font_semibold(size::FONT_SMALL),
            t.app_bar_dim,
        );
        let trigger = resp.id;
        let resp = resp.on_hover_text(strip.labels.more);
        let screen = ui.ctx().content_rect();
        let max_w = (screen.width() - 24.0).clamp(200.0, 320.0);
        let max_h = (screen.height() - more.bottom() - 24.0).clamp(140.0, 360.0);
        let popup = egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(220.0_f32.min(max_w));
            ui.set_max_width(max_w);
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.close();
                ui.memory_mut(|m| m.request_focus(trigger));
            }
            egui::ScrollArea::vertical().id_salt("app-tab-more-scroll").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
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
                    let a11y_label = if tb.dirty { format!("{} · {}", tb.name, strip.labels.unsaved) } else { tb.name.to_owned() };
                    item.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, &a11y_label));
                    if active || item.hovered() || item.has_focus() {
                        ui.painter().rect_filled(rr, CornerRadius::same(size::RADIUS_MD), if active { t.accent_soft } else { t.hover });
                    }
                    if active {
                        icons::paint(
                            ui,
                            Rect::from_center_size(pos2(rr.left() + 12.0, rr.center().y), vec2(14.0, 14.0)),
                            "check",
                            t.accent,
                        );
                    }
                    ui.painter().galley(pos2(rr.left() + 26.0, rr.center().y - galley.size().y / 2.0), galley, t.text);
                    if item.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        out.push(TabAction::Select(i));
                        ui.close();
                    }
                }
            });
        });
        ui.ctx().accesskit_node_builder(resp.id, |n| n.set_expanded(popup.is_some()));
        drawn.more = Some(more);
    }
    // + : a new project (opens Start).
    let new_side = if compact { 26.0 } else { NEW_TAB - 4.0 };
    let new = Rect::from_center_size(pos2(x + new_side / 2.0 + 2.0, cy), vec2(new_side, new_side));
    if crate::widgets::icon_button_at(ui, new, "plus", strip.labels.new, t.app_bar_dim, t.bar_highlight(22)).clicked() {
        out.push(TabAction::New);
    }
    drawn.new = new;
    (out, drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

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
