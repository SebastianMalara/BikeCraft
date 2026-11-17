//! Area "Progetto, studi e 3D": new project and wizards, import, archive,
//! sharing, templates, preferences and languages, special studies, 3D
//! generation and preview, diagnostics.
//!
//! Owned files: everything under `src/areas/project/`.
//! Status against Studio: `desktop/PARITY.md`.

mod archive;
mod beam;
mod bike_wizard;
mod cad_mesh;
mod cad_preview;
mod cad_raster;
pub mod capabilities;
mod connectivity;
mod diagnostics;
mod export3d;
mod family;
pub(crate) mod files;
#[allow(dead_code)]
pub mod handoff;
mod imports;
mod jobs;
mod longtail;
mod metadata;
mod power;
pub mod preferences;
mod remote;
mod share;
pub mod study_plot;
mod templates;
#[cfg(test)]
pub(crate) mod test_support;
mod text;
mod wizard;

use crate::area::Area;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![
        Box::new(remote::RelayStatus::default()),
        Box::new(metadata::Metadata::default()),
        Box::new(preferences::Preferences::default()),
        Box::new(imports::Imports::default()),
        Box::new(wizard::Wizard::default()),
        Box::new(bike_wizard::BikeWizard::default()),
        Box::new(archive::Archive::default()),
        Box::new(share::Share::default()),
        Box::new(templates::Templates::default()),
        Box::new(export3d::Export3d::default()),
        Box::new(longtail::Longtail::default()),
        Box::new(beam::Beam::default()),
        Box::new(power::Power::default()),
        Box::new(diagnostics::Diagnostics::default()),
    ]
}
