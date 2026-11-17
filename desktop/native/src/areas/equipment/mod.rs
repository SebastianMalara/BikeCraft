//! Area "Accessori, masse e libreria": accessories and bosses, cables,
//! cargo and bags, rack, pump, fenders, masses and BOM, component library.
//!
//! Owned files: everything under `src/areas/equipment/`.
//! Status against Studio: `desktop/PARITY.md`.

use crate::area::Area;

mod accessories;
mod boss_access;
mod cable_steering;
mod cables;
mod cargo;
mod collation;
mod controls;
mod fenders;
mod library;
mod library_model;
mod library_text;
mod mass_record;
mod masses;
mod mounted;
mod picking;
mod pump;
mod rack;
mod vendor;

#[cfg(test)]
mod parity_tests;

/// Studio disables every ordinary equipment tool on applied tandem/long-john
/// projects. Material longtails have no `special_frame` and keep these tools.
/// Future equipment panels must use this same gate for UI and Open requests.
pub(super) fn available(document: &serde_json::Value) -> bool {
    document.get("special_frame").is_none_or(serde_json::Value::is_null)
}

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(mounted::Mounted::default()),
        Box::new(cables::Cables::default()),
        Box::new(cargo::Cargo::default()),
        Box::new(masses::Masses::default()),
        Box::new(library::Library::default()),
    ]
}
