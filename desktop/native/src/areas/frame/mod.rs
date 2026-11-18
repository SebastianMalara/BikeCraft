//! Area "Telaio e costruzione": geometry and control modes, topology and
//! presets, tubes and profiles, rear triangle, joints, miters and CNC,
//! workshop, frame appearance and evidence.
//!
//! Owned files: everything under `src/areas/frame/`.
//! Status against Studio: `desktop/PARITY.md`.

mod appearance;
pub(crate) mod assumptions;
mod cnc;
mod construction;
#[cfg(test)]
mod construction_tests;
mod evidence;
mod form;
mod geometry;
mod hand_contact;
mod miter;
mod miter_model;
mod model;
mod profile;
mod rear;
mod rear_model;
mod special_frames;
pub(crate) mod study;
mod topology;
mod topology_model;
mod tube_picking;
mod tubes;
mod workshop;

use crate::area::Area;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(geometry::Geometry::default()),
        Box::new(hand_contact::HandContact::default()),
        Box::new(topology::Topology::default()),
        Box::new(special_frames::SpecialFrames::default()),
        Box::new(tubes::Tubes::default()),
        Box::new(rear::Rear::default()),
        Box::new(miter::Miter::default()),
        Box::new(cnc::Cnc::default()),
        Box::new(workshop::Workshop::default()),
        Box::new(appearance::Appearance::default()),
        Box::new(evidence::Evidence::default()),
        Box::new(assumptions::Assumptions::default()),
    ]
}
