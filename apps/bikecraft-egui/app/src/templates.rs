//! Reusable project templates (`docs/specs/project-templates.md`): the JSON files
//! Studio's **Reusable templates** dialog and `bikecraft template export` write,
//! `{"template_version": 1, "kind", "data"}`, extracted and applied by the core
//! (`project.template.extract`, `project.template.apply`). Files saved by Studio,
//! the CLI or MCP open here and the other way round.

use serde_json::{json, Value};

use crate::engine::Engine;

/// The template kinds, in Studio's menu order.
pub const KINDS: &[&str] = &["project", "geometry", "components", "dimensions", "notes", "appearance", "rider"];
/// Studio's drawing kinds: they change Studio's drawing settings, not the project.
pub const DRAWING_KINDS: &[&str] = &["visibility", "sheet"];
/// Studio refuses larger template files.
pub const MAX_BYTES: usize = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    TooLarge,
    MissingField(String),
    Json,
    Invalid,
    /// A visibility or sheet template: it applies to the drawing settings.
    DrawingOnly,
    /// The core refused it (its message).
    Core(String),
}

impl Error {
    pub fn message(&self, lang: crate::i18n::Lang) -> String {
        match self {
            Self::MissingField(field) => lang.f("template_missing_field", &[("field", field)]),
            Self::TooLarge => lang.t("template.tooLarge").to_string(),
            Self::Json => lang.t("template.invalidJson").to_string(),
            Self::Invalid => lang.t("template.invalid").to_string(),
            Self::DrawingOnly => lang.t("template_drawing_only").to_string(),
            Self::Core(m) => m.clone(),
        }
    }
}

/// Components and rider templates need an assembly.
pub fn needs_assembly(kind: &str) -> bool {
    matches!(kind, "components" | "rider")
}

/// The file name Studio downloads: `bikecraft-<kind>.template.json`.
pub fn file_name(kind: &str) -> String {
    format!("bikecraft-{kind}.template.json")
}

/// Read a template file with Studio's checks (size, JSON, version, kind, `data`,
/// exactly three members for a sheet template).
pub fn parse(bytes: &[u8]) -> Result<Value, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| Error::Json)?;
    let kind = value["kind"].as_str().unwrap_or("");
    let object = value.as_object().ok_or(Error::Invalid)?;
    if value["template_version"] != 1
        || !(KINDS.contains(&kind) || DRAWING_KINDS.contains(&kind))
        || !object.contains_key("data")
        || (kind == "sheet" && object.len() != 3)
    {
        return Err(Error::Invalid);
    }
    if DRAWING_KINDS.contains(&kind) {
        return Err(Error::DrawingOnly);
    }
    Ok(value)
}

/// A template of `kind` from `document`.
pub fn extract(engine: &Engine, document: &Value, kind: &str) -> Result<Value, Error> {
    let result = engine.query("project.template.extract", json!({"document": document, "kind": kind})).map_err(Error::Core)?;
    match result.get("template") {
        Some(t) if t.is_object() => Ok(t.clone()),
        _ => Err(Error::Invalid),
    }
}

/// The bytes of a template file as Studio saves it (`JSON.stringify(t, null, 2) + "\n"`).
pub fn file_bytes(template: &Value) -> Vec<u8> {
    bikecraft_host::json::pretty(template).into_bytes()
}

/// `document` with `template` applied (the whole group it names is replaced).
pub fn apply(engine: &Engine, document: &Value, template: &Value) -> Result<Value, Error> {
    let result = bikecraft_core::templates::apply(document, template, engine.resources()).map_err(|e| {
        if e.code == "template_missing_field" {
            Error::MissingField(e.path.rsplit('/').next().unwrap_or_default().into())
        } else {
            Error::Core(e.message)
        }
    })?;
    engine.settle(&result["document"]).map_err(Error::Core)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_checks() {
        assert_eq!(parse(b"{"), Err(Error::Json));
        assert_eq!(parse(br#"{"template_version":2,"kind":"project","data":{}}"#), Err(Error::Invalid));
        assert_eq!(parse(br#"{"template_version":1,"kind":"wheels","data":{}}"#), Err(Error::Invalid));
        assert_eq!(parse(br#"{"template_version":1,"kind":"project"}"#), Err(Error::Invalid));
        assert_eq!(parse(br#"{"template_version":1,"kind":"sheet","data":{},"x":1}"#), Err(Error::Invalid));
        assert!(parse(br#"{"template_version":1,"kind":"rider","data":null}"#).is_ok());
        assert_eq!(parse(&vec![b' '; MAX_BYTES + 1]), Err(Error::TooLarge));
        assert_eq!(file_name("geometry"), "bikecraft-geometry.template.json");
    }
}
