//! The shared Rust core, linked into this process.
//!
//! Every edition calls the same contract v1 operations and the same drawing
//! code: the CLI and MCP server through `bikecraft-core-cli`, the browser
//! through WebAssembly, and this application directly. Nothing is recomputed
//! here.

use bikecraft_core::{CoreResult, Resources};
use serde_json::{json, Value};

/// The component catalogue of the Python package: one source for every edition.
const CATALOG: &str = include_str!("../../../src/bikecraft/data/catalog.json");

pub struct Engine {
    resources: Resources,
}

impl Engine {
    pub fn new() -> Result<Self, String> {
        let catalog: Value = serde_json::from_str(CATALOG).map_err(|error| error.to_string())?;
        let resources = Resources::from_catalog(&catalog).map_err(|error| error.message)?;
        Ok(Self { resources })
    }

    /// The catalogue records the core uses, for `bikecraft_presentation` calls.
    pub fn resources(&self) -> &Resources {
        &self.resources
    }

    /// Run one contract v1 operation and return its result or its messages.
    pub fn run(&self, operation: &str, payload: Value) -> Result<Value, String> {
        let request = json!({ "contract_version": 1, "operation": operation, "payload": payload });
        let mut response = bikecraft_core::execute(&request, &self.resources);
        if response["ok"] == json!(true) {
            return Ok(response["result"].take());
        }
        Err(messages(&response["errors"]))
    }

    /// The drawing of one view, with labels in `language` (it, en, de, es, fr, pt).
    pub fn preview(&self, document: &Value, view: &str, language: &str) -> Result<Value, String> {
        self.presentation(|resources| {
            bikecraft_presentation::preview_in_language(document, view, resources, Some(&json!(language)), None)
        })
    }

    /// Run any `bikecraft_presentation` function (sheets, comparisons, animations…).
    pub fn presentation(&self, call: impl FnOnce(&Resources) -> CoreResult<Value>) -> Result<Value, String> {
        call(&self.resources).map_err(|error| error.message)
    }
}

fn messages(errors: &Value) -> String {
    let messages: Vec<&str> = errors
        .as_array()
        .map(|errors| errors.iter().filter_map(|error| error["message"].as_str()).collect())
        .unwrap_or_default();
    if messages.is_empty() {
        "Il motore ha rifiutato la richiesta.".into()
    } else {
        messages.join(" ")
    }
}
