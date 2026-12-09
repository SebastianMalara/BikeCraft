//! Beam studies using the shared core contract.
use crate::{run, HostError};
use bikecraft_core::Resources;
use serde_json::{json, Value};

/// Capture a portable beam study from a reference assembly and optional fixed rear support.
pub fn create(
    document: &Value,
    rear_support: Option<&Value>,
    resources: &Resources,
) -> Result<Value, HostError> {
    run(
        "beam.document.create",
        json!({"document": document, "rear_support": rear_support}),
        resources,
    )
}

/// Validate and resolve a portable study, returning Studio's `{study, beam}` result.
pub fn load(study: &Value, resources: &Resources) -> Result<Value, HostError> {
    run("beam.document.load", json!({"study": study}), resources)
}

/// Produce a SolidCraft command plan for a validated beam study.
///
/// The metadata identifies the embedded engine. Executable fingerprints
/// and catalog hashes are supplied by hosts that manage those artifacts.
pub fn compile(study: &Value, resources: &Resources) -> Result<Value, HostError> {
    run("beam.compile", json!({"study": study}), resources)
}
