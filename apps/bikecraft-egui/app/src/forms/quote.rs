//! Disegno › Quote e note (U4 P2): standard readings on the sheet, added dimensions and
//! notes (`project.annotations`, `annotations.js`), reset layout, visible parts and
//! drawing settings.
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Notes and added dimensions in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
