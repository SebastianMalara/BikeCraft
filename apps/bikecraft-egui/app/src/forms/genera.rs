//! 3D › Genera, Esporta and Aspetto (U4 P6): generate (STEP on native, open in
//! SolidCraft or FreeCAD), STEP, single bodies, preview mesh and reports, colours and
//! decals (`project.appearance`, `frame-appearance.js`). Needs the core packages C1
//! (body plan and mesh) and C2 (STEP) of `docs/u4-split-plan.md`.
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Generated files in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
