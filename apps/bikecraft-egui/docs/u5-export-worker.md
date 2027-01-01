# U5 prototype: the export encoders in a lazy browser worker

The first split of `u5-wasm-split-plan.md` (branch `ghostex/20a5188f`, b04e1a0f),
built and measured. The web build's main module no longer links the PDF, tiled
bag PDF, PNG/JPG/BMP, DXF, zip and GIF encoders, nor the full DejaVu faces. Native
calls the same encoders directly, as before.

## How it works

- `crates/bikecraft-sheet-pdf`: `job::Job` describes one export as data (PDF pages,
  bag template full size or on A4, raster, DXF, zip, GIF) and `Job::run` encodes it.
  The DejaVu faces are embedded only with the new default feature `embedded-fonts`;
  without it `set_fonts` installs them at run time. `raster::render` gives the
  display pixels without a file encoder and `bag_a4_grid` the A4 tile count without
  encoding the PDF.
- `export-wasm/`: a `cdylib` with `set_fonts` and `run(job_json)`, built separately
  by `build-web.sh` into `export/`.
- `web/export-worker.js`: a module worker that loads `export/` and the faces once,
  encodes each `{id, job}` and transfers the bytes back.
- `app/src/export_job.rs`: `Export` (ready bytes or a job) and `save`. Native runs
  the job at once; the web posts it to the worker (started on the first export),
  shows a progress card with Cancel (terminates the worker), downloads the result
  from the page, and reports errors to the panel that asked (or on the card). A
  second click while a job runs is ignored. `fonts_ready` fetches `fonts/` the first
  time Disegno draws the sheet; the worker fetches the same files.
- Unchanged: SVG, CSV and other text exports, the core's miter PDF, 3D exports
  (OBJ, STEP native only), the morph frame generation (main thread, as the plan says).

Shell files touched: `app.rs` (one line: `export_job::show` per frame), `lib.rs`
(module declarations), `sheet.rs` (display through `raster::render`, wait for the
faces), `forms/{esporta,officina,confronta}.rs` (return `Export`, save through
`export_job`), `shell-esporta.json` (five progress strings).

## Measurements (2026-12-10, release-wasm, wasm-opt -Oz, Brotli 11)

| Artifact | Before | After |
| --- | ---: | ---: |
| Main wasm, pristine fedf143d | 4,697,354 | — |
| Main wasm, with the export smoke driver | 4,698,528 | **4,069,950** |
| Main JS glue (+ inline snippet after) | 19,542 | 19,717 + 582 |
| Export wasm (first export only) | — | 1,030,429 |
| Export glue + worker script | — | 2,340 + 618 |
| DejaVu Sans + Mono (first Disegno or export) | in main wasm | 306,594 + 168,550 |

Main wasm: −628,578 bytes Brotli (16,923,730 raw, was 19,254,307), 120,050 under
the U4 budget of 4,190,000.

Headless Chromium on an Apple Silicon Mac, 1650×962, served locally:

| | Before | After |
| --- | ---: | ---: |
| First frame, unthrottled (median of 3) | 253 ms | 247 ms |
| First frame, 20 Mbit/s and 40 ms RTT, Brotli (median of 5) | 2,290 ms | 2,071 ms |
| Sheet PDF, first export (light / dark run) | 16 / 18 ms | 161 / 133 ms |
| Sheet PDF, warm | 7 ms | 14 ms |
| PNG at 150 dpi, A4 sheet | 135 ms | 152–161 ms |
| Morph GIF, 3 frames at 160 px | 36 ms | 35–39 ms |

The first export pays the worker start, the export module's compile and the font
fetch; the local server makes transfer free, so on a 20 Mbit/s link add about
0.4 s for the module (and 0.2 s for the faces if Disegno has not fetched them).
Warm jobs pay the JSON copy and the transfer.

## Proof

- `app/tests/export-web.cjs` with `?export_smoke=1` (`app/src/export_smoke.rs`,
  built with `BIKECRAFT_EXPORT_SMOKE=1 sh build-web.sh`; the release build leaves
  the driver out): 13 downloads per run (PDF cold and warm, multi-page PDF, zip
  of PDFs and of SVGs, PNG, JPG, BMP, DXF, SVG, bag PDF full and A4, GIF), light
  and dark, all byte-identical to the one-module build running the same driver;
  startup without exports requests neither the worker, `export/` nor `fonts/`.
- egui workspace tests (262 passed), the encoder crate's tests (including a job
  JSON round trip), clippy native and wasm with `-D warnings`, rustfmt.

## Open points

- Staging: `deploy/stage-preview.sh` puts the glue, main module, snippets, export
  worker and module and the faces in a fingerprinted folder `a/<hash>/` (cached for
  a year) and keeps the last three, so a tab on an older shell still finds its own
  worker and module. The snippet resolves the worker and the faces from the glue's
  folder. Language files stay next to the page. The Self-hosted package does not
  ship the egui web build yet (it serves Studio); when it does, it should serve the
  same staged folder.
- Results of a job still download when the user edited the project meanwhile (the
  file is the state at the click).
- Disegno shows "Loading the sheet fonts…" on the page until the faces arrive on
  first use.
- The officina tile count now comes from the layout alone; an encoding error (a
  missing glyph) shows at export time instead of in the tile line.
