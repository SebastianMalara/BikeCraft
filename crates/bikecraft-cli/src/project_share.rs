use base64::{engine::general_purpose::STANDARD, Engine as _};
use bikecraft_host::{json::canonical, share};
use serde_json::{json, Value};

use crate::{
    engine::{Engine, ToolResult},
    registry::{Arguments, INVALID_ARGUMENTS},
};

const PROJECT_SIZE: &str = "Il progetto supera il limite di 512 kB per la condivisione.";
const FILE_SIZE: usize = 4 * share::MAX_FILE_BYTES.div_ceil(3);

fn normalize(engine: &Engine, document: Value) -> ToolResult {
    Ok(engine.run("document.normalize", json!({"document": document}))?["document"].take())
}

fn export(engine: &Engine, document: Value) -> ToolResult {
    if canonical(&document).len() > share::MAX_PLAINTEXT {
        return Err(PROJECT_SIZE);
    }
    let document = normalize(engine, document)?;
    let sealed = share::seal(&document).map_err(|error| match error {
        share::Error::TooLarge => PROJECT_SIZE,
        _ => INVALID_ARGUMENTS,
    })?;
    Ok(json!({"file_base64": STANDARD.encode(sealed.file), "key": sealed.key}))
}

fn open(engine: &Engine, encoded: &str, key: &str) -> ToolResult {
    if encoded.len() > FILE_SIZE {
        return Err("Il file di condivisione supera il limite.");
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Usa un file di condivisione codificato in Base64.")?;
    let key = if key.chars().take(65).count() <= 64 {
        key
    } else {
        ""
    };
    let document = share::open(&bytes, key).map_err(|error| match error {
        share::Error::Format => "Il file di condivisione non è valido o supera il limite.",
        share::Error::Key => "La chiave deve contenere 43 caratteri base64url.",
        share::Error::KeyEncoding => "La chiave di condivisione non è valida.",
        share::Error::Authentication => "Chiave errata o file di condivisione alterato.",
        share::Error::Project => "Il contenuto autenticato non è un progetto JSON valido.",
        share::Error::NotObject => "Il progetto deve essere un oggetto JSON.",
        _ => INVALID_ARGUMENTS,
    })?;
    Ok(json!({"document": normalize(engine, document)?}))
}

pub fn call(engine: &Engine, name: &str, mut args: Arguments) -> ToolResult {
    match name {
        "project_share_export" => {
            export(engine, args.remove("document").expect("validated document"))
        }
        "project_share_open" => {
            let (Some(encoded), Some(key)) = (
                args.get("file_base64").and_then(Value::as_str),
                args.get("key").and_then(Value::as_str),
            ) else {
                return Err("Il file Base64 e la chiave devono essere testo.");
            };
            open(engine, encoded, key)
        }
        _ => unreachable!("share tool registration"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_tools_report_size_limits_before_processing_content() {
        let engine = Engine::load(None).unwrap();
        let registry = crate::registry::Registry::load().unwrap();
        let document = json!({"oversized": "x".repeat(share::MAX_PLAINTEXT)});
        assert_eq!(
            registry
                .call(
                    &engine,
                    "project_share_export",
                    json!({"document": document})
                )
                .unwrap_err(),
            "Il progetto supera il limite di 512 kB per la condivisione."
        );

        let encoded = "A".repeat(4 * share::MAX_FILE_BYTES.div_ceil(3) + 1);
        assert_eq!(
            registry
                .call(
                    &engine,
                    "project_share_open",
                    json!({"file_base64":encoded,"key":"bad key"})
                )
                .unwrap_err(),
            "Il file di condivisione supera il limite."
        );
    }
}
