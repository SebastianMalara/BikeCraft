//! CAD preview job state shared between native Studio and the browser.

use std::sync::Arc;

use bikecraft_core::cad::PreviewMesh;
use serde_json::Value;

/// The stage a running CAD build reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Plan,
    Mesh,
    Step,
    Bodies,
}

/// What a finished [build] produced.
#[derive(Debug)]
pub struct Build {
    /// The plan's body names, in plan order.
    pub bodies: Vec<String>,
    pub mesh: Arc<PreviewMesh>,
    /// `project.cad_step`'s text and validation report (with STEP).
    pub step: Option<String>,
    pub report: Option<Value>,
    /// One STEP per body, in plan order (with STEP).
    pub body_steps: Vec<(String, String)>,
    /// The core's engine metadata of the build.
    pub metadata: Value,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    Failed(String),
    /// `project.cad_step` refused the geometry.
    Step(String),
}

/// Whether this build writes STEP (cadrum and OCCT are linked).
pub const STEP: bool = cfg!(all(feature = "step", not(target_family = "wasm")));
