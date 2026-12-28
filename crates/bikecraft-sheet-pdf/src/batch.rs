use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, ZipWriter};

#[derive(Clone, Copy, Deserialize, Serialize)]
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

#[derive(Deserialize, Serialize)]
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

pub(crate) fn slug(label: &str) -> String {
    let clean: String = bikecraft_core::plain(label)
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
            .filter(|v| ["side", "top", "seat_plan", "cockpit"].contains(v))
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

#[cfg(test)]
mod slug_tests {
    /// F-R15-03: a file name spells out the letters it cannot keep.
    #[test]
    fn a_file_name_keeps_every_letter() {
        assert_eq!(super::slug("Łódź Ångström Ærø ½"), "lodz-angstrom-aero-1-2");
        for name in ["ź".repeat(300), "中".repeat(90), "👨\u{200d}👩".into(), String::new()] {
            assert!(!super::slug(&name).is_empty(), "{name}");
        }
    }
}
