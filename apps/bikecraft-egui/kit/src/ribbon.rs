//! The two-level top bar (Q83): the workspace tile (level 1: Progetto · Disegno · 3D)
//! and, beside it, the tab row and the command groups of the active workspace
//! (level 2). The app describes everything as plain data; [`show`] draws it and
//! returns what was clicked.
//!
//! The overflow rule ([`fit`]) and the button/tab metrics are adapted from
//! SolidCraft's `crates/ui-kit/src/ribbon.rs` (commit 2d0d3d4b, MIT OR Apache-2.0,
//! Copyright (c) 2026 SolidCraft contributors). Changed: no galleries, no drag and
//! drop, no widget registry; label wrapping reduced to two lines.

use crate::icons;
use crate::theme::{self, size, TabAccent, Tokens};
use egui::{pos2, vec2, Align2, CornerRadius, CursorIcon, Rect, Sense, Stroke, Ui};

pub const COLLAPSED_WIDTH: f32 = 72.0;
pub const PANEL_GAP: f32 = 1.0;
pub const BUTTON_GAP: f32 = 3.0;
pub const BUTTON_MIN_WIDTH: f32 = 54.0;
pub const BUTTON_MAX_WIDTH: f32 = 76.0;
pub const BUTTON_HEIGHT: f32 = 56.0;
pub const MORE_ROOM: f32 = 40.0;
pub const TILE_WIDTH: f32 = 132.0;
/// The workspace tile as icons only, below [`COMPACT_RIBBON`].
pub const COMPACT_TILE_WIDTH: f32 = 48.0;
/// Below this ribbon width (phones, narrow windows) the workspace tile keeps its
/// icons only (names on hover).
pub const COMPACT_RIBBON: f32 = 700.0;

/// How a group is drawn on a row that may be too narrow for every button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Its first `shown` buttons; the caption's drop-down lists every command.
    Buttons,
    /// One button that opens the group's drop-down.
    Collapsed,
    /// In the » menu at the end of the row.
    More,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub shown: usize,
    pub widths: Vec<f32>,
}

impl Plan {
    fn full(widths: &[f32]) -> Self {
        Self { fit: Fit::Buttons, shown: widths.len(), widths: widths.to_vec() }
    }
    fn more() -> Self {
        Self { fit: Fit::More, shown: 0, widths: Vec::new() }
    }
    pub fn width(&self) -> f32 {
        match self.fit {
            Fit::Buttons => panel_width(self.widths.get(..self.shown).unwrap_or_default()),
            Fit::Collapsed => COLLAPSED_WIDTH,
            Fit::More => 0.0,
        }
    }
}

pub fn panel_width(buttons: &[f32]) -> f32 {
    (buttons.iter().sum::<f32>() + buttons.len().saturating_sub(1) as f32 * BUTTON_GAP + 8.0).max(COLLAPSED_WIDTH)
}

fn used(plans: &[Plan]) -> f32 {
    plans.iter().filter(|p| p.fit != Fit::More).map(|p| p.width() + PANEL_GAP).sum()
}

/// Fit groups (each a list of preferred button widths) into `room`, giving up as
/// little as it takes: buttons narrow to their minimum, then groups hand their last
/// buttons to their drop-down (the group showing most first, rightmost of equals)
/// and collapse, then the last groups go into the » menu. Depends only on `room`,
/// so it never flickers; nothing is dropped.
pub fn fit(groups: &[Vec<f32>], room: f32) -> Vec<Plan> {
    let room = if room.is_finite() { room } else { 0.0 };
    if let Some(plans) = shrink(groups, room) {
        return plans;
    }
    for kept in (0..groups.len()).rev() {
        if let Some(mut plans) = shrink(groups.get(..kept).unwrap_or_default(), room - MORE_ROOM) {
            plans.extend(groups.iter().skip(kept).map(|_| Plan::more()));
            return plans;
        }
    }
    groups.iter().map(|_| Plan::more()).collect()
}

fn shrink(groups: &[Vec<f32>], room: f32) -> Option<Vec<Plan>> {
    let mut plans: Vec<Plan> = groups.iter().map(|g| Plan::full(g)).collect();
    if used(&plans) <= room {
        return Some(plans);
    }
    for reduction in 1..=((BUTTON_MAX_WIDTH - BUTTON_MIN_WIDTH) as usize) {
        for (plan, group) in plans.iter_mut().zip(groups) {
            for (w, pref) in plan.widths.iter_mut().zip(group) {
                *w = (pref - reduction as f32).max(BUTTON_MIN_WIDTH);
            }
        }
        if used(&plans) <= room {
            return Some(plans);
        }
    }
    while used(&plans) > room {
        let (i, _) = plans
            .iter()
            .enumerate()
            .filter(|(_, p)| p.fit == Fit::Buttons && (p.shown > 1 || p.width() > COLLAPSED_WIDTH))
            .max_by(|(i, a), (j, b)| a.shown.cmp(&b.shown).then(i.cmp(j)))?;
        if let Some(p) = plans.get_mut(i) {
            p.shown = p.shown.saturating_sub(1).max(1);
            if p.shown == 1 {
                p.fit = Fit::Collapsed;
            }
        }
    }
    Some(plans)
}

// ----- data -------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub accent: TabAccent,
    pub shortcut: String,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: &'static str,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub enabled: bool,
    pub tooltip: String,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub label: String,
    pub buttons: Vec<Button>,
}

pub struct Ribbon<'a> {
    pub workspaces: &'a [Workspace],
    pub active_workspace: usize,
    pub tabs: &'a [Tab],
    pub active_tab: usize,
    pub groups: &'a [Group],
    /// Text of the "more" (») button tooltip.
    pub more_label: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Workspace(usize),
    Tab(usize),
    Command(&'static str),
}

// ----- drawing ----------------------------------------------------------------

fn label_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), theme::font(size::FONT_SMALL), theme::TEXTURE_TINT).size().x
}

/// A button's preferred width: its longest label line plus padding (labels wrap at
/// a space into at most two lines).
pub fn button_width(ui: &Ui, label: &str) -> f32 {
    let lines = two_lines(ui, label, BUTTON_MAX_WIDTH - 10.0);
    let widest = lines.iter().map(|l| label_width(ui, l)).fold(0.0, f32::max);
    (widest + 14.0).clamp(BUTTON_MIN_WIDTH, BUTTON_MAX_WIDTH)
}

fn two_lines(ui: &Ui, label: &str, width: f32) -> Vec<String> {
    if label_width(ui, label) <= width || !label.contains(' ') {
        return vec![label.to_owned()];
    }
    // The split that makes the wider line narrowest.
    let words: Vec<&str> = label.split(' ').collect();
    (1..words.len())
        .map(|k| (words[..k].join(" "), words[k..].join(" ")))
        .min_by(|a, b| {
            let wa = label_width(ui, &a.0).max(label_width(ui, &a.1));
            let wb = label_width(ui, &b.0).max(label_width(ui, &b.1));
            wa.total_cmp(&wb)
        })
        .map(|(a, b)| vec![a, b])
        .unwrap_or_else(|| vec![label.to_owned()])
}

fn truncate(ui: &Ui, text: &str, width: f32) -> String {
    if label_width(ui, text) <= width {
        return text.to_owned();
    }
    let mut s: String = text.to_owned();
    while !s.is_empty() && label_width(ui, &format!("{s}…")) > width {
        s.pop();
    }
    format!("{s}…")
}

fn dropdown_label(ui: &Ui, text: &str, width: f32) -> String {
    let room = width - label_width(ui, " ▾");
    if text.is_empty() || label_width(ui, text) > room && label_width(ui, "…") > room {
        return "▾".into();
    }
    format!("{} ▾", truncate(ui, text, room).trim_end())
}

/// Total height of the ribbon (tab row + group row).
pub fn height() -> f32 {
    size::TAB_ROW_HEIGHT + size::GROUP_ROW_HEIGHT
}

/// Draw the ribbon into `rect` (full width, [`height`] tall).
pub fn show(ui: &mut Ui, r: &Ribbon, rect: Rect) -> Vec<Action> {
    let t = theme::tokens(ui.ctx());
    let mut actions = Vec::new();
    let mut focus = crate::focus::Responsive::new(ui, ui.scope_id().with("ribbon-focus"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, t.toolbar);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.border));

    // Level 1: the workspace tile, one row per workspace, spanning both rows.
    let compact = rect.width() < COMPACT_RIBBON;
    let tile = Rect::from_min_size(rect.min, vec2(if compact { COMPACT_TILE_WIDTH } else { TILE_WIDTH }, rect.height()));
    workspace_tile(ui, &t, r, tile, &mut actions);

    // Level 2a: the tab row.
    let accent = r.workspaces.get(r.active_workspace).map(|w| w.accent).unwrap_or(t.ws_project);
    let tabs_row = Rect::from_min_max(pos2(tile.right() + 8.0, rect.top()), pos2(rect.right() - 8.0, rect.top() + size::TAB_ROW_HEIGHT));
    let tab_w = |tab: &Tab| ui.painter().layout_no_wrap(tab.label.clone(), theme::font_semibold(size::FONT_BUTTON), t.text).size().x + 24.0;
    let all_w = r.tabs.iter().map(|tab| tab_w(tab) + 2.0).sum::<f32>();
    let compact_tabs = all_w > tabs_row.width();
    if compact_tabs && !r.tabs.is_empty() {
        // Not every tab fits: the active one opens a menu of all of them.
        tab_menu(ui, &t, r, tabs_row, accent, &mut actions, &mut focus);
    }
    let mut x = tabs_row.left();
    for (i, tab) in r.tabs.iter().enumerate().filter(|_| !compact_tabs) {
        let w = tab_w(tab);
        let tr = Rect::from_min_size(pos2(x, tabs_row.top() + 4.0), vec2(w, tabs_row.height() - 6.0));
        let resp = ui.interact(tr, ui.scope_id().with(("ribbon-tab", tab.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        focus.control(&resp);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == r.active_tab, &tab.label));
        let active = i == r.active_tab;
        let (fill, ink) = if active {
            (accent.soft, accent.ink)
        } else if resp.hovered() {
            (t.hover, t.text)
        } else {
            (theme::NO_FILL, t.text)
        };
        ui.painter().rect_filled(tr, CornerRadius::same(size::RADIUS_MD), fill);
        crate::widgets::focus_outline(ui, &resp, resp.rect, size::RADIUS_MD, t.accent);
        let f = if active { theme::font_semibold(size::FONT_BUTTON) } else { theme::font_medium(size::FONT_BUTTON) };
        ui.painter().text(tr.center(), Align2::CENTER_CENTER, &tab.label, f, ink);
        if resp.clicked() {
            actions.push(Action::Tab(i));
        }
        x += w + 2.0;
    }
    ui.painter().hline(tabs_row.left()..=rect.right(), tabs_row.bottom() - 0.5, Stroke::new(1.0, t.toolbar.lerp_to_gamma(t.border, 0.6)));

    // Level 2b: the command groups.
    let groups_row = Rect::from_min_max(pos2(tile.right() + 6.0, tabs_row.bottom() + 2.0), pos2(rect.right() - 6.0, rect.bottom() - 2.0));
    let widths: Vec<Vec<f32>> = r.groups.iter().map(|g| g.buttons.iter().map(|b| button_width(ui, &b.label)).collect()).collect();
    let plans = fit(&widths, groups_row.width());
    let all_collapsed = plans.iter().all(|p| matches!(p.fit, Fit::Collapsed | Fit::More));
    let mut x = groups_row.left();
    let mut overflow: Vec<usize> = Vec::new();
    for (gi, (group, plan)) in r.groups.iter().zip(&plans).enumerate() {
        match plan.fit {
            Fit::More => {
                overflow.push(gi);
                continue;
            }
            Fit::Buttons => {
                let mut bx = x + 4.0;
                for (b, w) in group.buttons.iter().zip(&plan.widths).take(plan.shown) {
                    let br = Rect::from_min_size(pos2(bx, groups_row.top() + 2.0), vec2(*w, BUTTON_HEIGHT));
                    let resp = command_button(ui, &t, b, br, false);
                    if resp.clicked() && b.enabled {
                        resp.request_focus();
                        actions.push(Action::Command(b.id));
                    }
                    focus.control(&resp);
                    bx += w + BUTTON_GAP;
                }
            }
            Fit::Collapsed => {
                let top = if all_collapsed { groups_row.center().y - BUTTON_HEIGHT / 2.0 } else { groups_row.top() + 2.0 };
                let br = Rect::from_min_size(pos2(x + 4.0, top), vec2(COLLAPSED_WIDTH - 8.0, BUTTON_HEIGHT));
                let first = group.buttons.first();
                let fake = Button {
                    id: first.map_or("", |b| b.id),
                    label: group.label.clone(),
                    icon: first.map_or("layers", |b| b.icon),
                    enabled: true,
                    tooltip: group.label.clone(),
                };
                let resp = command_button(ui, &t, &fake, br, true);
                group_menu(ui.scope_id(), &resp, std::slice::from_ref(group), &mut actions, &mut focus);
            }
        }
        let gw = plan.width();
        // Collapsed groups already show "<group> ▾" on their button; avoid a duplicate caption.
        if plan.fit == Fit::Buttons {
            let cap = Rect::from_min_max(pos2(x, groups_row.bottom() - 18.0), pos2(x + gw, groups_row.bottom() - 2.0));
            let hidden = plan.shown < group.buttons.len();
            let caption = if hidden { dropdown_label(ui, &group.label, gw - 6.0) } else { truncate(ui, &group.label, gw - 6.0) };
            ui.painter().text(cap.center(), Align2::CENTER_CENTER, caption, theme::font(size::FONT_SMALL), t.text);
            if hidden {
                let resp = ui.interact(cap, ui.scope_id().with(("group-caption", gi)), Sense::click());
                group_menu(ui.scope_id(), &resp, std::slice::from_ref(group), &mut actions, &mut focus);
            }
        }
        x += gw;
        ui.painter().vline(x, groups_row.top() + 6.0..=groups_row.bottom() - 6.0, Stroke::new(1.0, t.border));
        x += PANEL_GAP;
    }
    if !overflow.is_empty() {
        let mr = Rect::from_min_size(pos2(x + 4.0, groups_row.top() + 14.0), vec2(30.0, 30.0));
        let resp = ui.interact(mr, ui.scope_id().with("ribbon-more"), Sense::click()).on_hover_text(r.more_label);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, r.more_label));
        if resp.hovered() {
            ui.painter().rect_filled(mr, CornerRadius::same(size::RADIUS_MD), t.hover);
        }
        ui.painter().text(mr.center(), Align2::CENTER_CENTER, "»", theme::font_semibold(16.0), t.icon);
        let groups: Vec<Group> = overflow.iter().filter_map(|i| r.groups.get(*i).cloned()).collect();
        group_menu(ui.scope_id(), &resp, &groups, &mut actions, &mut focus);
    }
    let anchor = r.tabs.get(r.active_tab).map(|tab| {
        if compact_tabs {
            ui.scope_id().with("ribbon-tab-menu")
        } else {
            ui.scope_id().with(("ribbon-tab", tab.id))
        }
    });
    focus.finish(ui, anchor, rect, compact_tabs, false);
    actions
}

/// The tab row when its tabs do not fit: the active tab with a ▾ that lists every tab.
fn tab_menu(
    ui: &Ui,
    t: &Tokens,
    r: &Ribbon,
    row: Rect,
    accent: TabAccent,
    actions: &mut Vec<Action>,
    focus: &mut crate::focus::Responsive,
) {
    let Some(active) = r.tabs.get(r.active_tab).or(r.tabs.first()) else { return };
    let text = format!("{} ▾", active.label);
    let w = ui.painter().layout_no_wrap(text.clone(), theme::font_semibold(size::FONT_BUTTON), t.text).size().x + 24.0;
    let tr = Rect::from_min_size(pos2(row.left(), row.top() + 4.0), vec2(w.min(row.width()), row.height() - 6.0));
    let resp = ui.interact(tr, ui.scope_id().with("ribbon-tab-menu"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    focus.control(&resp);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &active.label));
    ui.painter().rect_filled(tr, CornerRadius::same(size::RADIUS_MD), accent.soft);
    crate::widgets::focus_outline(ui, &resp, resp.rect, size::RADIUS_MD, t.accent);
    let shown = truncate(ui, &text, tr.width() - 12.0);
    ui.painter().text(tr.center(), Align2::CENTER_CENTER, shown, theme::font_semibold(size::FONT_BUTTON), accent.ink);
    let scope = ui.scope_id();
    let open = crate::widgets::show_menu(egui::Popup::menu(&resp), &mut |ui| {
        ui.set_min_width(180.0);
        for (i, tab) in r.tabs.iter().enumerate() {
            let item = ui.selectable_label(i == r.active_tab, &tab.label);
            focus.item(&item, scope.with(("ribbon-tab", tab.id)));
            item.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == r.active_tab, &tab.label));
            if item.clicked() {
                actions.push(Action::Tab(i));
            }
        }
    });
    if open {
        if resp.clicked() {
            resp.request_focus();
            focus.control(&resp);
        }
        focus.popup(egui::Popup::default_response_id(&resp));
    }
}

fn group_menu(scope: egui::Id, resp: &egui::Response, groups: &[Group], actions: &mut Vec<Action>, focus: &mut crate::focus::Responsive) {
    focus.control(resp);
    let screen = resp.ctx.content_rect();
    let max_w = (screen.width() - 24.0).clamp(180.0, 280.0);
    let max_h = (screen.height() - resp.rect.bottom() - 24.0).clamp(160.0, (screen.height() * 0.65).max(160.0));
    let trigger = resp.id;
    let open = crate::widgets::show_menu(egui::Popup::menu(resp), &mut |ui| {
        let t = theme::tokens(ui.ctx());
        let font = theme::font_medium(size::FONT_BODY);
        let natural = groups
            .iter()
            .flat_map(|g| g.buttons.iter())
            .map(|b| ui.painter().layout_no_wrap(b.label.clone(), font.clone(), t.text).size().x + 42.0)
            .fold(196.0_f32, f32::max);
        let width = natural.min(max_w);
        ui.set_min_width(width);
        ui.set_max_width(width);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.close();
            ui.memory_mut(|m| m.request_focus(trigger));
        }
        let scroll = egui::ScrollArea::vertical().id_salt(("ribbon-group-menu", trigger)).max_height(max_h).auto_shrink([false, true]);
        crate::widgets::scroll_menu(ui, trigger, scroll, &mut |ui| {
            let row_w = ui.available_width().max(width - 4.0);
            for (gi, g) in groups.iter().enumerate() {
                if groups.len() > 1 {
                    if gi > 0 {
                        ui.add_space(4.0);
                    }
                    ui.label(egui::RichText::new(g.label.to_uppercase()).size(size::FONT_SMALL - 1.0).color(t.text_dim));
                }
                for b in &g.buttons {
                    let ink = if b.enabled { t.text } else { t.text_dim.gamma_multiply(0.7) };
                    let icon_ink = if b.enabled { t.icon } else { t.text_dim.gamma_multiply(0.55) };
                    let galley = ui.painter().layout(b.label.clone(), font.clone(), ink, (row_w - 38.0).max(80.0));
                    let row_h = (galley.size().y + 12.0).max(32.0);
                    let sense = if b.enabled { Sense::click() } else { Sense::hover() };
                    let (r, item) = ui.allocate_exact_size(vec2(row_w, row_h), sense);
                    focus.item(&item, scope.with(("ribbon-cmd", b.id, false)));
                    item.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, b.enabled, &b.label));
                    let item = if !b.tooltip.is_empty() && b.tooltip != b.label { item.on_hover_text(&b.tooltip) } else { item };
                    if b.enabled && (item.hovered() || item.has_focus() || item.is_pointer_button_down_on()) {
                        let fill = if item.is_pointer_button_down_on() { t.press } else { t.hover };
                        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), fill);
                    }
                    crate::widgets::focus_outline(ui, &item, r.shrink(1.0), size::RADIUS_MD, t.accent);
                    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(16.0, 16.0)), b.icon, icon_ink);
                    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - galley.size().y / 2.0), galley, ink);
                    if item.hovered() && b.enabled {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if item.clicked() && b.enabled {
                        ui.memory_mut(|m| m.request_focus(trigger));
                        actions.push(Action::Command(b.id));
                        ui.close();
                    }
                }
            }
        });
    });
    if open {
        if resp.clicked() {
            resp.request_focus();
            focus.control(resp);
        }
        focus.popup(egui::Popup::default_response_id(resp));
    }
    resp.ctx.accesskit_node_builder(resp.id, |n| n.set_expanded(open));
}

/// Focus a command's visible ribbon control, or the menu containing it.
pub fn focus_command(ui: &Ui, ribbon: &Ribbon<'_>, command: &str) {
    let Some((index, group)) = ribbon.groups.iter().enumerate().find(|(_, g)| g.buttons.iter().any(|b| b.id == command)) else { return };
    let scope = ui.scope_id();
    let controls = [
        scope.with(("ribbon-cmd", command, false)),
        scope.with(("ribbon-cmd", group.buttons[0].id, true)),
        scope.with(("group-caption", index)),
        scope.with("ribbon-more"),
    ];
    if let Some(control) = controls.into_iter().find(|&id| ui.ctx().read_response(id).is_some_and(|r| r.enabled())) {
        ui.memory_mut(|m| m.request_focus(control));
    }
}

fn command_button(ui: &Ui, t: &Tokens, b: &Button, rect: Rect, dropdown: bool) -> egui::Response {
    let sense = if b.enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, ui.scope_id().with(("ribbon-cmd", b.id, dropdown)), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, b.enabled, &b.label));
    let resp = if b.tooltip.is_empty() { resp } else { resp.on_hover_text(&b.tooltip) };
    if b.enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        let fill = if resp.is_pointer_button_down_on() { t.press } else { t.hover };
        ui.painter().rect_filled(rect, CornerRadius::same(size::RADIUS_MD), fill);
    }
    let ink = if b.enabled { t.icon } else { t.text_dim.gamma_multiply(0.6) };
    let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 13.0), vec2(22.0, 22.0));
    icons::paint(ui, icon, b.icon, ink);
    let lines = two_lines(ui, &b.label, rect.width() - 8.0);
    let text_ink = if b.enabled { t.text } else { t.text_dim.gamma_multiply(0.7) };
    let font = theme::font(size::FONT_SMALL);
    let h = ui.fonts_mut(|f| f.row_height(&font));
    let mut row_top = rect.top() + 24.0;
    for (i, line) in lines.iter().enumerate() {
        let w = rect.width() - 6.0;
        let label = if dropdown && i + 1 == lines.len() { dropdown_label(ui, line, w) } else { truncate(ui, line, w) };
        let galley = ui.painter().layout_no_wrap(label, font.clone(), text_ink);
        let size = galley.size();
        ui.painter().galley(pos2(rect.center().x - size.x / 2.0, row_top), galley, text_ink);
        row_top += h.max(size.y);
    }
    if resp.hovered() && b.enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn workspace_tile(ui: &Ui, t: &Tokens, r: &Ribbon, tile: Rect, actions: &mut Vec<Action>) {
    let painter = ui.painter();
    let icons_only = tile.width() < TILE_WIDTH;
    painter.rect_filled(tile, 0.0, t.panel);
    painter.vline(tile.right() - 0.5, tile.y_range(), Stroke::new(1.0, t.border));
    let n = r.workspaces.len().max(1) as f32;
    let row_h = ((tile.height() - 8.0) / n).floor();
    for (i, ws) in r.workspaces.iter().enumerate() {
        let row = Rect::from_min_size(pos2(tile.left() + 6.0, tile.top() + 4.0 + i as f32 * row_h), vec2(tile.width() - 12.0, row_h - 2.0));
        let tip = if icons_only { format!("{} {}", ws.label, ws.shortcut).trim_end().to_owned() } else { ws.shortcut.clone() };
        let resp = ui.interact(row, ui.scope_id().with(("workspace", ws.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
        let active = i == r.active_workspace;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, &ws.label));
        let fill = if active {
            ws.accent.soft
        } else if resp.hovered() {
            t.hover
        } else {
            theme::NO_FILL
        };
        painter.rect_filled(row, CornerRadius::same(size::RADIUS_MD), fill);
        // The workspace's colour stripe.
        let stripe = Rect::from_min_size(row.min + vec2(0.0, 5.0), vec2(3.0, row.height() - 10.0));
        painter.rect_filled(stripe, CornerRadius::same(2), if active { ws.accent.color } else { ws.accent.color.gamma_multiply(0.45) });
        let ink = if active { ws.accent.ink } else { t.text };
        let icon_x = if icons_only { row.center().x + 2.0 } else { row.left() + 20.0 };
        icons::paint(
            ui,
            Rect::from_center_size(pos2(icon_x, row.center().y), vec2(17.0, 17.0)),
            ws.icon,
            if active { ws.accent.color } else { t.icon },
        );
        if !icons_only {
            let f = if active { theme::font_semibold(size::FONT_BUTTON) } else { theme::font_medium(size::FONT_BUTTON) };
            painter.text(pos2(row.left() + 36.0, row.center().y), Align2::LEFT_CENTER, &ws.label, f, ink);
        }
        if resp.clicked() {
            actions.push(Action::Workspace(i));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_when_there_is_room() {
        let plans = fit(&[vec![60.0, 70.0], vec![64.0]], 1000.0);
        assert!(plans.iter().all(|p| p.fit == Fit::Buttons && p.shown == p.widths.len()));
    }

    #[test]
    fn buttons_narrow_before_anything_hides() {
        let groups = vec![vec![76.0; 3], vec![76.0; 3]];
        let full = used(&[Plan::full(&groups[0]), Plan::full(&groups[1])]);
        let plans = fit(&groups, full - 20.0);
        assert!(plans.iter().all(|p| p.fit == Fit::Buttons && p.shown == 3));
        assert!(used(&plans) <= full - 20.0);
    }

    #[test]
    fn groups_collapse_then_overflow_never_exceeding_room() {
        let groups = vec![vec![70.0; 4], vec![70.0; 3], vec![70.0; 5], vec![70.0; 2]];
        let mut last_used = f32::MAX;
        for room in (40..1200).rev().step_by(7) {
            let plans = fit(&groups, room as f32);
            assert_eq!(plans.len(), groups.len());
            let more = plans.iter().any(|p| p.fit == Fit::More);
            let u = used(&plans) + if more { MORE_ROOM } else { 0.0 };
            assert!(u <= room as f32 + 0.01 || plans.iter().all(|p| p.fit == Fit::More), "room {room} used {u}");
            // Monotone: less room never shows more.
            assert!(used(&plans) <= last_used + 0.01);
            last_used = used(&plans);
        }
    }
}
