//! SolidCraft's egui look: IBM Plex Sans, its light/dark tokens, widget visuals and spacing.
//!
//! Adapted from https://github.com/tangency-labs/solidcraft at commit
//! 2d0d3d4b5f709086ff4c8095a037c50bc3634f92 (crates/theme/src/palettes.rs,
//! crates/theme/src/lib.rs `visuals()`/`apply()`, crates/look/fonts/ibm-plex-sans).
//! Copyright (c) 2026 SolidCraft contributors, MIT OR Apache-2.0. The IBM Plex
//! fonts are under the SIL Open Font License 1.1 (assets/OFL-IBMPlexSans.txt).
//! Only code and design tokens are used; SolidCraft's name, logo and icon
//! artwork (LICENSE-BRAND) are not.

use egui::{
    epaint::Shadow, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Vec2,
};
use std::sync::Arc;

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// SolidCraft's `Tokens::light()` / `Tokens::dark()` values that this prototype uses.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub workspace: Color32,
    pub card: Color32,
    pub header: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub bar: Color32,
    pub bar_line: Color32,
    pub bar_text: Color32,
    pub bar_muted: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                workspace: rgb(30, 34, 41), // tokens.field
                card: rgb(39, 43, 52),      // tokens.panel
                header: rgb(47, 52, 62),    // tokens.panel_header
                border: rgb(63, 69, 82),
                text: rgb(222, 226, 232),
                muted: rgb(148, 155, 168), // tokens.text_dim
                field: rgb(30, 34, 41),
                hover: rgb(54, 61, 74),
                accent: rgb(58, 136, 238),
                accent_soft: rgb(42, 70, 110),
                bar: rgb(28, 31, 38), // tokens.app_bar
                bar_line: rgb(47, 52, 62),
                bar_text: rgb(222, 226, 232),
                bar_muted: rgb(148, 155, 168),
            }
        } else {
            Self {
                dark,
                workspace: rgb(238, 241, 245), // tokens.nav_viewport
                card: rgb(250, 251, 252),      // tokens.panel
                header: rgb(236, 238, 242),
                border: rgb(208, 212, 220),
                text: rgb(38, 42, 50),
                muted: rgb(110, 116, 128),
                field: Color32::WHITE,
                hover: rgb(226, 234, 246),
                accent: rgb(38, 120, 218),
                accent_soft: rgb(214, 230, 250),
                bar: rgb(52, 56, 64), // tokens.app_bar (dark bar in the light theme too)
                bar_line: rgb(72, 77, 86),
                bar_text: rgb(236, 239, 244),
                bar_muted: rgb(170, 177, 190),
            }
        }
    }
}

pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    // IBM Plex Sans, the face SolidCraft's UI uses (SIL OFL 1.1), instanced to
    // three static weights and subset to Latin + arrows.
    let faces: [(&str, &[u8]); 3] = [
        ("Plex", include_bytes!("../assets/IBMPlexSans-Regular.ttf")),
        ("Plex-Medium", include_bytes!("../assets/IBMPlexSans-Medium.ttf")),
        ("Plex-SemiBold", include_bytes!("../assets/IBMPlexSans-SemiBold.ttf")),
    ];
    for (name, data) in faces {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(data)));
    }
    let regular = vec!["Plex".to_owned()];
    fonts.families.insert(FontFamily::Proportional, regular.clone());
    fonts.families.insert(FontFamily::Monospace, regular);
    fonts.families.insert(medium(), vec!["Plex-Medium".to_owned(), "Plex".to_owned()]);
    fonts.families.insert(semibold(), vec!["Plex-SemiBold".to_owned(), "Plex".to_owned()]);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &Context, p: &Palette) {
    // Style is stored per theme: select the matching one first, or the dark
    // visuals would land in the slot the system theme (light) is not using.
    ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
    let mut style = (*ctx.global_style()).clone();
    // Sizes and spacing from SolidCraft's tokens (font_heading 14, font_button 13,
    // font_body 12.5 label, font_small 11, space_6/space_4, radius 2/3 widgets).
    style.text_styles = [
        (TextStyle::Heading, FontId::new(14.0, semibold())),
        (TextStyle::Body, FontId::new(12.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.0, medium())),
        (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
    ]
    .into();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(6.0, 3.0);
    style.spacing.interact_size = Vec2::new(28.0, 28.0);
    style.spacing.window_margin = Margin::same(12);
    style.interaction.tooltip_delay = 0.3;

    // `visuals()` of solidcraft-ui-egui's theme, with the same token mapping.
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.card;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.header;
    v.override_text_color = Some(p.text);
    v.widgets.inactive.weak_bg_fill = p.header;
    v.widgets.inactive.bg_fill = p.header;
    v.widgets.active.weak_bg_fill = p.accent_soft;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.open.weak_bg_fill = p.header;
    for state in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        state.bg_stroke = Stroke::new(1.0, p.border);
    }
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(6);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(2);
    }
    v.widgets.hovered.corner_radius = CornerRadius::same(3);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(60) };
    style.visuals = v;
    ctx.set_global_style(style);
}
