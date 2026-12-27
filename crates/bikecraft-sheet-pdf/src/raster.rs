use resvg::tiny_skia::{Color, Pixmap, Transform};
use serde::{Deserialize, Serialize};

pub(crate) const PIXEL_LIMIT: &str = "L’immagine deve avere al massimo 6.000 pixel per lato e 20 megapixel.";

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpg,
    Bmp,
}

impl Format {
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpg => "image/jpeg",
            Self::Bmp => "image/bmp",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Bmp => "bmp",
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Size {
    Width { width_px: u32 },
    Viewport { width_px: u32, height_px: u32 },
    Paper { dpi: u16, page_mm: [f64; 2] },
}

pub struct Image {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Whether the size asked for leaves a side of the picture with no pixel at all.
pub(crate) fn no_pixels(svg: &str, size: Size) -> bool {
    match size {
        Size::Viewport { width_px, height_px } => width_px == 0 || height_px == 0,
        Size::Width { width_px } => {
            let shape = super::svg_options().ok().and_then(|options| usvg::Tree::from_str(svg, &options).ok());
            width_px == 0 || shape.is_some_and(|tree| (width_px as f32 * tree.size().height() / tree.size().width()).round() == 0.)
        }
        Size::Paper { .. } => false,
    }
}

pub(super) fn render_pixmap(
    svg: &str,
    size: Size,
    options: &usvg::Options<'_>,
    background: Option<[u8; 4]>,
) -> Result<(Pixmap, Option<u16>), String> {
    if svg.len() > super::MAX_SHEET_BYTES {
        return Err("Il disegno supera il limite di dimensione.".into());
    }
    let svg = svg.replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
    let invalid_svg = || "Il disegno SVG non è valido per l’immagine.".to_string();
    let xml = roxmltree::Document::parse(&svg).map_err(|_| invalid_svg())?;
    if let Some(missing) = super::missing_glyph(&xml)? {
        return Err(super::glyph_error("dell’immagine", missing));
    }
    let mut export = svg.clone();
    for handle in xml
        .descendants()
        .filter(|node| node.has_tag_name("circle") && node.has_attribute("data-drag"))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        export.replace_range(handle.range(), "");
    }

    let tree = usvg::Tree::from_str(&export, options).map_err(|_| invalid_svg())?;
    let [sw, sh] = [tree.size().width(), tree.size().height()].map(f64::from);
    let (width, height, dpi) = match size {
        Size::Width { width_px } => (
            width_px,
            (f64::from(width_px) * sh / sw).round() as u32,
            None,
        ),
        Size::Viewport {
            width_px,
            height_px,
        } => (width_px, height_px, None),
        Size::Paper { dpi, page_mm } => {
            let root = xml.root_element();
            if !(72..=300).contains(&dpi) {
                return Err("Imposta una risoluzione da 72 a 300 dpi.".into());
            }
            if ["width", "height"]
                .into_iter()
                .zip(page_mm)
                .any(|(key, mm)| {
                    !(100.0..=500.0).contains(&mm)
                        || root
                            .attribute(key)
                            .and_then(|v| v.strip_suffix("mm"))
                            .and_then(|v| v.parse::<f64>().ok())
                            != Some(mm)
                })
            {
                return Err("Le dimensioni fisiche della tavola non corrispondono.".into());
            }
            let [w, h] = page_mm.map(|mm| (mm * f64::from(dpi) / 25.4).round() as u32);
            (w, h, Some(dpi))
        }
    };
    if !(1..=6000).contains(&width)
        || !(1..=6000).contains(&height)
        || u64::from(width) * u64::from(height) > 20_000_000
    {
        return Err(PIXEL_LIMIT.into());
    }

    let scale = (f64::from(width) / sw).min(f64::from(height) / sh);
    let x = ((f64::from(width) - sw * scale) / 2.) as f32;
    let y = ((f64::from(height) - sh * scale) / 2.) as f32;
    let mut pixmap = Pixmap::new(width, height).expect("bounded pixel dimensions");
    pixmap.fill(if let Some([r, g, b, a]) = background {
        Color::from_rgba8(r, g, b, a)
    } else if dpi.is_some() {
        Color::WHITE
    } else {
        Color::from_rgba8(247, 250, 246, 255)
    });
    resvg::render(
        &tree,
        Transform::from_scale(scale as f32, scale as f32).post_translate(x, y),
        &mut pixmap.as_mut(),
    );
    Ok((pixmap, dpi))
}

/// The drawing as premultiplied RGBA pixels (`Image::bytes`), for display: the
/// same pixels [`encode`] writes, without a file encoder.
pub fn render(svg: &str, size: Size) -> Result<Image, String> {
    render_with_background(svg, size, None)
}

/// Use the viewport's colour in any letterboxing around the SVG.
pub fn render_with_background(
    svg: &str,
    size: Size,
    background: Option<[u8; 4]>,
) -> Result<Image, String> {
    let (pixmap, _) = render_pixmap(svg, size, &super::svg_options()?, background)?;
    let (width, height) = (pixmap.width(), pixmap.height());
    Ok(Image {
        bytes: pixmap.take(),
        width,
        height,
    })
}

pub fn encode(svg: &str, format: Format, size: Size) -> Result<Image, String> {
    encode_with_background(svg, format, size, None)
}

pub(crate) fn encode_with_background(
    svg: &str,
    format: Format,
    size: Size,
    background: Option<[u8; 4]>,
) -> Result<Image, String> {
    let (pixmap, dpi) = render_pixmap(svg, size, &super::svg_options()?, background)?;
    let width = pixmap.width();
    let height = pixmap.height();
    let pixels_per_meter = dpi.map(|dpi| (f64::from(dpi) / 0.0254).round() as u32);
    let mut bytes = Vec::new();
    match format {
        Format::Png => {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_pixel_dims(pixels_per_meter.map(|ppm| png::PixelDimensions {
                xppu: ppm,
                yppu: ppm,
                unit: png::Unit::Meter,
            }));
            encoder
                .write_header()
                .and_then(|mut writer| writer.write_image_data(pixmap.data()))
                .map_err(|_| "Non è stato possibile codificare il PNG.")?;
        }
        Format::Jpg => {
            let mut encoder = jpeg_encoder::Encoder::new(&mut bytes, 92);
            if let Some(dpi) = dpi {
                encoder.set_density(jpeg_encoder::PixelDensity::dpi(dpi));
            }
            encoder
                .encode(
                    pixmap.data(),
                    width as u16,
                    height as u16,
                    jpeg_encoder::ColorType::Rgba,
                )
                .map_err(|_| "Non è stato possibile codificare il JPEG.")?;
        }
        Format::Bmp => bytes = bmp(&pixmap, pixels_per_meter.unwrap_or(0)),
    }
    Ok(Image {
        bytes,
        width,
        height,
    })
}

fn bmp(pixmap: &Pixmap, ppm: u32) -> Vec<u8> {
    // BI_RGB rows are BGR, padded to 4 bytes. A negative height stores rows top to bottom.
    let width = pixmap.width();
    let height = pixmap.height();
    let stride = (width * 3).next_multiple_of(4);
    let size = stride * height;
    let mut bytes = Vec::with_capacity((54 + size) as usize);
    bytes.extend_from_slice(b"BM");
    for value in [54 + size, 0, 54, 40, width, (-(height as i32)) as u32] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    for value in [0, size, ppm, ppm, 0, 0] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    for row in pixmap.data().chunks_exact((width * 4) as usize) {
        for pixel in row.chunks_exact(4) {
            bytes.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        bytes.extend_from_slice(&[0; 3][..(stride - width * 3) as usize]);
    }
    bytes
}
