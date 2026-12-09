//! Geometry-calculator import (a JSON export or a share link), as Studio's dialog
//! does it: at most 64 kB of strict UTF-8 for a file, then the core's
//! `import.bikegeocalc`. The result (document, read and derived fields, assumed
//! fields and rim) is what Studio reviews before the user accepts it; the accepted
//! project opens unsaved.

use bikecraft_core::Resources;
use serde_json::{json, Value};

use crate::{run, HostError};

/// Studio's limit for an exported file (`bikegeocalc.error.size`).
pub const MAX_FILE_BYTES: usize = 64_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    File,
    Link,
}

/// Decode the bytes of an exported file (strict UTF-8).
pub fn decode(bytes: &[u8]) -> Result<String, HostError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(HostError::new(
            "bikegeocalc.error.size",
            "The file is larger than 64 kB.",
        ));
    }
    // `TextDecoder("utf-8", {fatal: true})` drops a byte-order mark.
    let text = String::from_utf8(bytes.to_vec())
        .map_err(|_| HostError::new("bikegeocalc.error.file", "The file is not UTF-8 text."))?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_string)
        .unwrap_or(text))
}

/// Run the import; the result carries `document`, `read`, `derived`,
/// `assumed_fields`, `assumed_bsd_mm` and `shadow`. Errors carry Studio's message
/// key (`bikegeocalc.error.file`, `.link`, `.noState`, `.size`, else `.geometry`).
pub fn import(source: Source, text: &str, resources: &Resources) -> Result<Value, HostError> {
    let kind = match source {
        Source::File => "file",
        Source::Link => "link",
    };
    run(
        "import.bikegeocalc",
        json!({"kind": kind, "source": text}),
        resources,
    )
    .map_err(|e| {
        let key = match e.key.as_str() {
            "bikegeocalc_file" => "bikegeocalc.error.file",
            "bikegeocalc_link" => "bikegeocalc.error.link",
            "bikegeocalc_no_state" => "bikegeocalc.error.noState",
            "bikegeocalc_size" => "bikegeocalc.error.size",
            _ => "bikegeocalc.error.geometry",
        };
        HostError::new(key, e.message)
    })
}
