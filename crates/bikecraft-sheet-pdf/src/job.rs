//! One export as plain data: what the app hands to the encoders, on the same
//! thread (native) or in the browser's export worker (a separate wasm module that
//! receives the job as JSON). [`Job::run`] gives the file's bytes.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{animation, batch, dxf, raster, table, Sheet};

/// Bumped when the JSON shape of [`Job`] changes, so an old worker never decodes
/// a new job.
pub const VERSION: u32 = 9;

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Job {
    /// One page per sheet ([`crate::encode`]).
    Pdf { sheets: Vec<Sheet> },
    /// A text table with notes on A4 pages ([`table::pages`]).
    Table { table: table::Table },
    /// The frame-bag template at full size ([`crate::encode_bag_template`]).
    BagTemplate { sheet: Sheet },
    /// The frame-bag template tiled on A4 pages ([`crate::encode_bag_a4`]).
    BagA4 { sheet: Sheet },
    /// PNG, JPG or BMP ([`raster::encode`]).
    Raster {
        svg: String,
        format: raster::Format,
        size: raster::Size,
        #[serde(default)]
        background: Option<[u8; 4]>,
    },
    /// Editable linework ([`dxf::encode`]).
    Dxf {
        svg: String,
        view: String,
        revision: String,
    },
    /// Several sheets as SVG or PDF files in a zip ([`batch::encode`]).
    Archive {
        entries: Vec<batch::Entry>,
        format: batch::Format,
    },
    /// The morph animation ([`animation::encode`]); `options` as `animation::Options`.
    Gif {
        frames: Vec<String>,
        options: Value,
        #[serde(default)]
        background: Option<[u8; 4]>,
    },
    /// #240: the cutting stock plan of the app's request ([`bikecraft_stock::run`]):
    /// JSON bytes the app shows, not a file.
    StockPlan { request: Value },
    /// Size previews and atomic apply run in the same on-demand worker.
    SizeRun { request: Value },
    /// Recovery ZIP for a family over the project size limit.
    FamilyRecovery { document: Value, limit: usize },
    /// Workshop exports for the selected sizes.
    FamilyArchive {
        package: Box<crate::family::Package>,
    },
    /// #240: the plan's table on A4 pages ([`crate::workshop::cut_plan_sheets`]).
    CutPlan {
        title: String,
        kerf: String,
        header: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// Workshop drawings, with an SVG for the selected member or a PDF of all tubes.
    ShopSheets {
        date: String,
        document: Value,
        catalog: Value,
        language: String,
        preview: Option<String>,
    },
    /// #241: tube-end labels on a label sheet ([`crate::workshop::label_sheets`]).
    Labels {
        paper: String,
        seam: String,
        labels: Vec<[String; 4]>,
    },
    /// #294: every miter template in one PDF ([`crate::miter_pack`]), laid out and
    /// drawn in the worker so the startup module keeps no page code.
    MiterPack { data: Value },
    /// A single developed wrap, with the PDF or DXF settings chosen in Studio.
    MiterTemplate { data: Value },
    /// The same drilled mesh for the 3D canvas and OBJ downloads.
    CadMesh {
        document: Value,
        catalog: Value,
        cope: bool,
    },
    /// A joint menu, a single preview or one development for a template pack.
    MiterStudy { request: Value, catalog: Value },
}

/// The envelope the worker receives: `{"version": VERSION, "job": {...}}`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    job: Job,
}

#[derive(Serialize)]
struct EnvelopeRef<'a> {
    version: u32,
    job: &'a Job,
}

/// Reason codes of the refusals a person can act on. The app words them; every
/// other failure of an encoder stays its own text.
pub const GIF_TOO_LARGE: &str = "gif_too_large";
pub const IMAGE_TOO_LARGE: &str = "image_too_large";

fn reason(error: String) -> String {
    match error.as_str() {
        animation::SOURCE_LIMIT | animation::SIZE_LIMIT => GIF_TOO_LARGE.into(),
        raster::PIXEL_LIMIT => IMAGE_TOO_LARGE.into(),
        // A frame too tall for the rasteriser, under the frame's own number.
        _ if error.ends_with(raster::PIXEL_LIMIT) => GIF_TOO_LARGE.into(),
        _ => error,
    }
}

/// For Studio's size window: on each size that failed because a number is outside a range,
/// `refused` = [rule, field, min, max, unit]. The other reasons name no box of that window.
fn ranges(result: &mut serde_json::Value, refused: &[(i32, Box<bikecraft_core::Refusal>)]) {
    for row in result["rows"].as_array_mut().into_iter().flatten() {
        let Some((_, why)) = refused.iter().find(|(id, _)| row["id"] == *id) else { continue };
        let [Some(min), Some(max)] = why.nums else { continue };
        if !matches!(why.rule, "open" | "closed") || !why.names[1].is_empty() {
            continue;
        }
        let field = why.words.as_ref().map_or(why.names[0], |words| words[0].as_str());
        row["refused"] = serde_json::json!([why.rule, field, min, max, why.unit]);
    }
}

static RESOURCES: std::sync::LazyLock<bikecraft_core::Resources> = std::sync::LazyLock::new(|| {
    let catalog =
        serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
    bikecraft_core::Resources::from_catalog(&catalog).unwrap()
});

impl Job {
    /// Encode the file.
    pub fn run(self) -> Result<Vec<u8>, String> {
        match self {
            Self::Pdf { sheets } => crate::encode(&sheets),
            Self::Table { table } => crate::encode(&table::pages(&table)?),
            Self::BagTemplate { sheet } => crate::encode_bag_template(sheet),
            Self::BagA4 { sheet } => crate::encode_bag_a4(&sheet).map(|(bytes, _)| bytes),
            Self::Raster {
                svg,
                format,
                size,
                background,
            } => raster::encode_with_background(&svg, format, size, background)
                .map(|image| image.bytes)
                // A side that rounds to no pixel is refused too, and is not "too large".
                .map_err(|error| if raster::no_pixels(&svg, size) { error } else { reason(error) }),
            Self::Dxf {
                svg,
                view,
                revision,
            } => dxf::encode(&svg, &view, &revision).map(String::into_bytes),
            Self::Archive { entries, format } => {
                batch::encode(entries, format).map(|archive| archive.bytes)
            }
            Self::Gif {
                frames,
                options,
                background,
            } => {
                let options = serde_json::from_value(options)
                    .map_err(|_| "Opzioni GIF non valide.".to_string())?;
                animation::encode_with_background(&frames, options, background).map(|gif| gif.bytes).map_err(reason)
            }
            Self::FamilyRecovery { document, limit } => crate::family::recovery(document, limit),
            Self::FamilyArchive { package } => {
                crate::family::encode(*package, &RESOURCES).map(|a| a.bytes)
            }
            Self::SizeRun { request } => {
                let mut refused = Vec::new();
                let result = match bikecraft_core::size_run::run_explained(&request, &RESOURCES, &mut refused) {
                    Ok(mut result) => {
                        ranges(&mut result, &refused);
                        result
                    }
                    Err(e)
                        if e.path.starts_with("/payload/rules/rows/")
                            && e.path.ends_with("/label") =>
                    {
                        serde_json::json!({"invalid_label": true})
                    }
                    Err(e) => return Err(e.to_string()),
                };
                serde_json::to_vec(&result).map_err(|e| e.to_string())
            }
            Self::StockPlan { request } => bikecraft_stock::run(&request),
            Self::CutPlan {
                title,
                kerf,
                header,
                rows,
            } => crate::encode(&crate::workshop::cut_plan_sheets(
                &title, &kerf, &header, &rows,
            )),
            #[cfg(feature = "shop-sheets")]
            Self::ShopSheets {
                date,
                document,
                catalog,
                language,
                preview,
            } => {
                let resources = bikecraft_core::Resources::from_catalog(&catalog)
                    .map_err(|error| error.message)?;
                let sheets = crate::shop::sheets(
                    &document,
                    &resources,
                    &language,
                    [297., 210.],
                    preview.as_deref(),
                    &date,
                )?;
                if sheets.is_empty() {
                    return Err(crate::shop::unavailable(&language).into());
                }
                if preview.is_some() {
                    Ok(sheets.into_iter().next().unwrap().svg.into_bytes())
                } else {
                    // Up to 32 fitted auxiliary tubes plus the standard frame members.
                    crate::encode_pages(&sheets, 42)
                }
            }
            #[cfg(not(feature = "shop-sheets"))]
            Self::ShopSheets { .. } => Err("Tube shop sheets require the export worker.".into()),
            #[cfg(feature = "shop-sheets")]
            Self::MiterTemplate { data } => bikecraft_core::encode_template_file(&data),
            #[cfg(not(feature = "shop-sheets"))]
            Self::MiterTemplate { .. } => Err("Template files require the export worker.".into()),
            Self::Labels {
                paper,
                seam,
                labels,
            } => crate::encode(&crate::workshop::label_sheets(&paper, &seam, &labels)),
            #[cfg(feature = "shop-sheets")]
            Self::CadMesh {
                document,
                catalog,
                cope,
            } => {
                let resources =
                    bikecraft_core::Resources::from_catalog(&catalog).map_err(|e| e.message)?;
                let mesh = bikecraft_core::cad::preview_mesh_with(
                    &document,
                    bikecraft_core::cad::Space::Ground,
                    cope,
                    &resources,
                )
                .map_err(|e| e.message)?;
                serde_json::to_vec(&mesh).map_err(|e| e.to_string())
            }
            #[cfg(not(feature = "shop-sheets"))]
            Self::CadMesh { .. } => Err("CAD previews require the export worker.".into()),
            #[cfg(feature = "shop-sheets")]
            Self::MiterStudy { request, catalog } => {
                let resources =
                    bikecraft_core::Resources::from_catalog(&catalog).map_err(|e| e.message)?;
                let mut result = bikecraft_core::template_request(&request, &resources)
                    .map_err(|e| e.message)?;
                if let Some(object) = result.as_object_mut() {
                    object.remove("samples");
                }
                serde_json::to_vec(&result).map_err(|e| e.to_string())
            }
            #[cfg(not(feature = "shop-sheets"))]
            Self::MiterStudy { .. } => Err("Wrap templates require the export worker.".into()),
            #[cfg(any(not(target_family = "wasm"), feature = "shop-sheets"))]
            Self::MiterPack { data } => crate::miter_pack::encode(data),
            #[cfg(all(target_family = "wasm", not(feature = "shop-sheets")))]
            Self::MiterPack { .. } => Err("Template packs require the export worker.".into()),
        }
    }

    /// The JSON the export worker reads.
    pub fn to_json(&self) -> String {
        serde_json::to_string(&EnvelopeRef {
            version: VERSION,
            job: self,
        })
        .expect("serializable job")
    }

    /// Decode and run a job sent as JSON (the export worker's entry point).
    pub fn run_json(json: &str) -> Result<Vec<u8>, String> {
        let envelope: Envelope =
            serde_json::from_str(json).map_err(|error| format!("Invalid export job: {error}"))?;
        if envelope.version != VERSION {
            return Err(format!(
                "Export job version {} is not {VERSION}; reload the page.",
                envelope.version
            ));
        }
        envelope.job.run()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "shop-sheets")]
    #[test]
    fn cad_worker_returns_the_native_drilled_mesh() {
        use bikecraft_core::cad::{preview_mesh_with, PreviewMesh, Space};
        let document = serde_json::from_str(include_str!(
            "../../../tests/fixtures/cad_features/feature-frame.json"
        ))
        .unwrap();
        let catalog: Value =
            serde_json::from_str(include_str!("../../../src/bikecraft/data/catalog.json")).unwrap();
        let resources = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
        for cope in [false, true] {
            let native = preview_mesh_with(&document, Space::Ground, cope, &resources).unwrap();
            let job = Job::CadMesh {
                document: document.clone(),
                cope,
                catalog: serde_json::json!({"tubes": resources.tubes}),
            };
            let bytes = Job::run_json(&job.to_json()).unwrap();
            let online: PreviewMesh = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(native.bodies.len(), online.bodies.len());
            for (a, b) in native.bodies.iter().zip(&online.bodies) {
                assert_eq!(a.id, b.id);
                assert_eq!(a.indices, b.indices);
                assert_eq!(a.vertices, b.vertices);
            }
            assert_eq!(native.markers, online.markers);
        }
    }

    #[test]
    fn a_job_through_json_gives_the_same_bytes() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="210mm" height="297mm" viewBox="0 0 210 297"><text x="20" y="40" font-size="8">Tavola 1:1 · Ø 31,8</text><path d="M 10 10 h 100" stroke="black"/></svg>"#;
        let sheet = || Sheet {
            svg: svg.into(),
            page_mm: [210., 297.],
        };
        let jobs = [
            Job::Pdf {
                sheets: vec![sheet()],
            },
            Job::BagTemplate { sheet: sheet() },
            Job::Raster {
                svg: svg.into(),
                format: raster::Format::Png,
                background: None,
                size: raster::Size::Paper {
                    dpi: 72,
                    page_mm: [210., 297.],
                },
            },
            Job::Raster {
                svg: svg.into(),
                format: raster::Format::Bmp,
                background: None,
                size: raster::Size::Width { width_px: 300 },
            },
        ];
        for job in jobs {
            let json = job.to_json();
            assert_eq!(Job::run_json(&json).unwrap(), job.run().unwrap());
        }
        assert!(
            Job::run_json(r#"{"version":0,"job":{"kind":"pdf","sheets":[]}}"#)
                .unwrap_err()
                .contains("version")
        );
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    fn svg(w: u32, h: u32) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\"/>")
    }

    #[test]
    fn a_limit_code_is_given_only_where_its_sentence_is_true() {
        let gif = |h: u32| {
            let frames = vec![svg(10, h); 2];
            let options = serde_json::json!({"width_px":160,"delay_ms":120,"repeat":true,"boomerang":false});
            Job::Gif { frames, options, background: None }.run().unwrap_err()
        };
        // Frame height over the animation's limit, and over the raster's.
        for h in [100, 1000] {
            assert_eq!(gif(h), GIF_TOO_LARGE, "{h}");
        }
        let image = |svg: String, size| Job::Raster { svg, format: raster::Format::Png, size, background: None }.run().unwrap_err();
        assert_eq!(image(svg(10, 10), raster::Size::Width { width_px: 6001 }), IMAGE_TOO_LARGE);
        // A side that rounds to no pixel is not too large.
        for size in [raster::Size::Viewport { width_px: 1, height_px: 0 }, raster::Size::Width { width_px: 1 }] {
            assert_ne!(image(svg(100, 10), size), IMAGE_TOO_LARGE);
        }
    }
}
