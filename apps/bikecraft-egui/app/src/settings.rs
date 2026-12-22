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
    pub fn format(self, mm: f64, lang: Lang) -> String {
        lang.number(self.show(mm), self.decimals())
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

pub const RECENT_LIMIT: usize = 8;

impl Settings {
    pub const SCALES: [f32; 3] = [1.0, 1.25, 1.5];

    pub fn add_recent(&mut self, name: &str, path: &str, when: u64) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, Recent { name: name.to_owned(), path: path.to_owned(), when });
        self.recent.truncate(RECENT_LIMIT);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Appearance,
    Layout,
    Units,
    Drawing,
    Catalogs,
    Navigation,
    Shortcuts,
    Cad,
    Privacy,
}

/// The page groups of the Settings design (UI plan §3.6): General alone, then
/// Look, Work, Input and Extend.
pub const GROUPS: &[(&str, &[Page])] = &[
    ("", &[Page::General]),
    ("settings.group.look", &[Page::Appearance, Page::Layout]),
    ("settings.group.work", &[Page::Units, Page::Drawing, Page::Catalogs]),
    ("settings.group.input", &[Page::Navigation, Page::Shortcuts]),
    ("settings.group.extend", &[Page::Cad, Page::Privacy]),
];

impl Page {
    pub const ALL: [Page; 10] = [
        Page::General,
        Page::Appearance,
        Page::Layout,
        Page::Units,
        Page::Drawing,
        Page::Catalogs,
        Page::Navigation,
        Page::Shortcuts,
        Page::Cad,
        Page::Privacy,
    ];

    /// The page's message key (its title).
    pub fn key(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Appearance => "appearance",
            Page::Layout => "layout",
            Page::Units => "units",
            Page::Drawing => "settings.page.drawing",
            Page::Catalogs => "settings.page.catalogs",
            Page::Navigation => "navigation",
            Page::Shortcuts => "shortcuts",
            Page::Cad => "settings.page.cad",
            Page::Privacy => "settings.page.privacy",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Page::General => "settings",
            Page::Appearance => "sun",
            Page::Layout => "panel-right",
            Page::Units => "ruler",
            Page::Drawing => "pencil-ruler",
            Page::Catalogs => "book-open",
            Page::Navigation => "mouse",
            Page::Shortcuts => "keyboard",
            Page::Cad => "box",
            Page::Privacy => "lock",
        }
    }

    /// Whether this build has the page: CAD and STEP needs the native app (local
    /// programs and OCCT), so the web build leaves it out.
    pub fn available(self) -> bool {
        self != Page::Cad || cfg!(not(target_family = "wasm"))
    }

    /// The message keys of the page's rows (labels, hints and choices): what the
    /// Settings search reads. Kept next to the page so a new row is searchable.
    pub fn rows(self) -> &'static [&'static str] {
        match self {
            Page::General => &["language", "language_hint", "settings_auto"],
            Page::Appearance => &["theme", "light", "dark", "system", "accent", "ui_scale", "ui_scale_hint"],
            Page::Layout => &["reset_layout", "reset_layout_hint", "layout_now"],
            Page::Units => &["length_unit", "length_hint"],
            Page::Drawing => &["settings.readings", "settings.readingsHint", "settings.hiddenReadings", "settings.showHidden"],
            Page::Catalogs => &["settings.tubeCatalog", "settings.tubeCatalogHint"],
            Page::Navigation => &["wheel", "wheel_hint", "wheel_zoom", "wheel_pan", "pan_how", "zoom_how"],
            Page::Shortcuts => &["shortcuts_hint"],
            Page::Cad => &["settings.step", "settings.stepHint", "settings.programs", "settings.programsHint"],
            Page::Privacy => &["settings.stored", "settings.storedHint", "settings.clearRecent", "settings.clearRecentHint"],
        }
    }
}

/// Lower case without the common Latin accents, so "unita" finds "Unità".
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ß' => 's',
            c => c,
        })
        .collect()
}

/// One page the Settings search found: the page and the labels that matched.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub page: Page,
    /// Message keys of the matching rows (empty when only the title matched).
    pub rows: Vec<&'static str>,
}

/// The Settings search: pages whose title or rows contain every word of `query`
/// in the interface language (or in English, as the command search allows).
/// Pages keep their order; an empty query finds nothing.
pub fn search(lang: Lang, query: &str) -> Vec<Found> {
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let hit = |key: &str| {
        [lang, Lang::En].iter().any(|l| {
            let text = fold(l.t(key));
            words.iter().all(|w| text.contains(w.as_str()))
        })
    };
    Page::ALL
        .iter()
        .filter(|p| p.available())
        .filter_map(|&page| {
            let rows: Vec<&'static str> = page.rows().iter().copied().filter(|k| hit(k)).collect();
            (hit(page.key()) || !rows.is_empty()).then_some(Found { page, rows })
        })
        .collect()
}

/// What the Settings window shows that lives outside [`Settings`].
#[derive(Clone, Debug, Default)]
pub struct Info {
    /// Panel sizes now (Layout page).
    pub layout_note: String,
    /// Records in the tube catalog the core uses (Catalogs page).
    pub tube_records: usize,
    /// Recent projects remembered on this device (Privacy page).
    pub recent: usize,
    /// (program, installed path) for the local CAD programs (CAD and STEP page).
    pub programs: Vec<(&'static str, Option<String>)>,
}

/// What the Settings window asks the app to do.
#[derive(Debug, PartialEq)]
pub enum Out {
    Close,
    ResetLayout,
    ClearRecent,
}

/// The Settings window: search and grouped page list on the left, rows on the
/// right, footer. Width 720 (560–960), at most 85 % of the window, centred;
/// moved by its header and resized by its side edges, remembered in `win` (§3.7).
/// `query` is the search text; ⌘F / Ctrl+F puts the cursor in it.
pub fn window(
    ui: &mut Ui,
    s: &mut Settings,
    page: &mut Page,
    query: &mut String,
    info: &Info,
    win: &mut bikecraft_ui_kit::panels::PanelPrefs,
) -> Vec<Out> {
    let lang = s.lang;
    let t = theme::tokens(ui.ctx());
    let mut out = Vec::new();
    let screen = ui.ctx().content_rect();
    // Dim the app behind and catch its clicks.
    egui::Area::new(egui::Id::NULL.with("settings-dim")).sense(Sense::hover()).order(egui::Order::Middle).fixed_pos(screen.min).show(
        ui.ctx(),
        |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), Sense::CLICK);
            ui.painter().rect_filled(r, 0.0, t.modal_scrim());
        },
    );
    let rect = bikecraft_ui_kit::panels::window_rect(screen, win, 600.0);
    let found = search(lang, query);
    // A search that leaves the open page out shows the first page it found.
    if !query.trim().is_empty() && !found.is_empty() && !found.iter().any(|f| f.page == *page) {
        *page = found[0].page;
    }
    if !page.available() {
        *page = Page::General;
    }
    let window = egui::Area::new(egui::Id::NULL.with("settings-window"))
        .kind(egui::UiKind::Modal)
        .sense(Sense::CLICK)
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min);
    window.show(ui.ctx(), |ui| {
        ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
        ui.ctx().accesskit_node_builder(ui.unique_id(), |n| n.set_bounds(crate::a11y::bounds(rect)));
        ui.set_min_size(rect.size());
        ui.set_max_size(rect.size());
        let p = ui.painter();
        p.add(theme::card_shadow(&t).as_shape(rect, CornerRadius::same(size::RADIUS_XL)));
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
        let title = ui.interact(grab, ui.unique_id().with("title"), Sense::hover());
        crate::a11y::heading(ui, &title, lang.t("settings"));
        crate::workspace::window_moves(ui, &t, "settings", grab, rect, win);
        let close = Rect::from_center_size(pos2(head.right() - 24.0, head.center().y), vec2(28.0, 28.0));
        if widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover).clicked() {
            out.push(Out::Close);
        }
        // Page list: the search box, then the pages by group (or the pages found).
        let list = Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(rect.left() + 196.0, rect.bottom() - 52.0));
        ui.painter().rect_filled(list.shrink2(vec2(0.0, 0.5)), CornerRadius::ZERO, t.toolbar);
        ui.painter().vline(list.right(), list.y_range(), Stroke::new(1.0, t.border));
        let search_rect = Rect::from_min_size(pos2(list.left() + 8.0, list.top() + 8.0), vec2(list.width() - 16.0, size::CONTROL_HEIGHT));
        let search_id = egui::Id::NULL.with("settings-search");
        let mut search_ui = ui.new_child(egui::UiBuilder::new().max_rect(search_rect));
        let edit = search_ui
            .add(egui::TextEdit::singleline(query).id(search_id).desired_width(search_rect.width()).hint_text(lang.t("settings.search")))
            .accessible_name(lang.t("settings.search"));
        if ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F))) {
            edit.request_focus();
        }
        let mut y = search_rect.bottom() + 8.0;
        let item_h = 28.0;
        let mut page_item = |ui: &mut Ui, y: &mut f32, pg: Page, sub: &[&'static str]| {
            let (key, icon) = (pg.key(), pg.icon());
            let r = Rect::from_min_size(pos2(list.left() + 8.0, *y), vec2(list.width() - 16.0, item_h));
            let resp = ui.interact(r, egui::Id::NULL.with(("settings-page", key)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *page == pg, lang.t(key)));
            let sel = *page == pg;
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
            ui.painter().with_clip_rect(r).text(
                pos2(r.left() + 32.0, r.center().y),
                Align2::LEFT_CENTER,
                lang.t(key),
                if sel { theme::font_semibold(size::FONT_BUTTON) } else { theme::font_medium(size::FONT_BUTTON) },
                t.text,
            );
            if resp.clicked() {
                *page = pg;
            }
            *y += item_h + 2.0;
            // The rows a search matched, under their page.
            for row in sub.iter().take(3) {
                let text = widgets::elide(ui, lang.t(row), theme::font(size::FONT_SMALL), r.width() - 36.0);
                ui.painter().with_clip_rect(list).text(
                    pos2(r.left() + 32.0, *y + 8.0),
                    Align2::LEFT_CENTER,
                    text,
                    theme::font(size::FONT_SMALL),
                    t.text_dim,
                );
                *y += 17.0;
            }
        };
        if query.trim().is_empty() {
            for (group, pages) in GROUPS {
                let pages: Vec<Page> = pages.iter().copied().filter(|p| p.available()).collect();
                if pages.is_empty() {
                    continue;
                }
                if !group.is_empty() {
                    y += 4.0;
                    ui.painter().text(
                        pos2(list.left() + 14.0, y + 8.0),
                        Align2::LEFT_CENTER,
                        lang.t(group).to_uppercase(),
                        theme::font_semibold(size::FONT_SMALL - 0.5),
                        t.text_dim,
                    );
                    y += 18.0;
                }
                for pg in pages {
                    page_item(ui, &mut y, pg, &[]);
                }
            }
        } else if found.is_empty() {
            let note = ui.painter().layout(
                lang.f("settings.noMatch", &[("query", query.trim())]),
                theme::font(size::FONT_SMALL),
                t.text_dim,
                list.width() - 28.0,
            );
            ui.painter().galley(pos2(list.left() + 14.0, y + 4.0), note, t.text_dim);
        } else {
            // Pages that would fall below the list are left out (a broad query matches most pages).
            for f in &found {
                if y + item_h > list.bottom() {
                    break;
                }
                page_item(ui, &mut y, f.page, &f.rows);
            }
        }
        // Body
        let body = Rect::from_min_max(pos2(list.right() + 20.0, head.bottom() + 14.0), pos2(rect.right() - 20.0, rect.bottom() - 60.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);
        let body_ui = &mut child;
        widgets::section(body_ui, lang.t(page.key()));
        match page {
            Page::General => {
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
                    let name_of = |a: Accent| {
                        lang.t(match a {
                            Accent::Blue => "colorSc2.accent.blue",
                            Accent::Teal => "colorSc2.accent.teal",
                            Accent::Green => "colorSc2.accent.green",
                            Accent::Orange => "colorSc2.accent.orange",
                            Accent::Violet => "colorSc2.accent.violet",
                        })
                    };
                    let mut shown = name_of(s.accent);
                    for a in Accent::ALL.iter().rev() {
                        let name = name_of(*a);
                        let col = theme::Tokens::new(t.dark, *a).accent;
                        let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, s.accent == *a, name));
                        ui.painter().circle_filled(r.center(), 9.0, col);
                        if s.accent == *a {
                            ui.painter().circle_stroke(r.center(), 11.5, Stroke::new(2.0, t.text));
                        }
                        if resp.has_focus() {
                            ui.painter().circle_stroke(r.center(), 12.5, Stroke::new(2.0, t.accent));
                        }
                        if resp.hovered() || resp.has_focus() {
                            shown = name;
                        }
                        if resp.clicked() {
                            s.accent = *a;
                            shown = name;
                        }
                    }
                    ui.label(shown);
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
                widgets::setting_row(body_ui, lang.t("reset_layout"), Some(lang.t("reset_layout_hint")), |ui| {
                    if widgets::button(ui, lang.t("reset_layout"), widgets::Kind::Secondary, true).clicked() {
                        out.push(Out::ResetLayout);
                    }
                });
                body_ui.add_space(8.0);
                body_ui.label(
                    RichText::new(format!("{}: {}", lang.t("layout_now"), info.layout_note)).size(size::FONT_SMALL).color(t.text_dim),
                );
            }
            Page::Units => {
                widgets::setting_row(body_ui, lang.t("length_unit"), Some(lang.t("length_hint")), |ui| {
                    widgets::segmented(
                        ui,
                        egui::Id::NULL.with("set-units"),
                        &mut s.units,
                        &[(Units::Millimetres, "mm".into()), (Units::Inches, "in".into())],
                    );
                });
            }
            Page::Drawing => {
                widgets::setting_row(body_ui, lang.t("settings.readings"), Some(lang.t("settings.readingsHint")), |ui| {
                    ui.checkbox(&mut s.readings, "");
                });
                let hidden = s.hidden_readings.len();
                widgets::setting_row(
                    body_ui,
                    lang.t("settings.hiddenReadings"),
                    Some(lang.f("settings.hiddenCount", &[("count", &hidden.to_string())]).as_str()),
                    |ui| {
                        if widgets::button(ui, lang.t("settings.showHidden"), widgets::Kind::Secondary, hidden > 0).clicked() {
                            s.hidden_readings.clear();
                        }
                    },
                );
            }
            Page::Catalogs => {
                widgets::note_row(
                    body_ui,
                    lang.t("settings.tubeCatalog"),
                    &lang.f("settings.tubeCatalogBody", &[("count", &info.tube_records.to_string())]),
                );
                body_ui.label(RichText::new(lang.t("settings.tubeCatalogHint")).size(size::FONT_SMALL).color(t.text_dim));
            }
            Page::Navigation => {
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
                body_ui.label(RichText::new(lang.t("shortcuts_hint")).size(size::FONT_SMALL).color(t.text_dim));
                body_ui.add_space(6.0);
                let mac = body_ui.ctx().os() == egui::os::OperatingSystem::Mac;
                egui::ScrollArea::vertical().id_salt("shortcuts-scroll").auto_shrink([false, false]).show(body_ui, |ui| {
                    for c in crate::commands::COMMANDS {
                        let Some(sc) = c.shortcut else { continue };
                        widgets::value_row(ui, c.label(lang), &sc.text(mac), 260.0);
                    }
                    widgets::value_row(ui, lang.t("search").trim_end_matches(" (S)"), "S", 260.0);
                    widgets::value_row(ui, lang.t("settings.search"), if mac { "⌘F" } else { "Ctrl+F" }, 260.0);
                    widgets::value_row(ui, lang.t("close"), "Esc", 260.0);
                });
            }
            Page::Cad => {
                widgets::note_row(body_ui, lang.t("settings.step"), lang.t("settings.stepHint"));
                widgets::section(body_ui, lang.t("settings.programs"));
                for (name, path) in &info.programs {
                    let shown = path.clone().unwrap_or_else(|| lang.t("settings.notFound").to_string());
                    widgets::value_row(body_ui, name, &shown, 140.0);
                }
                body_ui.add_space(6.0);
                body_ui.label(RichText::new(lang.t("settings.programsHint")).size(size::FONT_SMALL).color(t.text_dim));
            }
            Page::Privacy => {
                widgets::note_row(body_ui, lang.t("settings.stored"), lang.t("settings.storedHint"));
                widgets::setting_row(
                    body_ui,
                    lang.t("settings.clearRecent"),
                    Some(lang.f("settings.clearRecentHint", &[("count", &info.recent.to_string())]).as_str()),
                    |ui| {
                        if widgets::button(ui, lang.t("settings.clearRecent"), widgets::Kind::Secondary, info.recent > 0).clicked() {
                            out.push(Out::ClearRecent);
                        }
                    },
                );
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
        assert_eq!(Units::Inches.format(25.4, Lang::En), "1");
    }

    #[test]
    fn settings_search_finds_pages_by_their_rows_in_each_language() {
        let pages = |lang: Lang, query: &str| search(lang, query).into_iter().map(|f| f.page).collect::<Vec<_>>();
        // A row label finds its page: the accent colour lives on Appearance.
        assert_eq!(pages(Lang::En, "accent"), [Page::Appearance]);
        assert_eq!(pages(Lang::It, "accento"), [Page::Appearance]);
        // Accents and case do not matter; English works in any language.
        assert_eq!(pages(Lang::It, "UNITA"), [Page::Units]);
        assert!(pages(Lang::De, "wheel").contains(&Page::Navigation));
        assert!(pages(Lang::Fr, "lecture").contains(&Page::Drawing), "{:?}", pages(Lang::Fr, "lecture"));
        // The new pages are reachable: privacy and the tube catalog.
        assert!(pages(Lang::En, "recent").contains(&Page::Privacy));
        assert!(pages(Lang::Es, "tubos").contains(&Page::Catalogs));
        // Privacy names My parts, kept on this device (#311).
        assert!(pages(Lang::En, "my parts device").contains(&Page::Privacy));
        assert!(pages(Lang::It, "mie parti dispositivo").contains(&Page::Privacy));
        // Every word must match; nothing found is an empty list.
        assert!(search(Lang::En, "accent zzz").is_empty());
        assert!(search(Lang::En, "  ").is_empty());
        let found = search(Lang::En, "mouse wheel");
        assert_eq!(found[0].page, Page::Navigation);
        assert!(found[0].rows.contains(&"wheel"));
    }

    #[test]
    fn settings_pages_follow_the_design_groups() {
        let grouped: Vec<Page> = GROUPS.iter().flat_map(|(_, pages)| pages.iter().copied()).collect();
        assert_eq!(grouped, Page::ALL);
        assert_eq!(
            GROUPS.iter().map(|g| g.0).collect::<Vec<_>>(),
            ["", "settings.group.look", "settings.group.work", "settings.group.input", "settings.group.extend"]
        );
        for page in Page::ALL {
            assert!(bikecraft_ui_kit::icons::NAMES.contains(&page.icon()), "{page:?} icon");
            for key in std::iter::once(page.key()).chain(page.rows().iter().copied()) {
                for lang in Lang::ALL {
                    assert!(lang.has(key), "{key} in {lang:?}");
                }
            }
        }
        assert_eq!(Page::Cad.available(), cfg!(not(target_family = "wasm")));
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
