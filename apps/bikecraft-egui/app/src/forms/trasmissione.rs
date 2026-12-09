//! Trasmissione tab: U3 package P3 fills this module (see `docs/u3-split-plan.md`).
//! Add each command's [`Panel`] to `PANELS` and its tree rows to `tree`; the
//! command's phase stub disappears by itself.

use super::{Panel, TreeGroup};
use crate::app::BikeCraftApp;

pub const PANELS: &[Panel] = &[];

pub fn tree(_: &BikeCraftApp) -> Vec<TreeGroup> {
    Vec::new()
}
