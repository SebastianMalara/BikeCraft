//! Project files: the document as Studio writes it (`JSON.stringify(document, null,
//! 2) + "\n"`), opened the way Studio's Open does it: at most 512 kB, valid JSON, an
//! object, then the core's side preview, whose `document` (normalised) is what the
//! project holds from then on. A file saved here opens in Studio and a file Studio
//! saved opens here, with the same normalised document on both sides.

use bikecraft_core::Resources;
use serde_json::Value;

use crate::{json, HostError};

/// Studio's limit for an opened project file (`project.tooLarge`).
pub const MAX_PROJECT_BYTES: usize = 512_000;

/// Check and parse the bytes of a project file, without solving it.
pub fn parse(bytes: &[u8]) -> Result<Value, HostError> {
    if bytes.len() > MAX_PROJECT_BYTES {
        return Err(HostError::new(
            "project.tooLarge",
            "Il progetto supera 512 kB.",
        ));
    }
    // `File.text()` decodes UTF-8 with replacement and drops a byte-order mark.
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let value: Value = serde_json::from_str(text)
        .map_err(|_| HostError::new("project.badJson", "Il file non contiene JSON valido."))?;
    if !value.is_object() {
        return Err(HostError::new(
            "project.objectRequired",
            "Il progetto deve essere un oggetto JSON.",
        ));
    }
    Ok(value)
}

/// The document as the core normalises it for the side view (what Studio keeps as
/// its `documentState` after opening, creating or importing a project).
pub fn normalize(document: &Value, resources: &Resources) -> Result<Value, HostError> {
    let preview = bikecraft_presentation::preview_switchable(document, "side", resources)?;
    match preview.get("document") {
        Some(d) if d.is_object() => Ok(d.clone()),
        _ => Err(HostError::new(
            "project.objectRequired",
            "The core returned no document.",
        )),
    }
}

/// Open a project file: [`parse`], then [`normalize`].
pub fn open(bytes: &[u8], resources: &Resources) -> Result<Value, HostError> {
    normalize(&parse(bytes)?, resources)
}

/// The bytes of a saved project file, identical to Studio's Save.
pub fn save(document: &Value) -> Vec<u8> {
    json::pretty(document).into_bytes()
}

/// The project's name as Studio shows it: `geometry.name` of the frame.
pub fn name(document: &Value) -> Option<&str> {
    let frame = document
        .get("frame")
        .filter(|f| f.is_object())
        .unwrap_or(document);
    frame.get("geometry")?.get("name")?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_like_studio() {
        assert_eq!(
            parse(&vec![b' '; MAX_PROJECT_BYTES + 1]).unwrap_err().key,
            "project.tooLarge"
        );
        assert_eq!(parse(b"{nope").unwrap_err().key, "project.badJson");
        assert_eq!(parse(b"[1]").unwrap_err().key, "project.objectRequired");
        assert_eq!(parse(b"null").unwrap_err().key, "project.objectRequired");
        assert!(parse("\u{feff}{\"a\":1}".as_bytes()).is_ok());
    }

    #[test]
    fn names() {
        assert_eq!(
            name(&serde_json::json!({"geometry": {"name": "A"}})),
            Some("A")
        );
        assert_eq!(
            name(&serde_json::json!({"frame": {"geometry": {"name": "B"}}})),
            Some("B")
        );
        assert_eq!(name(&serde_json::json!({})), None);
    }
}
