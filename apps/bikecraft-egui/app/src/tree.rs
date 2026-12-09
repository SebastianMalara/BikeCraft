//! The project tree (§3.4): geometry (A–F), the standard readings with their eye
//! toggles, the frame's tubes, then the groups the panel modules add
//! ([`crate::forms::tree_groups`]: components, drivetrain, rider…).

use bikecraft_ui_kit::panels::{self, TreeMode};
use bikecraft_ui_kit::theme::{self, size, Tokens};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Ui};

use crate::app::{BikeCraftApp, PRIMARY};
use crate::commands::WORKSPACES;
use crate::workspace::{panel_header, part_label, part_reading, resize_handle};

pub fn tree_panel(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, mode: TreeMode, forced: bool) {
    let t = app.tokens;
    let lang = app.lang();
    widgets::paint_card(ui, rect, &t);
    let ws = WORKSPACES[app.workspace].id;
    if mode == TreeMode::Rail {
        let expand = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(32.0, 32.0));
        if widgets::icon_button_at(ui, expand, "chevrons-right", &format!("{} (⌘B)", lang.t("expand")), t.icon, t.hover).clicked() {
            let mut p = app.prefs();
            p.tree_collapsed = false;
            if forced {
                // No room for both: the parameter panel steps back to its header.
                p.params_collapsed = true;
            }
            app.set_prefs(p);
        }
        let items: &[(&str, &str)] = &[("ruler", "geometry"), ("layers", "tubes"), ("cog", "components"), ("pencil-ruler", "dimensions")];
        for (i, (icon, key)) in items.iter().enumerate() {
            let r = Rect::from_min_size(rect.min + vec2(8.0, 52.0 + i as f32 * 38.0), vec2(32.0, 32.0));
            if widgets::icon_button_at(ui, r, icon, lang.t(key), t.icon, t.hover).clicked() && *key == "geometry" && ws == "progetto" {
                app.open_command("primary");
            }
        }
        return;
    }
    let (icon, title) = match ws {
        "progetto" => ("list-tree", lang.t("tree")),
        "disegno" => ("layout-template", lang.t("sheets")),
        _ => ("box", lang.t("bodies")),
    };
    panel_header(ui, &t, rect, icon, title);
    let collapse = Rect::from_min_size(pos2(rect.right() - 36.0, rect.top() + 6.0), vec2(28.0, 28.0));
    if widgets::icon_button_at(ui, collapse, "chevrons-left", &format!("{} (⌘B)", lang.t("collapse")), t.icon, t.hover).clicked() {
        let mut p = app.prefs();
        p.tree_collapsed = true;
        app.set_prefs(p);
    }
    resize_handle(app, ui, rect, true);
    let body = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top() + panels::HEADER_HEIGHT + 6.0),
        pos2(rect.right() - 6.0, rect.bottom() - 6.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(body);
    egui::ScrollArea::vertical().id_salt("tree-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        match ws {
            "progetto" => project_tree(app, ui, &t),
            "disegno" => {
                tree_group(ui, &t, "layout-template", lang.t("sheet1"), true);
                tree_row(ui, &t, None, lang.t("side_view"), "1:5", false);
                tree_row(ui, &t, None, lang.t("title_block"), "", false);
            }
            _ => {
                tree_group(ui, &t, "box", lang.t("bodies"), true);
                for name in [lang.t("frame"), lang.t("fork"), lang.t("wheels")] {
                    tree_row(ui, &t, None, name, "U4", false);
                }
            }
        }
    });
}

/// The project tree (§3.1): geometry (A–F), the standard readings with their
/// eye toggles, the frame's tubes and the components (U3). Clicking a row opens
/// its panel; clicking a tube selects it on the drawing.
fn project_tree(app: &mut BikeCraftApp, ui: &mut Ui, t: &Tokens) {
    let lang = app.lang();
    let units = app.settings.units;
    tree_group(ui, t, "ruler", lang.t("geometry"), true);
    for (i, f) in PRIMARY.iter().enumerate() {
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
    let header = tree_group(ui, t, "pencil-ruler", lang.t("dimensions"), true);
    let eye = Rect::from_center_size(pos2(header.right() - 16.0, header.center().y), vec2(24.0, 24.0));
    let tip = lang.t(if on { "readings_hide" } else { "readings_show" });
    if widgets::icon_button_at(ui, eye, if on { "eye" } else { "eye-off" }, tip, t.icon, t.hover).clicked() {
        app.settings.readings = !on;
    }
    let editing = app.panel().and_then(|p| p.target);
    let placed: Vec<&str> = app.probe.readings.iter().map(|(id, _)| *id).collect();
    for row in crate::dims::readings(&app.doc().drawing.scene) {
        let hidden = app.settings.hidden_readings.iter().any(|h| h == row.id);
        let unit = if crate::dims::is_angle(row.id) { "°".to_string() } else { format!(" {}", units.suffix()) };
        let value = format!("{}{unit}", app.value_text(row.id, row.value));
        let resp = tree_row(ui, t, Some(crate::dims::code(row.id)), lang.t(crate::dims::message(row.id)), &value, editing == Some(row.id));
        let eye = Rect::from_center_size(pos2(resp.rect.left() + 12.0, resp.rect.center().y), vec2(20.0, 20.0));
        let shown = on && !hidden;
        let tip = if !shown {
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
            app.toggle_reading(row.id);
        } else if resp.clicked() {
            app.open_reading(row.id);
        }
    }

    tree_group(ui, t, "layers", lang.t("tubes"), true);
    let selected = app.doc().selected.clone();
    let tubes: Vec<(String, Option<f64>)> = app.doc().drawing.parts.iter().map(|p| (p.id.clone(), p.length)).collect();
    for (id, length) in tubes {
        let value = length.map_or(String::new(), |l| format!("{} {}", units.format(l), units.suffix()));
        if tree_row(ui, t, None, &part_label(lang, &id), &value, selected.as_deref() == Some(id.as_str())).clicked() {
            let again = selected.as_deref() == Some(id.as_str());
            app.doc_mut().selected = (!again).then(|| id.clone());
            if let (false, Some(reading)) = (again, part_reading(&id)) {
                app.open_reading(reading);
            }
        }
    }
    // The groups the panel modules add; a row opens its panel.
    let current = app.panel().map(|p| (p.cmd, p.sel.clone()));
    let mut open = None;
    for (g, group) in crate::forms::tree_groups(app).into_iter().enumerate() {
        tree_group(ui, t, group.icon, &group.label, true);
        for (r, row) in group.rows.into_iter().enumerate() {
            let selected = current.as_ref().is_some_and(|(cmd, sel)| *cmd == row.cmd && row.sel.iter().all(|(k, v)| sel.get(k) == Some(v)));
            let resp = ui.push_id(("tree-module-row", g, r), |ui| tree_row(ui, t, None, &row.label, &row.value, selected)).inner;
            if resp.clicked() {
                open = Some(row);
            }
        }
    }
    if let Some(row) = open {
        app.open_command(row.cmd);
        if app.panel().is_some_and(|p| p.cmd == row.cmd) {
            for (k, v) in row.sel {
                app.form_select(&k, v);
            }
        }
    }
    if crate::forms::componenti::tree(app).is_empty() {
        tree_group(ui, t, "cog", lang.t("components"), false);
        let phase = format!("{} U3", lang.t("phase"));
        let r = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover()).0;
        ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, phase, theme::font(size::FONT_SMALL), t.text_dim);
    }
}

fn tree_group(ui: &mut Ui, t: &Tokens, icon: &str, label: &str, open: bool) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, if open { "▾" } else { "▸" }, theme::font(10.0), t.text_dim);
    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 24.0, r.center().y), vec2(14.0, 14.0)), icon, t.icon);
    ui.painter().text(pos2(r.left() + 38.0, r.center().y), Align2::LEFT_CENTER, label, theme::font_semibold(size::FONT_LABEL), t.text);
    r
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
        let w = ui.painter().layout_no_wrap(l.to_owned(), theme::font_semibold(size::FONT_SMALL), t.accent).size().x;
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, l, theme::font_semibold(size::FONT_SMALL), t.accent);
        x += w.max(8.0) + 6.0;
    }
    let value_w = ui.painter().layout_no_wrap(value.to_owned(), theme::font_medium(size::FONT_BODY), t.text).size().x;
    let clip = Rect::from_min_max(pos2(x, r.top()), pos2(r.right() - value_w - 12.0, r.bottom()));
    ui.painter().with_clip_rect(clip).text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, theme::font(size::FONT_BODY), t.text);
    ui.painter().text(pos2(r.right() - 6.0, r.center().y), Align2::RIGHT_CENTER, value, theme::font_medium(size::FONT_BODY), t.text_dim);
    resp
}
