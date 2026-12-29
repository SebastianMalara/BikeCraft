# U4 split plan: Disegno and 3D, in parallel

U4 in `docs/planning/ui-solidcraft-style.md` (§3.2, §3.3, §5): the Disegno and 3D
workspaces reach Studio parity for output. That means the sheet editor (paper,
scale, title block, multi-project sheets), the four views and the separate
window; standard readings, added dimensions and notes, visible parts and drawing
settings; compare (revision, photo, deltas); the workshop (cut list, miter
templates, CNC, frame bag); every export (SVG, DXF, PNG/JPG, PDF, construction CSV,
components only #175, BOM); the 3D workspace with the preview mesh, section and
measure, and Progetto's 2D/3D switch (Q92); STEP on native; colours and decals.
The U4 gate is §3.7 with the sheet and the 3D view.

The work is split into package 0 (shared, done on this branch), six UI packages
P1 to P6, and four core packages C1 to C4 for what the Rust crates lack. Each
package owns its own files, so they can be built at the same time on top of
branch `ghostex/u2-progetto-core-egui` with package 0 merged.

## What already exists (inventory, 2026-12-09)

Studio (JS) is the behaviour reference. It reaches Rust through
`core-worker.js` (`studio.*` requests mapped to `bikecraft-wasm`'s `Engine`) and
the `bikecraft_sheet_pdf` wasm. The egui app calls the same Rust functions
directly.

| Feature | Studio | Rust today | Gap |
| --- | --- | --- | --- |
| Sheet: paper A4/A3/Letter, orientation, units, font, scale 1–200, title, subtitle | `drawing-sheet.js` (`studio.sheet`) | `bikecraft_presentation::sheet::from_payload` | none |
| Multi-project sheets (≤ 20 pages) | `drawing-sheet.js: importFiles` | `sheet::from_payload` per file, `bikecraft_sheet_pdf::encode`, `batch::encode` | none (the loop is the host's) |
| Views: side, chainstay plane, seatstay plane, cockpit | view ids `side`, `top`, `seat_plan`, `cockpit` | `preview_switchable`, `preview_in_language`, `stay_plane.rs` | none |
| Separate window | `detached-drawing.js` (popup) | — | UI only: an egui viewport |
| Added dimensions (aligned, angle, inclination) and notes | `annotations.js` (`project.annotations`) | core `annotations::apply`, `presentation/src/annotations.rs` | none |
| Standard readings on the sheet and in exports, reset layout | `standard-dimensions.js` (`drawStandards`, `withStandardAnnotations`) | the app's `dims.rs` places them on the canvas only | **C4** |
| Visible parts, centerlines, tube shades, export clean-up | `drawing-parts.js`, `drawingExportVariant`, `applyTubeShades` | — | **C4** |
| Compare against a revision, deltas, CSV, morph, GIF | `drawing-comparison.js` (`studio.compare`, `studio.morph`, `studio.gif`) | `comparison::from_payload` (`svg`, `deltas`, `csv`, `evidence_changes`), `morph::from_payload`, `sheet_pdf::animation::encode` | none; revisions come from the tab's history |
| Compare against a photo | `openPhoto`, `studio.calibrate_photo` | `comparison::calibration` | UI only: image decoding and the underlay |
| Cut list and fixture | `workshop.js` (`frame.workshop`) | core `workshop::analyze` (`cutlist_csv`, `fixture_csv`) | none |
| Miter templates (PDF tiled, DXF) | miter dialog in `studio.js` (`frame.miter`) | core `miters::study`, `miter_exports.rs` | none |
| CNC (G-code, drill, simulation) | `miter-cnc.js` (`frame.miter_cnc`) | core `miter_cnc`, `cnc_drill.rs` | none |
| Frame-bag template | `bindCargo.exportBag` (`project.frame_bag_template`, `studio.frame_bag_pdf`) | core `cargo::frame_bag_template`, `sheet_pdf::encode_bag_template`, `encode_bag_a4` | none |
| DXF, PNG/JPG/BMP, PDF | `studio.dxf`, `studio.raster`, `studio.pdf` | `presentation::dxf_source` + `sheet_pdf::dxf::encode`, `sheet_pdf::raster::encode`, `sheet_pdf::encode` | none |
| Construction CSV | `construction-export.js` | `construction::catalog`, `construction::from_payload` | none |
| Components only (#175) | `component-export.js` | `component_export::filter_svg`, `filter_inventory` | none |
| BOM CSV | `studio.js: massCsv` over `assembly.mass_properties` | the report is Rust, the CSV writer JS | app-side port in P4 (a CSV writer, not engine logic) |
| Generate 3D, preview mesh (OBJ), STEP, single bodies, reports | `studio.js: startBuild`, `cad-preview.js` (`/api/build/*`, `/api/step-build`) | **none**: Python `freecad_plan.py`, `step_ocp.py`, `build_jobs.py`, `solidcraft-cli`; Online answers 501 | **C1, C2, C3** |
| 3D viewer: section, measure | `cad-preview.js` (own WebGL), `cad-section.js` | — | UI only: P5 |
| Colours and decals | `frame-appearance.js` (`project.appearance`) | core `appearance::read/apply`, `presentation/src/appearance.rs` (2D) | 3D colours: **C1** |

`bikecraft-sheet-pdf`'s API: `encode(&[Sheet{svg, page_mm}])` (PDF, krilla),
`encode_bag_template`, `encode_bag_a4`, `raster::encode(svg, Format, Size)`,
`dxf::encode(svg, view, revision)`, `batch::encode(entries, Format)` (zip),
`animation::encode(frames, Options)` (GIF).

## Package 0: shared pieces (done, commit "egui app U4 package 0")

Package 0 is implemented and committed on this branch. Users see no change: the
Disegno and 3D canvases and trees look exactly as in U3.

- **Output registry.** `forms/mod.rs` gets a second table, `OUTPUT`, next to
  Progetto's `REGISTRY`, with one module per U4 package:
  `tavola.rs` (P1), `quote.rs` and `confronta.rs` (P2), `officina.rs` (P3),
  `esporta.rs` (P4), `modello.rs` (P5) and `genera.rs` (P6). Each exports an empty
  `PANELS` and a `tree(app)` hook, as the U3 modules do. `panel()`,
  `commands()` and `has_form()` read both tables, so a row added to a U4 table
  makes its command live (no "U4" badge) and puts it under the existing panel
  tests (`every_panel_builds_on_every_openable_example`, `every_panel_draws`,
  `every_form_panel_keeps_the_rules`). A panel may serve a command of another
  workspace: P3 registers Tubi › Officina › `miters` in `officina.rs`.
- **Workspace trees.** `forms::output_tree_groups(app, env)` collects the
  Disegno modules' groups (sheets and their content) or the 3D modules' groups
  (bodies). `tree.rs` draws them with the same rows as Progetto's module groups
  (`module_groups`, shared); while a workspace has none, its U3 placeholder rows
  stay.
- **Canvas hosts.** The Disegno canvas moved from `workspace.rs` to `sheet.rs`
  (P1's), the 3D canvas to `model3d.rs` (P5's), unchanged. `workspace.rs` only
  dispatches: `("progetto", true) | ("3d", _)` to `model3d::show`, Disegno to
  `sheet::show`. `navigate`, `paint_gradient`, `paint_raster` and `placeholder`
  are `pub(crate)` for them. Progetto's drawing, its view bar and its drags are
  untouched.
- **Per-tab state.** `Doc::sheet: sheet::State` and `Doc::model: model3d::State`,
  empty `Default` structs in the packages' own files. P1 and P5 add fields
  without editing `app.rs`. What must be saved goes in the document through
  the core, as in Studio; these structs hold view state and caches only.
- **wgpu for the 3D view.** `BikeCraftApp::wgpu` holds eframe's
  `egui_wgpu::RenderState` (`None` in tests), so P5 can render with wgpu
  without touching `lib.rs`.
- **Engine.** `Engine::query(op, payload)` returns a core operation's whole
  `result` (reports, templates, exports), where `Engine::operation` returns
  only the settled document. U3 packages each called `bikecraft_core::execute`
  themselves; U4 packages use `query`. Presentation functions
  (`sheet::from_payload`, `comparison::*`, `construction::*`,
  `component_export::*`, `preview_switchable`, `dxf_source`) are pure; packages
  call them directly from their own files with `app.engine.resources()`.
- **Dependency.** The app depends on `bikecraft-sheet-pdf` (PDF, raster, DXF,
  zip, GIF), re-exported as `crate::sheet_pdf`. It shares usvg/resvg 0.47 with the app; krilla is new. P4 measures
  the wasm size once the encoders are used.
- **Translations.** `shell-tavola.json`, `shell-quote.json` (P2, Confronta keys
  too), `shell-officina.json`, `shell-esporta.json`, `shell-modello.json` and
  `shell-genera.json`, empty, listed in `i18n::SHELL_FILES`. The font-subset test
  now reads every file in that list, so a new file needs no test edit.
- **Command table.** The Disegno and 3D commands were already in `commands.rs`
  with their "U4" phase; package 0 only moved the misplaced `// 3D (§3.3)`
  comment below `export_bom`. No package edits `commands.rs` except P4's icon
  column.

### Step 0.2: shared follow-ups (done, commit "egui app: U4 step 0.2")

Done by the P0 owner after package 0; how to use each piece:

- `Kind::Svg { svg, height }`: push it like any read-only field; `preview.rs`
  renders it on white paper and caches the texture per text and size.
- `rib!(…, "U4", Native)` marks a command native-only (`When::Native`).
- `preview::decode_image(bytes)` returns a `ColorImage` from PNG or JPEG.
- `app.request_pick(KEY)` / `app.take_pick()` in a panel action, as with
  `pick_panel_file`; the answer is `Pick::Point([x, y])` in drawing units or
  `Pick::Datum(node id)`. Esc cancels the pick and keeps the panel.

The plan as written before:

1. **`Kind::Svg { svg, height }`** in `forms/mod.rs` and `form_ui.rs`: a
   read-only SVG preview in a panel or window (resvg into a texture cached by
   content hash; light paper in both themes, as exports). P2 (comparison),
   P3 (templates, frame bag) and P4 (export preview) need it. Add `resvg`
   (workspace version) to the app.
2. **`When::Native`** in `commands.rs`: commands that need the file system or a
   local program (STEP, Open in SolidCraft, Open in FreeCAD, Separate window) show
   disabled on the web, with a "native app only" tooltip.
3. **Image decoding** for the photo comparison: PNG through tiny-skia, JPEG
   through a small pure-Rust decoder (`zune-jpeg`), checked on wasm.
4. **Point pick on the sheet**: `app.request_pick(key)` and `take_pick()`, the
   same pattern as `pick_panel_file`; P1's canvas answers with a point in
   drawing millimetres or the nearest datum (Studio's `annotations.js`
   `pickView`). Until then P2 offers datums and typed points, as Studio's
   fields do.

## Sharing the registry with K1 (suspension kinematics)

K1 (`docs/planning/full-suspension-kinematics.md`) adds a Kinematics tab in
Progetto, under Studies, with its own view mode on the side drawing, a travel
slider and synchronized curves. It is built in parallel. U4 and K1 meet only in
the shared tables; the rule is "Progetto lines are K1's, output lines are U4's":

| Shared place | K1 adds | U4 adds | Why they do not collide |
| --- | --- | --- | --- |
| `commands.rs`, `COMMANDS` | its rows after `beam`, in the Progetto block | nothing (P4: icon column of Disegno/3D rows only) | different hunks, separated by the unchanged `// Disegno (§3.2).` line |
| `forms/mod.rs`, modules | `pub mod cinematica;` in the Progetto block | the U4 block below it (done) | separate blocks |
| `forms/mod.rs`, panels | `cinematica::PANELS` in `REGISTRY` | `OUTPUT` (done) | separate constants; `panel()` reads both |
| `forms/mod.rs`, trees | `cinematica::tree` in `tree_groups` | `output_tree_groups` (done) | separate functions |
| `i18n.rs`, `SHELL_FILES` | `"shell-cinematica.json",` after `shell-studi.json` | its block after `shell-vista.json` (done) | separated by the unchanged `shell-vista.json` line |
| `workspace.rs`, view dispatch | its mode inside Progetto's `drawing_view`, or an arm before `("progetto", false)` | nothing more (the two U4 arms are done) | U4 never edits `drawing_view`, the view bar or the drag code |
| `app.rs`, `Doc` | its state, if any, as one field before `sheet` | nothing more (`sheet`, `model` done) | one-line hunks |

U4 packages never edit Progetto's side drawing, its view bar, `dims.rs` or the
Progetto modules. If K1 needs a canvas hook that U4 also needs (an overlay on
the drawing, a point pick), the P0 owner adds it once for both.

## Rules for every package

As in U3 (`docs/u3-split-plan.md`), with these changes:

- **Branching.** Branch from this branch after package 0. Own worktree, own
  `CARGO_TARGET_DIR` (deleted afterwards), builds through
  `nice -n 10 flock /Volumes/Workspace/.locks/egui-swarm-build.lock cargo …`
  with `CARGO_BUILD_JOBS=3`. Browser checks with a headless Playwright script
  from the shell.
- **Frozen files** (only the P0 owner edits them): `app.rs`, `engine.rs`,
  `forms/mod.rs`, `settings.rs`, `i18n.rs`, `commands.rs` (except P4's icon
  column), `tree.rs`, `form_ui.rs`, `workspace.rs`, `bottom.rs`, `dims.rs`,
  `lib.rs`, `Cargo.toml` files, `assets/i18n/shell.json`, `README.md`, every U3
  module in `forms/`, and the crates outside `apps/bikecraft-egui/` (core
  packages excepted). A package that needs one of them says so in its report.
- **No Studio changes.** Do not touch the JS Studio, the original Online adapter, the Online
  and Self-hosted editions, `examples/` or the Python package. UI packages do not
  touch the crates either; a gap goes in the report, or to its C package.
- **Same calls as Studio.** Use the operation or presentation function and the
  payload keys Studio's module sends, and cite the Studio function in a comment.
  Document edits (annotations, appearance, sheet settings stored in the
  document) are one undo step each. Exports and views never change the document
  or add a step.
- **Output files.** Every file goes through `io::export_file(name, bytes)`
  (native dialog, browser download) with Studio's file names
  (`bikecraft-distinta.csv`, …). Files are byte-identical to Studio's for the
  same document and options where the encoder is the same Rust code; tests
  compare them.
- **Labels, panel size, tests:** as in U3. Studio's keys first; new keys in
  the package's `shell-<group>.json`, six languages; §3.7 sizes; long results in
  a `Kind::Table` or a window; tests in `app/tests/<group>.rs`, screenshots
  only with `BIKECRAFT_SHOTS`.

### Acceptance tests (all packages)

1. Every new panel builds on every openable example; numbers parse back;
   letters unique (automatic once registered).
2. Every new panel draws at 100 % and 150 %, light and dark, inside §3.7
   (automatic).
3. Parity: for at least one action per panel, the operation (or presentation
   function) and payload equal Studio's, and the result (document, SVG, file
   bytes) equals what Studio gets for the same input.
4. Document edits are one undo step, byte for byte on undo; exports and view
   changes make none and leave the document untouched.
5. Core errors show in the panel and change nothing.
6. Light and dark screenshots at 1440 × 900 in the report.
7. `cargo test --workspace`, clippy on native (`--workspace --all-targets
   -D warnings`) and wasm (`-p bikecraft-egui --target wasm32-unknown-unknown
   -D warnings`); the web build still loads.
8. The root workspace's tests stay green (core packages run them too).

## P1: Sheet and views (Tavola, Viste)

**Difficulty:** hard (the sheet canvas, multi-project sheets, the viewport).

**Goal:**
- **Sheet canvas** in `sheet.rs`: the real sheet from
  `sheet::from_payload` (Studio's `drawing-sheet.js` payload: paper,
  orientation, units, font, scale 1–200, title, subtitle, view, centerlines),
  rasterised and cached per revision and settings in `sheet::State`; zoom and
  pan as today; Fit view fits the paper. Paper stays white in both themes.
- **Paper and scale, Title block:** panels with Studio's fields and checks.
  Where Studio stores them (document or preferences) decides where they live
  here; document edits are one step.
- **Multi-project sheets:** a window listing up to 20 projects (this tab plus
  files added with `pick_panel_file`), each rendered with its own sheet; the
  pages feed P4's PDF and zip export (`sheet::State` holds the list).
- **Views:** side, chainstay plane (`top`), seatstay plane (`seat_plan`),
  cockpit, through `preview_switchable`; the current view is per tab.
- **Separate window** (native): the current sheet in an egui deferred viewport
  that follows edits, as `detached-drawing.js`. On the web the command is
  disabled (step 0.2, `When::Native`).
- **Tree:** a Sheets group (sheet, its views, title block) in `tavola::tree`.
- **Hooks for P2:** an overlay entry point in `sheet.rs` (draw over the paper in
  paper millimetres) and the point pick of step 0.2.

**Owns:** `app/src/sheet.rs`, `app/src/forms/tavola.rs`,
`app/assets/i18n/shell-tavola.json`, `app/tests/tavola.rs`.

**Must not touch:** the frozen files and the other `forms/*.rs`.

**Depends on:** package 0; step 0.2 for `When::Native` and the pick.

**Acceptance tests:**
- The sheet SVG equals `studio.sheet`'s for the same payload on three
  examples, every paper and orientation, scales 1:5 and 1:10.
- Each view renders on every example that has it; a view the project lacks
  says so instead of failing.
- Changing paper, scale or title is one undo step if stored in the document,
  none otherwise; the view does not move.
- A three-project sheet list survives a tab switch and feeds P4's PDF (three
  pages).
- §3.7 with the sheet open at the six sizes; Fit view fits the paper.

## P2: Dimensions, notes and compare (Quote e note, Confronta)

**Difficulty:** hard (annotations editor, comparison window, photo calibration).

**Goal:**
- **Standard readings on the sheet:** on and off, per reading as in the
  Progetto tree, and **Reset layout**; through C4 once it lands (before that,
  the panel and settings work and the sheet shows the core's own dimensions).
- **Add dimension and Add note:** `project.annotations` with Studio's kinds
  (aligned, angle, inclination, note), anchors as datums or points, offset
  checks and messages (`annotations.js`); edit and delete existing ones from the
  Annotations tree group. One step per change.
- **Visible parts and Drawing settings:** Studio's `drawing-parts.js` groups and
  defaults, the centerlines and grid toggles; applied on the sheet through C4.
- **Compare against a revision:** a window choosing a step of this tab's history
  or a project file, the anchor (`bb`, `rear_axle`, `front_axle`, `head_top`),
  the comparison SVG (`comparison::from_payload`, step 0.2 `Kind::Svg`), the
  deltas table, CSV export, morph and GIF (`morph::from_payload`,
  `animation::encode`).
- **Compare against a photo:** open a PNG or JPEG, two-point calibration
  (`comparison::calibration`), opacity; the photo under the comparison in the
  window.
- **Deltas:** the table on its own, with CSV.
- **Tree:** Annotations and Comparisons groups.

**Owns:** `app/src/forms/quote.rs`, `app/src/forms/confronta.rs`,
`app/assets/i18n/shell-quote.json`, `app/tests/quote.rs`,
`app/tests/confronta.rs`.

**Must not touch:** the frozen files, `sheet.rs` (overlays go through P1's hook),
the other `forms/*.rs`.

**Depends on:** P1's overlay hook and the pick (step 0.2) for drawing on the sheet;
`Kind::Svg` and image decoding (step 0.2); C4 for readings and visible parts in the
sheet SVG.

**Acceptance tests:**
- Each annotation kind applies with Studio's payload and equals the core's
  document; Studio's two error messages show for bad anchors and offsets.
- The comparison between two history steps of the sample returns the same
  `deltas` and `csv` as `studio.compare`; the GIF equals `studio.gif`'s bytes.
- Photo calibration returns Studio's scale for the same two points.
- Hiding a part removes exactly its elements from the sheet (with C4).

## P3: Workshop (Officina) and Tubi › Miters

**Difficulty:** hard (miter templates and CNC options, several file kinds).

**Goal:**
- **Cut list:** `frame.workshop`, the cut list and fixture tables, CSV exports
  (`cutlist_csv`, `fixture_csv`), as `workshop.js`.
- **Miter templates** (Disegno) and **Miters** (Progetto, Tubi › Officina, the
  U3 leftover): one panel or window per tube end with Studio's options,
  `frame.miter` with `template_format` `pdf` (paper, tiled) or `dxf`, the
  template preview (`Kind::Svg`) and the export.
- **CNC:** `frame.miter_cnc`, G-code, drill G-code and the simulation JSON, as
  `miter-cnc.js`.
- **Frame-bag template:** `project.frame_bag_template`, then
  `sheet_pdf::encode_bag_template` or `encode_bag_a4` (tiles count shown).
- **Tree:** a Workshop group (tubes with their cut lengths).

**Owns:** `app/src/forms/officina.rs`, `app/assets/i18n/shell-officina.json`,
`app/tests/officina.rs`.

**Must not touch:** the frozen files, the other `forms/*.rs` (Tubi's module
included: `miters` is registered in `officina.rs`).

**Depends on:** `Engine::query`, `bikecraft-sheet-pdf`, `Kind::Svg` (step 0.2).

**Acceptance tests:**
- The cut list and fixture CSVs equal `frame.workshop`'s on three examples.
- A miter template PDF and DXF equal Studio's bytes for the same tube and
  options; the tiled PDF has Studio's page count.
- The CNC G-code equals `frame.miter_cnc`'s for the same post-processor options.
- The frame-bag PDF equals `studio.frame_bag_pdf`'s; the A4 tile count matches.
- `miters` loses its "U4" badge (update the assertion in `commands.rs` tests
  through the P0 owner).

## P4: Exports, icons and the sheet walk-through (Esporta)

**Difficulty:** simple (the encoders exist; the work is panels, names and checks).

**Goal:**
- **SVG, DXF, PNG/JPG, PDF** of the current sheet or view, with Studio's
  options (size, dpi, paper) and file names: `sheet_pdf::encode`,
  `raster::encode`, `dxf_source` + `dxf::encode`; multi-project PDF and zip from
  P1's list (`batch::encode`). The exported SVG uses C4's export variant when it
  lands (no handles, hidden parts removed); before that, the sheet SVG as is.
  *As shipped (`a564fab8`):* the raster menu offers PNG, JPG and BMP; on Online the
  PDF, raster, DXF and zip encoders run in the U5 lazy export worker
  (`docs/u5-export-worker.md`), SVG and CSV on the main thread.
- **Construction CSV:** `construction::catalog` (the field picker) and
  `construction::from_payload`.
- **Components only (#175):** pick components, then `component_export::filter_svg`
  and `filter_inventory` for the drawing and the list, as `component-export.js`.
- **BOM:** the two CSVs Studio writes (`bikecraft-distinta.csv`,
  `bikecraft-components.csv`) from `assembly.mass_properties`, porting
  `studio.js: massCsv` into `esporta.rs`. *As shipped:* the two actions sit in
  different panels. Disegno › Export › **Components only** has Download SVG and
  Download component BOM (CSV) (`bikecraft-components.csv`, the picked parts);
  Disegno › Export › **Bill of materials** has the whole-bike mass BOM (Download
  CSV, `bikecraft-distinta.csv`) and, since #208, the tube purchasing list
  (Download tube list (CSV), `bikecraft-tubes.csv`).
- **Icons (U3 leftover):** BikeCraft icons for the Disegno and 3D commands that
  still use stand-ins (`table`, `file-down`, `scissors`, `wrench`,
  `layout-template`, `box`, `sun`, `image`, `git-compare-arrows`, `file-up`,
  `file-json`, …): paper, title block, multi-sheet, the four views, separate
  window, standard dimensions, note, compare revision, compare photo, deltas,
  cut list, CNC, frame bag, each export format, generate, STEP, bodies, mesh,
  reports, colours, decals, orbit, section, measure. Two-tone, legible at 16
  and 20 pt, light and dark, in `kit/assets/icons` and `kit/src/icons.rs`.
- **Walk-through "export a sheet" (U3 leftover):** in `app/tests/esporta.rs`,
  the same harness and timing as `ergonomics.rs: timed_walk_throughs` (Disegno,
  paper A3, scale 1:5, export PDF), at 1440 × 900 and 1024 × 768, 100 and
  150 %, rules checked after every action, time written to `walkthroughs.txt`.
  The P0 owner moves it into the gate list when merging (done: README gate list).
- **Size:** record the wasm size (raw, gzip, brotli) with the encoders in use;
  budget +0.6 MB brotli over U3. Over budget, say so; splitting is U5's.

**Owns:** `app/src/forms/esporta.rs`, `app/assets/i18n/shell-esporta.json`,
`app/tests/esporta.rs`, the `kit/` icon files, the icon column of the Disegno
and 3D rows in `commands.rs`.

**Must not touch:** the other frozen files and the other `forms/*.rs`.

**Depends on:** `bikecraft-sheet-pdf` (done), P1 for sheet settings and the
multi-project list (until then: the default A3 sheet of the current view);
C4 for the clean SVG.

**Acceptance tests:**
- PDF, PNG, JPG and DXF bytes equal Studio's for the same sheet payload on three
  examples (same encoders, same inputs).
- The construction CSV and the component-only SVG and list equal Studio's.
- The BOM CSVs equal Studio's `massCsv` output on two examples (golden files
  produced once from Studio).
- Every command's icon exists (`ids_are_unique_and_icons_labels_exist`);
  icons legible at 16 and 20 pt, light and dark (screenshot sheet).
- The walk-through finishes in at most 6 actions at every size and scale.

## P5: The 3D view (3D workspace and Progetto's 2D/3D switch)

**Difficulty:** hard (renderer, navigation, section, measure, native and web).

**Goal:**
- **Viewer** in `model3d.rs`, used by the 3D workspace and by Progetto's 2D/3D
  switch (Q92): the preview mesh from C2, lit, per-body colours (C1), on the
  viewport gradient; orbit, pan, zoom (the Navigation settings' wheel rule), Fit
  view, a view compass top-right and the 3D view controls inside the canvas
  (SolidCraft style); `workspace.rs`'s view bar is not edited.
- **Renderer choice** (decided by P5, written in its report): default a wgpu
  paint callback rendering into an offscreen texture with its own depth buffer
  (`BikeCraftApp::wgpu`), working on WebGPU and WebGL2; fall back to CPU-projected
  `egui::Mesh` triangles sorted back to front when `wgpu` is `None` (tests,
  snapshots). Gate: 60 fps orbiting a 50 k-triangle frame at 1650 × 962
  natively, and at least 30 fps in the browser smoke.
- **Section:** an axis-aligned plane with a slider and the cut outline, as
  `cad-section.js: sectionSegments` (clip in the shader, outline on the CPU).
- **Measure:** two picked points (vertex or body bounding-box extreme, as
  `cad-preview.js`), the distance and the deltas, cleared with Esc.
- **Tree:** a Bodies group (one row per body, eye toggle, click selects and
  frames it) in `modello::tree`.
- Until C2 lands, the viewer runs on fixture meshes: OBJ files written once by
  today's Python build (`studio.py: export_preview_mesh`), parsed as
  `cad-preview.js: parseCadMesh` does.

**Owns:** `app/src/model3d.rs`, `app/src/forms/modello.rs`,
`app/assets/i18n/shell-modello.json`, `app/tests/modello.rs`, mesh fixtures
under `app/tests/fixtures/mesh/`.

**Must not touch:** the frozen files (`workspace.rs` and its view bar
included), the other `forms/*.rs`.

**Depends on:** package 0 (`Doc::model`, `BikeCraftApp::wgpu`); C2 for real
meshes; C1 for body names and colours.

**Acceptance tests:**
- The fixture mesh draws with the same body count and bounding box as Studio's
  viewer reports.
- Orbit, pan and zoom never move the 2D views; switching 2D/3D keeps each view.
- The section outline equals `sectionSegments` on the fixture for three planes.
- A measurement between two known vertices equals their distance.
- §3.7 with the 3D view at the six sizes; the frame rate gate.

## P6: 3D generate, export and appearance (Genera, Esporta 3D, Aspetto)

**Difficulty:** hard (mostly blocked on C1–C3; appearance is simple and can go first).

**Goal:**
- **Colours and decals:** `project.appearance` (`appearance::read/apply`), as
  `frame-appearance.js`: colours per part, decals with their files
  (`pick_panel_file`), the 2D artwork on the drawing; one undo step each. The
  3D colours follow through C1.
- **Generate:** builds the preview mesh (C2) and, on native, the STEP (C3) as a
  background job with progress and cancel, like Studio's build panel
  (`startBuild`, `runBuildCommand`), without a server.
- **Export:** STEP (native), single bodies (native), preview mesh (OBJ, all
  platforms), reports (validation from C3, mass report from
  `assembly.mass_properties`, BOM from P4's writer). *As shipped:* single bodies
  export a per-body OBJ on every platform (Online included) and a per-body STEP
  natively; Reports offers the mass report (`mass-report.json`) and `BOM.csv`
  everywhere and the verification report natively. Meshes are OBJ only (no STL).
  The full inventory per platform is in the egui README, **Exports**.
- **Open in SolidCraft / FreeCAD** (native, optional, Q77): write the STEP and
  open it with the installed program; hidden when absent. The `.FCStd` route
  (`freecadcmd` with the worker script) waits for its own package.
- **Tree:** a Generated group (last build, its files).

**Owns:** `app/src/forms/genera.rs`, `app/assets/i18n/shell-genera.json`,
`app/tests/genera.rs`.

**Must not touch:** the frozen files, `model3d.rs`, the other `forms/*.rs`.

**Depends on:** C1, C2, C3; step 0.2 `When::Native`.

**Acceptance tests:**
- Appearance edits equal Studio's `project.appearance` payload and document;
  one step each.
- On native, the STEP of three examples has C3's solid count and volumes; the
  OBJ reopens in P5's viewer with the same bodies.
- On the web, STEP and Open in commands are disabled with the native-only
  tooltip; the mesh export works.
- Cancel stops a build and leaves no file.

## Core packages (the gaps)

Like the Beam port in U3, these change the shared crates, so they run the
root workspace's tests too. They do not touch the egui app.

### C1: 3D body plan in Rust

**Difficulty:** hard. **Rust plan:** Phase 3, first half.

Port `freecad_plan.py: make_freecad_plan` (728 lines; the plan cadrum's
prototype consumes) into a new crate `crates/bikecraft-cad` (pure Rust, no
OCCT, builds for wasm): bodies (tubes swept along lines and arcs, round and oval
sections, lofts, revolved parts, plates with holes, booleans described), names,
and per-body colours from `project.appearance` (Python
`solidcraft.frame_color_commands`). Add the core operation that returns it.
**Acceptance:** the plan equals Python's JSON on every example the cadrum
prototype covers (`prototypes/cadrum-step/fixtures`, `dump_plan.py`), numbers
within 1e-6 mm.

### C2: preview mesh in Rust

**Difficulty:** hard.

Tessellate C1's bodies into per-body indexed meshes (positions, normals, body
id) in `bikecraft-cad`, pure Rust, for native and web; no booleans for the
preview (overlaps are fine, as Studio's preview); an OBJ writer for the export.
It can start from Python-dumped plans before C1 lands. **Acceptance:** per body,
the bounding box within 0.5 mm and the enclosed volume within 1 % of the OCP
solids on the prototype's 11 plans; watertight tubes; under 50 k triangles for a
complete bike at the default tolerance; 2 ms per tube natively.

### C3: STEP with cadrum (native)

**Difficulty:** hard. **Rust plan:** Phase 3, second half.

Move `prototypes/cadrum-step` into `bikecraft-cad` behind a `step` feature
(native only), with the prototype's five conditions: OCCT built from pinned
sources for releases, analytic per-body checks instead of `Solid::volume()` on
lofts, the oval B-spline approximation documented, solid names through a small
STEP post-writer, the LGPL obligations listed before the first signed binary.
Single-body STEP and a validation report. **Acceptance:** the prototype's 11 plans
and 107 solids within 0.1 % of `step_ocp`, same solid count, all valid; the app's
release build time and size recorded with the feature on.

### C4: drawing export variant and standard readings in presentation

**Difficulty:** hard.

Studio composes the exported and sheet SVG in JS: standard readings
(`standard-dimensions.js: drawStandards`, `withStandardAnnotations`, reset
layout through `frame.dimension_layout`), visible parts (`drawing-parts.js`),
tube shades (`tube-shades.js: applyTubeShades`), centerlines and grid, and the
clean-up of handles and hidden layers (`studio.js: drawingExportVariant`).
Port them into `bikecraft-presentation` (for example `export_variant(svg,
options)` and `standard_dimensions::svg(scene, options)`), reusing the logic
the egui app already ported in `dims.rs` (move it, do not copy it; switching the
app's canvas to call presentation is a P0 follow-up, since `dims.rs` is frozen
and K1 reads the same drawing). **Acceptance:** for three examples and the
default, all-on and all-off settings, the SVG equals Studio's exported SVG after
normalising ids and number printing; `sheet::from_payload` and the DXF accept it
unchanged.

## Order and merging

1. Package 0 (done). Step 0.2 next, by the P0 owner.
2. In parallel: P1, P3, P4 (simple), P5 on fixtures, P6's appearance part; C1,
   C2 (on dumped plans) and C4. C3 when the OCCT build route is chosen.
3. P2 after P1's overlay hook and step 0.2; P6's generate and export after C1–C3.
4. After each merge, the P0 owner runs the full suite, updates `README.md`
   (layout, U4 measurements, wasm size) and makes the shared-file follow-ups
   the packages asked for.
5. The U4 gate (§3.7 with the sheet and the 3D view): the ergonomics
   screenshots at the six sizes in Disegno and 3D; the four timed walk-throughs
   including "export a sheet"; a web build and browser smoke (sheet, PDF
   download, 3D orbit); one Live page with light and dark screenshots.

## Size of the work

| Package | Difficulty | Waits on |
| --- | --- | --- |
| P1 Sheet and views | hard | step 0.2 (pick, native-only) |
| P2 Dimensions, notes, compare | hard | P1 hook, step 0.2, C4 |
| P3 Workshop and miters | hard | step 0.2 (`Kind::Svg`) for previews |
| P4 Exports, icons, walk-through | simple | P1 for sheet settings, C4 for clean SVG |
| P5 3D view | hard | C2 for real meshes (fixtures until then) |
| P6 3D output and appearance | hard | C1, C2, C3 |
| C1 Body plan | hard | — |
| C2 Preview mesh | hard | C1 (or dumped plans) |
| C3 STEP with cadrum | hard | C1, OCCT build decision |
| C4 Export variant and readings | hard | — |
