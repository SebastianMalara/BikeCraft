//! File encoders for drawings produced by the BikeCraft renderer.
pub mod animation;
mod bag_tiles;
#[cfg(test)]
mod header_tests;
pub use bag_tiles::{bag_a4_grid, encode_bag_a4};
pub mod batch;
pub mod dxf;
pub mod family;
pub mod job;
#[cfg(any(not(target_family = "wasm"), feature = "shop-sheets"))]
pub mod miter_pack;
pub mod table;

pub mod raster;
pub mod reasons;
#[cfg(feature = "shop-sheets")]
pub mod shop;
pub mod workshop;
use krilla::{geom::Size, page::PageSettings, Document};
use krilla_svg::{SurfaceExt, SvgSettings};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

const FAMILY: &str = "DejaVu Sans";
const MONO_FAMILY: &str = "DejaVu Sans Mono";
/// The exact DejaVu faces every encoder draws text with. Native builds embed them
/// (`embedded-fonts`); the browser builds fetch the same files once and pass them
/// to [`set_fonts`], so the export module and the sheet display share one download.
#[cfg(feature = "embedded-fonts")]
const EMBEDDED: (&[u8], &[u8]) = (
    include_bytes!("../assets/DejaVuSans.ttf"),
    include_bytes!("../assets/DejaVuSansMono.ttf"),
);
static FONTS: OnceLock<(Vec<u8>, Vec<u8>)> = OnceLock::new();
static FONT_DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();

/// Install the sans and mono faces fetched at run time (browser builds). The first
/// call wins; returns whether these bytes were taken.
pub fn set_fonts(sans: Vec<u8>, mono: Vec<u8>) -> bool {
    FONTS.set((sans, mono)).is_ok()
}

/// Whether the encoders can draw text now (embedded faces or [`set_fonts`] done).
pub fn fonts_ready() -> bool {
    fonts().is_ok()
}

fn fonts() -> Result<(&'static [u8], &'static [u8]), String> {
    if let Some((sans, mono)) = FONTS.get() {
        return Ok((sans, mono));
    }
    #[cfg(feature = "embedded-fonts")]
    return Ok(EMBEDDED);
    #[cfg(not(feature = "embedded-fonts"))]
    Err("I font del disegno non sono ancora caricati.".into())
}
pub const MAX_PAGES: usize = 20;
const MAX_SHEET_BYTES: usize = 4_000_000;
const MAX_EXPORT_INPUT_BYTES: usize = 24_000_000;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub svg: String,
    pub page_mm: [f32; 2],
}

fn fontdb() -> Result<Arc<usvg::fontdb::Database>, String> {
    let (sans, mono) = fonts()?;
    Ok(FONT_DB
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(sans.to_vec());
            db.set_sans_serif_family(FAMILY);
            db.load_font_data(mono.to_vec());
            db.set_monospace_family(MONO_FAMILY);
            Arc::new(db)
        })
        .clone())
}

fn svg_options() -> Result<usvg::Options<'static>, String> {
    let fontdb = fontdb()?;
    Ok(usvg::Options {
        font_family: FAMILY.into(),
        fontdb,
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    })
}

fn missing_glyph(xml: &roxmltree::Document<'_>) -> Result<Option<char>, String> {
    let (sans, mono) = fonts()?;
    let invalid = |_| "I font del disegno non sono validi.".to_string();
    let sans = ttf_parser::Face::parse(sans, 0).map_err(invalid)?;
    let mono = ttf_parser::Face::parse(mono, 0).map_err(invalid)?;
    for node in xml.descendants().filter(|node| node.is_text()) {
        if !node.ancestors().any(|parent| parent.has_tag_name("text")) {
            continue;
        }
        let family = node
            .ancestors()
            .find_map(|parent| parent.attribute("font-family"));
        let face = if family.is_some_and(|name| name.starts_with(MONO_FAMILY)) {
            &mono
        } else {
            &sans
        };
        if let Some(missing) = node
            .text()
            .into_iter()
            .flat_map(str::chars)
            .find(|&c| !c.is_whitespace() && face.glyph_index(c).is_none())
        {
            return Ok(Some(missing));
        }
    }
    Ok(None)
}

fn glyph_error(format: &str, missing: char) -> String {
    format!(
        "Il font {format} non contiene il carattere U+{:04X}. Modifica il testo o esporta la tavola SVG.",
        missing as u32
    )
}

fn page_error(index: usize, reason: impl std::fmt::Display) -> String {
    format!("Pagina {}. {reason}", index + 1)
}

pub fn encode(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    encode_pages(sheets, MAX_PAGES)
}

/// #293/#294: shop sheets and the combined miter pack pick their own page cap.
pub(crate) fn encode_pages(sheets: &[Sheet], max_pages: usize) -> Result<Vec<u8>, String> {
    encode_bounded(sheets, 500., max_pages)
}

/// The bag template is already an exact-size SVG; retain that physical size.
pub fn encode_bag_template(sheet: Sheet) -> Result<Vec<u8>, String> {
    encode_bounded(&[sheet], 2000., MAX_PAGES)
}

fn encode_bounded(sheets: &[Sheet], max_mm: f32, max_pages: usize) -> Result<Vec<u8>, String> {
    if !(1..=max_pages).contains(&sheets.len()) {
        return Err(format!("Scegli da 1 a {max_pages} tavole per il PDF."));
    }
    if sheets.iter().map(|sheet| sheet.svg.len()).sum::<usize>() > MAX_EXPORT_INPUT_BYTES {
        return Err("Le tavole superano il limite complessivo del PDF.".into());
    }

    let options = svg_options()?;
    let mut output = Document::new();
    for (i, sheet) in sheets.iter().enumerate() {
        if sheet.svg.len() > MAX_SHEET_BYTES {
            return Err(page_error(i, "La tavola supera il limite di dimensione."));
        }
        let svg = sheet
            .svg
            .replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
        let xml = roxmltree::Document::parse(&svg)
            .map_err(|e| page_error(i, format!("La tavola SVG non è valida: {e}")))?;
        let root = xml.root_element();
        let mm = |key| {
            root.attribute(key)
                .and_then(|value| value.strip_suffix("mm"))
                .and_then(|value| value.parse::<f32>().ok())
        };
        let [width, height] = sheet.page_mm;
        if !root.has_tag_name(("http://www.w3.org/2000/svg", "svg"))
            || mm("width") != Some(width)
            || mm("height") != Some(height)
            || [width, height]
                .iter()
                .any(|v| !(100. ..=max_mm).contains(v))
        {
            return Err(page_error(
                i,
                "Le dimensioni fisiche della tavola non corrispondono.",
            ));
        }
        if let Some(missing) = missing_glyph(&xml)? {
            return Err(page_error(i, glyph_error("PDF", missing)));
        }
        let tree = usvg::Tree::from_str(&svg, &options)
            .map_err(|_| page_error(i, "Non è stato possibile leggere la tavola per il PDF."))?;
        let size = Size::from_wh(width * 72. / 25.4, height * 72. / 25.4)
            .expect("bounded page dimensions");
        let mut page = output.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        surface.draw_svg(&tree, size, SvgSettings::default());
        surface.finish();
        page.finish();
    }
    output
        .finish()
        .map_err(|_| "Non è stato possibile completare il PDF.".into())
}

#[cfg(test)]
mod bag_bounds_tests {
    use super::*;

    fn page(width: f32) -> Sheet {
        Sheet {
            svg: format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}mm\" height=\"200mm\" viewBox=\"0 0 {width} 200\"><path d=\"M 0 20 h 100\"/></svg>"),
            page_mm: [width, 200.],
        }
    }

    #[test]
    fn template_limit_does_not_widen_sheet_limit() {
        assert!(encode(&[page(501.)]).is_err());
        assert!(encode_bag_template(page(501.)).is_ok());
        assert!(encode_bag_template(page(2001.)).is_err());
    }

    #[cfg(feature = "embedded-fonts")]
    #[test]
    fn svg_options_shares_prepared_fontdb() {
        let first = svg_options().expect("embedded fonts ready");
        let second = svg_options().expect("shared fontdb");
        assert!(Arc::ptr_eq(&first.fontdb, &second.fontdb));
        assert_eq!(first.fontdb.faces().count(), 2);
    }

    #[cfg(not(feature = "embedded-fonts"))]
    #[test]
    fn svg_options_retries_after_initial_missing_fonts() {
        assert!(!fonts_ready());
        assert!(svg_options().is_err());
        let sans = include_bytes!("../assets/DejaVuSans.ttf").to_vec();
        let mono = include_bytes!("../assets/DejaVuSansMono.ttf").to_vec();
        assert!(set_fonts(sans, mono));
        assert!(fonts_ready());
        let first = svg_options().expect("fonts ready after set_fonts");
        let second = svg_options().expect("shared fontdb");
        assert!(Arc::ptr_eq(&first.fontdb, &second.fontdb));
        assert_eq!(first.fontdb.faces().count(), 2);
    }
}
