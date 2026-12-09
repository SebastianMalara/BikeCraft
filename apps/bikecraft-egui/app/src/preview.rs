//! Pictures inside panels and windows (U4 step 0.2): read-only SVG previews
//! ([`crate::forms::Kind::Svg`]) and photos decoded from PNG or JPEG for the
//! comparison overlay. Both give an [`egui::ColorImage`] the caller uploads as a
//! texture; [`svg_texture`] caches one per SVG text and size.
//!
//! Previews are drawn on light paper in both themes, as the exported files are.

use std::hash::{Hash, Hasher};

use egui::{Color32, ColorImage, Context, Id, TextureHandle, TextureOptions};

/// Largest side of a rendered preview, in pixels (keeps textures small).
const MAX_SIDE: u32 = 4096;

/// Render `svg` to fit `width` × `height` pixels (aspect kept) on white paper.
pub fn render_svg(svg: &str, options: &usvg::Options<'_>, width: u32, height: u32) -> Result<ColorImage, String> {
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
    pixmap.fill(tiny_skia::Color::WHITE);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(ColorImage::from_rgba_premultiplied([pw as usize, ph as usize], pixmap.data()))
}

/// The texture for `svg` at `width` × `height` pixels, rendered once and kept
/// while the same text and size are asked for (keyed by a hash of both).
pub fn svg_texture(ctx: &Context, options: &usvg::Options<'_>, svg: &str, width: u32, height: u32) -> Result<TextureHandle, String> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (svg, width, height).hash(&mut hasher);
    let key = hasher.finish();
    let id = Id::NULL.with(("svg-preview", key));
    if let Some(tex) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Ok(tex);
    }
    let image = render_svg(svg, options, width, height)?;
    let tex = ctx.load_texture(format!("svg-preview-{key:016x}"), image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Ok(tex)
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

/// The paper colour previews are drawn on.
pub const PAPER: Color32 = Color32::WHITE;

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> usvg::Options<'static> {
        usvg::Options::default()
    }

    #[test]
    fn svg_renders_on_white_paper_with_its_aspect() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" width="200" height="100"><rect x="50" y="25" width="100" height="50" fill="#000"/></svg>"##;
        let img = render_svg(svg, &options(), 400, 400).unwrap();
        assert_eq!(img.resolution(), [400, 200]);
        assert_eq!(img.pixels()[0], Color32::WHITE, "paper");
        assert_eq!(img.pixels()[100 * 400 + 200], Color32::BLACK, "drawing");
        assert!(render_svg("<svg", &options(), 10, 10).is_err());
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
