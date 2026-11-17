//! Area "Telaio e costruzione": geometry and control modes, topology and
//! presets, tubes and profiles, rear triangle, joints, miters and CNC,
//! workshop, frame appearance and evidence.
//!
//! Owned files: everything under `src/areas/frame/`.
//! Status against Studio: `desktop/PARITY.md`.

mod construction;
#[cfg(test)]
mod construction_tests;
mod geometry;
mod model;
mod profile;
mod topology;
mod topology_model;
mod tube_picking;
mod tubes;

use crate::area::Area;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(geometry::Geometry::default()),
        Box::new(topology::Topology::default()),
        Box::new(tubes::Tubes::default()),
    ]
}
