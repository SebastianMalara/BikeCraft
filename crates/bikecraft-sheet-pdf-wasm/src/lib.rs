//! Web adapter for the shared native encoders. Keep this API stable for Studio.
use serde::Deserialize;
use wasm_bindgen::prelude::*;

fn encode_pdf_impl(sheets_json: &str) -> Result<Vec<u8>, String> {
    use encoder::{encode, Sheet};
    let sheets: Vec<Sheet> = serde_json::from_str(sheets_json)
        .map_err(|_| String::from("Elenco tavole PDF non valido."))?;
    encode(&sheets)
}

#[wasm_bindgen]
pub fn encode_pdf(sheets_json: &str) -> Result<Vec<u8>, JsValue> {
    encode_pdf_impl(sheets_json).map_err(|message| JsValue::from_str(&message))
}

fn encode_bag_pdf_impl(sheet_json: &str, a4: bool) -> Result<Vec<u8>, String> {
    use encoder::{encode_bag_a4, encode_bag_template, Sheet};
    let sheet: Sheet =
        serde_json::from_str(sheet_json).map_err(|_| String::from("Sagoma non valida."))?;
    if a4 {
        encode_bag_a4(&sheet).map(|(bytes, _)| bytes)
    } else {
        encode_bag_template(sheet)
    }
}

#[wasm_bindgen]
pub fn encode_bag_pdf(sheet_json: &str, a4: bool) -> Result<Vec<u8>, JsValue> {
    encode_bag_pdf_impl(sheet_json, a4).map_err(|message| JsValue::from_str(&message))
}

fn encode_raster_impl(svg: &str, settings_json: &str) -> Result<Vec<u8>, String> {
    use encoder::raster::{encode, Format, Size};
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        format: Format,
        size: Size,
    }
    let settings: Settings = serde_json::from_str(settings_json)
        .map_err(|_| String::from("Impostazioni immagine non valide."))?;
    encode(svg, settings.format, settings.size).map(|image| image.bytes)
}

#[wasm_bindgen]
pub fn encode_raster(svg: &str, settings_json: &str) -> Result<Vec<u8>, JsValue> {
    encode_raster_impl(svg, settings_json).map_err(|message| JsValue::from_str(&message))
}

fn encode_dxf_impl(svg: &str, view: &str, revision: &str) -> Result<Vec<u8>, String> {
    use encoder::dxf::encode;
    encode(svg, view, revision).map(String::into_bytes)
}

#[wasm_bindgen]
pub fn encode_dxf(svg: &str, view: &str, revision: &str) -> Result<Vec<u8>, JsValue> {
    encode_dxf_impl(svg, view, revision).map_err(|message| JsValue::from_str(&message))
}

fn encode_gif_impl(frames_json: &str, settings_json: &str) -> Result<Vec<u8>, String> {
    use encoder::animation::encode;
    let frames: Vec<String> = serde_json::from_str(frames_json)
        .map_err(|_| String::from("Fotogrammi GIF non validi."))?;
    let options = serde_json::from_str(settings_json)
        .map_err(|_| String::from("Impostazioni GIF non valide."))?;
    encode(&frames, options).map(|gif| gif.bytes)
}

#[wasm_bindgen]
pub fn encode_gif(frames_json: &str, settings_json: &str) -> Result<Vec<u8>, JsValue> {
    encode_gif_impl(frames_json, settings_json).map_err(|message| JsValue::from_str(&message))
}

fn encode_batch_impl(entries_json: &str, format: &str) -> Result<Vec<u8>, String> {
    use encoder::batch::{encode, Format};
    let entries = serde_json::from_str(entries_json)
        .map_err(|_| String::from("Elenco tavole dell’archivio non valido."))?;
    let format = match format {
        "svg" => Format::Svg,
        "pdf" => Format::Pdf,
        _ => return Err(String::from("Scegli SVG o PDF.")),
    };
    encode(entries, format).map(|archive| archive.bytes)
}

#[wasm_bindgen]
pub fn encode_batch(entries_json: &str, format: &str) -> Result<Vec<u8>, JsValue> {
    encode_batch_impl(entries_json, format).map_err(|message| JsValue::from_str(&message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200mm" height="200mm" viewBox="0 0 200 200"><path d="M 10 10 h 80" stroke="black"/></svg>"#;

    #[test]
    fn pdf_and_bag_api_preserve_the_encoder_bytes() {
        let sheet = json!({"svg":SVG, "page_mm":[200,200]});
        let pdf = encode_pdf_impl(&json!([sheet]).to_string()).unwrap();
        assert_eq!(pdf, encode_bag_pdf_impl(&sheet.to_string(), false).unwrap());
        assert!(pdf.starts_with(b"%PDF"));
        assert!(encode_bag_pdf_impl(&sheet.to_string(), true)
            .unwrap()
            .starts_with(b"%PDF"));
        assert_eq!(
            encode_pdf_impl("{}").unwrap_err(),
            "Elenco tavole PDF non valido."
        );
        assert_eq!(
            encode_bag_pdf_impl("{}", false).unwrap_err(),
            "Sagoma non valida."
        );
    }

    #[test]
    fn raster_api_preserves_formats_and_strict_settings() {
        for (format, magic) in [
            ("png", &b"\x89PNG"[..]),
            ("jpg", &b"\xff\xd8"[..]),
            ("bmp", &b"BM"[..]),
        ] {
            let settings = json!({"format":format,"size":{"kind":"width","width_px":160}});
            assert!(encode_raster_impl(SVG, &settings.to_string())
                .unwrap()
                .starts_with(magic));
        }
        assert_eq!(
            encode_raster_impl(SVG, r#"{"extra":true}"#).unwrap_err(),
            "Impostazioni immagine non valide."
        );
    }

    #[test]
    fn dxf_api_keeps_metric_coordinates_and_revision_validation() {
        let svg = SVG.replace("200mm", "200");
        let revision = "a".repeat(64);
        let dxf = encode_dxf_impl(&svg, "side", &revision).unwrap();
        assert!(String::from_utf8(dxf).unwrap().contains("$INSUNITS\n70\n4"));
        assert_eq!(
            encode_dxf_impl(&svg, "side", "bad").unwrap_err(),
            "Vista o revisione DXF non valida."
        );
    }

    #[test]
    fn animation_and_batch_api_preserve_settings_and_error_texts() {
        let frames = json!([SVG, SVG]).to_string();
        assert!(encode_gif_impl(&frames, r#"{"width_px":160}"#)
            .unwrap()
            .starts_with(b"GIF89a"));
        assert_eq!(
            encode_gif_impl("{}", "{}").unwrap_err(),
            "Fotogrammi GIF non validi."
        );
        assert_eq!(
            encode_gif_impl(&frames, r#"{"extra":true}"#).unwrap_err(),
            "Impostazioni GIF non valide."
        );
        let entries =
            json!([{"label":"Road", "svg":SVG, "sheet":{"view":"side", "page_mm":[200,200]}}]);
        for format in ["pdf", "svg"] {
            assert!(encode_batch_impl(&entries.to_string(), format)
                .unwrap()
                .starts_with(b"PK"));
        }
        assert_eq!(
            encode_batch_impl("{}", "pdf").unwrap_err(),
            "Elenco tavole dell’archivio non valido."
        );
        assert_eq!(
            encode_batch_impl("[]", "png").unwrap_err(),
            "Scegli SVG o PDF."
        );
    }
}
