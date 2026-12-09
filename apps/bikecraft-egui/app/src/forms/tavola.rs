//! Disegno › Tavola and Viste (U4 P1): paper and scale, title block, multi-project
//! sheets, the four views and the separate window. Sheets come from
//! `bikecraft_presentation::sheet::from_payload`, as Studio's `studio.sheet`
//! (`drawing-sheet.js`).
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Sheets and their views in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
