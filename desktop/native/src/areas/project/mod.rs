//! Area "Progetto, studi e 3D": new project and wizards, import, archive,
//! sharing, templates, preferences and languages, special studies, 3D
//! generation and preview, diagnostics.
//!
//! Owned files: everything under `src/areas/project/`.
//! Status against Studio: `desktop/PARITY.md`.

mod diagnostics;
mod export3d;

use crate::area::Area;

pub fn areas() -> Vec<Box<dyn Area>> {
    vec![Box::new(export3d::Export3d::default()), Box::new(diagnostics::Diagnostics::default())]
}
