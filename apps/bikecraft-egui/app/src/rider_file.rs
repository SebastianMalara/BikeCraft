//! The reusable rider profile file (`.bcrider`, Q128): a project's `rider` object
//! as the core stores it (body measurements, posture preference, avatar lengths,
//! shoes), wrapped with a format name and a version. Saved from Rider → Profile,
//! loaded into another project there or into the bike wizard. The rider data
//! model is the core's own: loading checks it with `assembly.rider`.
//!
//! A BikeCraft project file with a rider is accepted too: its rider is taken.

use serde_json::{json, Value};

use crate::engine::Engine;

pub const EXTENSION: &str = "bcrider";
pub const FORMAT: &str = "bikecraft-rider";
pub const VERSION: u64 = 1;

/// The file bytes for a rider configuration (pretty JSON, ends with a newline).
pub fn save(rider: &Value) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(&json!({"format": FORMAT, "version": VERSION, "rider": rider})).unwrap_or_default();
    text.push('\n');
    text.into_bytes()
}

/// The file name for a project's rider profile.
pub fn file_name(project: &str) -> String {
    let stem = crate::io::file_name_for(project);
    format!("{}-rider.{EXTENSION}", stem.trim_end_matches(".json"))
}

/// Why a file is not a rider profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// Not JSON, or neither a rider profile nor a project with a rider.
    NotRider,
    /// A rider profile of a newer version.
    Version(u64),
    /// The core refused the rider (its message).
    Invalid(String),
}

/// The rider configuration in a `.bcrider` file (or a project with a rider),
/// checked against the core's rider model.
pub fn load(bytes: &[u8], engine: &Engine) -> Result<Value, LoadError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| LoadError::NotRider)?;
    let rider = if value["format"] == FORMAT {
        let version = value["version"].as_u64().unwrap_or(0);
        if version != VERSION {
            return Err(LoadError::Version(version));
        }
        value["rider"].clone()
    } else {
        value["rider"].clone()
    };
    if !rider.is_object() {
        return Err(LoadError::NotRider);
    }
    // The core reads (and so validates) the configuration as it would in a project.
    let probe = engine.new_project("blank", "en").map_err(LoadError::Invalid)?;
    engine.operation("assembly.rider", json!({"document": probe, "configuration": rider})).map_err(LoadError::Invalid)?;
    Ok(rider)
}

/// The message for a refused file, in the interface language.
pub fn error_text(lang: crate::i18n::Lang, error: &LoadError) -> String {
    match error {
        LoadError::NotRider => lang.t("riderFile.notRider").to_owned(),
        LoadError::Version(v) => lang.f("riderFile.version", &[("version", &v.to_string())]),
        LoadError::Invalid(message) => lang.f("riderFile.invalid", &[("message", message)]),
    }
}

/// Put a loaded rider into `document` (one core edit, the Rider profile's own).
pub fn apply(engine: &Engine, document: &Value, rider: &Value) -> Result<Value, String> {
    engine.operation("assembly.rider", json!({"document": document, "configuration": rider}))
}
