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

#[inline(never)]
fn setting_row(ui: &mut Ui, label: &str, hint: Option<&str>, add: &mut dyn FnMut(&mut Ui)) {
    if ui.available_width() >= 460.0 {
        widgets::setting_row(ui, label, hint, add);
    } else {
        ui.add_space(6.0);
        ui.label(RichText::new(label).font(theme::font_medium(size::FONT_LABEL)));
        if let Some(hint) = hint {
            ui.label(RichText::new(hint).size(size::FONT_SMALL).color(theme::tokens(ui.ctx()).text_dim));
        }
        add(ui);
    }
}

/// One joined control where the labels fit side by side, else buttons that wrap or stack.
#[inline(never)]
fn choices(ui: &mut Ui, id: &str, selected: Option<usize>, labels: &[&str]) -> Option<usize> {
    let options: Vec<(usize, String)> = labels.iter().enumerate().map(|(i, &label)| (i, label.to_owned())).collect();
    if widgets::segmented_width(ui, &options) <= ui.available_width() {
        let mut value = selected.unwrap_or(usize::MAX);
        return widgets::segmented(ui, egui::Id::NULL.with(id), &mut value, &options).then_some(value);
    }
    // The row on the desktop runs from the right; the choices still read from the left.
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), size::CONTROL_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
        |ui| {
            let mut clicked = None;
            for (index, &label) in labels.iter().enumerate() {
                let selected = selected == Some(index);
                let response = ui.add(egui::Button::selectable(selected, label).wrap());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
                if response.clicked() {
                    clicked = Some(index);
                }
            }
            clicked
        },
    )
    .inner
}

fn settings_action(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    if widgets::button_size(ui, label, None).x > ui.available_width() {
        widgets::wide_button(ui, label, enabled).clicked()
    } else {
        widgets::button(ui, label, widgets::Kind::Secondary, enabled).clicked()
    }
}

// A clipped row is painted for continuity, but only whole rows are interactive.
#[inline(never)]
fn list_options(
    ui: &mut Ui,
    anchor: egui::Id,
    labels: &[(&str, egui::Id)],
    selected: Option<usize>,
    focus: &mut bikecraft_ui_kit::focus::Responsive,
) -> Option<usize> {
    use egui::{Key, Modifiers};

    if labels.is_empty() {
        return None;
    }
    let id = ui.layer_id().id;
    let clip = ui.clip_rect();
    let bounds = Rect::from_x_y_ranges(ui.max_rect().x_range(), clip.y_range()).intersect(clip);
    ui.ctx().accesskit_node_builder(id, |n| n.set_bounds(crate::a11y::bounds(bounds)));
    let (focused, filter) = ui.memory(|m| (m.focused(), m.allows_interaction(ui.layer_id())));
    let current = (0..labels.len()).find(|&index| focused == Some(id.with(index)));
    let mut pending = ui.data_mut(|d| d.remove_temp::<usize>(id)).filter(|&i| i < labels.len());
    let mut keyboard_move = false;
    if filter && !ui.is_sizing_pass() {
        let key = ui.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, Key::Tab)
                || input.consume_key(Modifiers::SHIFT, Key::Tab)
                || input.consume_key(Modifiers::NONE, Key::Escape)
            {
                Some(Key::Escape)
            } else {
                [Key::ArrowDown, Key::ArrowUp, Key::Home, Key::End, Key::PageDown, Key::PageUp]
                    .into_iter()
                    .find(|&key| input.consume_key(Modifiers::NONE, key))
            }
        });
        if key == Some(Key::Escape) {
            ui.close();
            ui.memory_mut(|m| m.request_focus(anchor));
            return None;
        } else if let Some(key) = key {
            keyboard_move = true;
            let last = labels.len() - 1;
            let index = pending.or(current).or(selected).unwrap_or(0);
            let page = ((clip.height() / (size::CONTROL_HEIGHT + ui.spacing().item_spacing.y)) as usize).max(1);
            pending = Some(match key {
                Key::ArrowDown => {
                    if index == last {
                        0
                    } else {
                        index + 1
                    }
                }
                Key::ArrowUp => {
                    if index == 0 {
                        last
                    } else {
                        index - 1
                    }
                }
                Key::Home => 0,
                Key::End => last,
                Key::PageDown => (index + page).min(last),
                _ => index.saturating_sub(page),
            });
        }
    }

    let t = theme::tokens(ui.ctx());
    let width = ui.available_width();
    for (index, &(label, equivalent)) in labels.iter().enumerate() {
        let galley = ui.painter().layout(label.to_owned(), theme::font(size::FONT_BODY), t.text, (width - 16.0).max(1.0));
        let (_, rect) = ui.allocate_space(vec2(width, (galley.size().y + 8.0).max(size::CONTROL_HEIGHT)));
        let hit = rect.intersect(clip);
        let item = (hit.height() + 0.5 >= rect.height()).then(|| ui.interact(hit, id.with(index), Sense::click()));
        if pending == Some(index) && !ui.is_sizing_pass() {
            if let Some(item) = &item {
                item.request_focus();
                pending = None;
                ui.ctx().request_repaint();
            } else {
                widgets::reveal(ui, rect);
                if keyboard_move {
                    ui.ctx().request_discard("Reveal focused settings option");
                }
            }
        }
        let active = selected == Some(index);
        if active || item.as_ref().is_some_and(|item| item.hovered() || item.has_focus()) {
            ui.painter().rect_filled(rect, CornerRadius::same(size::RADIUS_MD), if active { t.accent_soft } else { t.hover });
        }
        if let Some(item) = &item {
            widgets::focus_outline(ui, item, rect, size::RADIUS_MD, t.accent);
        }
        ui.painter().galley(rect.left_center() + vec2(8.0, -galley.size().y / 2.0), galley, t.text);
        if let Some(item) = item {
            focus.item(&item, equivalent);
            item.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
            crate::a11y::option(&item, active);
            if item.clicked() {
                ui.close();
                ui.memory_mut(|m| m.request_focus(anchor));
                return Some(index);
            }
        }
    }
    if let Some(index) = pending {
        ui.data_mut(|d| d.insert_temp(id, index));
    }
    None
}

#[inline(never)]
fn settings_combo(
    ui: &mut Ui,
    id: &'static str,
    text: &str,
    width: f32,
    labels: &[(&str, egui::Id)],
    selected: Option<usize>,
    focus: &mut bikecraft_ui_kit::focus::Responsive,
) -> (egui::Response, Option<usize>) {
    let anchor = ui.make_persistent_id(egui::IdSalt::new(id));
    let popup = anchor.with("popup");
    if egui::Popup::is_id_open(ui.ctx(), popup) {
        // The list owns these keys even while its next row is scrolling into view.
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    } else {
        ui.data_mut(|d| d.remove_temp::<usize>(popup));
    }
    let mut choice = None;
    let menu = egui::ComboBox::from_id_salt(id)
        .selected_text(text)
        .width(width)
        .height(168.0)
        .truncate()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .popup_style(egui::style::StyleModifier::new(|style| {
            style.spacing.scroll = egui::style::ScrollStyle { foreground_color: true, ..egui::style::ScrollStyle::solid() };
        }))
        .show_ui(ui, |ui| choice = list_options(ui, anchor, labels, selected, focus));
    debug_assert_eq!(menu.response.id, anchor);
    let open = egui::Popup::is_id_open(ui.ctx(), popup);
    if open {
        focus.popup(popup);
    }
    focus.control(&menu.response);
    ui.ctx().accesskit_node_builder(anchor, |n| n.set_expanded(open));
    (menu.response, choice)
}

pub(crate) fn show_scroll_thumb(style: &mut egui::Style) {
    style.spacing.scroll.foreground_color = true;
    style.spacing.scroll.dormant_handle_opacity = 0.72;
}

// A phone keyboard can shrink the visible viewport without resizing the canvas.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function settings_viewport_edge(bottom) {
    const v = window.visualViewport;
    return v && v.scale === 1 ? (v.offsetTop + (bottom ? v.height : 0)) / window.innerHeight : Number(bottom);
}")]
extern "C" {
    fn settings_viewport_edge(bottom: bool) -> f32;
}

/// The Settings window: search and grouped page list on the left, rows on the
/// right, footer. The desktop window remembers its position and width in `win`.
/// Narrow or short screens put the page selector above the scrolling body.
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
    #[cfg(target_family = "wasm")]
    let screen = Rect::from_min_max(
        pos2(screen.left(), egui::lerp(screen.y_range(), settings_viewport_edge(false))),
        pos2(screen.right(), egui::lerp(screen.y_range(), settings_viewport_edge(true))),
    );
    let rect = bikecraft_ui_kit::panels::window_rect(screen, win, 600.0);
    let narrow = rect.width() < 535.0 || rect.height() < 400.0;
    let rect = if narrow { screen.shrink(6.0) } else { rect };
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
        let short = rect.height() < 250.0;
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), if short { 36.0 } else { 48.0 }));
        let reset = lang.t("restore_defaults");
        let ok = lang.t("ok");
        let padding = if short { 8.0 } else { 12.0 };
        let footer_width = rect.width() - 16.0;
        let gap = ui.spacing().item_spacing;
        let stack = widgets::button_size(ui, reset, None).x + widgets::button_size(ui, ok, None).x + gap.x > footer_width;
        let reset_height = if stack { widgets::button_size(ui, reset, Some(footer_width)).y } else { 0.0 };
        let nav_height = if short { size::CONTROL_HEIGHT + 20.0 } else { size::CONTROL_HEIGHT * 2.0 + 28.0 };
        let stacked_body = rect.height() - head.height() - nav_height - padding * 2.0 - size::CONTROL_HEIGHT - reset_height - gap.y;
        // Leave room for the first control below a wrapped row description.
        let reset_in_body = stack && stacked_body < 180.0;
        let footer_height = padding * 2.0 + size::CONTROL_HEIGHT + if stack && !reset_in_body { reset_height + gap.y } else { 0.0 };
        let footer_top = rect.bottom() - footer_height;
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
        if !narrow {
            crate::workspace::window_moves(ui, &t, "settings", grab, rect, win);
        }
        let close = Rect::from_center_size(pos2(head.right() - 24.0, head.center().y), vec2(28.0, 28.0));
        if widgets::icon_button_at(ui, close, "x", lang.t("close"), t.icon, t.hover).clicked() {
            out.push(Out::Close);
        }
        // Page list: the search box, then the pages by group (or the pages found).
        let list =
            Rect::from_min_max(pos2(rect.left(), head.bottom()), pos2(if narrow { rect.right() } else { rect.left() + 196.0 }, footer_top));
        ui.painter().rect_filled(list.shrink2(vec2(0.0, 0.5)), CornerRadius::ZERO, t.toolbar);
        if !narrow {
            ui.painter().vline(list.right(), list.y_range(), Stroke::new(1.0, t.border));
        }
        let nav_width = list.width() - 16.0;
        let search_width = if short { (nav_width - 8.0) * 0.5 } else { nav_width };
        let search_rect = Rect::from_min_size(pos2(list.left() + 8.0, list.top() + 8.0), vec2(search_width, size::CONTROL_HEIGHT));
        let search_id = egui::Id::NULL.with("settings-search");
        let mut search_ui = ui.new_child(egui::UiBuilder::new().max_rect(search_rect));
        let edit = search_ui
            .add(egui::TextEdit::singleline(query).id(search_id).desired_width(search_rect.width()).hint_text(lang.t("settings.search")))
            .accessible_name(lang.t("settings.search"));
        #[cfg(target_family = "wasm")]
        if edit.has_focus() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
        }
        if ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F))) {
            edit.request_focus();
        }
        let mut y = search_rect.bottom() + 8.0;
        let item_h = 28.0;
        let searching = !query.trim().is_empty();
        let picker = narrow && (!searching || !found.is_empty());
        let mut page_focus = bikecraft_ui_kit::focus::Responsive::new(ui, egui::Id::NULL.with("settings-page-focus"));
        let mut nav_anchor = search_id;
        let mut page_item = |ui: &mut Ui, y: &mut f32, pg: Page, sub: &[&'static str]| {
            let (key, icon) = (pg.key(), pg.icon());
            let r = Rect::from_min_size(pos2(list.left() + 8.0, *y), vec2(list.width() - 16.0, item_h));
            let resp = ui.interact(r, egui::Id::NULL.with(("settings-page", key)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, *page == pg, lang.t(key)));
            page_focus.control(&resp);
            let sel = *page == pg;
            if sel {
                nav_anchor = resp.id;
            }
            if sel {
                ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(size::RADIUS_MD), t.hover);
            }
            widgets::focus_outline(ui, &resp, r, size::RADIUS_MD, t.accent);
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
        if picker {
            let nav = if short {
                Rect::from_min_size(pos2(search_rect.right() + 8.0, search_rect.top()), search_rect.size())
            } else {
                Rect::from_min_size(pos2(search_rect.left(), y), search_rect.size())
            };
            let mut nav_ui = ui.new_child(egui::UiBuilder::new().id_salt("page-picker").max_rect(nav));
            let pages: Vec<_> =
                Page::ALL.into_iter().filter(|pg| pg.available() && (!searching || found.iter().any(|f| f.page == *pg))).collect();
            let labels: Vec<_> = pages.iter().map(|pg| (lang.t(pg.key()), egui::Id::NULL.with(("settings-page", pg.key())))).collect();
            let selected = pages.iter().position(|pg| pg == page);
            let (response, choice) =
                settings_combo(&mut nav_ui, "settings-page", lang.t(page.key()), nav.width(), &labels, selected, &mut page_focus);
            if let Some(choice) = choice {
                *page = pages[choice];
            }
            nav_anchor = response.id;
            y = response.rect.bottom() + 8.0;
        } else if !searching {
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
        } else if found.is_empty() && !narrow {
            let note = ui.painter().layout(
                lang.f("settings.noMatch", &[("query", query.trim())]),
                theme::font(size::FONT_SMALL),
                t.text_dim,
                list.width() - 28.0,
            );
            ui.painter().galley(pos2(list.left() + 14.0, y + 4.0), note, t.text_dim);
        } else if !narrow {
            // Pages that would fall below the list are left out (a broad query matches most pages).
            for f in &found {
                if y + item_h > list.bottom() {
                    break;
                }
                page_item(ui, &mut y, f.page, &f.rows);
            }
        }
        page_focus.finish(ui, Some(nav_anchor), rect, picker, false);
        // Body
        let body_start = if narrow { pos2(rect.left() + 12.0, y + 4.0) } else { pos2(list.right() + 20.0, head.bottom() + 14.0) };
        let body = Rect::from_min_max(body_start, pos2(rect.right() - if narrow { 12.0 } else { 20.0 }, footer_top - 2.0));
        let mut child =
            ui.new_child(egui::UiBuilder::new().id_salt("page-body").max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(body);
        if !narrow {
            child.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
        }
        show_scroll_thumb(child.style_mut());
        let mut reset_clicked = false;
        // The keyboard can leave less room than egui's default minimum scroll height.
        let scroll = egui::ScrollArea::vertical().min_scrolled_height(0.0).id_salt(page.key()).auto_shrink([false, false]);
        widgets::scroll_body(&mut child, scroll, &mut |body_ui| {
            if narrow && searching && found.is_empty() {
                body_ui
                    .label(RichText::new(lang.f("settings.noMatch", &[("query", query.trim())])).size(size::FONT_SMALL).color(t.text_dim));
            } else {
                show_page(body_ui, s, *page, info, &mut out, lang, &t);
            }
            if reset_in_body {
                body_ui.add_space(8.0);
                reset_clicked = widgets::wide_button(body_ui, reset, true).clicked();
            }
        });
        // Footer
        let foot = Rect::from_min_max(pos2(rect.left(), footer_top), rect.max);
        ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, t.border));
        let layout = if stack && !reset_in_body {
            egui::Layout::top_down(egui::Align::Max)
        } else {
            egui::Layout::right_to_left(egui::Align::Center)
        };
        // A narrow window has no room for the desktop's wider margin.
        let inset = if narrow { 8.0 } else { 16.0 };
        let mut f = ui.new_child(egui::UiBuilder::new().max_rect(foot.shrink2(vec2(inset, padding))).layout(layout));
        if widgets::button(&mut f, ok, widgets::Kind::Primary, true).clicked() {
            out.push(Out::Close);
        }
        if !reset_in_body {
            reset_clicked = if stack {
                widgets::wide_button(&mut f, reset, true).clicked()
            } else {
                widgets::button(&mut f, reset, widgets::Kind::Quiet, true).clicked()
            };
        }
        if reset_clicked {
            let keep = (s.recent.clone(), s.layout.clone(), s.lang);
            *s = Settings { recent: keep.0, layout: keep.1, lang: keep.2, ..Settings::default() };
        }
    });
    out
}

fn show_page(body_ui: &mut Ui, s: &mut Settings, page: Page, info: &Info, out: &mut Vec<Out>, lang: Lang, t: &theme::Tokens) {
    widgets::section(body_ui, lang.t(page.key()));
    match page {
        Page::General => {
            setting_row(body_ui, lang.t("language"), Some(lang.t("language_hint")), &mut |ui| {
                let labels = Lang::ALL.map(|lang| (lang.native_name(), ui.make_persistent_id(egui::IdSalt::new("set-lang"))));
                let mut focus = bikecraft_ui_kit::focus::Responsive::new(ui, egui::Id::NULL.with("settings-language-focus"));
                let width = 160.0_f32.min(ui.available_width());
                let selected = Lang::ALL.iter().position(|&l| l == s.lang);
                let (response, choice) = settings_combo(ui, "set-lang", s.lang.native_name(), width, &labels, selected, &mut focus);
                focus.finish(ui, Some(response.id), ui.clip_rect(), false, true);
                if let Some(choice) = choice {
                    s.lang = Lang::ALL[choice];
                }
            });
            body_ui.add_space(10.0);
            body_ui.label(RichText::new(lang.t("settings_auto")).size(size::FONT_SMALL).color(t.text_dim));
        }
        Page::Appearance => {
            setting_row(body_ui, lang.t("theme"), None, &mut |ui| {
                let modes = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];
                let selected = modes.iter().position(|&mode| mode == s.theme);
                if let Some(index) = choices(ui, "set-theme", selected, &[lang.t("light"), lang.t("dark"), lang.t("system")]) {
                    s.theme = modes[index];
                }
            });
            setting_row(body_ui, lang.t("accent"), None, &mut |ui| {
                let name_of = |a: Accent| {
                    lang.t(match a {
                        Accent::Blue => "colorSc2.accent.blue",
                        Accent::Teal => "colorSc2.accent.teal",
                        Accent::Green => "colorSc2.accent.green",
                        Accent::Orange => "colorSc2.accent.orange",
                        Accent::Violet => "colorSc2.accent.violet",
                    })
                };
                // The colour's name, then the colours from blue to violet. The name is written
                // last, as it follows the colour pointed at. In the desktop row, which runs
                // from the right, that puts it left of them; narrower, it has its own line
                // above, so the colours do not move as it changes.
                let side = ui.layout().is_horizontal();
                let line = (!side).then(|| ui.allocate_space(vec2(ui.available_width(), 18.0)).1);
                let count = Accent::ALL.len() as f32;
                let width = if side { count * 24.0 + (count - 1.0) * ui.spacing().item_spacing.x } else { ui.available_width() };
                let mut shown = name_of(s.accent);
                let colours = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(!side);
                ui.allocate_ui_with_layout(vec2(width, 24.0), colours, |ui| {
                    for a in Accent::ALL {
                        let name = name_of(a);
                        let col = theme::Tokens::new(t.dark, a).accent;
                        let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, s.accent == a, name));
                        ui.painter().circle_filled(r.center(), 9.0, col);
                        if s.accent == a {
                            ui.painter().circle_stroke(r.center(), 11.5, Stroke::new(2.0, t.text));
                        }
                        if resp.has_focus() {
                            ui.painter().circle_stroke(r.center(), 12.5, Stroke::new(2.0, t.accent));
                        }
                        if resp.hovered() || resp.has_focus() {
                            shown = name;
                        }
                        if resp.clicked() {
                            s.accent = a;
                            shown = name;
                        }
                    }
                });
                match line {
                    Some(line) => ui.new_child(egui::UiBuilder::new().max_rect(line)).label(shown),
                    None => ui.label(shown),
                };
            });
            setting_row(body_ui, lang.t("ui_scale"), Some(lang.t("ui_scale_hint")), &mut |ui| {
                let labels = Settings::SCALES.map(|scale| format!("{} %", (scale * 100.0) as u32));
                let selected = Settings::SCALES.iter().position(|&scale| (s.ui_scale * 100.0).round() == scale * 100.0);
                if let Some(index) = choices(ui, "set-scale", selected, &labels.each_ref().map(String::as_str)) {
                    s.ui_scale = Settings::SCALES[index];
                }
            });
        }
        Page::Layout => {
            setting_row(body_ui, lang.t("reset_layout"), Some(lang.t("reset_layout_hint")), &mut |ui| {
                if settings_action(ui, lang.t("reset_layout"), true) {
                    out.push(Out::ResetLayout);
                }
            });
            body_ui.add_space(8.0);
            body_ui
                .label(RichText::new(format!("{}: {}", lang.t("layout_now"), info.layout_note)).size(size::FONT_SMALL).color(t.text_dim));
        }
        Page::Units => {
            setting_row(body_ui, lang.t("length_unit"), Some(lang.t("length_hint")), &mut |ui| {
                let units = [Units::Millimetres, Units::Inches];
                if let Some(index) = choices(ui, "set-units", units.iter().position(|&unit| unit == s.units), &units.map(Units::suffix)) {
                    s.units = units[index];
                }
            });
        }
        Page::Drawing => {
            setting_row(body_ui, lang.t("settings.readings"), Some(lang.t("settings.readingsHint")), &mut |ui| {
                ui.checkbox(&mut s.readings, "").accessible_name(lang.t("settings.readings"));
            });
            let hidden = s.hidden_readings.len();
            setting_row(
                body_ui,
                lang.t("settings.hiddenReadings"),
                Some(lang.f("settings.hiddenCount", &[("count", &hidden.to_string())]).as_str()),
                &mut |ui| {
                    if settings_action(ui, lang.t("settings.showHidden"), hidden > 0) {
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
            setting_row(body_ui, lang.t("wheel"), Some(lang.t("wheel_hint")), &mut |ui| {
                let modes = [WheelMode::Zoom, WheelMode::Pan];
                if let Some(index) =
                    choices(ui, "set-wheel", modes.iter().position(|&mode| mode == s.wheel), &[lang.t("wheel_zoom"), lang.t("wheel_pan")])
                {
                    s.wheel = modes[index];
                }
            });
            widgets::note_row(body_ui, lang.t("pan_how"), lang.t("pan_how_body"));
            widgets::note_row(body_ui, lang.t("zoom_how"), lang.t("zoom_how_body"));
        }
        Page::Shortcuts => {
            body_ui.label(RichText::new(lang.t("shortcuts_hint")).size(size::FONT_SMALL).color(t.text_dim));
            body_ui.add_space(6.0);
            let mac = body_ui.ctx().os() == egui::os::OperatingSystem::Mac;
            for c in crate::commands::COMMANDS {
                let Some(sc) = c.shortcut else { continue };
                widgets::value_row(body_ui, c.label(lang), &sc.text(mac), 260.0);
            }
            widgets::value_row(body_ui, lang.t("search").trim_end_matches(" (S)"), "S", 260.0);
            widgets::value_row(body_ui, lang.t("settings.search"), if mac { "⌘F" } else { "Ctrl+F" }, 260.0);
            widgets::value_row(body_ui, lang.t("close"), "Esc", 260.0);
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
            setting_row(
                body_ui,
                lang.t("settings.clearRecent"),
                Some(lang.f("settings.clearRecentHint", &[("count", &info.recent.to_string())]).as_str()),
                &mut |ui| {
                    if settings_action(ui, lang.t("settings.clearRecent"), info.recent > 0) {
                        out.push(Out::ClearRecent);
                    }
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolling_an_option_focuses_it_in_the_requested_frame() {
        let ctx = egui::Context::default();
        let mut target = None;
        let id = "test-settings-choices";
        let key = egui::Id::NULL.with(id);
        let labels = [("A", key), ("B", key), ("C", key), ("D", key), ("E", key), ("F", key), ("G", key), ("H", key), ("I", key)];
        for (frame, end) in [None, None, Some(egui::Key::End), None, Some(egui::Key::Home), None].into_iter().enumerate() {
            let events = end
                .into_iter()
                .map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE })
                .collect();
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                let mut focus = bikecraft_ui_kit::focus::Responsive::new(ui, key);
                let anchor = ui.make_persistent_id(egui::IdSalt::new(id));
                let popup = anchor.with("popup");
                if frame == 0 {
                    ui.memory_mut(|m| m.request_focus(anchor));
                    egui::Popup::open_id(ui.ctx(), popup);
                }
                settings_combo(ui, id, "A", 145.0, &labels, Some(0), &mut focus);
                if let Some(key) = end {
                    target = Some(popup.with(if key == egui::Key::End { labels.len() - 1 } else { 0usize }));
                }
                assert!(egui::Popup::is_id_open(ui.ctx(), popup));
            })
            .drop_without_applying_deltas();
            if frame == 3 || frame == 5 {
                assert_eq!(ctx.memory(|m| m.focused()), target, "Option focus should settle on the next frame");
            }
        }
    }

    #[test]
    fn phone_page_content_fits_in_every_language_and_scale() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx, None);
        let tokens = theme::Tokens::new(false, Accent::Blue);
        theme::apply(&ctx, &tokens);
        let info = Info {
            layout_note: "Progetto · Phone · Progetto 240 pt, Parametri 320 pt".into(),
            tube_records: 123,
            recent: 1,
            programs: vec![("SolidCraft", Some("/Applications/SolidCraft.app".into())), ("FreeCAD", None)],
        };
        for lang in Lang::ALL {
            for scale in [1.0, 1.3, 1.5] {
                for phone in [320.0, 390.0] {
                    let body_width = phone / scale - 36.0;
                    for page in Page::ALL.into_iter().filter(|p| p.available()) {
                        let mut settings = Settings { hidden_readings: vec!["reach".into()], ui_scale: scale, lang, ..Settings::default() };
                        let bounds = Rect::from_min_size(egui::Pos2::ZERO, vec2(body_width, 1_500.0));
                        ctx.run_ui(egui::RawInput::default(), |ui| {
                            // Render the full scrolled content to include controls below the fold.
                            let mut body =
                                ui.new_child(egui::UiBuilder::new().max_rect(bounds).layout(egui::Layout::top_down(egui::Align::Min)));
                            body.set_clip_rect(bounds);
                            show_page(&mut body, &mut settings, page, &info, &mut Vec::new(), lang, &tokens);
                            assert!(
                                body.min_rect().right() <= bounds.right() + 1.0,
                                "{lang:?} {page:?} at {phone}px and scale {scale}: {:?} extends past {bounds:?}",
                                body.min_rect()
                            );
                        })
                        .drop_without_applying_deltas();
                    }
                }
            }
        }
    }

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
