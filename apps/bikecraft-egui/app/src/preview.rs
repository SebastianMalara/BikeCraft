//! Pictures inside panels and windows (U4 step 0.2): read-only SVG previews
//! ([`crate::forms::Kind::Svg`]) and photos decoded from PNG or JPEG for the
//! comparison overlay. Both give an [`egui::ColorImage`] the caller uploads as a
//! texture; [`svg_texture`] caches one per SVG text and size.
//!
//! In-app previews use the active theme. Paper exports use its light palette.

use std::hash::{Hash, Hasher};

use bikecraft_ui_kit::theme::{self, Tokens};
use egui::{Color32, ColorImage, Context, Id, TextureHandle, TextureOptions};

/// Largest side of a rendered preview, in pixels (keeps textures small).
const MAX_SIDE: u32 = 4096;

/// High-contrast dark-theme ink for technical drawing and sheet annotations
/// (`data-drawing-annotations="true"`). Keeps light mode untouched and lifts
/// dark accents so thin 1 px dimension lines and small labels comfortably clear
/// WCAG AA 4.5:1 against the dark sheet background (`#1e2229` / `#161a1f`).
#[inline]
pub fn dark_annotation_ink(tokens: &Tokens) -> Color32 {
    if !tokens.dark {
        return tokens.accent;
    }
    let [r, g, b, _] = tokens.accent.to_array();
    // Default dark Accent::Blue (#3a88ee) lifts to #78b4ff (7.42:1 on #1e2229).
    if [r, g, b] == [58, 136, 238] {
        return Color32::from_rgb(120, 180, 255);
    }
    // Lift other dark accents 35% toward white (7.68:1–9.20:1 on #1e2229).
    Color32::from_rgb(
        ((u16::from(r) * 65 + 8975) / 100) as u8,
        ((u16::from(g) * 65 + 8975) / 100) as u8,
        ((u16::from(b) * 65 + 8975) / 100) as u8,
    )
}

/// Recolour shared renderer SVG at the application boundary without changing
/// its geometry, metadata, or the Studio/vector encoder contracts.
pub fn themed_svg(svg: &str, tokens: &Tokens, paper: bool, appearance: bool) -> Result<String, String> {
    let xml = usvg::roxmltree::Document::parse(svg).map_err(|error| error.to_string())?;
    let mut drawing = tokens.drawing;
    if paper {
        drawing.bg = theme::PAPER;
    }
    let annotation_ink = if tokens.dark && !paper { dark_annotation_ink(tokens) } else { tokens.accent };
    let mut edits = Vec::new();
    for node in xml.descendants().filter(|node| node.is_element()) {
        if node.ancestors().skip(1).any(|ancestor| ancestor.has_attribute("data-artwork")) {
            continue;
        }
        if node.has_attribute("data-artwork") {
            if !appearance {
                edits.push((node.range(), String::new()));
            }
            continue;
        }
        let authored = node.attribute("data-authored-paint").filter(|_| appearance);
        if node.has_tag_name("feColorMatrix") && node.parent_element().and_then(|parent| parent.attribute("id")) == Some("reference-color")
        {
            if let Some(values) = node.attributes().find(|attr| attr.name() == "values") {
                let [r, g, b] = theme::srgb(tokens.accent);
                edits.push((values.range_value(), format!("0 0 0 0 {r} 0 0 0 0 {g} 0 0 0 0 {b} 0 0 0 1 0")));
            }
        }
        let (ann_color, ann_halo) = match node.attribute("data-drawing-annotations") {
            Some(v) => (Some(if v == "true" { annotation_ink } else { tokens.accent }), false),
            None if node.has_tag_name("text") => match node.ancestors().find_map(|p| p.attribute("data-drawing-annotations")) {
                Some(v) => (Some(if v == "true" { annotation_ink } else { tokens.accent }), true),
                None => (None, false),
            },
            None => (None, false),
        };
        for attr in node.attributes().filter(|attr| matches!(attr.name(), "fill" | "stroke" | "stop-color" | "flood-color")) {
            if authored == Some(attr.name()) {
                continue;
            }
            let Some(rgb) = source_rgb(attr.value()) else { continue };
            let ink = match node.attribute("data-theme") {
                Some("marker") if attr.name() == "fill" => tokens.accent,
                Some("marker") => tokens.on_accent,
                Some("marker-label") => tokens.on_accent,
                Some("mode-set" | "mode-calculated" | "mode-fixed") if attr.value() == "white" => drawing.bg,
                Some("mode-set") => theme::Tokens::new(tokens.dark, theme::Accent::Blue).accent,
                Some("mode-calculated") => tokens.success,
                Some("mode-fixed") => drawing.dimension,
                _ => match ann_color {
                    Some(_) if ann_halo && attr.name() != "fill" => drawing.bg,
                    Some(c) => c,
                    None => match attr.value() {
                        "white" => drawing.bg,
                        "black" => drawing.frame,
                        _ => tokens.svg_ink(rgb, &drawing),
                    },
                },
            };
            edits.push((attr.range_value(), theme::hex(ink)));
        }
    }
    let root = xml.root_element();
    if root.attribute("fill").is_none() {
        let start = root.range().start + 1 + root.tag_name().name().len();
        edits.push((start..start, format!(" fill=\"{}\"", theme::hex(drawing.frame))));
    }
    edits.sort_unstable_by_key(|(range, _)| range.start);
    let mut output = String::with_capacity(svg.len());
    let mut offset = 0;
    for (range, value) in edits {
        output.push_str(&svg[offset..range.start]);
        output.push_str(&value);
        offset = range.end;
    }
    output.push_str(&svg[offset..]);
    Ok(output)
}

fn source_rgb(source: &str) -> Option<[u8; 3]> {
    let hex = match source {
        "white" => "ffffff",
        "black" => "000000",
        _ => source.strip_prefix('#')?,
    };
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        3 => Some([8, 4, 0].map(|shift| (((value >> shift) & 15) as u8) * 17)),
        6 => Some([16, 8, 0].map(|shift| (value >> shift) as u8)),
        _ => None,
    }
}

pub fn paper_svg(app: &crate::app::BikeCraftApp, svg: &str) -> Result<String, String> {
    themed_svg(svg, &Tokens::new(false, app.settings.accent), true, false)
}

/// Render `svg` to fit `width` × `height` pixels (aspect kept).
pub fn render_svg(svg: &str, options: &usvg::Options<'_>, width: u32, height: u32, background: Color32) -> Result<ColorImage, String> {
    let tree = usvg::Tree::from_str(svg, options).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (sw, sh) = (size.width(), size.height());
    if sw <= 0.0 || sh <= 0.0 {
        return Err("empty SVG".into());
    }
    let (w, h) = (width.clamp(1, MAX_SIDE) as f32, height.clamp(1, MAX_SIDE) as f32);
    let scale = (w / sw).min(h / sh);
    let (pw, ph) = (((sw * scale).round() as u32).max(1), ((sh * scale).round() as u32).max(1));
    let mut pixmap = tiny_skia::Pixmap::new(pw, ph).ok_or("preview too large")?;
    pixmap.fill(tiny_skia::Color::from_rgba8(background.r(), background.g(), background.b(), background.a()));
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], pixmap.data()))
}

/// The texture for `svg` at `width` × `height` pixels, rendered once and kept
/// while the same text and size are asked for (keyed by a hash of both).
pub fn svg_texture(ctx: &Context, options: &usvg::Options<'_>, svg: &str, width: u32, height: u32) -> Result<TextureHandle, String> {
    themed_texture(ctx, options, svg, [width, height], false)
}

/// Rendered previews with the pass that last drew each one. Entries not drawn in
/// this pass or the previous one are dropped, which frees their GPU textures:
/// every edit, resize or opacity step makes a new key.
type Cache = Vec<(u64, u64, TextureHandle)>;

pub(crate) fn themed_texture(
    ctx: &Context,
    options: &usvg::Options<'_>,
    svg: &str,
    [width, height]: [u32; 2],
    appearance: bool,
) -> Result<TextureHandle, String> {
    let tokens = theme::tokens(ctx);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (svg, width, height, tokens.drawing.bg, tokens.accent, appearance).hash(&mut hasher);
    let key = hasher.finish();
    let pass = ctx.cumulative_pass_nr();
    let id = Id::NULL.with("svg-preview-cache");
    let mut cache = ctx.data_mut(|d| d.remove_temp::<Cache>(id)).unwrap_or_default();
    cache.retain(|(_, used, _)| pass.saturating_sub(*used) <= 1);
    let found = cache.iter_mut().find(|(k, _, _)| *k == key).map(|entry| {
        entry.1 = pass;
        entry.2.clone()
    });
    let result = match found {
        Some(tex) => Ok(tex),
        None => themed_svg(svg, &tokens, false, appearance)
            .and_then(|svg| render_svg(&svg, options, width, height, tokens.drawing.bg))
            .map(|image| {
                let tex = ctx.load_texture(format!("svg-preview-{key:016x}"), image, TextureOptions::LINEAR);
                cache.push((key, pass, tex.clone()));
                tex
            }),
    };
    ctx.data_mut(|d| d.insert_temp(id, cache));
    result
}

/// Decode a PNG or JPEG photo (by its signature) to straight RGBA.
pub fn decode_image(bytes: &[u8]) -> Result<ColorImage, String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let pixmap = tiny_skia::Pixmap::decode_png(bytes).map_err(|e| format!("PNG: {e}"))?;
        return Ok(ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data()));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let options = zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::RGBA);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(zune_core::bytestream::ZCursor::new(bytes), options);
        let pixels = decoder.decode().map_err(|e| format!("JPEG: {e:?}"))?;
        let (w, h) = decoder.dimensions().ok_or("JPEG without size")?;
        if pixels.len() != w * h * 4 {
            return Err("JPEG: unexpected pixel data".into());
        }
        return Ok(ColorImage::from_rgba_unmultiplied([w, h], &pixels));
    }
    Err("not a PNG or JPEG image".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> usvg::Options<'static> {
        usvg::Options::default()
    }

    #[test]
    fn svg_renders_on_white_paper_with_its_aspect() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" width="200" height="100"><rect x="50" y="25" width="100" height="50" fill="#000"/></svg>"##;
        let img = render_svg(svg, &options(), 400, 400, theme::PAPER).unwrap();
        assert_eq!(img.resolution(), [400, 200]);
        assert_eq!(img.pixels()[0], Color32::WHITE, "paper");
        assert_eq!(img.pixels()[100 * 400 + 200], Color32::BLACK, "drawing");
        assert!(render_svg("<svg", &options(), 10, 10, theme::PAPER).is_err());
    }

    /// No drawing text may lose its font through the app's table. Coverage: the
    /// family names the drawings write as attributes (probed directly, plus one
    /// name no table could hold), every family the sample side view names, and
    /// two real labels parsed with their original markup — the top view's BB
    /// label and one cable schedule row — which must yield nonempty outlines.
    /// Not covered: CSS style attributes, tspan mixes, font weights, and the
    /// DOM-built export SVGs. usvg drops a text whose family the table cannot
    /// answer (it tries the named families, then the generic ones, then serif
    /// last) without a word.
    #[test]
    fn no_drawing_text_loses_its_font() {
        let engine = crate::engine::Engine::new().unwrap();
        let options = engine.svg_options();
        let keeps_text = |family: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><text x="10" y="50" font-family="{family}" font-size="20">Hg</text></svg>"#
            );
            let tree = usvg::Tree::from_str(&svg, options).unwrap();
            fn has_text(group: &usvg::Group) -> bool {
                group.children().iter().any(|node| match node {
                    usvg::Node::Text(_) => true,
                    usvg::Node::Group(g) => has_text(g),
                    _ => false,
                })
            }
            has_text(tree.root())
        };
        for family in [
            "system-ui",
            "system-ui, sans-serif",
            "system-ui,sans-serif",
            "sans-serif",
            "DejaVu Sans",
            "DejaVu Sans Mono,monospace",
            "No Such Font Anywhere",
        ] {
            assert!(keeps_text(family), "family {family:?} drops its text");
        }
        let doc = crate::engine::Engine::sample_document();
        let side = bikecraft_presentation::preview_in_language(&doc, "side", engine.resources(), Some(&serde_json::json!("en")), None).unwrap();
        let xml = usvg::roxmltree::Document::parse(side["svg"].as_str().unwrap()).unwrap();
        for node in xml.descendants().filter(|n| n.has_tag_name("text")) {
            if let Some(family) = node.ancestors().find_map(|a| a.attribute("font-family")) {
                assert!(keeps_text(family), "side view family {family:?} drops its text");
            }
        }

        // One real label with its original markup must yield nonempty outlines:
        // the element as the drawing wrote it, plus the font-family it inherits.
        fn outlines_nonempty(source: &str, node: usvg::roxmltree::Node, options: &usvg::Options) -> bool {
            let inherited = node.ancestors().find_map(|a| a.attribute("font-family")).unwrap_or("DejaVu Sans");
            let markup = &source[node.range()];
            let mini = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><g font-family="{inherited}">{markup}</g></svg>"#
            );
            let Ok(tree) = usvg::Tree::from_str(&mini, options) else { return false };
            fn has_ink(group: &usvg::Group) -> bool {
                group.children().iter().any(|node| match node {
                    usvg::Node::Path(p) => !p.data().verbs().is_empty(),
                    usvg::Node::Group(g) => has_ink(g),
                    usvg::Node::Text(t) => has_ink(t.flattened()),
                    _ => false,
                })
            }
            has_ink(tree.root())
        }
        fn text_of(node: &usvg::roxmltree::Node) -> String {
            node.descendants().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
        }

        // The top view's BB label.
        let top = bikecraft_presentation::preview_in_language(&doc, "top", engine.resources(), Some(&serde_json::json!("en")), None).unwrap();
        let top_svg = top["svg"].as_str().unwrap();
        let top_xml = usvg::roxmltree::Document::parse(top_svg).unwrap();
        let bb = top_xml
            .descendants()
            .find(|n| n.has_tag_name("text") && text_of(n).trim_start().starts_with("BB "))
            .expect("top view BB label");
        assert!(outlines_nonempty(top_svg, bb, options), "top view BB label gives no outlines: {:?}", text_of(&bb));

        // One cable schedule row: a document with cables, first cell of the schedule.
        let mut cables = bikecraft_core::assembly::promote_document(&doc).unwrap();
        cables["cables"] = serde_json::json!({"guides":[
            {"id":"g1","tube":"down_tube","kind":"port","length_mm":9,"width_mm":6,"channels":1,
             "stand_off_mm":0,"fitting":"grommet",
             "placement":{"reference":"start","offset_mm":200.,"around":"angle","angle_deg":-90.}},
            {"id":"g2","tube":"top_tube","kind":"guide","length_mm":12,"width_mm":5,"channels":1,
             "stand_off_mm":1,"fitting":"cable",
             "placement":{"reference":"start","offset_mm":120.,"around":"angle","angle_deg":0.}}
        ],"routes":[{"id":"r1","purpose":"other","diameter_mm":4.,"bend_radius_mm":25.,
            "routing":"external","waypoints":[[440.,80.,570.],[480.,57.,505.],{"guide":"g2"}]}]});
        let drawn = bikecraft_presentation::preview_in_language(&cables, "side", engine.resources(), Some(&serde_json::json!("en")), None).unwrap();
        let drawn_svg = drawn["svg"].as_str().unwrap();
        let drawn_xml = usvg::roxmltree::Document::parse(drawn_svg).unwrap();
        let schedule = drawn_xml
            .descendants()
            .find(|n| n.attribute("data-cable-schedule") == Some("true"))
            .expect("cable schedule group");
        let row = schedule
            .descendants()
            .find(|n| n.has_tag_name("text") && !text_of(n).trim().is_empty())
            .expect("cable schedule row");
        assert!(outlines_nonempty(drawn_svg, row, options), "cable schedule row gives no outlines: {:?}", text_of(&row));
    }

    #[test]
    fn technical_svg_uses_theme_roles_and_drops_artwork() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
          <rect width="100" height="100" fill="white"/>
          <path data-tube-outline="" stroke="#365149" fill="none" d="M1 1L4 4"/>
          <g data-artwork="x" fill="#912f47"><text>Artwork</text></g>
          <g data-drawing-annotations="true" stroke="#24665f"><text fill="#123c36" stroke="#f7faf6">Note</text></g>
        </svg>"##;
        for dark in [false, true] {
            for accent in [theme::Accent::Blue, theme::Accent::Violet] {
                let t = Tokens::new(dark, accent);
                let check = |paper| {
                    let themed = themed_svg(svg, &t, paper, false).unwrap();
                    let xml = usvg::roxmltree::Document::parse(&themed).unwrap();
                    assert!(!themed.contains("Artwork"));
                    let paper_color = theme::hex(if paper { theme::PAPER } else { t.drawing.bg });
                    assert_eq!(xml.descendants().find(|n| n.has_tag_name("rect")).unwrap().attribute("fill"), Some(paper_color.as_str()));
                    let outline = xml.descendants().find(|n| n.has_attribute("data-tube-outline")).unwrap();
                    assert_eq!(outline.attribute("stroke"), Some(theme::hex(t.drawing.frame).as_str()));
                    assert_eq!(outline.attribute("d"), Some("M1 1L4 4"));
                    let expected_annotation = if paper { t.accent } else { dark_annotation_ink(&t) };
                    assert_eq!(
                        xml.descendants().find(|n| n.has_tag_name("text")).unwrap().attribute("fill"),
                        Some(theme::hex(expected_annotation).as_str())
                    );
                };
                check(false);
                if !dark {
                    check(true);
                }
            }
        }
    }

    #[test]
    fn svg_textures_are_cached_by_text_and_size() {
        let ctx = egui::Context::default();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="10" height="10"/>"#;
        let a = svg_texture(&ctx, &options(), svg, 100, 50).unwrap();
        let b = svg_texture(&ctx, &options(), svg, 100, 50).unwrap();
        let c = svg_texture(&ctx, &options(), svg, 120, 50).unwrap();
        assert_eq!(a.id(), b.id());
        assert_ne!(a.id(), c.id());
        assert_eq!(a.resolution(), [50, 50]);
    }

    #[test]
    fn previews_no_longer_drawn_free_their_textures() {
        // Ponytail audit #251: every new key (edit, resize, opacity step) used to
        // keep its texture for the whole session.
        let ctx = egui::Context::default();
        let before = ctx.tex_manager().read().num_allocated();
        for width in 100..140 {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="{width}" height="10"/>"#);
                let _ = svg_texture(ui.ctx(), &options(), &svg, width, 50).unwrap();
            });
            // No renderer here: drop the frame's texture uploads and frees.
            output.textures_delta.clear();
        }
        let after = ctx.tex_manager().read().num_allocated();
        assert!(after <= before + 3, "{before} textures before, {after} after 40 previews");
    }

    #[test]
    fn png_and_jpeg_photos_decode() {
        // A 2 × 1 PNG: red, then half-transparent blue.
        let mut pixmap = tiny_skia::Pixmap::new(2, 1).unwrap();
        pixmap.pixels_mut()[0] = tiny_skia::ColorU8::from_rgba(255, 0, 0, 255).premultiply();
        pixmap.pixels_mut()[1] = tiny_skia::ColorU8::from_rgba(0, 0, 255, 128).premultiply();
        let png = pixmap.encode_png().unwrap();
        let img = decode_image(&png).unwrap();
        assert_eq!(img.resolution(), [2, 1]);
        assert_eq!(img.pixels()[0], Color32::from_rgb(255, 0, 0));
        assert_eq!(img.pixels()[1].a(), 128);
        // A 16 × 8 baseline JPEG, white on the left half, black on the right.
        let jpeg = include_bytes!("../tests/data/photo-16x8.jpg");
        let img = decode_image(jpeg).unwrap();
        assert_eq!(img.resolution(), [16, 8]);
        let (left, right) = (img.pixels()[4 * 16 + 2], img.pixels()[4 * 16 + 13]);
        assert!(left.r() > 200 && right.r() < 50, "{left:?} {right:?}");
        assert!(decode_image(b"GIF89a").is_err());
        assert!(decode_image(&[0xFF, 0xD8, 0xFF, 0x00]).is_err());
    }
}
