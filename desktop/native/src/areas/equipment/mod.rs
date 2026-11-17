//! Area "Accessori, masse e libreria": accessories and bosses, cables,
//! cargo and bags, rack, pump, fenders, masses and BOM, component library.
//!
//! Owned files: everything under `src/areas/equipment/`.
//! Status against Studio: `desktop/PARITY.md`.

use crate::area::Area;

mod controls;
mod fenders;
mod mounted;
mod pump;
mod rack;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![Box::new(mounted::Mounted::default())]
}
