//! BikeCraft host logic with no server, no HTTP and no file-system assumptions
//! (Rust plan, Phase 1). Callers hand in bytes and get bytes and documents back;
//! the egui app uses it on native platforms and in WebAssembly.
//!
//! What is here (the pieces the egui app's U2 phase needs):
//!
//! - [`json`]: project files and revision ids written exactly as the web Studio
//!   and the Online archive write them.
//! - [`project`]: open (size, JSON and object checks, then the core's own
//!   normalisation, as Studio's Open does) and save.
//! - [`history`]: undo and redo over every edit, each step named by its revision.
//! - [`changes`]: the "changed dimensions" summary between two revisions.
//! - [`bcad`]: BikeCAD `.bcad` import (port of `bikecraft.bcad` and
//!   the previous Online Studio).
//! - [`csv_import`]: CSV geometry import with a mapping preset and explicit units
//!   (port of `bikecraft.presets` and the previous Online Studio).
//! - [`bikegeocalc`]: geometry-calculator import (file or share link) around the
//!   core's `import.bikegeocalc`.
//! - [`cad_build`]: the 3D build the app and the CLI share (plan, preview, STEP;
//!   with `step`, build folders written for the CLI tools).
//! - [`cad_jobs`] (with `step`): persistent build jobs run by a detached worker.
//! - [`cad_tasks`] (with `step`): the STEP tasks on cadrum (supplied yoke and
//!   accessory mounts, the catalog reference, tube interior sections).

pub mod archive;
#[cfg(not(target_family = "wasm"))]
pub mod asset_verify;
pub mod bcad;
pub mod bikegeocalc;
#[cfg(not(target_family = "wasm"))]
pub mod cad_build;
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub mod cad_jobs;
pub mod cad_preview;
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub mod cad_tasks;
pub mod changes;
pub mod csv_import;
pub mod history;
pub mod parts;
/// Studio's JSON text and revision ids; shared with the presentation crate so
/// sheets and comparisons print the archive's revision.
pub use bikecraft_presentation::json;
pub mod project;
pub mod share;
pub mod store;
#[cfg(not(target_family = "wasm"))]
pub mod task_archive;
#[cfg(not(target_family = "wasm"))]
pub mod tasks;

use bikecraft_core::{CoreError, Resources};
use serde_json::{json, Value};

/// `YYYY-MM-DD` for a Unix time (UTC), without a date library.
pub fn utc_date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Generate native STEP with the resolved plan's nominal bodies and validation report.
#[cfg(all(feature = "step", not(target_family = "wasm")))]
pub fn export_step(
    document: &Value,
    space: bikecraft_core::cad::Space,
    body_name: Option<&str>,
    resources: &Resources,
) -> Result<bikecraft_core::cad::StepExport, HostError> {
    bikecraft_core::cad::export_step(document, space, body_name, resources).map_err(Into::into)
}

/// A failure the user can act on. `key` names the message in Studio's tables
/// (`project.badJson`, `import.error.xml`, …) when there is one, else the core's
/// error code; `message` is the text Studio's host gives (Italian for the import
/// errors, as in Python and the Online adapter) or the core's message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostError {
    pub key: String,
    pub message: String,
    /// The core's refusal data, for a UI that words it itself.
    pub refusal: Option<Box<bikecraft_core::Refusal>>,
}

impl HostError {
    pub fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            message: message.into(),
            refusal: None,
        }
    }
}

impl From<CoreError> for HostError {
    fn from(e: CoreError) -> Self {
        Self {
            key: e.code,
            message: e.message,
            refusal: e.refusal,
        }
    }
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for HostError {}

/// Run one core operation through the versioned contract, as the Python host's
/// `native_runtime.run` and the Online adapter's `run` do.
pub fn run(operation: &str, payload: Value, resources: &Resources) -> Result<Value, HostError> {
    // The typed call, so a refusal keeps its field and limits for a UI that words them.
    bikecraft_core::execute_typed(
        &json!({"contract_version": 1, "operation": operation, "payload": payload}),
        resources,
    )
    .map_err(HostError::from)
}

/// The core result and its contract, engine and generator metadata.
pub fn run_with_metadata(
    operation: &str,
    payload: Value,
    resources: &Resources,
) -> Result<(Value, Value), HostError> {
    let result = run(operation, payload, resources)?;
    let metadata = bikecraft_core::engine_metadata();
    Ok((result, json!({
        "contract_version": metadata["contract_version"],
        "engine": metadata["engine"],
        "generator_versions": metadata["generator_versions"],
    })))
}
