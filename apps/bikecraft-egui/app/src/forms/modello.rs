//! 3D › Vista (U4 P5): orbit, section and measure on the preview mesh, and the
//! bodies tree. The generate, export and appearance commands are P6's (`genera.rs`).
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Bodies in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
