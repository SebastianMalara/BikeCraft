//! The dark application bar (quick actions, document tabs, command search, language,
//! theme, Settings), small dialogs (pending changes, unsaved changes on close or quit,
//! bikegeocalc link, About) and toasts.

use bikecraft_ui_kit::app_bar::{self, DocTab, TabAction};
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::toast::{self, Lead};
use bikecraft_ui_kit::{icons, widgets};
use egui::{Align2, CornerRadius, Frame, Id, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::{BikeCraftApp, Prompt, Screen, ToastKind, mac, now_ms};
use crate::commands::{self, Hit, WORKSPACES};
use crate::i18n::Lang;
use crate::io::Action;

fn bar_icon(ui: &Ui, rect: Rect, icon: &str, tip: &str, enabled: bool, t: &bikecraft_ui_kit::Tokens) -> bool {
    if !enabled {
        let response = ui.interact(rect, ui.unique_id().with(("disabled", icon)), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, tip));
        icons::paint(ui, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon, t.app_bar_dim.gamma_multiply(0.5));
        return false;
    }
    widgets::icon_button_at(ui, rect, icon, tip, t.app_bar_text, t.bar_highlight(22)).clicked()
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

pub fn app_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, t.app_bar);
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.app_bar_line));
    let cy = rect.center().y;
    let compact = rect.width() < COMPACT_BAR;
    let phone = rect.width() < PHONE_BAR;
    let mut x = rect.left()
        + if phone {
            4.0
        } else if compact {
            6.0
        } else {
            10.0
        };
    // Brand: a generic bike glyph from the open icon set and the word mark (dropped on
    // narrow windows to leave the room to the tabs).
    let brand_icon = if phone { 16.0 } else { 18.0 };
    icons::paint(ui, Rect::from_center_size(pos2(x + brand_icon / 2.0, cy), vec2(brand_icon, brand_icon)), "bike", t.accent);
    x += if phone { 18.0 } else { 24.0 };
    if rect.width() >= 1200.0 {
        let g = ui.painter().layout_no_wrap("BikeCraft".into(), theme::font_semibold(size::FONT_SUBTITLE), t.app_bar_text);
        let gw = g.size().x;
        ui.painter().galley(pos2(x, cy - g.size().y / 2.0), g, t.app_bar_text);
        x += gw + 10.0;
    }
    let b = if compact { 26.0 } else { 30.0 };
    let gap = 2.0;
    let cell = |x: f32| Rect::from_min_size(pos2(x, cy - b / 2.0), vec2(b, b));
    let quick: &[&str] = if phone { &["save", "undo", "redo"] } else { &["open", "save", "undo", "redo"] };
    for &id in quick {
        let c = commands::find(id).expect("app command");
        let enabled = app.enabled(c.when);
        if bar_icon(ui, cell(x), c.icon, &tip(app, ui, id), enabled, &t) {
            app.run_command(id, &ui.ctx().clone());
        }
        x += b + gap;
    }
    if !phone && app.screen == Screen::Work && app.has_doc() {
        let menu =
            widgets::icon_button_at(ui, cell(x), "chevron-down", lang.t("template_project_menu"), t.app_bar_text, t.bar_highlight(22));
        project_menu(app, &menu);
        x += b + gap;
    }
    let div_pad = if phone { 2.0 } else { 4.0 };
    ui.painter().vline(x + div_pad, cy - 9.0..=cy + 9.0, Stroke::new(1.0, t.app_bar_line));
    let tabs_left = x + if phone { 6.0 } else { 10.0 };

    // Right side, right to left: phone overflow menu (or Settings/Theme/Language) and Search.
    let mut r = rect.right() - if phone { 4.0 } else { 6.0 };
    if phone {
        phone_overflow_menu(app, ui, cell(r - b));
        r -= b + gap;
        let dark = t.dark;
        if bar_icon(ui, cell(r - b), if dark { "sun" } else { "moon" }, lang.t("theme_toggle"), true, &t) {
            app.send(Action::ToggleTheme);
        }
        r -= b + gap;
    } else {
        let settings = widgets::icon_button_id(
            ui,
            Id::NULL.with("app-settings-invoker"),
            cell(r - b),
            "settings",
            &tip(app, ui, "settings"),
            t.app_bar_text,
            t.bar_highlight(22),
        );
        if settings.clicked() {
            settings.request_focus();
            app.dialog_opener(settings.id);
            app.send(Action::Settings);
        }
        r -= b + gap;
        let dark = t.dark;
        if bar_icon(ui, cell(r - b), if dark { "sun" } else { "moon" }, lang.t("theme_toggle"), true, &t) {
            app.send(Action::ToggleTheme);
        }
        r -= b + gap;
        r = language_button(app, ui, r, cy, compact) - if compact { 4.0 } else { 8.0 };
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
            return;
        }
        if bar_icon(ui, cell(r - b), "search", lang.t("search"), true, &t) {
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

fn menu_row(ui: &mut Ui, t: &bikecraft_ui_kit::Tokens, icon: &str, label: &str, selected: bool, hint: &str) -> egui::Response {
    let font = if selected { theme::font_semibold(size::FONT_BODY) } else { theme::font_medium(size::FONT_BODY) };
    let row_w = ui.available_width().max(180.0);
    let galley = ui.painter().layout(label.to_owned(), font, t.text, (row_w - if hint.is_empty() { 38.0 } else { 128.0 }).max(80.0));
    let row_h = (galley.size().y + 12.0).max(32.0);
    let (r, resp) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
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

fn project_menu(app: &mut BikeCraftApp, menu: &egui::Response) {
    let ctx = &menu.ctx;
    let lang = app.lang();
    let t = app.tokens;
    let key = menu.id.with("imports");
    let mut imports = ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or_default();
    let popup = egui::Popup::menu(menu).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(344.0_f32.min(ctx.content_rect().width() - 32.0));
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if escape && !imports {
            ui.close();
            menu.request_focus();
        }
        ui.set_max_height((ctx.content_rect().bottom() - menu.rect.bottom() - 32.0).max(64.0));
        egui::ScrollArea::vertical().show(ui, |ui| {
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
                                if menu_row(ui, &t, if action.is_none() { "keyboard" } else { "file-input" }, lang.t(label), false, "")
                                    .clicked()
                                {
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
    ctx.data_mut(|d| d.insert_temp(key, popup.is_some() && imports));
    ctx.accesskit_node_builder(menu.id, |n| n.set_expanded(popup.is_some()));
}

/// Phone top-bar overflow menu: Open, Save as template, Language (6 languages) and Settings.
fn phone_overflow_menu(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let trigger = widgets::icon_button_id(
        ui,
        Id::NULL.with("app-settings-invoker"),
        rect,
        "chevron-down",
        lang.t("phone_bar.menu"),
        t.app_bar_text,
        t.bar_highlight(22),
    );
    let trigger_id = trigger.id;
    let screen = ui.ctx().content_rect();
    let max_w = (screen.width() - 24.0).clamp(200.0, 260.0);
    let max_h = (screen.height() - rect.bottom() - 24.0).clamp(180.0, 420.0);
    let menu_row = |ui: &mut Ui, icon: &str, label: &str, selected: bool| menu_row(ui, &t, icon, label, selected, "");
    let mut chosen: Option<Action> = None;
    let mut open_templates = false;
    let popup = egui::Popup::menu(&trigger).show(|ui| {
        ui.set_min_width(200.0_f32.min(max_w));
        ui.set_max_width(max_w);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.close();
            ui.memory_mut(|m| m.request_focus(trigger_id));
        }
        egui::ScrollArea::vertical().id_salt("phone-bar-overflow").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            if menu_row(ui, "folder-open", lang.t("open"), false).clicked() {
                chosen = Some(Action::Open);
                ui.close();
            }
            if app.screen == Screen::Work && app.has_doc() && menu_row(ui, "layout-template", lang.t("template_save_menu"), false).clicked()
            {
                open_templates = true;
                ui.close();
            }
            if menu_row(ui, "settings", lang.t("settings"), false).clicked() {
                chosen = Some(Action::Settings);
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new(lang.t("language_menu")).size(size::FONT_SMALL).color(t.text_dim));
            for l in Lang::ALL {
                if menu_row(ui, if l == lang { "check" } else { "languages" }, l.native_name(), l == lang).clicked() {
                    chosen = Some(Action::SetLang(l));
                    ui.close();
                    ui.memory_mut(|m| m.request_focus(trigger_id));
                }
            }
        });
    });
    ui.ctx().accesskit_node_builder(trigger.id, |n| n.set_expanded(popup.is_some()));
    if open_templates {
        app.dialog_opener(trigger_id);
        app.open_templates();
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
fn language_button(app: &mut BikeCraftApp, ui: &mut Ui, right: f32, cy: f32, compact: bool) -> f32 {
    let t = app.tokens;
    let lang = app.lang();
    let w = if compact { 38.0 } else { 46.0 };
    let rect = Rect::from_min_max(pos2(right - w, cy - 12.0), pos2(right, cy + 12.0));
    let resp = ui.interact(rect, Id::NULL.with("app-lang"), Sense::click());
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
    let popup = egui::Popup::menu(&resp).show(|ui| {
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| n.set_role(egui::Role::ListBox));
        ui.set_min_width(160.0);
        for l in Lang::ALL {
            let option = ui.selectable_label(l == lang, l.native_name());
            crate::a11y::option(&option, l == lang);
            if option.clicked() {
                app.send(Action::SetLang(l));
                ui.close();
                resp.request_focus();
            }
        }
    });
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_value(lang.native_name());
        n.set_expanded(popup.is_some());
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
                for (i, hit) in results.iter().enumerate() {
                    let (label, icon) = hit_label(hit, lang);
                    let enabled = match hit {
                        Hit::Command(c) => app.enabled(c.when),
                        Hit::Tab(..) => app.has_doc(),
                        Hit::Setting(_) => true,
                    };
                    let (_, r) = ui.allocate_space(vec2(ui.available_width(), 28.0));
                    let resp = ui.interact(r, hit_id(hit), if enabled { Sense::click() } else { Sense::hover() });
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
                    if i == selected || resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(size::RADIUS_MD),
                            if i == selected { t.accent_soft } else { t.hover },
                        );
                    }
                    let ink = if enabled { t.text } else { t.text_dim };
                    icons::paint(ui, Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(14.0, 14.0)), icon, ink);
                    ui.painter().text(
                        pos2(r.left() + 30.0, r.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        theme::font_medium(size::FONT_BODY),
                        ink,
                    );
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
                    ui.ctx().accesskit_node_builder(resp.id, |n| {
                        n.set_description(right.clone());
                        n.set_selected(i == selected);
                    });
                    ui.painter().text(
                        pos2(r.right() - 8.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        right,
                        theme::font(size::FONT_SMALL),
                        if i == selected { t.text } else { t.text_dim },
                    );
                    if (resp.clicked() || (enter && i == selected)) && enabled {
                        chosen = Some(*hit);
                    }
                }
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

/// Pending-changes question, unsaved changes on close or quit, bikegeocalc link, About.
pub fn dialogs(app: &mut BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    let ctx = ui.ctx().clone();
    // While a change waits for the library's lock, the panel says so and the
    // destination waits with it: no question yet.
    if app.pending_cmd.is_some() && !app.pending_repair && !crate::forms::componenti::deferred::parked(app) {
        let mut answer = None;
        egui::Modal::new(Id::NULL.with("pending")).show(&ctx, |ui| {
            ui.set_width(360.0);
            modal_title(ui, lang.t("pending_title"));
            ui.add_space(6.0);
            ui.label(lang.t("pending_body"));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, lang.t("apply"), widgets::Kind::Primary, true).clicked() {
                    answer = Some(Some(true));
                }
                if widgets::button(ui, lang.t("discard"), widgets::Kind::Secondary, true).clicked() {
                    answer = Some(Some(false));
                }
                if widgets::button(ui, lang.t("panel.stay"), widgets::Kind::Quiet, true).clicked() {
                    answer = Some(None);
                }
            });
        });
        if let Some(answer) = answer {
            app.answer_pending(answer);
        }
    }
    match app.prompt {
        Some(Prompt::Close(id)) => {
            let Some(i) = app.doc_index(id) else {
                app.prompt = None;
                return;
            };
            let name = app.docs[i].name(lang);
            let mut done = false;
            egui::Modal::new(Id::NULL.with("close-doc")).show(&ctx, |ui| {
                ui.set_width(400.0);
                modal_title(ui, &lang.f("close_title", &[("name", &name)]));
                ui.add_space(6.0);
                ui.label(lang.t("close_body"));
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let save_label = if app.docs[i].path.is_some() && cfg!(not(target_family = "wasm")) {
                        lang.t("save")
                    } else {
                        lang.t("save_ellipsis")
                    };
                    if widgets::button(ui, save_label, widgets::Kind::Primary, true).clicked() {
                        app.save_and_close(i, &ctx);
                        done = true;
                    }
                    if widgets::button(ui, lang.t("dont_save"), widgets::Kind::Secondary, true).clicked() {
                        app.close_doc(i);
                        done = true;
                    }
                    if widgets::button(ui, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
                        done = true;
                    }
                });
            });
            if done {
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
            let mut done = false;
            egui::Modal::new(Id::NULL.with("quit")).show(&ctx, |ui| {
                ui.set_width(400.0);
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
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::button(ui, lang.t("cancel"), widgets::Kind::Primary, true).clicked() {
                        done = true;
                    }
                    if widgets::button(ui, lang.t("quit_anyway"), widgets::Kind::Secondary, true).clicked() {
                        app.quit_now(&ctx);
                    }
                });
            });
            if done {
                app.prompt = None;
            }
        }
        None => {}
    }
    if let Some(mut link) = app.link_dialog.take() {
        let mut keep = true;
        egui::Modal::new(Id::NULL.with("bgc-link")).show(&ctx, |ui| {
            ui.set_width(440.0);
            modal_title(ui, lang.t("paste_link"));
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut link).desired_width(f32::INFINITY).hint_text("https://…"))
                .accessible_name(lang.t("paste_link"));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, lang.t("import_action"), widgets::Kind::Primary, !link.trim().is_empty()).clicked() {
                    let source = link.trim().to_string();
                    app.review_bikegeocalc(bikecraft_host::bikegeocalc::Source::Link, source.clone(), &source);
                    keep = false;
                }
                if widgets::button(ui, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
                    keep = false;
                }
            });
        });
        if keep {
            app.link_dialog = Some(link);
        }
    }
    crate::forms::diagram::import_review(app, ui);
    if app.about_open {
        let mut close = false;
        egui::Modal::new(Id::NULL.with("about")).show(&ctx, |ui| {
            ui.set_width(420.0);
            let title = ui.label(RichText::new("BikeCraft").font(theme::font_semibold(size::FONT_PAGE_HEADING)));
            crate::a11y::heading(ui, &title, "BikeCraft");
            ui.label(env!("CARGO_PKG_VERSION"));
            ui.add_space(8.0);
            ui.label(RichText::new(lang.t("about_credits")).size(size::FONT_BODY));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, lang.t("ok"), widgets::Kind::Primary, true).clicked() {
                    close = true;
                }
            });
        });
        if close {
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
