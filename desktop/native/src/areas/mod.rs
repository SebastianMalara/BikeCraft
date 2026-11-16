//! Feature areas. Each folder belongs to one work area (see `desktop/PARITY.md`)
//! and registers its modules in its own `mod.rs`, so parallel work does not
//! touch this file.

pub mod components;
pub mod documents;
pub mod equipment;
pub mod frame;
pub mod project;

use crate::area::Area;

/// Every area except the drawing canvas, in the order their controls appear.
pub fn all() -> Vec<Box<dyn Area>> {
    let mut areas = frame::areas();
    areas.extend(components::areas());
    areas.extend(equipment::areas());
    areas.extend(project::areas());
    areas
}
