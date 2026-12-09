//! Disegno › Confronta (U4 P2): against a revision of the history, against a photo
//! (`comparison::calibration`), deltas (`bikecraft_presentation::comparison`, as
//! Studio's `studio.compare` in `drawing-comparison.js`).
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Comparisons in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
