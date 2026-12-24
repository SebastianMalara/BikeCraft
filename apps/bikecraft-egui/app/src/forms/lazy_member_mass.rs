//! On-demand canonical eight-member mass report, split out of the WASM startup
//! module into `parts/bikecraft_parts_bg.<hash>.wasm`.
//! Reach it only through [`super::member_mass_door`].
use bikecraft_core::member_mass;
use serde_json::Value;

use crate::app::BikeCraftApp;

#[inline(never)]
pub(super) fn report(app: &BikeCraftApp) -> Result<Value, String> {
    member_mass::report_for_document(&app.doc().document, app.engine.resources()).map_err(|e| e.message)
}
