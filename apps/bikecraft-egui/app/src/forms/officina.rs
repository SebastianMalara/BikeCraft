//! Disegno › Officina (U4 P3), plus Progetto's Tubi › Officina › Miters: cut list
//! (`frame.workshop`), miter templates (`frame.miter`), CNC (`frame.miter_cnc`) and the
//! frame-bag template (`project.frame_bag_template`).
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Workshop outputs in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
