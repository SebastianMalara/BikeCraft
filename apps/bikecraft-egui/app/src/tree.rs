//! The project tree (§3.4): geometry (A–F), the standard readings with their eye
//! toggles, the frame's tubes, then the groups the panel modules add
//! ([`crate::forms::tree_groups`]: components, drivetrain, rider…). Clicking a
//! group's header (triangle or text) collapses or expands it; the state lives in
//! the project tab ([`crate::app::Doc::tree_closed`]).

use bikecraft_ui_kit::panels::{self, Edge, TreeMode};
use bikecraft_ui_kit::theme::{self, Tokens, size};
use bikecraft_ui_kit::{icons, widgets};
use egui::{Align2, CornerRadius, Id, Rect, Sense, Ui, pos2, vec2};

use crate::app::{BikeCraftApp, PRIMARY};
use crate::commands::WORKSPACES;
use crate::workspace::{move_tree, panel_header, part_label, resize_tree};

pub fn tree_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: TreeMode, forced: bool) {
    let t = app.tokens;
    let lang = app.lang();
    widgets::paint_card(ui, rect, &t);
    let ws = WORKSPACES[app.workspace].id;
    let ws_env = WORKSPACES[app.workspace].env;
    let right = app.prefs().tree_edge() == Edge::Right;
    if mode == TreeMode::Rail {
        return rail(app, ui, rect, forced, right);
    }
    let (icon, title) = match ws {
        "progetto" => ("list-tree", lang.t("tree")),
        "disegno" => ("layout-template", lang.t("sheets")),
        _ => ("box", lang.t("bodies")),
    };
    panel_header(ui, &t, rect, icon, title);
    // The header moves the panel (§3.7 rule 6); the collapse button stays clickable.
    let head = Rect::from_min_max(rect.min, pos2(rect.right() - 38.0, rect.top() + panels::HEADER_HEIGHT));
    move_tree(app, ui, head, rect);
    let collapse = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    // The chevrons point at the edge the tree goes back to.
    let back = if right { "chevrons-right" } else { "chevrons-left" };
    if widgets::icon_button_at(ui, collapse, back, &format!("{} (⌘B)", lang.t("collapse")), t.icon, t.hover).clicked() {
        // A list opened from the rail only closes: the saved preference was never touched.
        if !app.rail_list_open() {
            let mut p = app.prefs();
            p.tree_collapsed = true;
            app.set_prefs(p);
        }
        app.close_rail_list();
    }
    resize_tree(app, ui, rect);
    let body = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top() + panels::HEADER_HEIGHT + 6.0),
        pos2(rect.right() - 6.0, rect.bottom() - 6.0),
    );
    let output = crate::forms::output_tree_groups(app, ws_env);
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
                if group(app, ui, &t, "disegno:sheet1", "layout-template", lang.t("sheet1"), 0.0).1 {
                    tree_row(ui, &t, None, lang.t("side_view"), "1:5", false);
                    tree_row(ui, &t, None, lang.t("title_block"), "", false);
                }
            }
            _ => {
                if group(app, ui, &t, "model:bodies", "box", lang.t("bodies"), 0.0).1 {
                    for name in [lang.t("frame"), lang.t("fork"), lang.t("wheels")] {
                        tree_row(ui, &t, None, name, "U4", false);
                    }
                }
            }
        }
    });
}

/// The rail's icons and whether each shows: `>>`, then in Progetto one for each of its groups.
pub(crate) fn rail_items(app: &BikeCraftApp) -> [(&'static str, &'static str, bool); 5] {
    let progetto = WORKSPACES[app.workspace].id == "progetto";
    [
        ("chevrons-right", "expand", true),
        ("ruler", "geometry", progetto),
        ("layers", "tubes", progetto && !app.doc().drawing.parts.is_empty()),
        ("cog", "components", progetto && !crate::forms::componenti::tree(app).is_empty()),
        ("pencil-ruler", "dimensions", progetto),
    ]
}

pub(crate) fn rail_id(key: &str) -> Id {
    Id::NULL.with(("rail", key))
}

/// The collapsed tree.
fn rail(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, forced: bool, right: bool) {
    let t = app.tokens;
    let lang = app.lang();
    for (i, (icon, key, _)) in rail_items(app).into_iter().filter(|i| i.2).enumerate() {
        let slot = Rect::from_min_size(rect.min + panels::rail_slot(i, rect.height()), egui::Vec2::splat(panels::RAIL_BUTTON));
        let label = lang.t(if key == "dimensions" { "dimensions.ground" } else { key });
        let tip = if i == 0 { format!("{label} (⌘B)") } else { label.to_owned() };
        let icon = if i == 0 && right { "chevrons-left" } else { icon };
        let button = widgets::icon_button_id(ui, rail_id(key), slot, icon, &tip, t.icon, t.hover);
        if !button.clicked() {
            continue;
        }
        if key == "geometry" {
            app.open_command("primary");
            // With no room for both, the panel alone.
            if forced {
                continue;
            }
        } else if key == "dimensions" && forced {
            // With no room for the tree, the standard-dimensions sheet has every reading.
            app.open_command("standard_dims");
            continue;
        }
        if i > 0 {
            let group = if key == "components" { format!("module:{}", lang.t(key)) } else { key.to_string() };
            app.doc_mut().tree_closed.remove(&group);
            ui.data_mut(|d| d.insert_temp(reveal_id(), Id::NULL.with(group.as_str())));
        }
        app.open_tree(forced, button.id);
    }
}

/// The group to scroll to the next time the tree is drawn.
fn reveal_id() -> Id {
    Id::NULL.with("tree-reveal")
}

/// The project tree (§3.1): geometry (A–F), the standard readings with their
/// eye toggles, the frame's tubes and the components (U3). Clicking a row opens
/// its panel; clicking a tube selects it on the drawing.
fn project_tree(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens) {
    let lang = app.lang();
    let units = app.settings.units;
    let open = group(app, ui, t, "geometry", "ruler", lang.t("geometry"), 0.0).1;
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
    let moved = !bikecraft_presentation::standard_dimensions::layout(&app.doc().document).is_empty();
    let reserve = if moved { 56.0 } else { 30.0 };
    let (header, open) = group(app, ui, t, "dimensions", "pencil-ruler", lang.t("dimensions.ground"), reserve);
    let eye = Rect::from_center_size(pos2(header.right() - 16.0, header.center().y), vec2(24.0, 24.0));
    let tip = lang.t(if on { "readings_hide" } else { "readings_show" });
    if widgets::icon_button_at(ui, eye, if on { "eye" } else { "eye-off" }, tip, t.icon, t.hover).clicked() {
        app.settings.readings = !on;
    }
    // Studio's "Reset layout" of the readings: back to their automatic lanes, one undo step.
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

    let open = group(app, ui, t, "tubes", "layers", lang.t("tubes"), 0.0).1;
    let selected = app.doc().selected.clone();
    let tubes: Vec<(String, Option<f64>)> =
        if open { app.doc().drawing.parts.iter().map(|p| (p.id.clone(), p.length)).collect() } else { Vec::new() };
    let names = app.tubes();
    for (id, length) in tubes {
        let value = length.map_or(String::new(), |l| format!("{} {}", units.format(l, lang), units.suffix()));
        if tree_row(ui, t, None, &part_label(lang, &names, &id), &value, selected.as_deref() == Some(id.as_str())).clicked() {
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
}

/// A group header of the active tab's tree; a click on it (triangle or text)
/// collapses or expands the group. Returns its rect and whether it is open.
fn group(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens, key: &str, icon: &str, label: &str, right_reserve: f32) -> (Rect, bool) {
    let mut open = !app.doc().tree_closed.contains(key);
    let (r, resp) = ui.push_id(("tree-group", key), |ui| tree_group(ui, t, icon, label, open, right_reserve)).inner;
    // A rail icon asked for this group. Beside the panel, Geometry leaves the focus to it.
    if ui.data(|d| d.get_temp::<Id>(reveal_id())) == Some(Id::NULL.with(key)) {
        resp.scroll_to_me(Some(egui::Align::TOP));
        if key != "geometry" {
            resp.request_focus();
        }
        ui.data_mut(|d| d.remove::<Id>(reveal_id()));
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

fn tree_group(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, open: bool, right_reserve: f32) -> (Rect, egui::Response) {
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
    widgets::focus_outline(ui, &resp, r, size::RADIUS_SM, t.accent);
    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(14.0, 14.0)), icon, t.icon);
    let font = theme::font_semibold(size::FONT_LABEL);
    let left = r.left() + 38.0;
    let right = r.right() - right_reserve;
    let shown = widgets::elide(ui, label, font.clone(), (right - left).max(0.0));
    let clip = Rect::from_min_max(pos2(left, r.top()), pos2(right.max(left), r.bottom()));
    ui.painter().with_clip_rect(clip).text(pos2(left, r.center().y), Align2::LEFT_CENTER, shown, font, t.text);
    (r, resp)
}

/// A list of four or more numbers as its range and count; anything else as is.
pub fn short_value(value: &str) -> String {
    let numbers: Vec<&str> = value.split(" / ").collect();
    if numbers.len() < 4 || numbers.iter().any(|n| n.parse::<f64>().is_err()) {
        return value.to_owned();
    }
    format!("{}–{} ({})", numbers[0], numbers[numbers.len() - 1], numbers.len())
}

fn tree_row(ui: &mut Ui, t: &Tokens, letter: Option<&str>, label: &str, value: &str, selected: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{label} {value}")));
    if selected {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_SM), t.hover);
    }
    let mut x = r.left() + 26.0;
    if let Some(l) = letter {
        let ink = if selected || resp.hovered() { t.text } else { t.accent };
        let w = ui.painter().layout_no_wrap(l.to_owned(), theme::font_semibold(size::FONT_SMALL), ink).size().x;
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, l, theme::font_semibold(size::FONT_SMALL), ink);
        x += w.max(8.0) + 6.0;
    }
    // A long value never runs over its label: a list shows its range, any other
    // value is shortened; both show in full on hover.
    let room = (r.width() - 90.0).max(0.0);
    let drawn = widgets::elide(ui, &short_value(value), theme::font_medium(size::FONT_BODY), room);
    let value_w = ui.painter().layout_no_wrap(drawn.clone(), theme::font_medium(size::FONT_BODY), t.text).size().x;
    let clip = Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - value_w - 12.0, r.bottom()));
    // A label shortened to its room ends with "…" and shows in full on hover.
    let shown = widgets::elide(ui, label, theme::font(size::FONT_BODY), clip.width().max(0.0));
    ui.painter().with_clip_rect(clip).text(pos2(x, r.center().y), Align2::LEFT_CENTER, &shown, theme::font(size::FONT_BODY), t.text);
    let value_ink = if selected || resp.hovered() { t.text } else { t.text_dim };
    ui.painter().text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, &drawn, theme::font_medium(size::FONT_BODY), value_ink);
    match (shown != label, drawn != value) {
        (false, false) => resp,
        (true, false) => resp.on_hover_text(label),
        (_, true) => resp.on_hover_text(format!("{label} {value}")),
    }
}

/// The groups the panel modules add (Progetto's, or a U4 workspace's); clicking a
/// row opens its panel with the row's selector values.
fn module_groups(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens, groups: Vec<crate::forms::TreeGroup>) {
    let current = app.panel().map(|p| (p.cmd, p.sel.clone()));
    let mut open = None;
    let mut toggle = None;
    for (g, group) in groups.into_iter().enumerate() {
        // Keyed by its label: a language switch re-expands a collapsed module group.
        if !self::group(app, ui, t, &format!("module:{}", group.label), group.icon, &group.label, 0.0).1 {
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
