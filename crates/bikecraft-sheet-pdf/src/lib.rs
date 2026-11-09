//! File encoders for drawings produced by the BikeCraft renderer.
pub mod animation;
mod bag_tiles;
pub use bag_tiles::encode_bag_a4;
pub mod batch;
pub mod dxf;

pub mod raster;
use krilla::{geom::Size, page::PageSettings, Document};
use krilla_svg::{SurfaceExt, SvgSettings};
use serde::Deserialize;

const FONT: &[u8] = include_bytes!("../assets/DejaVuSans.ttf");
const FAMILY: &str = "DejaVu Sans";
const MONO_FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
const MONO_FAMILY: &str = "DejaVu Sans Mono";
pub const MAX_PAGES: usize = 20;
const MAX_SHEET_BYTES: usize = 4_000_000;
const MAX_EXPORT_INPUT_BYTES: usize = 24_000_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub svg: String,
    pub page_mm: [f32; 2],
}

fn svg_options() -> usvg::Options<'static> {
    let mut options = usvg::Options {
        font_family: FAMILY.into(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    options.fontdb_mut().load_font_data(FONT.to_vec());
    options.fontdb_mut().set_sans_serif_family(FAMILY);
    options.fontdb_mut().load_font_data(MONO_FONT.to_vec());
    options.fontdb_mut().set_monospace_family(MONO_FAMILY);
    options
}

fn missing_glyph(xml: &roxmltree::Document<'_>) -> Option<char> {
    let sans = ttf_parser::Face::parse(FONT, 0).expect("bundled sans font");
    let mono = ttf_parser::Face::parse(MONO_FONT, 0).expect("bundled mono font");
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
            return Some(missing);
        }
    }
    None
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
    encode_bounded(sheets, 500.)
}

/// The bag template is already an exact-size SVG; retain that physical size.
pub fn encode_bag_template(sheet: Sheet) -> Result<Vec<u8>, String> {
    encode_bounded(&[sheet], 2000.)
}

fn encode_bounded(sheets: &[Sheet], max_mm: f32) -> Result<Vec<u8>, String> {
    if !(1..=MAX_PAGES).contains(&sheets.len()) {
        return Err(format!("Scegli da 1 a {MAX_PAGES} tavole per il PDF."));
    }
    if sheets.iter().map(|sheet| sheet.svg.len()).sum::<usize>() > MAX_EXPORT_INPUT_BYTES {
        return Err("Le tavole superano il limite complessivo del PDF.".into());
    }

    let options = svg_options();
    let mut output = Document::new();
    for (i, sheet) in sheets.iter().enumerate() {
        if sheet.svg.len() > MAX_SHEET_BYTES {
            return Err(page_error(i, "La tavola supera il limite di dimensione."));
        }
        let svg = sheet
            .svg
            .replace("font-family=\"system-ui", "font-family=\"DejaVu Sans");
        let xml = roxmltree::Document::parse(&svg)
            .map_err(|_| page_error(i, "La tavola SVG non è valida."))?;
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
        if let Some(missing) = missing_glyph(&xml) {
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

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn encode_pdf(sheets_json: &str) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    let sheets: Vec<Sheet> = serde_json::from_str(sheets_json)
        .map_err(|_| wasm_bindgen::JsValue::from_str("Elenco tavole PDF non valido."))?;
    encode(&sheets).map_err(|error| wasm_bindgen::JsValue::from_str(&error))
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn encode_bag_pdf(sheet_json: &str, a4: bool) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    let sheet: Sheet = serde_json::from_str(sheet_json)
        .map_err(|_| wasm_bindgen::JsValue::from_str("Sagoma non valida."))?;
    let pdf = if a4 {
        encode_bag_a4(&sheet).map(|(bytes, _)| bytes)
    } else {
        encode_bag_template(sheet)
    };
    pdf.map_err(|e| wasm_bindgen::JsValue::from_str(&e))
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
}
