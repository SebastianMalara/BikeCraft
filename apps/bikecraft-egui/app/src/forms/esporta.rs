//! Disegno › Esporta (U4 P4): SVG, DXF, PNG/JPG, PDF, construction CSV, components
//! only (#175) and BOM, through `bikecraft-sheet-pdf` and `io::export_file`.
//!
//! Package 0 left the table empty: the commands keep their "U4" stub until a row
//! is added here. See `docs/u4-split-plan.md` for the owner and the rules.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

/// Exports in the workspace tree (none yet: `tree.rs` keeps its placeholder rows).
pub fn tree(_app: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
