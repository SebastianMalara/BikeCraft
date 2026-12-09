//! The dark application bar, the command search, small dialogs and toasts.

use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::{icons, widgets};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Frame, Id, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::app::{now_ms, BikeCraftApp, Screen};
use crate::commands;
use crate::i18n::Lang;
use crate::io::Action;

fn bar_icon(ui: &Ui, rect: Rect, icon: &str, tip: &str, enabled: bool, t: &bikecraft_ui_kit::Tokens) -> bool {
    if !enabled {
        icons::paint(ui, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon, t.app_bar_dim.gamma_multiply(0.5));
        return false;
    }
    widgets::icon_button_at(ui, rect, icon, tip, t.app_bar_text, Color32::from_white_alpha(22)).clicked()
}

pub fn app_bar(app: &mut BikeCraftApp, ui: &mut Ui, rect: Rect) {
    let t = app.tokens;
    let lang = app.lang();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, t.app_bar);
    p.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, t.app_bar_line));
    let cy = rect.center().y;
    let mut x = rect.left() + 10.0;
    // Brand: a generic bike glyph from the open icon set and the word mark.
    icons::paint(ui, Rect::from_center_size(pos2(x + 9.0, cy), vec2(18.0, 18.0)), "bike", Color32::from_rgb(0x8f, 0xb0, 0xff));
    x += 24.0;
    let g = ui.painter().layout_no_wrap("BikeCraft".into(), theme::font_semibold(size::FONT_SUBTITLE), t.app_bar_text);
    let gw = g.size().x;
    ui.painter().galley(pos2(x, cy - g.size().y / 2.0), g, t.app_bar_text);
    x += gw + 12.0;
    ui.painter().vline(x, cy - 9.0..=cy + 9.0, Stroke::new(1.0, t.app_bar_line));
    x += 6.0;
    let b = 30.0;
    let cell = |x: f32| Rect::from_min_size(pos2(x, cy - b / 2.0), vec2(b, b));
    let home_on = app.screen == Screen::Home;
    let home = cell(x);
    if home_on {
        ui.painter().rect_filled(home, CornerRadius::same(size::RADIUS_MD), Color32::from_white_alpha(30));
    }
    if bar_icon(ui, home, "house", lang.t("home"), true, &t) {
        app.send(Action::Home);
    }
    x += b + 2.0;
    for (icon, key, action, enabled) in [
        ("folder-open", "open", Action::Open, true),
        ("save", "save", Action::Save, true),
        ("undo-2", "undo", Action::Undo, app.current > 0),
        ("redo-2", "redo", Action::Redo, app.current + 1 < app.history.len()),
    ] {
        if bar_icon(ui, cell(x), icon, lang.t(key), enabled, &t) {
            app.send(action);
        }
        x += b + 2.0;
    }
    let left_end = x + 8.0;

    // Right side, right to left: language, theme, settings, search.
    let mut r = rect.right() - 8.0;
    let seg_w = 64.0;
    let seg = Rect::from_min_max(pos2(r - seg_w, cy - 12.0), pos2(r, cy + 12.0));
    ui.painter().rect(
        seg,
        CornerRadius::same(size::RADIUS_MD),
        Color32::from_white_alpha(10),
        Stroke::new(1.0, t.app_bar_line),
        StrokeKind::Inside,
    );
    for (i, (text, l)) in [("IT", Lang::It), ("EN", Lang::En)].into_iter().enumerate() {
        let s = Rect::from_min_size(seg.min + vec2(i as f32 * seg_w / 2.0, 0.0), vec2(seg_w / 2.0, seg.height())).shrink(2.0);
        let resp = ui.interact(s, Id::NULL.with(("lang", text)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, lang == l, text));
        if lang == l {
            ui.painter().rect_filled(s, CornerRadius::same(size::RADIUS_SM), t.app_bar_text);
        } else if resp.hovered() {
            ui.painter().rect_filled(s, CornerRadius::same(size::RADIUS_SM), Color32::from_white_alpha(18));
        }
        ui.painter().text(
            s.center(),
            Align2::CENTER_CENTER,
            text,
            theme::font_semibold(size::FONT_CAPTION),
            if lang == l { t.app_bar } else { t.app_bar_dim },
        );
        if resp.clicked() {
            app.send(if l == Lang::It { Action::LangIt } else { Action::LangEn });
        }
    }
    r = seg.left() - 6.0;
    let dark = t.dark;
    if bar_icon(ui, cell(r - b), if dark { "sun" } else { "moon" }, lang.t("theme_toggle"), true, &t) {
        app.send(Action::ToggleTheme);
    }
    r -= b + 2.0;
    if bar_icon(ui, cell(r - b), "settings", lang.t("settings"), true, &t) {
        app.send(Action::Settings);
    }
    r -= b + 8.0;
    let search_w = (r - left_end - 160.0).clamp(120.0, 240.0);
    let search = Rect::from_min_max(pos2(r - search_w, cy - 12.0), pos2(r, cy + 12.0));
    search_field(app, ui, search);
    r = search.left() - 12.0;

    // Centre: document name and the unsaved marker.
    let name = app.doc_name();
    let mid = Rect::from_min_max(pos2(left_end, rect.top()), pos2(r, rect.bottom()));
    if mid.width() > 60.0 {
        let dirty = app.dirty();
        let text = if dirty { format!("{name}  •") } else { name };
        let g = ui.painter().layout_no_wrap(text, theme::font_medium(size::FONT_BUTTON), t.app_bar_text);
        let pos = pos2((mid.center().x - g.size().x / 2.0).max(mid.left()), cy - g.size().y / 2.0);
        let resp = ui.interact(Rect::from_min_size(pos, g.size()), Id::NULL.with("doc-name"), Sense::hover());
        if dirty {
            resp.on_hover_text(lang.t("unsaved"));
        }
        ui.painter().with_clip_rect(mid).galley(pos, g, t.app_bar_text);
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
        Color32::from_white_alpha(if focused { 26 } else { 14 }),
        Stroke::new(1.0, if focused { t.accent } else { t.app_bar_line }),
        StrokeKind::Inside,
    );
    icons::paint(ui, Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(13.0, 13.0)), "search", t.app_bar_dim);
    let row_h = ui.fonts_mut(|f| f.row_height(&theme::font(size::FONT_BODY)));
    let inner = Rect::from_min_max(
        pos2(rect.left() + 26.0, rect.center().y - row_h / 2.0),
        pos2(rect.right() - 6.0, rect.center().y + row_h / 2.0),
    );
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
            ui.add(edit)
        })
        .inner;
    let results = commands::search(&app.search, lang, 8);
    if (focused || resp.has_focus()) && !results.is_empty() {
        let mut chosen = None;
        egui::Area::new(Id::NULL.with("search-results"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.left_bottom() + vec2(0.0, 4.0))
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(rect.width().max(260.0));
                    for (wi, ti, c) in &results {
                        let ws = &commands::WORKSPACES[*wi];
                        let place = format!("{} › {}", lang.t(&format!("ws_{}", ws.id)), lang.pick(ws.tabs[*ti].it, ws.tabs[*ti].en));
                        let r = ui.add(
                            egui::Button::new(format!("{}    {place}", c.label(lang)))
                                .frame(false)
                                .min_size(vec2(ui.available_width(), 24.0)),
                        );
                        if r.clicked() {
                            chosen = Some((*wi, *ti, c.id));
                        }
                    }
                });
            });
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            chosen = chosen.or_else(|| results.first().map(|(w, t, c)| (*w, *t, c.id)));
        }
        if let Some((wi, ti, id)) = chosen {
            app.workspace = wi;
            app.tabs[wi] = ti;
            app.screen = Screen::Work;
            app.search.clear();
            ui.memory_mut(|m| m.surrender_focus(egui::Id::NULL.with("command-search")));
            app.open_command(id);
        }
    }
}

/// Pending-changes question, bikegeocalc link, About.
pub fn dialogs(app: &mut BikeCraftApp, ui: &mut Ui) {
    let lang = app.lang();
    let ctx = ui.ctx().clone();
    if let Some(next) = app.pending_cmd {
        let mut close = false;
        egui::Modal::new(Id::NULL.with("pending")).show(&ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(lang.t("pending_title")).font(theme::font_semibold(size::FONT_HEADING)));
            ui.add_space(6.0);
            ui.label(lang.t("pending_body"));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, lang.t("apply"), widgets::Kind::Primary, true).clicked() {
                    if app.apply_panel() {
                        app.panel = None;
                        app.open_command(next);
                    }
                    close = true;
                }
                if widgets::button(ui, lang.t("discard"), widgets::Kind::Secondary, true).clicked() {
                    app.panel = None;
                    app.open_command(next);
                    close = true;
                }
                if widgets::button(ui, lang.t("cancel"), widgets::Kind::Quiet, true).clicked() {
                    close = true;
                }
            });
        });
        if close {
            app.pending_cmd = None;
        }
    }
    if let Some(mut link) = app.link_dialog.take() {
        let mut keep = true;
        egui::Modal::new(Id::NULL.with("bgc-link")).show(&ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new(lang.t("paste_link")).font(theme::font_semibold(size::FONT_HEADING)));
            ui.add_space(8.0);
            ui.add(egui::TextEdit::singleline(&mut link).desired_width(f32::INFINITY).hint_text("https://bikegeocalc.com/…"));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, lang.t("import_action"), widgets::Kind::Primary, !link.trim().is_empty()).clicked() {
                    match app.engine.import_bikegeocalc("link", link.trim()) {
                        Ok(doc) => {
                            app.load(doc, None, lang.t("imported"), "file-input");
                            keep = false;
                        }
                        Err(e) => app.toast(e, true),
                    }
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
    if app.about_open {
        let mut close = false;
        egui::Modal::new(Id::NULL.with("about")).show(&ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("BikeCraft").font(theme::font_semibold(size::FONT_PAGE_HEADING)));
            ui.label(format!("egui app {} · U0", env!("CARGO_PKG_VERSION")));
            ui.add_space(8.0);
            ui.label(RichText::new(lang.pick(
                "Interfaccia derivata da SolidCraft (MIT OR Apache-2.0). Icone Lucide (ISC). Carattere IBM Plex Sans (SIL OFL 1.1). Dettagli in NOTICE.",
                "UI derived from SolidCraft (MIT OR Apache-2.0). Lucide icons (ISC). IBM Plex Sans font (SIL OFL 1.1). Details in NOTICE.",
            )).size(size::FONT_BODY));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, "OK", widgets::Kind::Primary, true).clicked() {
                    close = true;
                }
            });
        });
        if close {
            app.about_open = false;
        }
    }
}

/// A short message bottom-right for four seconds (errors stay eight).
pub fn toast(app: &mut BikeCraftApp, ui: &mut Ui) {
    let Some((text, error, at)) = app.toast.clone() else { return };
    let age = now_ms() - at;
    if age > if error { 8000.0 } else { 4000.0 } {
        app.toast = None;
        return;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
    let t = app.tokens;
    let screen = ui.ctx().content_rect();
    let g = ui.painter().layout(text, theme::font(size::FONT_BODY), t.text, 420.0);
    let size = g.size() + vec2(36.0, 18.0);
    let rect = Rect::from_min_size(pos2(screen.right() - size.x - 16.0, screen.bottom() - size.y - 48.0), size);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::NULL.with("toast")));
    painter.add(theme::card_shadow(&t).as_shape(rect, CornerRadius::same(size::RADIUS_LG)));
    painter.rect(
        rect,
        CornerRadius::same(size::RADIUS_LG),
        t.panel,
        Stroke::new(1.0, if error { t.error } else { t.border }),
        StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(3.0, rect.height() - 16.0)),
        CornerRadius::same(2),
        if error { t.error } else { t.success },
    );
    painter.galley(rect.min + vec2(20.0, 9.0), g, t.text);
}
