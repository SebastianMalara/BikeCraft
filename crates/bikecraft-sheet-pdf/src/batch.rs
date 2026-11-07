use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, ZipWriter};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Svg,
    Pdf,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Pdf => "pdf",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub label: String,
    pub svg: String,
    pub sheet: Value,
}

pub struct Archive {
    pub bytes: Vec<u8>,
    pub manifest: Value,
}

fn slug(label: &str) -> String {
    let clean: String = label
        .chars()
        .take(48)
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let clean = clean.trim_matches('-');
    if clean.is_empty() {
        "tavola".into()
    } else {
        clean.into()
    }
}

pub fn encode(entries: Vec<Entry>, format: Format) -> Result<Archive, String> {
    if !(1..=super::MAX_PAGES).contains(&entries.len()) {
        return Err(format!(
            "Scegli da 1 a {} tavole per l’archivio.",
            super::MAX_PAGES
        ));
    }
    if entries.iter().map(|e| e.svg.len()).sum::<usize>() > super::MAX_EXPORT_INPUT_BYTES {
        return Err("Le tavole superano il limite complessivo dell’archivio.".into());
    }
    let zip_error = |_| "Non è stato possibile completare l’archivio ZIP.".to_string();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut files = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let Entry { label, svg, sheet } = entry;
        let view = sheet["view"]
            .as_str()
            .filter(|v| ["side", "top", "cockpit"].contains(v))
            .ok_or_else(|| super::page_error(index, "Vista della tavola non valida."))?;
        if svg.len() > super::MAX_SHEET_BYTES || label.chars().count() > 256 {
            return Err(super::page_error(
                index,
                "La tavola supera il limite di dimensione.",
            ));
        }
        let filename = format!(
            "{:02}-{}-{view}.{}",
            index + 1,
            slug(&label),
            format.extension()
        );
        zip.start_file(&filename, options).map_err(zip_error)?;
        let content = match format {
            Format::Svg => svg.into_bytes(),
            Format::Pdf => {
                let page_mm = serde_json::from_value(sheet["page_mm"].clone())
                    .map_err(|_| super::page_error(index, "Dimensioni della tavola non valide."))?;
                super::encode(&[super::Sheet { svg, page_mm }]).map_err(|error| {
                    super::page_error(index, error.strip_prefix("Pagina 1. ").unwrap_or(&error))
                })?
            }
        };
        zip.write_all(&content)
            .map_err(|_| "Non è stato possibile scrivere la tavola nell’archivio.")?;
        files.push(json!({"file":filename,"label":label,"sheet":sheet}));
    }
    let manifest = json!({"version":1,"format":format.extension(),"files":files});
    zip.start_file("manifest.json", options)
        .map_err(zip_error)?;
    let mut manifest_bytes = serde_json::to_vec_pretty(&manifest).expect("serializable manifest");
    manifest_bytes.push(b'\n');
    zip.write_all(&manifest_bytes)
        .map_err(|_| "Non è stato possibile scrivere l’indice dell’archivio.")?;
    Ok(Archive {
        bytes: zip.finish().map_err(zip_error)?.into_inner(),
        manifest,
    })
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn encode_batch(entries_json: &str, format: &str) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    let entries = serde_json::from_str(entries_json)
        .map_err(|_| wasm_bindgen::JsValue::from_str("Elenco tavole dell’archivio non valido."))?;
    let format = match format {
        "svg" => Format::Svg,
        "pdf" => Format::Pdf,
        _ => return Err(wasm_bindgen::JsValue::from_str("Scegli SVG o PDF.")),
    };
    encode(entries, format)
        .map(|archive| archive.bytes)
        .map_err(|error| wasm_bindgen::JsValue::from_str(&error))
}
