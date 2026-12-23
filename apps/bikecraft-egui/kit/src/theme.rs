//! Design tokens (light and dark), fonts and the egui style built from them.
//!
//! Adapted from SolidCraft (https://github.com/tangency-labs/solidcraft, commit
//! 2d0d3d4b5f709086ff4c8095a037c50bc3634f92): token values from
//! `crates/theme/src/palettes.rs` (`Tokens::light()` / `Tokens::dark()`), the
//! `visuals()` / `apply()` mapping from `crates/theme/src/lib.rs`, and the IBM Plex
//! Sans face from `crates/look/fonts/ibm-plex-sans`. Copyright (c) 2026 SolidCraft
//! contributors, MIT OR Apache-2.0. Changed: reduced to the tokens BikeCraft uses,
//! BikeCraft-specific tokens added (drawing colours, workspace accents), accent presets.

use egui::{
    epaint::Shadow, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, medium())
}
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// The accent colour the user picks in Settings (Q89: light and dark plus an accent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Blue,
    Teal,
    Green,
    Orange,
    Violet,
}

impl Accent {
    pub const ALL: [Accent; 5] = [Accent::Blue, Accent::Teal, Accent::Green, Accent::Orange, Accent::Violet];

    /// (accent, soft) for light and dark. Blue is SolidCraft's own accent; the others
    /// follow SolidCraft's workspace accents (sheet, sketch, surface, form).
    fn colors(self, dark: bool) -> (Color32, Color32) {
        match (self, dark) {
            (Accent::Blue, false) => (rgb(28, 109, 200), rgb(214, 230, 250)),
            (Accent::Blue, true) => (rgb(58, 136, 238), rgb(42, 70, 110)),
            (Accent::Teal, false) => (rgb(30, 111, 150), rgb(225, 240, 247)),
            (Accent::Teal, true) => (rgb(79, 179, 217), rgb(31, 58, 71)),
            (Accent::Green, false) => (rgb(5, 127, 69), rgb(222, 242, 230)),
            (Accent::Green, true) => (rgb(46, 170, 98), rgb(30, 64, 46)),
            (Accent::Orange, false) => (rgb(164, 80, 0), rgb(251, 235, 216)),
            (Accent::Orange, true) => (rgb(224, 138, 52), rgb(74, 52, 30)),
            (Accent::Violet, false) => (rgb(115, 73, 205), rgb(238, 232, 250)),
            (Accent::Violet, true) => (rgb(150, 124, 230), rgb(56, 46, 88)),
        }
    }
}

/// A workspace's colour stripe and its soft fill (SolidCraft's `TabAccent`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabAccent {
    pub color: Color32,
    pub soft: Color32,
    pub ink: Color32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    // Chrome
    pub app_bar: Color32,
    pub app_bar_line: Color32,
    pub app_bar_text: Color32,
    pub app_bar_dim: Color32,
    pub toolbar: Color32,
    pub panel: Color32,
    /// Panels floating over the canvas: the panel colour, slightly translucent.
    pub floating: Color32,
    pub panel_header: Color32,
    pub border: Color32,
    pub control_border: Color32,
    pub field: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub icon: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub hover: Color32,
    pub press: Color32,
    pub timeline: Color32,
    pub viewport_top: Color32,
    pub viewport_bottom: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub success: Color32,
    // Start page (SolidCraft `file_*`)
    pub file_background: Color32,
    pub file_surface: Color32,
    pub file_border: Color32,
    pub file_rail: Color32,
    pub file_rail_hover: Color32,
    pub file_rail_ink: Color32,
    pub file_primary: Color32,
    pub file_primary_ink: Color32,
    pub file_primary_border: Color32,
    pub file_dim: Color32,
    // Workspaces: Progetto, Disegno, 3D
    pub ws_project: TabAccent,
    pub ws_drawing: TabAccent,
    pub ws_model: TabAccent,
    // BikeCraft drawing: every colour on the sheet comes from here, in both themes.
    pub drawing: DrawingTokens,
}

/// The drawing's colours (sheet, grid, bike, dimensions, handles). The on-screen
/// drawing follows the theme. Exports use the light palette on white paper.
/// No decorative green: handles and selection use the accent, the rest is neutral.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawingTokens {
    /// The sheet (paper) behind the drawing.
    pub bg: Color32,
    /// The 25 mm grid.
    pub grid: Color32,
    /// Main tubes and outlines.
    pub frame: Color32,
    /// Secondary members (stays, fork) a step lighter than the frame.
    pub frame_muted: Color32,
    /// Tyres and rims.
    pub wheel: Color32,
    /// Ground and reference lines.
    pub guide: Color32,
    /// Dimension lines, arrows and their text.
    pub dimension: Color32,
    /// Drag handles and the editable dimension.
    pub handle: Color32,
    /// Text and icons on a filled handle.
    pub handle_ink: Color32,
    /// Selected or hovered parts.
    pub selection: Color32,
    /// The dashed tube centre lines drawn over the tubes.
    pub centerline: Color32,
}

/// An unmodified texture multiplier and an empty fill are renderer sentinels.
pub const TEXTURE_TINT: Color32 = Color32::WHITE;
pub const NO_FILL: Color32 = Color32::TRANSPARENT;
pub const PAPER: Color32 = Color32::WHITE;

pub fn hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

pub fn srgb(color: Color32) -> [f32; 3] {
    [color.r(), color.g(), color.b()].map(|channel| f32::from(channel) / 255.0)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Translate the shared Studio drawing's source swatches at the egui boundary.
pub fn drawing_ink(rgb: [u8; 3], d: &DrawingTokens) -> Color32 {
    match rgb {
        // Sheet, axle caps, the background rectangle.
        [0xf7, 0xfa, 0xf6] | [0xff, 0xff, 0xff] | [0xf8, 0xfb, 0xf7] => d.bg,
        // Bottom-bracket shell inside.
        [0xed, 0xf3, 0xef] | [0xee, 0xf3, 0xed] => mix(d.bg, d.frame, 0.06),
        // Main tubes and outlines.
        [0x24, 0x39, 0x2d] | [0x1c, 0x30, 0x2a] | [0x33, 0x3b, 0x37] => d.frame,
        // The halo round a drag handle separates it from the tubes.
        [0x25, 0x3e, 0x32] => d.bg,
        // Drag handles (Studio's lime).
        [0xd3, 0xff, 0x78] => d.handle,
        // Stays and fork.
        [0x54, 0x73, 0x5e] | [0x49, 0x69, 0x56] | [0x8b, 0x9f, 0x92] => d.frame_muted,
        [0x36, 0x51, 0x49] | [0x17, 0x2d, 0x26] => d.frame,
        [0x63, 0x7d, 0x8e] => d.dimension,
        // Dimension lines and their text.
        [0x65, 0x75, 0x68] | [0x32, 0x45, 0x39] => d.dimension,
        // Ground and rim reference lines.
        [0xa5, 0xb6, 0xa8] | [0xdc, 0xe5, 0xde] | [0xa4, 0xb9, 0xa9] => d.guide,
        // Tyres.
        [0xbc, 0xca, 0xc1] => d.wheel,
        // Tube centre lines.
        [0xf8, 0xff, 0xf9] => d.centerline,
        // Grid.
        [0xdc, 0xe6, 0xdc] => d.grid,
        _ => {
            // Studio's sheet is about 0.98 light and its darkest ink about 0.2.
            let [r, g, b] = rgb.map(|channel| f32::from(channel) / 255.0);
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            mix(d.bg, d.frame, ((0.98 - lum) / 0.78).clamp(0.0, 1.0))
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// Sizes, in logical points at 100 % UI scale (SolidCraft's spacing and type scale).
pub mod size {
    pub const RADIUS_SM: u8 = 4;
    pub const RADIUS_MD: u8 = 6;
    pub const RADIUS_LG: u8 = 8;
    pub const RADIUS_XL: u8 = 10;
    pub const CONTROL_HEIGHT: f32 = 28.0;
    /// Actions used at the bench, with gloves or on a tablet: a 44 pt target.
    pub const BENCH_HEIGHT: f32 = 44.0;
    pub const ROW_HEIGHT: f32 = 28.0;
    pub const FONT_SMALL: f32 = 11.0;
    pub const FONT_CAPTION: f32 = 11.5;
    pub const FONT_BODY: f32 = 12.0;
    pub const FONT_LABEL: f32 = 12.5;
    pub const FONT_BUTTON: f32 = 13.0;
    pub const FONT_HEADING: f32 = 14.0;
    pub const FONT_SUBTITLE: f32 = 15.0;
    pub const FONT_PAGE_HEADING: f32 = 20.0;
    pub const FONT_START_TITLE: f32 = 28.0;
    pub const SPACE_4: f32 = 4.0;
    pub const SPACE_6: f32 = 6.0;
    pub const SPACE_8: f32 = 8.0;
    pub const SPACE_12: f32 = 12.0;
    pub const SPACE_16: f32 = 16.0;
    pub const SPACE_24: f32 = 24.0;
    /// App bar (brand, file commands, document) and the two ribbon rows.
    pub const APP_BAR_HEIGHT: f32 = 36.0;
    pub const TAB_ROW_HEIGHT: f32 = 30.0;
    pub const GROUP_ROW_HEIGHT: f32 = 78.0;
    /// Start page rail width and tile sizes (SolidCraft `file_nav_width`, `file_tile_height`).
    pub const FILE_NAV_WIDTH: f32 = 248.0;
    pub const FILE_NAV_HEIGHT: f32 = 38.0;
    pub const FILE_TILE_HEIGHT: f32 = 84.0;
    pub const FILE_RECENT_HEIGHT: f32 = 52.0;
}

impl Tokens {
    pub fn new(dark: bool, accent: Accent) -> Self {
        let mut t = if dark { Self::dark() } else { Self::light() };
        let (a, soft) = accent.colors(dark);
        t.accent = a;
        t.accent_soft = soft;
        let tab = TabAccent { color: a, soft, ink: if dark { t.text } else { mix(a, Color32::BLACK, 0.22) } };
        t.ws_project = tab;
        t.ws_drawing = tab;
        t.ws_model = tab;
        t.file_primary = soft;
        t.file_primary_ink = tab.ink;
        t.file_primary_border = a;
        t.file_rail = if dark { soft } else { a };
        t.file_rail_hover = mix(t.file_rail, t.file_rail_ink, 0.12);
        t.drawing.handle = a;
        t.drawing.selection = a;
        t
    }

    /// Keep small letters legible on both the diagram and the matching field.
    pub fn badge_colors(&self, active: bool) -> (Color32, Color32) {
        if active {
            self.primary_colors(false, false)
        } else {
            (self.accent_soft, self.text)
        }
    }

    pub(crate) fn primary_colors(&self, hovered: bool, down: bool) -> (Color32, Color32) {
        // The dark theme uses brighter accents. Keep the fill opaque even on hover.
        let (ink, shade) = if self.dark { (Color32::BLACK, Color32::WHITE) } else { (self.on_accent, Color32::BLACK) };
        let amount = if down {
            0.15
        } else if hovered {
            0.07
        } else {
            0.0
        };
        (mix(self.accent, shade, amount), ink)
    }

    /// The workshop SVG signals edge contact in amber.
    pub fn svg_ink(&self, source: [u8; 3], drawing: &DrawingTokens) -> Color32 {
        match source {
            [0x96, 0x3a, 0x00] => self.warning,
            _ => drawing_ink(source, drawing),
        }
    }

    pub fn bar_highlight(&self, opacity: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(self.app_bar_text.r(), self.app_bar_text.g(), self.app_bar_text.b(), opacity)
    }

    pub fn modal_scrim(&self) -> Color32 {
        Color32::from_black_alpha(if self.dark { 120 } else { 70 })
    }

    pub fn model_materials(&self) -> [Color32; 3] {
        if self.dark {
            [rgb(165, 177, 197), rgb(84, 92, 107), rgb(191, 199, 212)]
        } else {
            [rgb(89, 105, 129), rgb(57, 65, 80), rgb(148, 159, 177)]
        }
    }

    pub fn light() -> Self {
        let text = rgb(38, 42, 50);
        Self {
            dark: false,
            app_bar: rgb(52, 56, 64),
            app_bar_line: rgb(72, 77, 86),
            app_bar_text: rgb(236, 239, 244),
            app_bar_dim: rgb(170, 177, 190),
            toolbar: rgb(246, 247, 249),
            panel: rgb(250, 251, 252),
            floating: Color32::from_rgba_unmultiplied(250, 251, 252, 238),
            panel_header: rgb(236, 238, 242),
            border: rgb(208, 212, 220),
            control_border: rgb(130, 138, 150),
            field: Color32::WHITE,
            text,
            text_dim: rgb(103, 109, 121),
            icon: rgb(70, 78, 92),
            accent: rgb(28, 109, 200),
            accent_soft: rgb(214, 230, 250),
            on_accent: Color32::WHITE,
            hover: rgb(226, 234, 246),
            press: rgb(220, 226, 234),
            timeline: rgb(232, 235, 240),
            viewport_top: rgb(240, 243, 247),
            viewport_bottom: rgb(203, 210, 221),
            error: rgb(214, 54, 54),
            warning: rgb(156, 95, 10),
            success: rgb(39, 107, 44),
            file_background: rgb(247, 249, 251),
            file_surface: Color32::WHITE,
            file_border: rgb(224, 229, 236),
            file_rail: rgb(35, 110, 173),
            file_rail_hover: rgb(43, 118, 180),
            file_rail_ink: Color32::WHITE,
            file_primary: rgb(227, 240, 251),
            file_primary_ink: rgb(26, 80, 127),
            file_primary_border: rgb(50, 139, 211),
            file_dim: rgb(58, 70, 86),
            ws_project: TabAccent { color: rgb(28, 109, 200), soft: rgb(214, 230, 250), ink: rgb(22, 85, 156) },
            ws_drawing: TabAccent { color: rgb(30, 111, 150), soft: rgb(225, 240, 247), ink: rgb(30, 111, 150) },
            ws_model: TabAccent { color: rgb(115, 73, 205), soft: rgb(238, 232, 250), ink: rgb(115, 73, 205) },
            drawing: DrawingTokens {
                bg: rgb(252, 252, 253),
                grid: rgb(229, 232, 237),
                frame: rgb(40, 46, 56),
                frame_muted: rgb(92, 101, 116),
                wheel: rgb(150, 158, 171),
                guide: rgb(178, 185, 196),
                dimension: rgb(88, 97, 112),
                handle: rgb(28, 109, 200),
                handle_ink: Color32::WHITE,
                selection: rgb(28, 109, 200),
                centerline: rgb(252, 252, 253),
            },
        }
    }

    pub fn dark() -> Self {
        let text = rgb(222, 226, 232);
        Self {
            dark: true,
            app_bar: rgb(28, 31, 38),
            app_bar_line: rgb(47, 52, 62),
            app_bar_text: text,
            app_bar_dim: rgb(148, 155, 168),
            toolbar: rgb(39, 43, 52),
            panel: rgb(39, 43, 52),
            floating: Color32::from_rgba_unmultiplied(39, 43, 52, 240),
            panel_header: rgb(47, 52, 62),
            border: rgb(63, 69, 82),
            control_border: rgb(116, 124, 140),
            field: rgb(30, 34, 41),
            text,
            text_dim: rgb(148, 155, 168),
            icon: rgb(208, 214, 226),
            accent: rgb(58, 136, 238),
            accent_soft: rgb(42, 70, 110),
            on_accent: Color32::WHITE,
            hover: rgb(54, 61, 74),
            press: rgb(70, 78, 96),
            timeline: rgb(33, 37, 45),
            viewport_top: rgb(46, 52, 64),
            viewport_bottom: rgb(38, 43, 53),
            error: rgb(240, 100, 96),
            warning: rgb(236, 170, 70),
            success: rgb(92, 184, 110),
            file_background: rgb(31, 35, 43),
            file_surface: rgb(39, 43, 52),
            file_border: rgb(63, 69, 82),
            file_rail: rgb(30, 80, 128),
            file_rail_hover: rgb(46, 99, 149),
            file_rail_ink: Color32::WHITE,
            file_primary: rgb(27, 48, 72),
            file_primary_ink: rgb(156, 199, 245),
            file_primary_border: rgb(58, 136, 238),
            file_dim: rgb(180, 187, 200),
            ws_project: TabAccent { color: rgb(58, 136, 238), soft: rgb(42, 70, 110), ink: text },
            ws_drawing: TabAccent { color: rgb(42, 127, 168), soft: rgb(31, 58, 71), ink: rgb(79, 179, 217) },
            ws_model: TabAccent { color: rgb(123, 99, 166), soft: rgb(56, 46, 88), ink: rgb(190, 170, 240) },
            drawing: DrawingTokens {
                bg: rgb(30, 34, 41),
                grid: rgb(46, 52, 62),
                frame: rgb(218, 223, 230),
                frame_muted: rgb(158, 166, 180),
                wheel: rgb(112, 121, 136),
                guide: rgb(88, 97, 112),
                dimension: rgb(160, 168, 182),
                handle: rgb(58, 136, 238),
                handle_ink: Color32::WHITE,
                selection: rgb(58, 136, 238),
                centerline: rgb(30, 34, 41),
            },
        }
    }

    /// Hairline used between groups and under rows.
    pub fn line(&self) -> Stroke {
        Stroke::new(1.0, self.border)
    }
}

/// IBM Plex Sans (SIL OFL 1.1), instanced to three static weights, Latin + arrows subset.
/// `fallback` covers the symbols the subset lacks (such as the Command and Shift signs
/// and small triangles); the app passes the DejaVu Sans face it already bundles for the
/// drawing, so it is not embedded twice.
pub fn install_fonts(ctx: &Context, fallback: Option<&'static [u8]>) {
    let mut fonts = FontDefinitions::empty();
    let faces: [(&str, &[u8]); 3] = [
        ("Plex", include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf")),
        ("Plex-Medium", include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf")),
        ("Plex-SemiBold", include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf")),
    ];
    for (name, data) in faces {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(data)));
    }
    let mut tail = vec!["Plex".to_owned()];
    if let Some(data) = fallback {
        fonts.font_data.insert("Fallback".to_owned(), Arc::new(FontData::from_static(data)));
        tail.push("Fallback".to_owned());
    }
    let with = |first: &str| std::iter::once(first.to_owned()).chain(tail.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, tail.clone());
    fonts.families.insert(FontFamily::Monospace, tail.clone());
    fonts.families.insert(medium(), with("Plex-Medium"));
    fonts.families.insert(semibold(), with("Plex-SemiBold"));
    ctx.set_fonts(fonts);
}

/// Store the tokens in the context (read back with [`tokens`]) and build the egui style.
pub fn apply(ctx: &Context, t: &Tokens) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL.with("bikecraft-tokens"), *t));
    // Style is stored per theme: select the matching one first, or the dark
    // visuals would land in the slot the system theme is not using.
    ctx.set_theme(if t.dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut style = (*ctx.global_style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::new(size::FONT_HEADING, semibold())),
        (TextStyle::Body, FontId::new(size::FONT_LABEL, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(size::FONT_BUTTON, medium())),
        (TextStyle::Small, FontId::new(size::FONT_SMALL, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(size::FONT_LABEL, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    style.spacing.interact_size = Vec2::new(28.0, size::CONTROL_HEIGHT);
    style.spacing.window_margin = Margin::same(12);
    style.interaction.tooltip_delay = 0.3;

    let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = t.panel;
    v.window_fill = t.panel;
    v.window_stroke = Stroke::new(1.0, t.border);
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.panel_header;
    v.override_text_color = Some(t.text);
    v.weak_text_color = Some(t.text_dim);
    v.hyperlink_color = t.accent;
    v.warn_fg_color = t.warning;
    v.error_fg_color = t.error;
    v.text_edit_bg_color = Some(t.field);
    v.widgets.noninteractive.bg_fill = t.panel;
    v.widgets.noninteractive.weak_bg_fill = t.panel;
    v.widgets.open.bg_fill = t.panel_header;
    v.widgets.open.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.inactive.weak_bg_fill = t.panel_header;
    v.widgets.inactive.bg_fill = t.panel_header;
    v.widgets.active.weak_bg_fill = t.accent_soft;
    v.widgets.active.bg_fill = t.accent_soft;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0, t.accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0, t.text);
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.hover;
    v.widgets.open.weak_bg_fill = t.panel_header;
    for state in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        state.bg_stroke = Stroke::new(1.0, t.control_border);
    }
    v.window_corner_radius = CornerRadius::same(size::RADIUS_LG);
    v.menu_corner_radius = CornerRadius::same(size::RADIUS_MD);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.hovered] {
        w.corner_radius = CornerRadius::same(size::RADIUS_MD);
    }
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if t.dark { 110 } else { 50 }) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 40 }) };
    style.visuals = v;
    ctx.set_global_style(style);
}

/// The tokens last passed to [`apply`] (light tokens before the first call).
pub fn tokens(ctx: &Context) -> Tokens {
    ctx.data(|d| d.get_temp(egui::Id::NULL.with("bikecraft-tokens"))).unwrap_or_else(Tokens::light)
}

/// A floating card's shadow (SolidCraft's panel cards).
pub fn card_shadow(t: &Tokens) -> Shadow {
    Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 28 }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badges_and_primary_buttons_meet_small_text_contrast() {
        let t = Tokens::new(false, Accent::Blue);
        let luminance = |c: Color32| {
            let rgba = egui::Rgba::from(c);
            0.2126 * rgba.r() + 0.7152 * rgba.g() + 0.0722 * rgba.b()
        };
        assert!((luminance(rgb(250, 251, 252)) + 0.05) / (luminance(t.accent) + 0.05) >= 4.5);
        for accent in Accent::ALL {
            for dark in [false, true] {
                let t = Tokens::new(dark, accent);
                for (fill, ink) in [
                    (t.toolbar, t.text),
                    (t.toolbar, t.text_dim),
                    (t.panel, t.text_dim),
                    t.badge_colors(false),
                    t.badge_colors(true),
                    t.primary_colors(true, false),
                    t.primary_colors(true, true),
                    (t.ws_project.soft, t.ws_project.ink),
                    (t.ws_drawing.soft, t.ws_drawing.ink),
                    (t.ws_model.soft, t.ws_model.ink),
                    (t.file_primary, t.file_primary_ink),
                ] {
                    let (a, b) = (luminance(fill), luminance(ink));
                    assert_eq!(fill.a(), 255);
                    assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5, "{accent:?} dark={dark} {fill:?} {ink:?}");
                }
            }
        }
        for t in [Tokens::light(), Tokens::dark()] {
            for tab in [t.ws_project, t.ws_drawing, t.ws_model] {
                let (a, b) = (luminance(tab.soft), luminance(tab.ink));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5, "dark={} {tab:?}", t.dark);
            }
        }
    }

    #[test]
    fn accents_change_only_accent_tokens() {
        let a = Tokens::new(false, Accent::Blue);
        let b = Tokens::new(false, Accent::Orange);
        assert_ne!(a.accent, b.accent);
        assert_eq!(a.panel, b.panel);
        assert_eq!(Tokens::new(true, Accent::Blue).accent, Tokens::dark().accent);
    }

    #[test]
    fn drawing_follows_the_theme_without_decorative_green() {
        let lum = |c: Color32| 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
        let light = Tokens::light().drawing;
        let dark = Tokens::dark().drawing;
        assert!(lum(light.bg) > 200.0 && lum(dark.bg) < 60.0, "the sheet follows the theme");
        for d in [light, dark] {
            assert!((lum(d.frame) - lum(d.bg)).abs() > 150.0, "frame contrasts with the sheet");
            assert!((lum(d.grid) - lum(d.bg)).abs() < 40.0, "the grid stays quiet");
            // Neutral colours: no channel dominates (green above all).
            for c in [d.bg, d.grid, d.frame, d.frame_muted, d.wheel, d.guide, d.dimension, d.centerline] {
                let (r, g, b) = (c.r() as i32, c.g() as i32, c.b() as i32);
                assert!(g - r.min(b) < 24, "{c:?} is tinted");
            }
        }
        // Handles follow the chosen accent.
        assert_eq!(Tokens::new(true, Accent::Orange).drawing.handle, Tokens::new(true, Accent::Orange).accent);
    }

    #[test]
    fn control_borders_meet_non_text_contrast() {
        let luminance = |c: Color32| {
            let rgba = egui::Rgba::from(c);
            0.2126 * rgba.r() + 0.7152 * rgba.g() + 0.0722 * rgba.b()
        };
        for t in [Tokens::light(), Tokens::dark()] {
            let b = luminance(t.control_border);
            for bg in [t.panel, t.field] {
                let s = luminance(bg);
                assert!((b.max(s) + 0.05) / (b.min(s) + 0.05) >= 3.0, "dark={} border={:?} bg={:?}", t.dark, t.control_border, bg);
            }
        }
    }

    #[test]
    fn text_contrasts_with_panels() {
        // Rough luminance check: body text stays far from its panel in both themes.
        let lum = |c: Color32| 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
        for t in [Tokens::light(), Tokens::dark()] {
            assert!((lum(t.text) - lum(t.panel)).abs() > 120.0);
            assert!((lum(t.app_bar_text) - lum(t.app_bar)).abs() > 120.0);
        }
    }
}
