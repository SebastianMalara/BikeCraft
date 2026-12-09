//! Settings (UI plan §3.6): one serde struct with defaults, stored by eframe
//! (a `ron` file on native, `localStorage` on the web) as soon as it changes, and
//! the Settings window.

use crate::i18n::Lang;
use bikecraft_ui_kit::panels::LayoutMemory;
use bikecraft_ui_kit::theme::{self, size};
use bikecraft_ui_kit::{widgets, Accent};
use egui::{pos2, vec2, Align2, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use serde::{Deserialize, Serialize};

pub const STORAGE_KEY: &str = "bikecraft-settings";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Units {
    #[default]
    Millimetres,
    Inches,
}

impl Units {
    pub fn suffix(self) -> &'static str {
        match self {
            Units::Millimetres => "mm",
            Units::Inches => "in",
        }
    }
    /// Millimetres to the display unit.
    pub fn show(self, mm: f64) -> f64 {
        match self {
            Units::Millimetres => mm,
            Units::Inches => mm / 25.4,
        }
    }
    /// Display unit back to millimetres.
    pub fn parse(self, v: f64) -> f64 {
        match self {
            Units::Millimetres => v,
            Units::Inches => v * 25.4,
        }
    }
    pub fn decimals(self) -> usize {
        match self {
            Units::Millimetres => 1,
            Units::Inches => 2,
        }
    }
    pub fn format(self, mm: f64) -> String {
        format!("{:.*}", self.decimals(), self.show(mm))
    }
}

/// What a mouse wheel does on the canvas (trackpads always pan with two fingers and
/// zoom with a pinch; ⌘/Ctrl + wheel always zooms).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WheelMode {
    #[default]
    Zoom,
    Pan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub name: String,
    pub path: String,
    /// Seconds since the Unix epoch.
    pub when: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub theme: ThemeMode,
    pub accent: Accent,
    pub units: Units,
    /// 1.0, 1.25 or 1.5.
    pub ui_scale: f32,
    pub layout: LayoutMemory,
    pub recent: Vec<Recent>,
    pub bottom_open: bool,
    pub wheel: WheelMode,
    /// Standard dimension readings on the side drawing (Studio's preset toggle).
    pub readings: bool,
    /// Readings the user hid, by id.
    pub hidden_readings: Vec<String>,
    /// View switches the panel modules keep (U3: "show_rider", …), by name; absent
    /// means the module's default. Modules add names here instead of new fields.
    pub flags: std::collections::BTreeMap<String, bool>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Lang::It,
            theme: ThemeMode::System,
            accent: Accent::Blue,
            units: Units::Millimetres,
            ui_scale: 1.0,
            layout: LayoutMemory::default(),
            recent: Vec::new(),
            bottom_open: false,
            wheel: WheelMode::Zoom,
            readings: true,
            hidden_readings: Vec::new(),
            flags: Default::default(),
        }
    }
}

impl Settings {
    pub const SCALES: [f32; 3] = [1.0, 1.25, 1.5];

    pub fn add_recent(&mut self, name: &str, path: &str, when: u64) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, Recent { name: name.to_owned(), path: path.to_owned(), when });
        self.recent.truncate(8);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Layout,
    Units,
    Navigation,
    Shortcuts,
}

impl Page {
    pub const ALL: [Page; 6] = [Page::General, Page::Appearance, Page::Layout, Page::Units, Page::Navigation, Page::Shortcuts];

    /// The page's message key (its title).
    pub fn key(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Appearance => "appearance",
            Page::Layout => "layout",
            Page::Units => "units",
            Page::Navigation => "navigation",
            Page::Shortcuts => "shortcuts",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Page::General => "settings",
            Page::Appearance => "sun",
            Page::Layout => "panel-right",
            Page::Units => "ruler",
            Page::Navigation => "mouse",
            Page::Shortcuts => "keyboard",
        }
    }
}

/// What the Settings window asks the app to do.
#[derive(Debug, PartialEq)]
pub enum Out {
    Close,
    ResetLayout,
}

/// The Settings window: page list on the left, rows on the right, footer.
/// Width 720 (560–960), at most 85 % of the window, centred; moved by its
/// header and resized by its side edges, remembered in `win` (§3.7).
pub fn window(
    ui: &mut Ui,
    s: &mut Settings,
    page: &mut Page,
    layout_note: &str,
    win: &mut bikecraft_ui_kit::panels::PanelPrefs,
) -> Vec<Out> {
    let lang = s.lang;
    let t = theme::tokens(ui.ctx());
    let mut out = Vec::new();
    let screen = ui.ctx().content_rect();
    // Dim the app behind and catch its clicks.
    egui::Area::new(egui::Id::NULL.with("settings-dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ui.ctx(), |ui| {
        let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(r, 0.0, egui::Color32::from_black_alpha(if t.dark { 120 } else { 70 }));
    });
    let rect = bikecraft_ui_kit::panels::window_rect(screen, win, 600.0);
    egui::Area::new(egui::Id::NULL.with("settings-window")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
        ui.set_min_size(rect.size());
        ui.set_max_size(rect.size());
        let p = ui.painter();
        p.add(
            egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: egui::Color32::from_black_alpha(80) }
                .as_shape(rect, CornerRadius::same(size::RADIUS_XL)),
        );
        p.rect(rect, CornerRadius::same(size::RADIUS_XL), t.panel, Stroke::new(1.0, t.border), StrokeKind::Inside);
        // Header
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), 48.0));
        p.text(
            head.left_center() + vec2(18.0, 0.0),
            Align2::LEFT_CENTER,
            lang.t("settings"),
            theme::font_semibold(size::FONT_SUBTITLE + 1.0),
            t.text,
        );
        p.hline(rect.x_range(), head.bottom(), Stroke::new(1.0, t.border));
        let grab = Rect::from_min_max(head.min, pos2(head.right() - 44.0, head.bottom()));
        crate::workspace::window_moves(ui, &t, "settings", grab, rect, win);
        let close = Rect::from_center_size(pos2(head.right() - 24.0, head.center().y), vec2(28.0, 28.0));
        if widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover).clicked() {
            out.push(Out::Close);
        }
        // Page list
        let list = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.left() + 180.0, rect.bottom() - 52.0));
        p.rect_filled(list.shrink2(vec2(0.0, 0.5)), CornerRadius::ZERO, t.toolbar);
        p.vline(list.right(), list.y_range(), Stroke::new(1.0, t.border));
        for (i, pg) in Page::ALL.iter().enumerate() {
            let (key, icon) = (pg.key(), pg.icon());
            let r = Rect::from_min_size(pos2(list.left() + 8.0, list.top() + 10.0 + i as f32 * 34.0), vec2(list.width() - 16.0, 30.0));
            let resp = ui.interact(r, egui::Id::NULL.with(("settings-page", key)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *page == *pg, lang.t(key)));
            let sel = *page == *pg;
            if sel {
                ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.hover);
            }
            bikecraft_ui_kit::icons::paint(
                ui,
                Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(15.0, 15.0)),
                icon,
                if sel { t.accent } else { t.icon },
            );
            ui.painter().text(
                pos2(r.left() + 32.0, r.center().y),
                Align2::LEFT_CENTER,
                lang.t(key),
                if sel { theme::font_semibold(size::FONT_BUTTON) } else { theme::font_medium(size::FONT_BUTTON) },
                t.text,
            );
            if resp.clicked() {
                *page = *pg;
            }
        }
        // Body
        let body = Rect::from_min_max(pos2(list.right() + 20.0, head.bottom() + 14.0), pos2(rect.right() - 20.0, rect.bottom() - 60.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);
        let body_ui = &mut child;
        match page {
            Page::General => {
                widgets::section(body_ui, lang.t("general"));
                widgets::setting_row(body_ui, lang.t("language"), Some(lang.t("language_hint")), |ui| {
                    egui::ComboBox::from_id_salt("set-lang").selected_text(s.lang.native_name()).width(160.0).show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            ui.selectable_value(&mut s.lang, l, l.native_name());
                        }
                    });
                });
                body_ui.add_space(10.0);
                body_ui.label(RichText::new(lang.t("settings_auto")).size(size::FONT_SMALL).color(t.text_dim));
            }
            Page::Appearance => {
                widgets::section(body_ui, lang.t("appearance"));
                widgets::setting_row(body_ui, lang.t("theme"), None, |ui| {
                    widgets::segmented(
                        ui,
                        egui::Id::NULL.with("set-theme"),
                        &mut s.theme,
                        &[
                            (ThemeMode::Light, lang.t("light").into()),
                            (ThemeMode::Dark, lang.t("dark").into()),
                            (ThemeMode::System, lang.t("system").into()),
                        ],
                    );
                });
                widgets::setting_row(body_ui, lang.t("accent"), None, |ui| {
                    for a in Accent::ALL.iter().rev() {
                        let col = theme::Tokens::new(t.dark, *a).accent;
                        let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, s.accent == *a, format!("{a:?}")));
                        ui.painter().circle_filled(r.center(), 9.0, col);
                        if s.accent == *a {
                            ui.painter().circle_stroke(r.center(), 11.5, Stroke::new(2.0, t.text));
                        }
                        if resp.clicked() {
                            s.accent = *a;
                        }
                    }
                });
                widgets::setting_row(body_ui, lang.t("ui_scale"), Some(lang.t("ui_scale_hint")), |ui| {
                    let opts: Vec<(u32, String)> =
                        Settings::SCALES.iter().map(|v| ((v * 100.0) as u32, format!("{} %", (v * 100.0) as u32))).collect();
                    let mut cur = (s.ui_scale * 100.0).round() as u32;
                    if widgets::segmented(ui, egui::Id::NULL.with("set-scale"), &mut cur, &opts) {
                        s.ui_scale = cur as f32 / 100.0;
                    }
                });
            }
            Page::Layout => {
                widgets::section(body_ui, lang.t("layout"));
                widgets::setting_row(body_ui, lang.t("reset_layout"), Some(lang.t("reset_layout_hint")), |ui| {
                    if widgets::button(ui, lang.t("reset_layout"), widgets::Kind::Secondary, true).clicked() {
                        out.push(Out::ResetLayout);
                    }
                });
                body_ui.add_space(8.0);
                body_ui.label(RichText::new(format!("{}: {layout_note}", lang.t("layout_now"))).size(size::FONT_SMALL).color(t.text_dim));
            }
            Page::Navigation => {
                widgets::section(body_ui, lang.t("navigation"));
                widgets::setting_row(body_ui, lang.t("wheel"), Some(lang.t("wheel_hint")), |ui| {
                    widgets::segmented(
                        ui,
                        egui::Id::NULL.with("set-wheel"),
                        &mut s.wheel,
                        &[(WheelMode::Zoom, lang.t("wheel_zoom").into()), (WheelMode::Pan, lang.t("wheel_pan").into())],
                    );
                });
                widgets::note_row(body_ui, lang.t("pan_how"), lang.t("pan_how_body"));
                widgets::note_row(body_ui, lang.t("zoom_how"), lang.t("zoom_how_body"));
            }
            Page::Shortcuts => {
                widgets::section(body_ui, lang.t("shortcuts"));
                body_ui.label(RichText::new(lang.t("shortcuts_hint")).size(size::FONT_SMALL).color(t.text_dim));
                body_ui.add_space(6.0);
                let mac = body_ui.ctx().os() == egui::os::OperatingSystem::Mac;
                egui::ScrollArea::vertical().id_salt("shortcuts-scroll").auto_shrink([false, false]).show(body_ui, |ui| {
                    for c in crate::commands::COMMANDS {
                        let Some(sc) = c.shortcut else { continue };
                        widgets::value_row(ui, c.label(lang), &sc.text(mac), 260.0);
                    }
                    widgets::value_row(ui, lang.t("search").trim_end_matches(" (S)"), "S", 260.0);
                    widgets::value_row(ui, lang.t("close"), "Esc", 260.0);
                });
            }
            Page::Units => {
                widgets::section(body_ui, lang.t("units"));
                widgets::setting_row(body_ui, lang.t("length_unit"), Some(lang.t("length_hint")), |ui| {
                    widgets::segmented(
                        ui,
                        egui::Id::NULL.with("set-units"),
                        &mut s.units,
                        &[(Units::Millimetres, "mm".into()), (Units::Inches, "in".into())],
                    );
                });
            }
        }
        // Footer
        let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 52.0), rect.max);
        ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, t.border));
        let mut f = ui.new_child(
            egui::UiBuilder::new().max_rect(foot.shrink2(vec2(16.0, 12.0))).layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        if widgets::button(&mut f, lang.t("ok"), widgets::Kind::Primary, true).clicked() {
            out.push(Out::Close);
        }
        if widgets::button(&mut f, lang.t("restore_defaults"), widgets::Kind::Quiet, true).clicked() {
            let keep = (s.recent.clone(), s.layout.clone(), s.lang);
            *s = Settings { recent: keep.0, layout: keep.1, lang: keep.2, ..Settings::default() };
        }
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        out.push(Out::Close);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_round_trip() {
        for u in [Units::Millimetres, Units::Inches] {
            assert!((u.parse(u.show(382.0)) - 382.0).abs() < 1e-9);
        }
        assert_eq!(Units::Inches.format(25.4), "1.00");
    }

    #[test]
    fn recent_list_is_deduplicated_and_capped() {
        let mut s = Settings::default();
        for i in 0..12 {
            s.add_recent("a", &format!("/p/{i}.json"), i);
        }
        s.add_recent("a", "/p/5.json", 99);
        assert_eq!(s.recent.len(), 8);
        assert_eq!(s.recent[0].path, "/p/5.json");
    }
}
