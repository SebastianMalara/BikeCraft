//! The dark application bar (quick actions, document tabs, command search, language,
//! theme, Settings), small dialogs (pending changes, unsaved changes on close or quit,
//! bikegeocalc link, About) and toasts.

use bikecraft_ui_kit::app_bar::{self, DocTab, TabAction};
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::toast::{self, Lead};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, CornerRadius, Frame, Id, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::app::{mac, now_ms, BikeCraftApp, Prompt, Screen, ToastKind};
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

/// Below this width the bar turns compact: no Undo and Redo (editing stays
/// desktop-first, Q91) and the search folds into an icon that opens it over the tabs.
pub const COMPACT_BAR: f32 = 700.0;
/// Below this width (phones) the bar keeps only Open, and the theme toggle
/// leaves for Settings: the project tabs keep room for a readable name.
pub const PHONE_BAR: f32 = 480.0;

pub fn app_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, t.app_bar);
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.app_bar_line));
    let cy = rect.center().y;
    let mut x = rect.left() + 10.0;
    // Brand: a generic bike glyph from the open icon set and the word mark (dropped on
    // narrow windows to leave the room to the tabs).
    icons::paint(ui, Rect::from_center_size(pos2(x + 9.0, cy), vec2(18.0, 18.0)), "bike", t.accent);
    x += 24.0;
    if rect.width() >= 1200.0 {
        let g = ui.painter().layout_no_wrap("BikeCraft".into(), theme::font_semibold(size::FONT_SUBTITLE), t.app_bar_text);
        let gw = g.size().x;
        ui.painter().galley(pos2(x, cy - g.size().y / 2.0), g, t.app_bar_text);
        x += gw + 10.0;
    }
    let b = 30.0;
    let cell = |x: f32| Rect::from_min_size(pos2(x, cy - b / 2.0), vec2(b, b));
    let compact = rect.width() < COMPACT_BAR;
    let phone = rect.width() < PHONE_BAR;
    let quick: &[&str] = if phone {
        &["open"]
    } else if compact {
        &["open", "save"]
    } else {
        &["open", "save", "undo", "redo"]
    };
    for &id in quick {
        let c = commands::find(id).expect("app command");
        let enabled = app.enabled(c.when);
        if bar_icon(ui, cell(x), c.icon, &tip(app, ui, id), enabled, &t) {
            app.run_command(id, &ui.ctx().clone());
        }
        x += b + 2.0;
    }
    if app.screen == Screen::Work && app.has_doc() {
        let menu =
            widgets::icon_button_at(ui, cell(x), "chevron-down", lang.t("template_project_menu"), t.app_bar_text, t.bar_highlight(22));
        egui::Popup::menu(&menu).show(|ui| {
            if ui.button(lang.t("template_save_menu")).clicked() {
                ui.close();
                app.dialog_opener(menu.id);
                app.open_templates();
            }
        });
        x += b + 2.0;
    }
    ui.painter().vline(x + 4.0, cy - 9.0..=cy + 9.0, Stroke::new(1.0, t.app_bar_line));
    let tabs_left = x + 10.0;

    // Right side, right to left: Settings, theme, language, search.
    let mut r = rect.right() - 6.0;
    if bar_icon(ui, cell(r - b), "settings", &tip(app, ui, "settings"), true, &t) {
        app.send(Action::Settings);
    }
    r -= b + 2.0;
    if !phone {
        let dark = t.dark;
        if bar_icon(ui, cell(r - b), if dark { "sun" } else { "moon" }, lang.t("theme_toggle"), true, &t) {
            app.send(Action::ToggleTheme);
        }
        r -= b + 2.0;
    }
    r = language_button(app, ui, r, cy) - 8.0;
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
            search_field(app, ui, search);
            if ui.memory(|m| m.has_focus(id)) {
                ui.data_mut(|d| d.remove::<bool>(asked_id));
            }
            app.probe.doc_tabs.clear();
            return;
        }
        if bar_icon(ui, cell(r - b), "search", lang.t("search"), true, &t) {
            ui.data_mut(|d| d.insert_temp(asked_id, true));
        }
        r -= b + 6.0;
    } else {
        let search_w = ((r - tabs_left) * 0.3).clamp(150.0, 260.0);
        let search = Rect::from_min_max(pos2(r - search_w, cy - 12.0), pos2(r, cy + 12.0));
        search_field(app, ui, search);
        r = search.left() - 12.0;
    }

    // Document tabs between the quick actions and the search.
    let names: Vec<String> = app.docs.iter().map(|d| d.name(lang)).collect();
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
            TabAction::Home => app.screen = Screen::Home,
            TabAction::Select(i) => app.switch_to(i),
            TabAction::Close(i) => app.request_close(i),
            TabAction::New => app.send(Action::New),
        }
    }
}

/// The interface language as a short code with a menu of the six languages; returns
/// the left edge it used.
fn language_button(app: &mut BikeCraftApp, ui: &mut Ui, right: f32, cy: f32) -> f32 {
    let t = app.tokens;
    let lang = app.lang();
    let rect = Rect::from_min_max(pos2(right - 46.0, cy - 12.0), pos2(right, cy + 12.0));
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

fn hit_label(hit: &Hit, lang: Lang) -> (String, &'static str) {
    match hit {
        Hit::Command(c) => (c.label(lang).to_string(), c.icon),
        Hit::Tab(wi, ti) => {
            let tab = commands::tabs(WORKSPACES[*wi].env)[*ti];
            (lang.t(&format!("tab.{tab}")).to_string(), WORKSPACES[*wi].icon)
        }
        Hit::Setting(p) => (lang.t(p.key()).to_string(), p.icon()),
    }
}

fn search_field(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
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
    let open = (focused || resp.has_focus()) && !app.search.trim().is_empty();
    if !open {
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
    let width = rect.width().max(380.0);
    let left = (rect.right() - width).max(8.0);
    egui::Area::new(Id::NULL.with("search-results")).order(egui::Order::Foreground).fixed_pos(pos2(left, rect.bottom() + 4.0)).show(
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
                        _ => true,
                    };
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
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
                        &label,
                        theme::font_medium(size::FONT_BODY),
                        ink,
                    );
                    let mut right = place(hit, lang);
                    if let Hit::Command(c) = hit {
                        if let Some(s) = c.shortcut {
                            right = format!("{right}   {}", s.text(mac));
                        }
                        if !enabled {
                            right = lang.t("unavailable").to_string();
                        }
                    }
                    ui.painter().text(
                        pos2(r.right() - 8.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        right,
                        theme::font(size::FONT_SMALL),
                        t.text_dim,
                    );
                    if resp.clicked() && enabled {
                        chosen = Some(*hit);
                    }
                }
            });
        },
    );
    if enter && !results.is_empty() {
        chosen = chosen.or(results.get(selected).copied());
    }
    if let Some(hit) = chosen {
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
    if app.pending_cmd.is_some() && !crate::forms::componenti::deferred::parked(app) {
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
                if widgets::button(ui, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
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
                        app.close_after_save = Some(id);
                        app.save_doc(i, &ctx, false);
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
            let dirty: Vec<String> = app.docs.iter().filter(|d| d.dirty()).map(|d| d.name(lang)).collect();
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
    import_review(app, ui);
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

/// The review of an import (a `.bcad` file, a geometry calculator export or a CSV
/// table), as Studio shows it before "Use imported project": the dimensions read, the
/// notes, the preset for `.bcad`; for a CSV table also the mapping preset, the units
/// and the rows to open.
fn import_review(app: &mut BikeCraftApp, ui: &mut Ui) {
    let Some(review) = app.import_review.as_ref() else { return };
    let lang = app.lang();
    let ctx = ui.ctx().clone();
    let t = app.tokens;
    let bcad_preset = match &review.source {
        crate::app::ImportSource::Bcad { preset, .. } => Some(preset.clone()),
        _ => None,
    };
    let csv = match &review.source {
        crate::app::ImportSource::Csv(csv) => Some(csv.as_ref()),
        _ => None,
    };
    let mut accept = false;
    let mut close = false;
    let mut new_preset: Option<String> = None;
    let mut csv_change: Option<CsvChange> = None;
    let title = if bcad_preset.is_some() {
        lang.t("import_bcad")
    } else if csv.is_some() {
        lang.t("import_csv")
    } else {
        lang.t("import")
    };
    egui::Modal::new(Id::NULL.with("import-review")).show(&ctx, |ui| {
        ui.set_width(if csv.is_some() { 560.0 } else { 480.0 });
        modal_title(ui, title.trim_end_matches('…'));
        ui.label(RichText::new(&review.file).size(size::FONT_SMALL).color(t.text_dim));
        ui.add_space(8.0);
        if let Some(preset) = &bcad_preset {
            ui.horizontal(|ui| {
                ui.label(lang.t("import.bcadPreset"));
                let shown = app.starters.iter().find(|s| &s.0 == preset).map_or(preset.as_str(), |s| s.1.as_str());
                egui::ComboBox::from_id_salt("bcad-preset").selected_text(shown).show_ui(ui, |ui| {
                    for (id, name, _) in &app.starters {
                        if ui.selectable_label(id == preset, name).clicked() && id != preset {
                            new_preset = Some(id.clone());
                        }
                    }
                });
            });
            ui.label(RichText::new(lang.t("import.bcadHelp")).size(size::FONT_SMALL).color(t.text_dim));
            ui.add_space(6.0);
        }
        if let Some(csv) = csv {
            csv_change = csv_controls(ui, lang, &t, csv);
        }
        match &review.result {
            Err(e) => {
                ui.label(RichText::new(e).color(t.error));
                if csv.is_some() {
                    ui.label(RichText::new(lang.t("import.csvUnitHint")).size(size::FONT_SMALL).color(t.text_dim));
                }
            }
            Ok(imported) => {
                if let Some(csv) = csv.filter(|c| c.models.len() > 1) {
                    if let Some(change) = csv_rows(ui, lang, &t, csv) {
                        csv_change = Some(change);
                    }
                    ui.add_space(6.0);
                }
                ui.label(RichText::new(&imported.name).font(theme::font_semibold(size::FONT_BODY)));
                ui.add_space(4.0);
                // The rows get a fixed width short of the scroll bar, which floats over
                // the content and would cover the right-aligned values.
                let width = ui.available_width() - 16.0;
                egui::ScrollArea::vertical().id_salt("import-review-rows").auto_shrink([false, true]).max_height(240.0).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        for (label, value) in &imported.rows {
                            widgets::value_row(ui, label, value, 300.0);
                        }
                        ui.add_space(6.0);
                        for note in &imported.notes {
                            ui.label(RichText::new(format!("• {note}")).size(size::FONT_SMALL).color(t.text_dim));
                        }
                    });
                });
            }
        }
        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let chosen = csv.map_or(1, |c| c.chosen.len());
            let label = if chosen > 1 {
                lang.f("import.csvOpenMany", &[("count", &chosen.to_string())])
            } else {
                lang.t("import.apply").to_string()
            };
            let ready = review.result.is_ok() && chosen > 0;
            if widgets::button(ui, &label, widgets::Kind::Primary, ready).clicked()
                || (ready && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                accept = true;
            }
            if widgets::button(ui, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
                close = true;
            }
        });
    });
    if let Some(preset) = new_preset {
        if let Some(review) = app.import_review.take() {
            if let crate::app::ImportSource::Bcad { text, .. } = review.source {
                app.review_bcad(review.file, text, preset);
            }
        }
    } else if let Some(change) = csv_change {
        match change {
            CsvChange::Builtin(id) => app.change_csv(|c| {
                c.preset = crate::app::CsvPreset::Builtin(id);
                c.length = None;
                c.angle = None;
            }),
            CsvChange::PickPreset => app.send(crate::io::Action::ImportCsvPreset),
            CsvChange::Length(unit) => app.change_csv(|c| c.length = Some(unit)),
            CsvChange::Angle(unit) => app.change_csv(|c| c.angle = Some(unit)),
            CsvChange::Show(i) => app.show_csv_model(i),
            CsvChange::Choose(i, on) => {
                if let Some(crate::app::ImportSource::Csv(csv)) = app.import_review.as_mut().map(|r| &mut r.source) {
                    if on {
                        csv.chosen.insert(i);
                    } else {
                        csv.chosen.remove(&i);
                    }
                }
            }
            CsvChange::All(on) => {
                if let Some(crate::app::ImportSource::Csv(csv)) = app.import_review.as_mut().map(|r| &mut r.source) {
                    csv.chosen = if on { (0..csv.models.len()).collect() } else { Default::default() };
                }
            }
        }
    } else if accept {
        app.accept_import();
    } else if close {
        app.import_review = None;
    }
}

/// What the user changed in a CSV import review.
enum CsvChange {
    Builtin(&'static str),
    PickPreset,
    Length(String),
    Angle(String),
    Show(usize),
    Choose(usize, bool),
    All(bool),
}

/// The CSV review's mapping preset and units: the units are always explicit, the
/// preset's own until the user picks others.
fn csv_controls(ui: &mut Ui, lang: Lang, t: &theme::Tokens, csv: &crate::app::CsvImport) -> Option<CsvChange> {
    use bikecraft_host::csv_import::{uniform_unit, ANGLE_UNITS, BUILTIN, LENGTH_UNITS};
    let mut change = None;
    let base = csv.base_preset().ok();
    let preset_name = |id: &str| lang.t(&format!("import.csvPreset.{id}")).to_string();
    let shown = match &csv.preset {
        crate::app::CsvPreset::Builtin(id) => preset_name(id),
        crate::app::CsvPreset::File(name, _) => name.clone(),
    };
    egui::Grid::new("csv-import-controls").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
        ui.label(lang.t("import.mapping"));
        egui::ComboBox::from_id_salt("csv-preset").selected_text(shown).width(320.0).show_ui(ui, |ui| {
            for (id, _) in BUILTIN {
                let on = matches!(csv.preset, crate::app::CsvPreset::Builtin(p) if p == *id);
                if ui.selectable_label(on, preset_name(id)).clicked() && !on {
                    change = Some(CsvChange::Builtin(id));
                }
            }
            if ui.selectable_label(matches!(csv.preset, crate::app::CsvPreset::File(..)), lang.t("import.csvPresetFile")).clicked() {
                change = Some(CsvChange::PickPreset);
            }
        });
        ui.end_row();
        for (angle, label, units) in [(false, "import.csvLength", &LENGTH_UNITS[..]), (true, "import.csvAngle", &ANGLE_UNITS[..])] {
            ui.label(lang.t(label));
            let current = if angle { csv.angle.clone() } else { csv.length.clone() }
                .or_else(|| base.as_ref().and_then(|p| uniform_unit(p, angle)))
                .unwrap_or_default();
            // No unit is selected while the preset mixes units: the user picks one.
            let current: &'static str = units.iter().copied().find(|u| *u == current).unwrap_or("");
            let mut picked = current;
            let options: Vec<(&'static str, String)> =
                units.iter().map(|u| (*u, if *u == "deg" { "°".to_string() } else { u.to_string() })).collect();
            widgets::segmented(ui, Id::NULL.with(("csv-unit", angle)), &mut picked, &options);
            if picked != current {
                change = Some(if angle { CsvChange::Angle(picked.into()) } else { CsvChange::Length(picked.into()) });
            }
            ui.end_row();
        }
    });
    ui.label(RichText::new(lang.t("import.mappingHelp")).size(size::FONT_SMALL).color(t.text_dim));
    ui.add_space(6.0);
    change
}

/// The rows of a CSV table: one check per row to open it, a click shows its values.
fn csv_rows(ui: &mut Ui, lang: Lang, t: &theme::Tokens, csv: &crate::app::CsvImport) -> Option<CsvChange> {
    let mut change = None;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang.f("import.csvRows", &[("count", &csv.models.len().to_string())]))
                .font(theme::font_semibold(size::FONT_BODY)),
        );
        let all = csv.chosen.len() == csv.models.len();
        let mut on = all;
        if ui.checkbox(&mut on, lang.t("import.csvAll")).changed() {
            change = Some(CsvChange::All(on));
        }
    });
    egui::ScrollArea::vertical().id_salt("csv-import-models").max_height(150.0).show(ui, |ui| {
        for (i, model) in csv.models.iter().enumerate() {
            ui.horizontal(|ui| {
                let mut on = csv.chosen.contains(&i);
                let check = ui.checkbox(&mut on, "");
                let label = RichText::new(model.label(lang)).color(if i == csv.shown { t.accent } else { t.text });
                let show = ui.selectable_label(i == csv.shown, label);
                if check.labelled_by(show.id).changed() {
                    change = Some(CsvChange::Choose(i, on));
                }
                if show.clicked() {
                    change = Some(CsvChange::Show(i));
                }
            });
        }
    });
    change
}

/// Toasts at the bottom right, above the bottom bar: four seconds, errors eight.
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
    let mut free =
        Rect::from_min_max(pos2(screen.left() + 16.0, screen.top() + 80.0), pos2(screen.right() - 16.0, screen.bottom() - inset));
    if app.panel_shown()
        && app.panel().is_some_and(|p| p.cmd == "special")
        && app.toasts.iter().any(|t| t.undo_label == Some("special.undo"))
    {
        if let Some(layout) = app.probe.layout.as_ref() {
            free = free.intersect(layout.free.shrink(8.0));
            free.max.y -= 34.0;
        }
    }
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
                ToastKind::Error => Lead::Error,
            },
            left: (1.0 - (t.paused_at.unwrap_or(now) - t.at) / life(t)) as f32,
            action: t.undo.filter(|&id| active == Some(id) && app.drag.is_none()).map(|_| lang.t(t.undo_label.unwrap_or("undo"))),
        })
        .collect();
    let mut paused = vec![false; items.len()];
    let closed = toast::column(ui, free, &items, app.lang().t("common.close"), |i| paused[i] = true);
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
