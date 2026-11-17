//! Area "Accessori, masse e libreria": accessories and bosses, cables,
//! cargo and bags, rack, pump, fenders, masses and BOM, component library.
//!
//! Owned files: everything under `src/areas/equipment/`.
//! Status against Studio: `desktop/PARITY.md`.

use crate::area::Area;

mod accessories;
mod boss_access;
mod controls;
mod fenders;
mod mounted;
mod picking;
mod pump;
mod rack;

/// Studio disables every ordinary equipment tool on applied tandem/long-john
/// projects. Material longtails have no `special_frame` and keep these tools.
/// Future equipment panels must use this same gate for UI and Open requests.
pub(super) fn available(document: &serde_json::Value) -> bool {
    document.get("special_frame").is_none_or(serde_json::Value::is_null)
}

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![Box::new(mounted::Mounted::default())]
}
