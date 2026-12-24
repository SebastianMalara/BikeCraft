//! The project tree (§3.4): geometry (A–F), the standard readings with their eye
//! toggles, the frame's tubes, then the groups the panel modules add
//! ([`crate::forms::tree_groups`]: components, drivetrain, rider…). Clicking a
//! group's header (triangle or text) collapses or expands it; the state lives in
//! the project tab ([`crate::app::Doc::tree_closed`]).

use bikecraft_ui_kit::panels::{self, TreeMode};
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};

use crate::app::{BikeCraftApp, PRIMARY};
use crate::commands::WORKSPACES;
use crate::workspace::{move_tree, panel_header, part_label, resize_tree};

pub fn tree_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: TreeMode, forced: bool) {
    let t = app.tokens;
    if mode == TreeMode::Rail {
        return rail(app, ui, rect, forced);
    }
    widgets::paint_card(ui, rect, &t);
    let collapse = header(app, ui, rect);
    // The header moves the panel (§3.7 rule 6); the collapse button stays clickable.
    let head = Rect::from_min_max(rect.min, pos2(rect.right() - 38.0, rect.top() + panels::HEADER_HEIGHT));
    move_tree(app, ui, head, rect);
    if collapse.clicked() {
        let mut p = app.prefs();
        p.tree_collapsed = true;
        app.set_prefs(p);
    }
    resize_tree(app, ui, rect);
    body(app, ui, rect);
}

/// The collapsed tree: `>>`, then in Progetto one icon for each of its groups.
fn rail(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, forced: bool) {
    let t = app.tokens;
    let lang = app.lang();
    let mut items = vec![("chevrons-right", "expand")];
    if WORKSPACES[app.workspace].id == "progetto" {
        items.push(("ruler", "geometry"));
        if !app.doc().drawing.parts.is_empty() {
            items.push(("layers", "tubes"));
        }
        if !crate::forms::componenti::tree(app).is_empty() {
            items.push(("cog", "components"));
        }
        items.push(("pencil-ruler", "dimensions"));
    }
    let slot = |i| Rect::from_min_size(rect.min + panels::rail_slot(i, rect.height()), egui::Vec2::splat(panels::RAIL_BUTTON));
    // As wide as the icons shown, which may be fewer than the layout left room for.
    let width = slot(items.len() - 1).right() + 8.0 - rect.left();
    widgets::paint_card(ui, Rect::from_min_size(rect.min, vec2(width, rect.height())), &t);
    for (i, (icon, key)) in items.into_iter().enumerate() {
        let id = Id::NULL.with(("rail", key));
        let tip = if i == 0 { format!("{} (⌘B)", lang.t(key)) } else { lang.t(key).to_string() };
        if !widgets::icon_button_id(ui, id, slot(i), icon, &tip, t.icon, t.hover).clicked() {
            continue;
        }
        let group = match key {
            "geometry" => {
                app.open_command("primary");
                if forced {
                    continue;
                }
                key.to_string()
            }
            // With no room for the tree, the standard-dimensions sheet has every reading.
            "dimensions" if forced => {
                app.open_command("standard_dims");
                continue;
            }
            "components" => format!("module:{}", lang.t(key)),
            "expand" => String::new(),
            _ => key.to_string(),
        };
        app.doc_mut().tree_closed.remove(&group);
        ui.data_mut(|d| d.insert_temp(reveal_id(), group));
        if forced {
            // No room beside the rail: the tree opens over the work area until dismissed.
            ui.data_mut(|d| d.insert_temp(flyout_id(), id));
            egui::Popup::open_id(ui.ctx(), flyout_id());
        } else {
            let mut p = app.prefs();
            p.tree_collapsed = false;
            app.set_prefs(p);
        }
    }
    if forced && egui::Popup::is_id_open(ui.ctx(), flyout_id()) {
        flyout(app, ui, rect);
    }
}

fn flyout_id() -> Id {
    Id::NULL.with("tree-flyout")
}

/// The group to scroll to the next time the tree is drawn.
fn reveal_id() -> Id {
    Id::NULL.with("tree-reveal")
}

/// Set by a click on a row of the tree.
fn picked_id() -> Id {
    Id::NULL.with("tree-picked")
}

/// The tree over a window too narrow to hold it: the open panel stays as it is underneath.
/// `<<`, Esc, a tap elsewhere or picking a row closes it.
fn flyout(app: &mut BikeCraftApp, ui: &mut Ui, rail: Rect) {
    let t = app.tokens;
    let screen = ui.ctx().content_rect();
    let width = panels::TREE.default.min(screen.width() - 16.0);
    // A low window needs its whole height.
    let top = if screen.bottom() - rail.top() < 320.0 { screen.top() + 8.0 } else { rail.top() };
    let rect = Rect::from_min_size(pos2(rail.left().min(screen.right() - 8.0 - width), top), vec2(width, screen.bottom() - 8.0 - top));
    ui.data_mut(|d| d.remove::<bool>(picked_id()));
    let mut back = false;
    egui::Popup::new(flyout_id(), ui.ctx().clone(), rect.min, ui.layer_id())
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(egui::Frame::NONE)
        .show(|ui| {
            ui.allocate_exact_size(rect.size(), Sense::hover());
            widgets::paint_card(ui, rect, &t);
            let collapse = header(app, ui, rect);
            // `>>` opens no group: the keyboard starts on `<<`.
            if ui.data(|d| d.get_temp::<String>(reveal_id())).is_some_and(|g| g.is_empty()) && !ui.is_sizing_pass() {
                collapse.request_focus();
                ui.data_mut(|d| d.remove::<String>(reveal_id()));
            }
            back = collapse.clicked();
            body(app, ui, rect);
        });
    if back || ui.data(|d| d.get_temp::<bool>(picked_id())).is_some() {
        egui::Popup::close_id(ui.ctx(), flyout_id());
    }
    if back || (!egui::Popup::is_id_open(ui.ctx(), flyout_id()) && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
        if let Some(opener) = ui.data(|d| d.get_temp::<Id>(flyout_id())) {
            ui.memory_mut(|m| m.request_focus(opener));
        }
    }
}

/// The tree's title bar; returns its `<<` button.
fn header(app: &BikeCraftApp, ui: &mut Ui, rect: Rect) -> egui::Response {
    let t = app.tokens;
    let lang = app.lang();
    let (icon, title) = match WORKSPACES[app.workspace].id {
        "progetto" => ("list-tree", lang.t("tree")),
        "disegno" => ("layout-template", lang.t("sheets")),
        _ => ("box", lang.t("bodies")),
    };
    panel_header(ui, &t, rect, icon, title);
    let collapse = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    widgets::icon_button_at(ui, collapse, "chevrons-left", &format!("{} (⌘B)", lang.t("collapse")), t.icon, t.hover)
}

fn body(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let ws = WORKSPACES[app.workspace].id;
    let body = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top() + panels::HEADER_HEIGHT + 6.0),
        pos2(rect.right() - 6.0, rect.bottom() - 6.0),
    );
    let output = crate::forms::output_tree_groups(app, WORKSPACES[app.workspace].env);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body);
    egui::ScrollArea::vertical().id_salt("tree-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        crate::size_run::tree(app, ui);
        match ws {
            "progetto" => project_tree(app, ui, &t),
            // The U4 workspaces: their modules' groups, else the placeholder rows.
            _ if !output.is_empty() => module_groups(app, ui, &t, output),
            "disegno" => {
                if group(app, ui, &t, "disegno:sheet1", "layout-template", lang.t("sheet1")).1 {
                    tree_row(ui, &t, None, lang.t("side_view"), "1:5", false);
                    tree_row(ui, &t, None, lang.t("title_block"), "", false);
                }
            }
            _ => {
                if group(app, ui, &t, "model:bodies", "box", lang.t("bodies")).1 {
                    for name in [lang.t("frame"), lang.t("fork"), lang.t("wheels")] {
                        tree_row(ui, &t, None, name, "U4", false);
                    }
                }
            }
        }
        widgets::reveal_focus(ui);
    });
}

/// The project tree (§3.1): geometry (A–F), the standard readings with their
/// eye toggles, the frame's tubes and the components (U3). Clicking a row opens
/// its panel; clicking a tube selects it on the drawing.
fn project_tree(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens) {
    let lang = app.lang();
    let units = app.settings.units;
    let open = group(app, ui, t, "geometry", "ruler", lang.t("geometry")).1;
    for (i, f) in PRIMARY.iter().enumerate().filter(|_| open) {
        let unit = if f.angle { "°".to_string() } else { format!(" {}", units.suffix()) };
        let value = format!("{}{unit}", app.field_text(f));
        if tree_row(ui, t, Some(f.letter), f.label(lang), &value, false).clicked() {
            app.open_command("primary");
            if let Some(p) = app.panel_mut() {
                p.focus = Some(i);
            }
        }
    }

    // Dimensions: one eye for all (Studio's preset toggle), one per reading.
    let on = app.settings.readings;
    let (header, open) = group(app, ui, t, "dimensions", "pencil-ruler", lang.t("dimensions"));
    let eye = Rect::from_center_size(pos2(header.right() - 16.0, header.center().y), vec2(24.0, 24.0));
    let tip = lang.t(if on { "readings_hide" } else { "readings_show" });
    if widgets::icon_button_at(ui, eye, if on { "eye" } else { "eye-off" }, tip, t.icon, t.hover).clicked() {
        app.settings.readings = !on;
    }
    // Studio's "Reset layout" of the readings: back to their automatic lanes, one undo step.
    let moved = !bikecraft_presentation::standard_dimensions::layout(&app.doc().document).is_empty();
    if moved {
        let reset = Rect::from_center_size(pos2(header.right() - 42.0, header.center().y), vec2(24.0, 24.0));
        if widgets::icon_button_at(ui, reset, "undo-2", lang.t("readings_reset"), t.icon, t.hover).clicked() {
            app.reset_reading_layout();
        }
    }
    let editing = app.panel().and_then(|p| p.target);
    let placed: Vec<&str> = app.probe.readings.iter().map(|(id, _)| *id).collect();
    let is_phone = app.probe.screen_size.x < crate::chrome::PHONE_BAR;
    let phone_compact = app.phone_compact_readings(app.probe.screen_size.x);
    if open && is_phone && on {
        let toggle_label = lang.t(if phone_compact { "phone_dims.show_all" } else { "phone_dims.compact" });
        if widgets::wide_button(ui, toggle_label, true).clicked() {
            app.set_phone_all_readings(phone_compact);
        }
        ui.add_space(4.0);
    }
    for row in bikecraft_presentation::standard_dimensions::readings(&app.doc().drawing.scene).into_iter().filter(|_| open) {
        let hidden = app.settings.hidden_readings.iter().any(|h| h == row.id);
        let compact_suppressed = phone_compact && !bikecraft_presentation::standard_dimensions::PHONE_KEYS.contains(&row.id);
        let unit =
            if bikecraft_presentation::standard_dimensions::is_angle(row.id) { "°".to_string() } else { format!(" {}", units.suffix()) };
        let value = format!("{}{unit}", app.value_text(row.id, row.value));
        let resp = tree_row(
            ui,
            t,
            Some(bikecraft_presentation::standard_dimensions::code(row.id)),
            lang.t(bikecraft_presentation::standard_dimensions::message(row.id)),
            &value,
            editing == Some(row.id),
        );
        let eye = Rect::from_center_size(pos2(resp.rect.left() + 12.0, resp.rect.center().y), vec2(24.0, 24.0));
        let shown = on && !hidden && !compact_suppressed;
        let tip = if compact_suppressed && on && !hidden {
            lang.t("phone_dims.hidden_compact")
        } else if !shown {
            lang.t("reading_hidden")
        } else if placed.contains(&row.id) {
            lang.t("reading_show")
        } else {
            lang.t("reading_unplaced")
        };
        let toggled = widgets::icon_button_id(
            ui,
            Id::NULL.with(("reading-eye", row.id)),
            eye,
            if shown { "eye" } else { "eye-off" },
            tip,
            t.icon,
            t.hover,
        )
        .clicked();
        if toggled {
            if compact_suppressed {
                app.set_phone_all_readings(true);
                if hidden {
                    app.toggle_reading(row.id);
                }
            } else {
                app.toggle_reading(row.id);
            }
        } else if resp.clicked() {
            app.open_reading(row.id);
        }
    }

    let open = group(app, ui, t, "tubes", "layers", lang.t("tubes")).1;
    let selected = app.doc().selected.clone();
    let tubes: Vec<(String, Option<f64>)> =
        if open { app.doc().drawing.parts.iter().map(|p| (p.id.clone(), p.length)).collect() } else { Vec::new() };
    for (id, length) in tubes {
        let value = length.map_or(String::new(), |l| format!("{} {}", units.format(l, lang), units.suffix()));
        if tree_row(ui, t, None, &part_label(lang, &id), &value, selected.as_deref() == Some(id.as_str())).clicked() {
            // A second click on the row of a tube whose panel is open changes
            // nothing (panel and highlight stay); with no panel it deselects.
            if selected.as_deref() != Some(id.as_str()) {
                app.open_tube(&id);
            } else if !app.tube_panel_open(&id) {
                app.doc_mut().selected = None;
            }
        }
    }
    // The groups the panel modules add; a row opens its panel.
    let groups = crate::forms::tree_groups(app);
    module_groups(app, ui, t, groups);
    // Until a components group exists, a placeholder header (collapsible too).
    if crate::forms::componenti::tree(app).is_empty() && group(app, ui, t, "components", "cog", lang.t("components")).1 {
        let phase = format!("{} U3", lang.t("phase"));
        let r = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover()).0;
        ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, phase, theme::font(size::FONT_SMALL), t.text_dim);
    }
}

/// A group header of the active tab's tree; a click on it (triangle or text)
/// collapses or expands the group. Returns its rect and whether it is open.
fn group(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens, key: &str, icon: &str, label: &str) -> (Rect, bool) {
    let mut open = !app.doc().tree_closed.contains(key);
    let (r, resp) = ui.push_id(("tree-group", key), |ui| tree_group(ui, t, icon, label, open)).inner;
    // A rail icon asked for this group. Geometry leaves the focus to the panel it opens.
    if !ui.is_sizing_pass() && ui.data(|d| d.get_temp::<String>(reveal_id())).is_some_and(|g| g == key) {
        resp.scroll_to_me(Some(egui::Align::TOP));
        if key != "geometry" {
            resp.request_focus();
        }
        ui.data_mut(|d| d.remove::<String>(reveal_id()));
    }
    if resp.clicked() {
        open = !open;
        let closed = &mut app.doc_mut().tree_closed;
        if open {
            closed.remove(key);
        } else {
            closed.insert(key.to_string());
        }
    }
    (r, open)
}

fn tree_group(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, open: bool) -> (Rect, egui::Response) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, true, label));
    ui.ctx().accesskit_node_builder(resp.id, |n| n.set_expanded(open));
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.hover);
    }
    ui.painter().text(
        pos2(r.left() + 6.0, r.center().y),
        Align2::LEFT_CENTER,
        if open { "▾" } else { "▸" },
        theme::font(10.0),
        if resp.hovered() { t.text } else { t.text_dim },
    );
    focus_ring(ui, t, &resp);
    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(14.0, 14.0)), icon, t.icon);
    ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, label, theme::font_semibold(size::FONT_LABEL), t.text);
    (r, resp)
}

fn focus_ring(ui: &Ui, t: &Tokens, resp: &egui::Response) {
    if resp.has_focus() {
        let stroke = egui::Stroke::new(2.0, t.accent);
        ui.painter().rect_stroke(resp.rect, CornerRadius::same(size::RADIUS_SM), stroke, egui::StrokeKind::Inside);
    }
}

fn tree_row(ui: &mut Ui, t: &Tokens, letter: Option<&str>, label: &str, value: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label} {value}")));
    if selected {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.hover);
    }
    focus_ring(ui, t, &resp);
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(picked_id(), true));
    }
    let mut x = r.left() + 26.0;
    if let Some(l) = letter {
        let ink = if selected || resp.hovered() { t.text } else { t.accent };
        let w = ui.painter().layout_no_wrap(l.to_owned(), theme::font_semibold(size::FONT_SMALL), ink).size().x;
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, l, theme::font_semibold(size::FONT_SMALL), ink);
        x += w.max(8.0) + 6.0;
    }
    let value_w = ui.painter().layout_no_wrap(value.to_owned(), theme::font_medium(size::FONT_BODY), t.text).size().x;
    let clip = Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - value_w - 12.0, r.bottom()));
    // A label shortened to its room ends with "…" and shows in full on hover.
    let shown = widgets::elide(ui, label, theme::font(size::FONT_BODY), clip.width().max(0.0));
    ui.painter().with_clip_rect(clip).text(pos2(x, r.center().y), Align2::LEFT_CENTER, &shown, theme::font(size::FONT_BODY), t.text);
    let value_ink = if selected || resp.hovered() { t.text } else { t.text_dim };
    ui.painter().text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, value, theme::font_medium(size::FONT_BODY), value_ink);
    if shown != label {
        return resp.on_hover_text(label);
    }
    resp
}

/// The groups the panel modules add (Progetto's, or a U4 workspace's); clicking a
/// row opens its panel with the row's selector values.
fn module_groups(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens, groups: Vec<crate::forms::TreeGroup>) {
    let current = app.panel().map(|p| (p.cmd, p.sel.clone()));
    let mut open = None;
    let mut toggle = None;
    for (g, group) in groups.into_iter().enumerate() {
        // Keyed by its label: a language switch re-expands a collapsed module group.
        if !self::group(app, ui, t, &format!("module:{}", group.label), group.icon, &group.label).1 {
            continue;
        }
        for (r, row) in group.rows.into_iter().enumerate() {
            let selected = current.as_ref().is_some_and(|(cmd, sel)| *cmd == row.cmd && row.sel.iter().all(|(k, v)| sel.get(k) == Some(v)));
            let resp = ui.push_id(("tree-module-row", g, r), |ui| tree_row(ui, t, None, &row.label, &row.value, selected)).inner;
            let eyed = row.eye.is_some_and(|eye| {
                let at = Rect::from_center_size(pos2(resp.rect.left() + 12.0, resp.rect.center().y), vec2(20.0, 20.0));
                let tip = app.lang().t(if eye.shown { "tree_hide" } else { "tree_show" });
                let icon = if eye.shown { "eye" } else { "eye-off" };
                widgets::icon_button_id(ui, Id::NULL.with(("tree-module-eye", g, r)), at, icon, tip, t.icon, t.hover).clicked()
            });
            if eyed {
                toggle = row.eye.map(|eye| (eye, row.sel.clone()));
            } else if resp.clicked() {
                open = Some(row);
            }
        }
    }
    if let Some((eye, sel)) = toggle {
        (eye.set)(app, &sel, !eye.shown);
    }
    if let Some(row) = open {
        app.open_panel_selection(row.cmd, row.sel);
    }
}
