//! The export module of BikeCraft Online (U5). `web/export-worker.js` loads it in a
//! browser worker on the first export, passes the DejaVu faces with [`set_fonts`]
//! and calls [`run`] with one [`Job`] as JSON per export. The app's main module
//! no longer links the PDF, raster, DXF, zip and GIF encoders; native builds call
//! the same `Job::run` directly.
use bikecraft_sheet_pdf::job::Job;
use wasm_bindgen::prelude::*;

/// Install the sans and mono faces (the worker fetches `fonts/DejaVuSans*.ttf`).
#[wasm_bindgen]
pub fn set_fonts(sans: Vec<u8>, mono: Vec<u8>) {
    bikecraft_sheet_pdf::set_fonts(sans, mono);
}

/// Encode one export job (`{"version", "job"}` JSON) into the file's bytes.
#[wasm_bindgen]
pub fn run(job: &str) -> Result<Vec<u8>, JsError> {
    Job::run_json(job).map_err(|error| JsError::new(&error))
}

/// The job format this module reads (`bikecraft_sheet_pdf::job::VERSION`).
#[wasm_bindgen]
pub fn job_version() -> u32 {
    bikecraft_sheet_pdf::job::VERSION
}
