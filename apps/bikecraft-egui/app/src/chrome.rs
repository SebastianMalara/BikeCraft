//! The dark application bar (quick actions, document tabs, command search, language,
//! theme, Settings), small dialogs (pending changes, unsaved changes on close or quit,
//! bikegeocalc link, About) and toasts.

use bikecraft_ui_kit::app_bar::{self, DocTab, TabAction};
use bikecraft_ui_kit::focus::Responsive;
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::toast::{self, Lead};
use bikecraft_ui_kit::{icons, widgets};
use egui::{Align2, Color32, CornerRadius, Frame, Galley, Id, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::sync::Arc;

use crate::app::{BikeCraftApp, Prompt, Screen, ToastKind, mac, now_ms};
use crate::commands::{self, Hit, WORKSPACES};
use crate::i18n::Lang;
use crate::io::Action;

fn action_id(command: &str) -> Id {
    Id::NULL.with(("app-action", command))
}

/// Desktop Settings and phone More actions share an id, so closing Settings
/// returns there even when the window changed size meanwhile.
fn settings_invoker() -> Id {
    Id::NULL.with("app-settings-invoker")
}

#[inline(never)]
fn bar_icon(ui: &Ui, id: Id, rect: Rect, icon: &str, tip: &str, enabled: bool, t: &bikecraft_ui_kit::Tokens) -> egui::Response {
    if enabled {
        return widgets::icon_button_id(ui, id, rect, icon, tip, t.app_bar_text, t.bar_highlight(22));
    }
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, tip));
    icons::paint(ui, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon, t.app_bar_dim.gamma_multiply(0.5));
    response
}

/// A command's label with its shortcut, for tooltips.
fn tip(app: &BikeCraftApp, ui: &Ui, id: &str) -> String {
    let Some(c) = commands::find(id) else { return id.to_string() };
    match c.shortcut {
        Some(s) => format!("{} ({})", c.label(app.lang()), s.text(mac(ui.ctx()))),
        None => c.label(app.lang()).to_string(),
    }
}

/// Below this width the bar turns compact: search folds into an icon over the tabs
/// and icon buttons tighten to 26 pt.
pub const COMPACT_BAR: f32 = 700.0;
/// Below this width (phones) Save, Undo, Redo, Search and Theme stay one tap away
/// while Open, Save as template, Language and Settings live in a labelled overflow menu
/// so the active project tab keeps >= 80 pt even with multiple projects open.
pub const PHONE_BAR: f32 = 480.0;
const PHONE_QUICK: &[&str] = &["save", "undo", "redo"];
const BAR_GAP: f32 = 2.0;
const PHONE_PAD: f32 = 4.0;
const PHONE_BRAND: f32 = 18.0;
const PHONE_DIVIDER: f32 = 6.0;
const COMPACT_BUTTON: f32 = 26.0;

fn phone_slots(width: f32, projects: usize, was_picker_only: bool) -> (bool, bool) {
    let cell = COMPACT_BUTTON + BAR_GAP;
    let fixed = 3.0 * cell + 2.0 * PHONE_PAD + PHONE_DIVIDER + BAR_GAP;
    let full = fixed + PHONE_BRAND + PHONE_QUICK.len() as f32 * cell + app_bar::minimum_strip_width(projects, false);
    let picker_only = width < full + if was_picker_only { 4.0 } else { 0.0 };
    let brand = !picker_only || width >= fixed + PHONE_BRAND + app_bar::minimum_strip_width(projects, true);
    (picker_only, brand)
}

pub fn app_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, t.app_bar);
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.app_bar_line));
    let cy = rect.center().y;
    let compact = rect.width() < COMPACT_BAR;
    let phone = rect.width() < PHONE_BAR;
    let picker_id = Id::NULL.with("toolbar-picker-only");
    let was_picker_only = ui.data(|d| d.get_temp::<bool>(picker_id)).unwrap_or(false);
    let (picker_only, brand) = if phone { phone_slots(rect.width(), app.docs.len(), was_picker_only) } else { (false, true) };
    ui.data_mut(|d| d.insert_temp(picker_id, picker_only));
    let mut focus = Responsive::new(ui, Id::NULL.with("toolbar-focus"));
    let anchor = if phone { settings_invoker() } else { action_id("open") };
    let mut x = rect.left()
        + if phone {
            PHONE_PAD
        } else if compact {
            6.0
        } else {
            10.0
        };
    // Brand: a generic bike glyph from the open icon set and the word mark (dropped on
    // narrow windows to leave the room to the tabs).
    let brand_icon = if phone { 16.0 } else { 18.0 };
    if brand {
        icons::paint(ui, Rect::from_center_size(pos2(x + brand_icon / 2.0, cy), vec2(brand_icon, brand_icon)), "bike", t.accent);
        x += if phone { PHONE_BRAND } else { 24.0 };
    }
    if rect.width() >= 1200.0 {
        let g = ui.painter().layout_no_wrap("BikeCraft".into(), theme::font_semibold(size::FONT_SUBTITLE), t.app_bar_text);
        let gw = g.size().x;
        ui.painter().galley(pos2(x, cy - g.size().y / 2.0), g, t.app_bar_text);
        x += gw + 10.0;
    }
    let b = if compact { COMPACT_BUTTON } else { 30.0 };
    let gap = BAR_GAP;
    let cell = |x: f32| Rect::from_min_size(pos2(x, cy - b / 2.0), vec2(b, b));
    let quick: &[&str] = if phone { PHONE_QUICK } else { &["open", "save", "undo", "redo"] };
    for &id in quick.iter().filter(|_| !picker_only) {
        let c = commands::find(id).expect("app command");
        let enabled = app.enabled(c.when);
        let response = bar_icon(ui, action_id(id), cell(x), c.icon, &tip(app, ui, id), enabled, &t);
        focus.control(&response);
        if response.clicked() {
            app.run_command(id, &ui.ctx().clone());
        }
        x += b + gap;
    }
    if !phone && app.screen == Screen::Work && app.has_doc() {
        let menu = widgets::icon_button_id(
            ui,
            action_id("templates"),
            cell(x),
            "chevron-down",
            lang.t("template_project_menu"),
            t.app_bar_text,
            t.bar_highlight(22),
        );
        project_menu(app, &menu, &mut focus);
        x += b + gap;
    }
    let div_pad = if phone { 2.0 } else { 4.0 };
    ui.painter().vline(x + div_pad, cy - 9.0..=cy + 9.0, Stroke::new(1.0, t.app_bar_line));
    let tabs_left = x + if phone { PHONE_DIVIDER } else { 10.0 };

    // Right side, right to left: phone overflow menu (or Settings/Theme/Language) and Search.
    let mut r = rect.right() - if phone { PHONE_PAD } else { 6.0 };
    if phone {
        let displaced: &[&str] = if picker_only { &["save", "undo", "redo", "close_tab"] } else { &[] };
        phone_overflow_menu(app, ui, cell(r - b), displaced, &mut focus);
        r -= b + gap;
        if theme_button(ui, cell(r - b), lang, &t) {
            app.send(Action::ToggleTheme);
        }
        r -= b + gap;
    } else {
        let response = bar_icon(ui, settings_invoker(), cell(r - b), "settings", &tip(app, ui, "settings"), true, &t);
        focus.control_as(&response, action_id("settings"));
        if response.clicked() {
            response.request_focus();
            app.dialog_opener(response.id);
            app.send(Action::Settings);
        }
        r -= b + gap;
        if theme_button(ui, cell(r - b), lang, &t) {
            app.send(Action::ToggleTheme);
        }
        r -= b + gap;
        r = language_button(app, ui, r, cy, compact, &mut focus) - if compact { 4.0 } else { 8.0 };
    }
    if compact {
        // The search icon opens the field over the tabs; it folds back once it
        // loses focus with nothing typed.
        let id = Id::NULL.with("command-search");
        let asked_id = Id::NULL.with("command-search-open");
        let asked = ui.data(|d| d.get_temp::<bool>(asked_id)).unwrap_or(false);
        if asked || ui.memory(|m| m.has_focus(id)) || !app.search.is_empty() {
            if asked {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let search = Rect::from_min_max(pos2(tabs_left, cy - 12.0), pos2(r, cy + 12.0));
            search_field(app, ui, search, compact);
            if ui.memory(|m| m.has_focus(id)) {
                ui.data_mut(|d| d.remove::<bool>(asked_id));
            }
            app.probe.doc_tabs.clear();
            focus.finish(ui, Some(anchor), rect, phone, was_picker_only != picker_only);
            return;
        }
        if bar_icon(ui, action_id("search"), cell(r - b), "search", lang.t("search"), true, &t).clicked() {
            ui.data_mut(|d| d.insert_temp(asked_id, true));
        }
        r -= b + if phone { 4.0 } else { 6.0 };
    } else {
        let search_w = ((r - tabs_left) * 0.3).clamp(150.0, 260.0);
        let search = Rect::from_min_max(pos2(r - search_w, cy - 12.0), pos2(r, cy + 12.0));
        search_field(app, ui, search, compact);
        r = search.left() - 12.0;
    }

    // Document tabs between the quick actions and the search.
    let names: Vec<String> = app.docs.iter().map(|d| crate::project_windows::tab_name(d, lang)).collect();
    let tabs: Vec<DocTab> = app.docs.iter().zip(&names).map(|(d, n)| DocTab { name: n, dirty: d.dirty(), id: d.id }).collect();
    let strip = app_bar::Strip {
        tabs: &tabs,
        selected: (app.screen == Screen::Work && app.has_doc()).then_some(app.active),
        picker_only,
        labels: app_bar::Labels {
            home: lang.t("home"),
            new: lang.t("new_tab"),
            close: lang.t("close_tab"),
            unsaved: lang.t("unsaved"),
            more: lang.t("open_projects"),
        },
    };
    let area = Rect::from_min_max(pos2(tabs_left, rect.top()), pos2(r, rect.bottom()));
    let (actions, drawn) = app_bar::show(ui, &strip, area);
    if let Some(close) = &drawn.active_close {
        focus.control_as(close, action_id("close_tab"));
    }
    focus.finish(ui, Some(anchor), rect, phone, was_picker_only != picker_only);
    app.probe.doc_tabs = drawn.tabs;
    for a in actions {
        match a {
            TabAction::Home => app.request_home_tab(),
            TabAction::Select(i) => app.switch_to(i),
            TabAction::Close(i) => app.request_close(i),
            TabAction::New => app.send(Action::New),
        }
    }
}

fn theme_button(ui: &Ui, rect: Rect, lang: Lang, tokens: &bikecraft_ui_kit::Tokens) -> bool {
    bar_icon(ui, action_id("theme"), rect, if tokens.dark { "sun" } else { "moon" }, lang.t("theme_toggle"), true, tokens).clicked()
}

#[inline(never)]
fn menu_row(ui: &mut Ui, t: &bikecraft_ui_kit::Tokens, icon: &str, label: &str, selected: bool, hint: &str) -> egui::Response {
    let font = if selected { theme::font_semibold(size::FONT_BODY) } else { theme::font_medium(size::FONT_BODY) };
    let row_w = ui.available_width().max(180.0);
    let galley = ui.painter().layout(label.to_owned(), font, t.text, (row_w - if hint.is_empty() { 38.0 } else { 128.0 }).max(80.0));
    let row_h = (galley.size().y + 12.0).max(32.0);
    let (r, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label));
    if selected || resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), if selected { t.accent_soft } else { t.hover });
    }
    if resp.has_focus() || resp.hovered() {
        ui.painter().rect_stroke(r.shrink(1.0), CornerRadius::same(size::RADIUS_MD), Stroke::new(2.0, t.accent), StrokeKind::Inside);
    }
    icons::paint(
        ui,
        Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(16.0, 16.0)),
        icon,
        if selected { t.accent } else { t.icon },
    );
    ui.painter().galley(pos2(r.left() + 30.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    if !hint.is_empty() {
        ui.painter().text(r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, hint, theme::font(size::FONT_SMALL), t.text_dim);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn project_menu(app: &mut BikeCraftApp, menu: &egui::Response, focus: &mut Responsive) {
    focus.control(menu);
    let ctx = &menu.ctx;
    let lang = app.lang();
    let t = app.tokens;
    let key = menu.id.with("imports");
    let mut imports = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or_default();
    let popup = egui::Popup::menu(menu).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let popup_id = popup.get_id();
    let open = widgets::show_menu(popup, &mut |ui| {
        ui.set_width(344.0_f32.min(ctx.content_rect().width() - 32.0));
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if escape && !imports {
            ui.close();
            menu.request_focus();
        }
        ui.set_max_height((ctx.content_rect().bottom() - menu.rect.bottom() - 32.0).max(64.0));
        widgets::scroll_menu(ui, menu.id, egui::ScrollArea::vertical(), &mut |ui| {
            let entries = [
                ("save_as", "save_as"),
                ("import", "import"),
                ("templates", "template_save_menu"),
                ("archive", "revisions"),
                ("share", "share.entry"),
                ("close_tab", "close_tab"),
            ];
            for (id, label) in entries {
                if id == "close_tab" {
                    ui.separator();
                }
                let c = commands::find(id).unwrap();
                let mut hint = c.shortcut.map(|s| s.text(mac(ctx))).unwrap_or_default();
                if id == "import" {
                    hint.push_str(if imports { "  ▴" } else { "  ▾" });
                }
                let row = menu_row(ui, &t, c.icon, lang.t(label), false, &hint);
                focus.item(&row, action_id(id));
                if id == "import" {
                    if escape && imports {
                        imports = false;
                        row.request_focus();
                    } else if row.clicked() {
                        imports = !imports;
                    }
                    ctx.accesskit_node_builder(row.id, |n| n.set_expanded(imports));
                    if imports {
                        ui.indent(key, |ui| {
                            for (label, action) in [
                                ("import_bgc_file", Some(Action::ImportBikegeocalc)),
                                ("import_bgc_link", None),
                                ("import_bcad", Some(Action::ImportBcad)),
                                ("import_csv", Some(Action::ImportCsv)),
                            ] {
                                let row =
                                    menu_row(ui, &t, if action.is_none() { "keyboard" } else { "file-input" }, lang.t(label), false, "");
                                focus.item(&row, menu.id);
                                if row.clicked() {
                                    app.dialog_opener(menu.id);
                                    if let Some(action) = action {
                                        app.run(action, ctx);
                                    } else {
                                        app.link_dialog = Some(String::new());
                                    }
                                    ui.close();
                                }
                            }
                        });
                    }
                } else if row.clicked() {
                    ui.close();
                    app.dialog_opener(menu.id);
                    app.run_command(id, ctx);
                }
            }
        });
    });
    if open {
        focus.popup(popup_id);
    }
    ctx.data_mut(|d| d.insert_temp(key, open && imports));
    ctx.accesskit_node_builder(menu.id, |n| n.set_expanded(open));
}

/// Phone top-bar overflow menu: Open, Save as template, Language (6 languages) and Settings.
fn phone_overflow_menu(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, quick: &[&'static str], focus: &mut Responsive) {
    let t = app.tokens;
    let lang = app.lang();
    let trigger = widgets::icon_button_id(
        ui,
        settings_invoker(),
        rect,
        "chevron-down",
        lang.t("phone_bar.menu"),
        t.app_bar_text,
        t.bar_highlight(22),
    );
    focus.control_as(&trigger, action_id("phone-more"));
    let trigger_id = trigger.id;
    let screen = ui.ctx().content_rect();
    let max_w = (screen.width() - 24.0).clamp(200.0, 260.0);
    let max_h = (screen.height() - rect.bottom() - 24.0).clamp(180.0, 420.0);
    let menu_row = |ui: &mut Ui, icon: &str, label: &str, selected: bool| menu_row(ui, &t, icon, label, selected, "");
    let mut chosen: Option<Action> = None;
    let mut quick_command = None;
    let mut open_templates = false;
    let open = widgets::show_menu(egui::Popup::menu(&trigger), &mut |ui| {
        ui.set_min_width(200.0_f32.min(max_w));
        ui.set_max_width(max_w);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.close();
            ui.memory_mut(|m| m.request_focus(trigger_id));
        }
        let scroll = egui::ScrollArea::vertical().id_salt("phone-bar-overflow").max_height(max_h).auto_shrink([false, true]);
        widgets::scroll_menu(ui, trigger_id, scroll, &mut |ui| {
            let row = menu_row(ui, "folder-open", lang.t("open"), false);
            focus.item(&row, action_id("open"));
            if row.clicked() {
                chosen = Some(Action::Open);
                ui.close();
            }
            for &id in quick {
                let c = commands::find(id).expect("app command");
                if ui
                    .add_enabled_ui(app.enabled(c.when), |ui| {
                        let row = menu_row(ui, c.icon, c.label(lang), false);
                        focus.item(&row, action_id(id));
                        row.clicked()
                    })
                    .inner
                {
                    quick_command = Some(id);
                    ui.close();
                }
            }
            if app.screen == Screen::Work && app.has_doc() {
                let row = menu_row(ui, "layout-template", lang.t("template_save_menu"), false);
                focus.item(&row, action_id("templates"));
                if row.clicked() {
                    open_templates = true;
                    ui.close();
                }
            }
            let row = menu_row(ui, "settings", lang.t("settings"), false);
            focus.item(&row, action_id("settings"));
            if row.clicked() {
                chosen = Some(Action::Settings);
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new(lang.t("language_menu")).size(size::FONT_SMALL).color(t.text_dim));
            for l in Lang::ALL {
                let row = menu_row(ui, if l == lang { "check" } else { "languages" }, l.native_name(), l == lang);
                focus.item(&row, Id::NULL.with("app-lang"));
                if row.clicked() {
                    chosen = Some(Action::SetLang(l));
                    ui.close();
                    ui.memory_mut(|m| m.request_focus(trigger_id));
                }
            }
        });
    });
    if open {
        if trigger.clicked() {
            trigger.request_focus();
            focus.control_as(&trigger, action_id("phone-more"));
        }
        focus.popup(egui::Popup::default_response_id(&trigger));
    }
    ui.ctx().accesskit_node_builder(trigger.id, |n| n.set_expanded(open));
    if open_templates {
        app.dialog_opener(trigger_id);
        app.open_templates();
    } else if let Some(id) = quick_command {
        app.run_command(id, ui.ctx());
    } else if let Some(action) = chosen {
        if matches!(action, Action::Settings) {
            trigger.request_focus();
            app.dialog_opener(trigger_id);
        }
        app.send(action);
    }
}

/// The interface language as a short code with a menu of the six languages; returns
/// the left edge it used.
fn language_button(app: &mut BikeCraftApp, ui: &mut Ui, right: f32, cy: f32, compact: bool, focus: &mut Responsive) -> f32 {
    let t = app.tokens;
    let lang = app.lang();
    let w = if compact { 38.0 } else { 46.0 };
    let rect = Rect::from_min_max(pos2(right - w, cy - 12.0), pos2(right, cy + 12.0));
    let resp = ui.interact(rect, Id::NULL.with("app-lang"), Sense::click());
    focus.control(&resp);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, lang.t("language_menu")));
    ui.painter().rect(
        rect,
        CornerRadius::same(size::RADIUS_MD),
        t.bar_highlight(if resp.hovered() { 22 } else { 10 }),
        Stroke::new(1.0, t.app_bar_line),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center() - vec2(5.0, 0.0),
        Align2::CENTER_CENTER,
        lang.code().to_uppercase(),
        theme::font_semibold(size::FONT_CAPTION),
        t.app_bar_text,
    );
    icons::paint(ui, Rect::from_center_size(pos2(rect.right() - 10.0, cy), vec2(10.0, 10.0)), "chevron-down", t.app_bar_dim);
    let resp = resp.on_hover_text(lang.t("language_menu"));
    let open = widgets::show_menu(egui::Popup::menu(&resp), &mut |ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| n.set_role(egui::Role::ListBox));
        ui.set_min_width(160.0);
        for l in Lang::ALL {
            let option = ui.selectable_label(l == lang, l.native_name());
            focus.item(&option, resp.id);
            crate::a11y::option(&option, l == lang);
            if option.clicked() {
                app.send(Action::SetLang(l));
                ui.close();
                resp.request_focus();
            }
        }
    });
    if open {
        focus.popup(egui::Popup::default_response_id(&resp));
    }
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_value(lang.native_name());
        n.set_expanded(open);
    });
    rect.left()
}

/// Where a search hit lives, shown after its label.
fn place(hit: &Hit, lang: Lang) -> String {
    match hit {
        Hit::Command(c) => match commands::workspace_of(c.env) {
            Some(wi) => format!("{} › {}", lang.t(&format!("ws_{}", WORKSPACES[wi].id)), lang.t(&format!("tab.{}", c.tab))),
            None => lang.t("app_place").to_string(),
        },
        Hit::Tab(wi, _) => format!("{} › {}", lang.t(&format!("ws_{}", WORKSPACES[*wi].id)), lang.t("search_tab")),
        Hit::Setting(_) => lang.t("search_setting").to_string(),
    }
}

fn hit_label(hit: &Hit, lang: Lang) -> (&'static str, &'static str) {
    match hit {
        Hit::Command(c) => (c.label(lang), c.icon),
        Hit::Tab(wi, ti) => {
            let tab = commands::tabs(WORKSPACES[*wi].env)[*ti];
            (lang.t(&format!("tab.{tab}")), WORKSPACES[*wi].icon)
        }
        Hit::Setting(p) => (lang.t(p.key()), p.icon()),
    }
}

/// A search result's row, `width` wide: its height, and where its name and its
/// place go, from the row's top left. They share a line while they fit; the name
/// wins it, and the place goes below.
fn hit_row(ui: &Ui, width: f32, label: &str, place: &str, ink: Color32, dim: Color32) -> (f32, [(Pos2, Arc<Galley>); 2]) {
    let wide = width - 38.0;
    let name = ui.painter().layout(label.to_owned(), theme::font_medium(size::FONT_BODY), ink, wide);
    let place = ui.painter().layout(place.to_owned(), theme::font(size::FONT_SMALL), dim, wide);
    let (n, p) = (name.size(), place.size());
    if name.rows.len() == 1 && place.rows.len() == 1 && n.x + 12.0 + p.x <= wide {
        return (28.0, [(pos2(30.0, 14.0 - n.y / 2.0), name), (pos2(width - 8.0 - p.x, 14.0 - p.y / 2.0), place)]);
    }
    (n.y + p.y + 10.0, [(pos2(30.0, 4.0), name), (pos2(30.0, 6.0 + n.y), place)])
}

fn search_field(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect, compact: bool) {
    let t = app.tokens;
    let lang = app.lang();
    let id = Id::NULL.with("command-search");
    let focused = ui.memory(|m| m.has_focus(id));
    ui.painter().rect(
        rect,
        CornerRadius::same(size::RADIUS_MD),
        t.bar_highlight(if focused { 26 } else { 14 }),
        Stroke::new(1.0, if focused { t.accent } else { t.app_bar_line }),
        StrokeKind::Inside,
    );
    icons::paint(ui, Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(13.0, 13.0)), "search", t.app_bar_dim);
    let row_h = ui.fonts_mut(|f| f.row_height(&theme::font(size::FONT_BODY)));
    let inner = Rect::from_min_max(
        pos2(rect.left() + 26.0, rect.center().y - row_h / 2.0),
        pos2(rect.right() - 6.0, rect.center().y + row_h / 2.0),
    );
    // Arrow keys move the highlighted result; read them before the text field sees them.
    let sel_id = Id::NULL.with("command-search-selected");
    let mut selected: usize = ui.data(|d| d.get_temp(sel_id)).unwrap_or(0);
    let (down, up, enter) = if focused {
        ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.key_pressed(egui::Key::Enter),
            )
        })
    } else {
        (false, false, false)
    };
    let edit = egui::TextEdit::singleline(&mut app.search)
        .id(id)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .text_color(t.app_bar_text)
        .hint_text(RichText::new(lang.t("search")).color(t.app_bar_dim))
        .font(theme::font(size::FONT_BODY))
        .desired_width(inner.width());
    // The app bar is dark in both themes: use its own text colours here, or the light
    // theme's dark text (and the hint derived from it) would be painted dark on dark.
    let resp = ui
        .scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.visuals_mut().override_text_color = Some(t.app_bar_text);
            ui.visuals_mut().weak_text_color = Some(t.app_bar_dim);
            ui.add(edit).accessible_name(lang.t("search"))
        })
        .inner;
    if resp.changed() {
        selected = 0;
    }
    // Search also matches English command labels in every language.
    if resp.gained_focus() || resp.changed() {
        crate::i18n::ensure_loaded(crate::i18n::Lang::En, ui.ctx());
    }
    let results = commands::search(&app.search, lang, 10);
    let area = Id::NULL.with("search-results");
    let hit_id = |hit: &Hit| match hit {
        Hit::Command(c) => area.with(c.id),
        Hit::Setting(p) => area.with(p.key()),
        Hit::Tab(w, t) => area.with((*w, *t)),
    };
    let focus = ui.memory(|m| m.focused());
    let in_results = results.iter().position(|hit| Some(hit_id(hit)) == focus);
    if let Some(i) = in_results {
        selected = i;
    }
    // Keep the popup alive between pointer press (editor blur) and release.
    let was_open = egui::Popup::is_id_open(ui.ctx(), area);
    let pressed = was_open
        && ui.memory(|m| m.area_rect(area)).is_some_and(|r| {
            ui.input(|i| (i.pointer.any_down() || i.pointer.any_released()) && i.pointer.interact_pos().is_some_and(|p| r.contains(p)))
        });
    let mut open = (focused || resp.has_focus() || in_results.is_some() || pressed) && !app.search.trim().is_empty();
    if was_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.search.clear();
        resp.surrender_focus();
        ui.ctx().request_repaint();
        open = false;
    }
    ui.ctx().accesskit_node_builder(id, |n| n.set_expanded(open));
    if !open {
        // A blurred compact editor would otherwise keep covering the document tabs.
        if compact && !resp.has_focus() {
            app.search.clear();
        }
        egui::Popup::close_id(ui.ctx(), area);
        ui.data_mut(|d| d.insert_temp(sel_id, 0usize));
        return;
    }
    if !results.is_empty() {
        if down {
            selected = (selected + 1) % results.len();
        }
        if up {
            selected = (selected + results.len() - 1) % results.len();
        }
        selected = selected.min(results.len() - 1);
    }
    ui.data_mut(|d| d.insert_temp(sel_id, selected));
    let mut chosen = None;
    let mac = mac(ui.ctx());
    let width = rect.width().max(380.0).min((ui.ctx().content_rect().width() - 16.0).max(200.0));
    let left = (rect.right() - width).max(8.0);
    // Give this foreground area first refusal on Escape in BikeCraftApp::shortcuts.
    egui::Popup::open_id(ui.ctx(), area);
    egui::Area::new(area).role(egui::Role::Group).order(egui::Order::Foreground).fixed_pos(pos2(left, rect.bottom() + 4.0)).show(
        ui.ctx(),
        |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(width - 12.0);
                if results.is_empty() {
                    ui.label(RichText::new(lang.t("search_none")).color(t.text_dim));
                }
                // Two-line rows can pass the bottom of a phone: the list then scrolls.
                let room = ui.ctx().content_rect().bottom() - rect.bottom() - 24.0;
                egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
                    for (i, hit) in results.iter().enumerate() {
                        let (label, icon) = hit_label(hit, lang);
                        let enabled = match hit {
                            Hit::Command(c) => app.enabled(c.when),
                            Hit::Tab(..) => app.has_doc(),
                            Hit::Setting(_) => true,
                        };
                        let ink = if enabled { t.text } else { t.text_dim };
                        let mut right = place(hit, lang);
                        if let Hit::Command(c) = hit {
                            if let Some(s) = c.shortcut {
                                right.push_str("   ");
                                right.push_str(&s.text(mac));
                            }
                        }
                        if !enabled {
                            right.push_str(" · ");
                            right.push_str(lang.t("unavailable"));
                        }
                        let width = ui.available_width();
                        let dim = if i == selected { t.text } else { t.text_dim };
                        let (height, texts) = hit_row(ui, width, label, &right, ink, dim);
                        let (_, r) = ui.allocate_space(vec2(width, height));
                        let resp = ui.interact(r, hit_id(hit), if enabled { Sense::click() } else { Sense::hover() });
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
                        if i == selected || resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(size::RADIUS_MD),
                                if i == selected { t.accent_soft } else { t.hover },
                            );
                        }
                        let line = texts[0].0.y + texts[0].1.rows[0].height() / 2.0;
                        icons::paint(ui, Rect::from_center_size(r.min + vec2(14.0, line), vec2(14.0, 14.0)), icon, ink);
                        for (at, text) in texts {
                            ui.painter().galley(r.min + at.to_vec2(), text, ink);
                        }
                        if i == selected && (up || down) {
                            resp.scroll_to_me(None);
                        }
                        ui.ctx().accesskit_node_builder(resp.id, |n| {
                            n.set_description(right.clone());
                            n.set_selected(i == selected);
                        });
                        if (resp.clicked() || (enter && i == selected)) && enabled {
                            chosen = Some(*hit);
                        }
                    }
                });
            });
        },
    );
    if enter && chosen.is_none() {
        resp.request_focus();
    }
    if let Some(hit) = chosen {
        egui::Popup::close_id(ui.ctx(), area);
        app.dialog_opener(id);
        app.search.clear();
        ui.memory_mut(|m| m.surrender_focus(id));
        let ctx = ui.ctx().clone();
        match hit {
            Hit::Command(c) => app.run_command(c.id, &ctx),
            Hit::Tab(wi, ti) => {
                if app.has_doc() {
                    app.set_workspace(wi);
                    app.tabs[wi] = ti;
                    app.screen = Screen::Work;
                }
            }
            Hit::Setting(p) => {
                app.settings_page = p;
                app.settings_open = true;
            }
        }
    }
}

pub(crate) fn modal_title(ui: &mut Ui, text: &str) {
    let title = ui.label(RichText::new(text).font(theme::font_semibold(size::FONT_HEADING)));
    crate::a11y::heading(ui, &title, text);
}

/// A dialog up to `width` wide that fits any window: its text wraps and scrolls, and its
/// buttons stay in view, one under the other when they do not fit side by side.
/// Returns the button clicked and the dialog's place.
#[inline(never)]
pub(crate) fn show_dialog(
    ctx: &egui::Context,
    name: &str,
    width: f32,
    actions: widgets::Actions,
    reason: Option<(&str, bool)>,
    body: &mut dyn FnMut(&mut Ui),
) -> (Option<usize>, Rect) {
    show_dialog_hint(ctx, name, width, actions, reason, None, body)
}

pub(crate) fn show_dialog_hint(
    ctx: &egui::Context,
    name: &str,
    width: f32,
    actions: widgets::Actions,
    reason: Option<(&str, bool)>,
    hint: Option<&str>,
    body: &mut dyn FnMut(&mut Ui),
) -> (Option<usize>, Rect) {
    // The frame of the dialog and a margin around it.
    let room = ctx.content_rect().size() - vec2(36.0, 36.0);
    let mut clicked = None;
    let modal = egui::Modal::new(Id::NULL.with(name)).show(ctx, |ui| {
        let width = width.min(room.x);
        ui.set_width(width);
        ui.set_max_height(room.y);
        crate::settings::show_scroll_thumb(ui.style_mut());
        let (height, stacked) = widgets::actions_height(ui, width, actions);
        let t = theme::tokens(ctx);
        let is_err = reason.is_some_and(|(_, is_err)| is_err);
        let reason_color = if is_err { t.error } else { t.text_dim };
        let sp = ui.spacing().item_spacing.y;
        let small_font = theme::font(size::FONT_SMALL);
        // F2: match main's `RichText::new(e).color(t.error)` font (`TextStyle::Body`, FONT_LABEL).
        let body_font = egui::TextStyle::Body.resolve(ui.style());
        let small_line_h = ui.fonts_mut(|f| f.row_height(&small_font));
        let hint_galley = hint.map(|text| ui.painter().layout(text.to_owned(), small_font.clone(), t.text_dim, width));
        let hint_room = hint_galley.as_ref().map_or(0.0, |g| g.size().y + 4.0 + sp);
        let max_reason_h = (small_line_h * 4.0).min((room.y - height - hint_room - 64.0).max(0.0));
        let (reason_galley, reason_overflow) = match reason {
            Some((text, _)) => {
                // S3: short refusals use body size like main; compact small size stays for
                // non-error hints ("Choose at least one row.") and truncated long refusals.
                let primary_font = if is_err { body_font } else { small_font.clone() };
                let full = ui.painter().layout(text.to_owned(), primary_font, reason_color, width);
                if full.size().y <= max_reason_h {
                    (Some(full), None)
                } else {
                    let mut job = egui::text::LayoutJob::simple(text.to_owned(), small_font, reason_color, width);
                    job.wrap.max_rows = (max_reason_h / small_line_h.max(1.0)).floor().max(1.0) as usize;
                    job.wrap.overflow_character = Some('…');
                    let short = ui.fonts_mut(|f| f.layout_job(job));
                    (Some(short), Some(text))
                }
            }
            None => (None, None),
        };
        let reason_room = reason_galley.as_ref().map_or(0.0, |g| g.size().y + 6.0 + sp);
        let scroll = egui::ScrollArea::vertical()
            .max_height((room.y - height - reason_room - hint_room - 12.0 - 2.0 * sp).max(0.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, true]);
        widgets::scroll_body(ui, scroll, &mut |ui| {
            body(ui);
            if let Some(full_text) = reason_overflow {
                ui.add_space(6.0);
                ui.add(egui::Label::new(egui::RichText::new(full_text).size(size::FONT_SMALL).color(reason_color)).wrap());
            }
        });
        if let Some(galley) = reason_galley {
            ui.add_space(6.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
            ui.painter().galley(rect.min, galley, reason_color);
            if let Some((text, _)) = reason {
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
                // F3: omit hover tooltip on shortened long refusals so it never covers buttons.
                if reason_overflow.is_none() {
                    resp.on_hover_text(text);
                }
            }
        }
        if let Some(galley) = hint_galley {
            ui.add_space(4.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
            ui.painter().galley(rect.min, galley, t.text_dim);
            if let Some(text) = hint {
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
            }
        }
        ui.add_space(12.0);
        clicked = widgets::dialog_actions(ui, stacked, actions, reason.map(|(text, _)| text));
    });
    (clicked, modal.response.rect)
}

/// Pending-changes question, unsaved changes on close or quit, bikegeocalc link, About.
pub fn dialogs(app: &mut BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    let ctx = ui.ctx().clone();
    // While a change waits for the library's lock, the panel says so and the
    // destination waits with it: no question yet.
    if app.pending_cmd.is_some() && !app.pending_repair && !crate::forms::componenti::deferred::parked(app) {
        let actions = [
            (lang.t("apply"), widgets::Kind::Primary, true),
            (lang.t("discard"), widgets::Kind::Secondary, true),
            (lang.t("panel.stay"), widgets::Kind::Quiet, true),
        ];
        let skip = usize::from(app.check_typed(app.form().as_ref()));
        let (clicked, _) = show_dialog(&ctx, "pending", 360.0, &actions[skip..], None, &mut |ui| {
            modal_title(ui, lang.t("pending_title"));
            ui.add_space(6.0);
            ui.label(lang.t(if skip == 0 { "pending_body" } else { "p4.runInputs" }));
        });
        if let Some(i) = clicked {
            app.answer_pending([Some(true), Some(false), None][i + skip]);
        }
    }
    match app.prompt {
        Some(Prompt::Close(id)) => {
            let Some(i) = app.doc_index(id) else {
                app.prompt = None;
                return;
            };
            let name = app.docs[i].name(lang);
            let save_label =
                if app.docs[i].path.is_some() && cfg!(not(target_family = "wasm")) { lang.t("save") } else { lang.t("save_ellipsis") };
            let actions = [
                (save_label, widgets::Kind::Primary, true),
                (lang.t("dont_save"), widgets::Kind::Secondary, true),
                (lang.t("cancel"), widgets::Kind::Quiet, true),
            ];
            let (clicked, _) = show_dialog(&ctx, "close-doc", 400.0, &actions, None, &mut |ui| {
                modal_title(ui, &lang.f("close_title", &[("name", &name)]));
                ui.add_space(6.0);
                ui.label(lang.t("close_body"));
            });
            if let Some(clicked) = clicked {
                if clicked == 0 {
                    app.save_and_close(i, &ctx);
                } else if clicked == 1 {
                    app.close_doc(i);
                }
                app.prompt = None;
            }
        }
        Some(Prompt::Quit) => {
            let dirty: Vec<String> =
                app.docs.iter().enumerate().filter(|(i, _)| app.doc_needs_save_or_discard(*i)).map(|(_, d)| d.name(lang)).collect();
            if dirty.is_empty() {
                app.quit_now(&ctx);
                return;
            }
            let actions = [(lang.t("cancel"), widgets::Kind::Primary, true), (lang.t("quit_anyway"), widgets::Kind::Secondary, true)];
            let (clicked, _) = show_dialog(&ctx, "quit", 400.0, &actions, None, &mut |ui| {
                modal_title(ui, lang.t("quit_title"));
                ui.add_space(6.0);
                if dirty.len() == 1 {
                    ui.label(lang.f("quit_body_one", &[("name", &dirty[0])]));
                } else {
                    ui.label(lang.f("quit_body", &[("count", &dirty.len().to_string())]));
                    for n in &dirty {
                        ui.label(RichText::new(format!("• {n}")).color(app.tokens.text_dim));
                    }
                }
            });
            match clicked {
                Some(0) => app.prompt = None,
                Some(_) => app.quit_now(&ctx),
                None => {}
            }
        }
        None => {}
    }
    if let Some(mut link) = app.link_dialog.take() {
        let actions =
            [(lang.t("import_action"), widgets::Kind::Primary, !link.trim().is_empty()), (lang.t("cancel"), widgets::Kind::Quiet, true)];
        let (clicked, _) = show_dialog(&ctx, "bgc-link", 440.0, &actions, None, &mut |ui| {
            modal_title(ui, lang.t("paste_link"));
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut link).desired_width(f32::INFINITY).hint_text("https://…"))
                .accessible_name(lang.t("paste_link"));
        });
        match clicked {
            Some(0) => {
                let source = link.trim().to_string();
                app.review_bikegeocalc(bikecraft_host::bikegeocalc::Source::Link, source.clone(), &source);
            }
            Some(_) => {}
            None => app.link_dialog = Some(link),
        }
    }
    crate::forms::diagram::import_review(app, ui);
    if app.about_open {
        let (clicked, _) = show_dialog(&ctx, "about", 420.0, &[(lang.t("ok"), widgets::Kind::Primary, true)], None, &mut |ui| {
            let title = ui.label(RichText::new("BikeCraft").font(theme::font_semibold(size::FONT_PAGE_HEADING)));
            crate::a11y::heading(ui, &title, "BikeCraft");
            ui.label(env!("CARGO_PKG_VERSION"));
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t("about_credits")).size(size::FONT_BODY));
        });
        if clicked.is_some() {
            app.about_open = false;
        }
    }
}

/// Collect all actual occupied rectangles on this frame so toasts never cover panels,
/// moved/resized cards (including resize handles), floating windows, modals, expanded
/// bottom history tables, or the 2D | 3D switcher.
fn toast_obstacles(app: &BikeCraftApp, ui: &Ui) -> Vec<Rect> {
    let mut obs = Vec::new();
    if let Some(layout) = app.probe.layout.as_ref() {
        if let Some(tree) = layout.tree {
            obs.push(tree);
        }
        if let Some(params) = layout.params {
            let padded = if layout.params_mode == bikecraft_ui_kit::panels::ParamsMode::Floating {
                params.expand(bikecraft_ui_kit::panels::CARD_RESIZE_TARGET / 2.0)
            } else {
                params
            };
            obs.push(padded);
        }
    }
    if let Some(win) = app.probe.window {
        obs.push(win);
    }
    obs.extend(app.probe.overlays.iter().copied());
    // Also respect any active modal dialog in chrome.rs without altering its layout.
    let active_modals: [(&str, bool); 5] = [
        ("pending", app.pending_cmd.is_some()),
        ("close-doc", matches!(app.prompt, Some(Prompt::Close(_)))),
        ("quit", matches!(app.prompt, Some(Prompt::Quit))),
        ("bgc-link", app.link_dialog.is_some()),
        ("about", app.about_open),
    ];
    ui.ctx().memory(|m| {
        for (name, on) in active_modals {
            if on {
                if let Some(r) = m.area_rect(Id::NULL.with(name)) {
                    obs.push(r);
                }
            }
        }
    });
    if let Some(vb) = app.probe.view_bar {
        obs.push(vb);
    }
    if let Some(bar) = app.probe.bottom_bar {
        obs.push(bar);
    }
    obs
}

/// Find the clearest unobstructed zone inside `bounds` where the highest-priority toast's
/// final padded rectangle clears every obstacle, trimming `min.y` against obstacles above.
fn pick_toast_zone(ui: &Ui, bounds: Rect, preferred: Rect, first_item: &toast::Item, obstacles: &[Rect]) -> Option<Rect> {
    if bounds.width() < 140.0 || bounds.height() < 38.0 {
        return None;
    }
    let mut candidates: Vec<Rect> = Vec::new();
    let push = |list: &mut Vec<Rect>, r: Rect| {
        let r = r.intersect(bounds);
        if r.width() >= 140.0 && r.height() >= 38.0 {
            list.push(r);
        }
    };
    push(&mut candidates, preferred);
    // Lift preferred above any obstacle that overlaps its bottom-right footprint (e.g. 2D|3D bar).
    for o in obstacles {
        if o.top() > bounds.top() + 38.0 {
            push(&mut candidates, Rect::from_min_max(preferred.min, pos2(preferred.right(), o.top() - 8.0)));
        }
        if o.left() > bounds.left() + 140.0 {
            push(&mut candidates, Rect::from_min_max(bounds.min, pos2(o.left() - 8.0, bounds.bottom())));
        }
        if o.right() < bounds.right() - 140.0 {
            push(&mut candidates, Rect::from_min_max(pos2(o.right() + 8.0, bounds.top()), bounds.max));
        }
    }
    // Also test combinations: left of a side obstacle AND above view_bar/bottom obstacles.
    let base_len = candidates.len();
    for i in 0..base_len {
        let z = candidates[i];
        for o in obstacles {
            let w = toast::column_width(z);
            let h = toast::measure_height(ui, w, first_item);
            let r = Rect::from_min_max(pos2(z.right() - w, z.bottom() - h), pos2(z.right(), z.bottom()));
            if r.expand(4.0).intersects(*o) {
                if o.top() - 8.0 >= z.top() + h {
                    push(&mut candidates, Rect::from_min_max(z.min, pos2(z.right(), o.top() - 8.0)));
                }
                if o.left() - 8.0 >= z.left() + 140.0 {
                    push(&mut candidates, Rect::from_min_max(z.min, pos2(o.left() - 8.0, z.bottom())));
                }
                if o.right() + 8.0 <= z.right() - 140.0 {
                    push(&mut candidates, Rect::from_min_max(pos2(o.right() + 8.0, z.top()), z.max));
                }
            }
        }
    }
    // Top-right and top-center strips below the ribbon.
    let top_h = toast::measure_height(ui, toast::column_width(bounds), first_item);
    push(&mut candidates, Rect::from_min_max(bounds.min, pos2(bounds.right(), (bounds.top() + top_h + 2.0).min(bounds.bottom()))));
    let cx = bounds.center().x;
    let cw = toast::column_width(bounds);
    push(
        &mut candidates,
        Rect::from_min_max(
            pos2((cx - cw / 2.0).max(bounds.left()), bounds.top()),
            pos2((cx + cw / 2.0).min(bounds.right()), (bounds.top() + top_h + 2.0).min(bounds.bottom())),
        ),
    );
    for mut z in candidates {
        let w = toast::column_width(z);
        let h = toast::measure_height(ui, w, first_item);
        if z.height() < h || z.width() < w {
            continue;
        }
        let first_rect = Rect::from_min_max(pos2(z.right() - w, z.bottom() - h), pos2(z.right(), z.bottom()));
        if !bounds.contains_rect(first_rect) {
            continue;
        }
        if obstacles.iter().any(|o| o.intersects(first_rect.expand(4.0))) {
            continue;
        }
        // Trim `z.min.y` below any obstacle hovering above this column so stacked toasts stay clear too.
        let col_x = Rect::from_min_max(pos2(first_rect.left() - 4.0, z.top()), pos2(first_rect.right() + 4.0, first_rect.top()));
        for o in obstacles {
            if o.intersects(col_x) {
                z.min.y = z.min.y.max(o.bottom() + 8.0);
            }
        }
        if z.bottom() - z.top() >= h {
            return Some(z);
        }
    }
    None
}

/// Toasts placed clear of panels, moved cards, windows, modals, bottom bar and 2D|3D switcher;
/// four seconds, errors and Undo eight. When no clear zone exists, falls back to the interactive
/// bottom status strip (or pauses and preserves Errors + Undo while a modal owns input).
pub fn toasts(app: &mut BikeCraftApp, ui: &mut Ui) {
    let now = now_ms();
    let life = |t: &crate::app::Toast| if t.kind == ToastKind::Error || t.undo.is_some() { 8000.0 } else { 4000.0 };
    app.toasts.retain(|t| t.paused_at.unwrap_or(now) - t.at < life(t));
    if app.toasts.is_empty() {
        return;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    let screen = ui.ctx().content_rect();
    let inset = 48.0_f32;
    #[cfg(target_family = "wasm")]
    let inset = inset.max(crate::selfhost::toast_inset() / ui.ctx().zoom_factor());
    let top = app.probe.canvas.map_or(screen.top() + size::APP_BAR_HEIGHT + 8.0, |c| c.top() + 8.0);
    let mut bottom = screen.bottom() - inset;
    if let Some(bar) = app.probe.bottom_bar {
        bottom = bottom.min(bar.top() - 8.0);
    }
    let bounds = Rect::from_min_max(pos2(screen.left() + 8.0, top), pos2(screen.right() - 8.0, bottom));
    let preferred = app.probe.layout.as_ref().map_or(bounds, |layout| bounds.intersect(layout.free.shrink(8.0)));
    let active = app.docs.get(app.active).map(|d| d.id);
    let lang = app.lang();
    let items: Vec<toast::Item> = app
        .toasts
        .iter()
        .map(|t| toast::Item {
            text: &t.text,
            lead: match t.kind {
                ToastKind::Info => Lead::Info,
                ToastKind::Success => Lead::Done,
                ToastKind::Warning => Lead::Warning,
                ToastKind::Error => Lead::Error,
            },
            left: (1.0 - (t.paused_at.unwrap_or(now) - t.at) / life(t)) as f32,
            action: t.undo.filter(|&id| active == Some(id) && app.drag.is_none()).map(|_| lang.t(t.undo_label.unwrap_or("undo"))),
        })
        .collect();
    // Priority order: newest Error and Undo-bearing toasts first, then newest Info/Done.
    let mut order: Vec<usize> = (0..items.len()).rev().collect();
    order.sort_by_key(|&i| {
        let urgent = matches!(items[i].lead, Lead::Warning | Lead::Error) || items[i].action.is_some();
        if urgent { 0u8 } else { 1u8 }
    });

    let modal_active = ui.ctx().memory(|m| m.top_modal_layer().is_some());
    let obstacles = toast_obstacles(app, ui);
    let mut paused = vec![false; items.len()];
    let mut closed = None;

    if modal_active {
        // Active modal scrim makes lower-layer floating toasts inert: pause every queued toast
        // so Errors and Undo survive intact and return immediately on modal dismissal.
        paused.fill(true);
    } else if let Some(zone) = order.first().and_then(|&first| pick_toast_zone(ui, bounds, preferred, &items[first], &obstacles)) {
        let out = toast::column_ordered(ui, zone, &items, &order, lang.t("common.close"), |i| paused[i] = true);
        // Pause any queued toasts that did not fit in the height budget.
        for (i, p) in paused.iter_mut().enumerate() {
            if !out.shown.contains(&i) {
                *p = true;
            }
        }
        app.probe.toasts = out.rects;
        closed = out.closed;
    } else {
        // No clear floating canvas zone: pause queued toasts and use the interactive bottom
        // status strip on Work if unobstructed.
        paused.fill(true);
        if app.screen == Screen::Work {
            let bar_strip = Rect::from_min_max(pos2(screen.left(), screen.bottom() - bikecraft_ui_kit::history_bar::HEIGHT), screen.max);
            let strip_blocked = app.probe.overlays.iter().any(|o| o.intersects(bar_strip));
            if !strip_blocked {
                if let Some(&top_idx) = order.first() {
                    let (act, rect) = toast::inline_bar(ui, bar_strip, &items[top_idx], lang.t("common.close"));
                    app.probe.toast_fallback = Some(rect);
                    if let Some(action) = act {
                        closed = Some((top_idx, action));
                    }
                }
            }
        }
    }

    for (toast, pause) in app.toasts.iter_mut().zip(paused) {
        if pause {
            toast.paused_at.get_or_insert(now);
        } else if let Some(start) = toast.paused_at.take() {
            toast.at += now - start;
        }
    }
    if let Some((i, action)) = closed {
        app.toasts.remove(i);
        if action {
            app.run(Action::Undo, ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn studio(ctx: &egui::Context, projects: usize) -> BikeCraftApp {
        let mut app = BikeCraftApp::new(ctx, crate::settings::Settings::default(), false);
        app.store = Box::new(crate::store::Memory::default());
        let project: serde_json::Value = serde_json::from_str(include_str!("../../../../examples/albarda-m.json")).unwrap();
        for _ in 0..projects {
            assert!(app.load(project.clone(), None, "open", true));
        }
        app
    }

    fn draw(ctx: &egui::Context, app: &mut BikeCraftApp, width: f32, scale: f32) -> egui::FullOutput {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 36.0));
        let mut input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
        input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(scale);
        ctx.run_ui(input, |ui| app_bar(app, ui, rect))
    }

    /// A long command name and a long place never overlap: at a desktop's width,
    /// at 390 px, and at 390 px with 150 % text.
    #[test]
    fn a_search_result_never_overlaps_its_place() {
        let ctx = egui::Context::default();
        let _app = studio(&ctx, 0);
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            for width in [368.0, 362.0, 232.0] {
                for lang in Lang::ALL {
                    for command in crate::commands::COMMANDS {
                        let hit = Hit::Command(command);
                        let (label, _) = hit_label(&hit, lang);
                        let right = format!("{}   ⇧⌘Z · {}", place(&hit, lang), lang.t("unavailable"));
                        let (height, [name, under]) = hit_row(ui, width, label, &right, Color32::WHITE, Color32::WHITE);
                        let row = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
                        let [name, under] = [name, under].map(|(at, text)| Rect::from_min_size(at, text.size()));
                        let what = format!("{width} {lang:?} {label} | {right}: {name:?} {under:?}");
                        assert!(!name.intersects(under), "{what}");
                        assert!(row.expand(0.5).contains_rect(name) && row.expand(0.5).contains_rect(under), "{what}");
                    }
                }
            }
        });
        frame.textures_delta.clear();
    }

    #[test]
    fn toolbar_width_sweep() {
        let mut cases = 0;
        for count in [1, 2, 3, 8] {
            let ctx = egui::Context::default();
            let mut app = studio(&ctx, count);
            for lang in Lang::ALL {
                app.settings.lang = lang;
                for long in [false, true] {
                    for (i, doc) in app.docs.iter_mut().enumerate() {
                        doc.drawing.name = if long {
                            format!("Projekt {} – Überlanger Name für Studio und Werkstatt", i + 1)
                        } else {
                            (i + 1).to_string()
                        };
                    }
                    for dirty in [false, true] {
                        for doc in &mut app.docs {
                            if dirty {
                                doc.history.set_saved(String::new());
                            } else {
                                doc.history.mark_saved();
                            }
                        }
                        for scale in [1.0, 1.25, 1.3, 1.5] {
                            for width in (200..=700).chain((200..700).rev()) {
                                draw(&ctx, &mut app, width as f32, scale).drop_without_applying_deltas();
                                let targets = ctx.interactive_rects_last_pass();
                                let bounds = Rect::from_min_size(egui::Pos2::ZERO, vec2(width as f32, 36.0));
                                assert!(targets.len() >= 6, "{width} pt, {scale}, {count}, {lang:?}: {targets:?}");
                                for (i, target) in targets.iter().enumerate() {
                                    assert!(
                                        target.width() >= 23.8 && target.height() >= 23.8 && bounds.contains_rect(*target),
                                        "{width} pt, {scale}, {count}, {lang:?}: {target:?}"
                                    );
                                    assert_eq!(
                                        targets.iter().filter(|r| r.contains(target.center())).count(),
                                        1,
                                        "{width} pt, {scale}, {target:?}"
                                    );
                                    for other in &targets[..i] {
                                        assert!(
                                            !target.intersect(*other).is_positive(),
                                            "{width} pt, {scale}, {count}, {lang:?}: {target:?} overlaps {other:?}"
                                        );
                                    }
                                }
                                cases += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(cases, 384_384);
        println!("{cases} toolbar frames");
    }

    #[test]
    fn toolbar_unsaved_sweep() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut app = studio(&ctx, 3);
        for (i, doc) in app.docs.iter_mut().enumerate() {
            doc.drawing.name = format!("Project {}", i + 1);
        }
        for lang in Lang::ALL {
            app.settings.lang = lang;
            for dirty in [None, Some(0), Some(2)] {
                for (i, doc) in app.docs.iter_mut().enumerate() {
                    if dirty == Some(i) {
                        doc.history.set_saved(String::new());
                    } else {
                        doc.history.mark_saved();
                    }
                }
                for width in [213.0, 390.0, 1650.0] {
                    let out = draw(&ctx, &mut app, width, 1.5);
                    let tree = out.platform_output.accesskit_update.as_ref().unwrap();
                    let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label()).collect();
                    let marked_picker =
                        labels.iter().any(|label| label.starts_with(lang.t("open_projects")) && label.contains(lang.t("unsaved")));
                    assert_eq!(marked_picker, width < 1000.0 && dirty.is_some());
                    if width < 1000.0 {
                        let pixel_mark = out.shapes.iter().find_map(|s| match &s.shape {
                            egui::Shape::Circle(circle) if circle.radius == 2.0 => Some(circle),
                            _ => None,
                        });
                        assert_eq!(pixel_mark.is_some(), dirty.is_some(), "{lang:?}, {dirty:?}, {width}");
                        if let Some(circle) = pixel_mark {
                            assert_eq!(circle.fill != egui::Color32::TRANSPARENT, dirty == Some(2));
                        }
                    }
                    if let Some(i) = dirty.filter(|_| width > 1000.0) {
                        assert!(labels.contains(&format!("Project {} · {}", i + 1, lang.t("unsaved")).as_str()));
                    }
                    out.drop_without_applying_deltas();
                }
            }
        }
    }
}
