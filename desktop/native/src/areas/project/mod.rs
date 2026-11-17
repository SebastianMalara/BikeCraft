//! Area "Progetto, studi e 3D": new project and wizards, import, archive,
//! sharing, templates, preferences and languages, special studies, 3D
//! generation and preview, diagnostics.
//!
//! Owned files: everything under `src/areas/project/`.
//! Status against Studio: `desktop/PARITY.md`.

mod archive;
mod bike_wizard;
pub mod capabilities;
mod diagnostics;
mod export3d;
mod family;
mod files;
#[allow(dead_code)]
pub mod handoff;
mod imports;
mod jobs;
mod metadata;
pub mod preferences;
#[cfg(test)]
mod test_support;
mod text;
mod wizard;

use crate::area::Area;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(metadata::Metadata::default()),
        Box::new(preferences::Preferences::default()),
        Box::new(imports::Imports::default()),
        Box::new(wizard::Wizard::default()),
        Box::new(bike_wizard::BikeWizard::default()),
        Box::new(archive::Archive::default()),
        Box::new(export3d::Export3d::default()),
        Box::new(diagnostics::Diagnostics::default()),
    ]
}
