# BikeCraft egui app (U2 Progetto core, U3 tabs)

The new BikeCraft interface in egui, one UI for the native app and Online
(WebAssembly), in the visual style of SolidCraft. Plan:
`docs/planning/ui-solidcraft-style.md` (decisions Q83–Q92, panel rules §3.7);
technical base: `docs/planning/full-rust-native.md` and `prototypes/egui`.

U0 was the skeleton (shell, panel rules, one real view); U1 adds document tabs,
the command table, six languages, canvas navigation, the packaged macOS app and
the measured web build. U2a moves files, imports and undo onto `bikecraft-host`;
U2b adds the project tree, Studio's standard dimension readings on the drawing
and direct editing; U2c the Telaio and Tubi panels; U3 the other Progetto tabs; U4
the Disegno and 3D workspaces. Every ribbon command now opens its own panel,
window or view; none opens a phase stub any more (the stub path in `form_ui.rs`
stays for commands added later).

The Progetto commands at `a564fab8`, by tab:

| Tab | Commands |
| --- | --- |
| Frame | Primary dimensions, Rear end, References, Topologies, Special frames, Add tube, Lock frame, Solve modes, Import geometry, Dimension sources |
| Tubes | Tube catalog, Profile and bends, Sections, Sleeves, Seatstays, Chainstays, Rear triangle, Tube material, Miters, Cable routing |
| Components | Fork, Headset, Stem, Handlebar, Saddle, Seatpost, Wheels, Brakes, Bottles, Fenders, Pump, Rack, Bags and loads, From catalog, Parts library |
| Drivetrain | Configure (the drivetrain configurator window), Motor and battery (clearance study), Chainrings and cogs, Cranks, Chain or belt, Chainline, Derailleurs, Pedals, Lab, Gear table, Compatibility |
| Rider | Profile, Posture and pedalling, Shoes and cleats, Assisted fit, Show rider |
| Checks | Mass and loads, Support tolerances, Steering, Lean clearance, Fork travel, UCI, Project checks, Connections report |
| Studies | Long John, Longtail, Tandem, Beam, Suspension kinematics (its own window, see K1) |

Each is a `forms::Panel` row in `forms::REGISTRY` (`app/src/forms/mod.rs`), except
Primary dimensions (its own form in `form_ui.rs`), the drivetrain configurator and
Suspension kinematics (windows). Disegno and 3D register their output panels in
`forms::OUTPUT`.

## Layout

| Path | What |
| --- | --- |
| `kit/` (`bikecraft-ui-kit`) | Tokens (light and dark, accent presets), IBM Plex Sans, icons (Lucide, ISC), the two-level ribbon with SolidCraft's overflow rule, the floating-panel rules (`panels.rs`), widgets, bottom bar, start page parts |
| `app/` (`bikecraft-egui`, binary `bikecraft`) | Start page, Progetto · Disegno · 3D, parameter panel, side drawing, history, Settings, native dialogs (`rfd`) and macOS menus (`muda`) |
| `app/src/commands.rs` | The command table: every command once (id, label key, icon, environment, tab, group, shortcut, enabled state); ribbon, search, menus, shortcuts and Settings › Shortcuts read it |
| `app/assets/i18n/` | `shell.json` (the app's own keys, six languages), one `shell-<group>.json` per U3 package (merged at load; a key lives in one file only) and `studio.<lang>.json` (Studio's message tables, ported by `tools/port-messages.mjs`; only the messages the app uses) |
| `app/src/forms/` | The panel model and registry (`mod.rs`: fields, `Panel` rows, `Draft`, tree hooks) and one module per ribbon tab (`telaio.rs`, `tubi.rs`, `componenti.rs`, …): each command's fields built from the solved project, and how a panel's values become one engine edit |
| `app/src/form_ui.rs`, `tree.rs`, `bottom.rs`, `workspace.rs` | Drawing a form panel; the project tree; the bottom bar; the Progetto layout, drawing and views |
| `app/src/sheet.rs`, `model3d.rs` | The Disegno sheet and the 3D view (U4) |
| `app/tests/ergonomics.rs`, `shell.rs`, `project.rs`, `drawing.rs`, `forms.rs` | egui_kittest checks on the real frame (see below) and the screenshot runs |
| `app/tests/componenti.rs`, `trasmissione.rs`, `ciclista.rs`, `verifiche.rs`, `studi.rs`, `beam.rs`, `vista.rs` | The U3 packages' checks: Studio payload parity, one undo step per edit, core errors, windows, screenshots |
| `app/src/kinematics/`, `app/tests/kinematics.rs`, `kinematics_shell.rs`, `kinematics-web.cjs` | The K1 suspension kinematics study (`docs/planning/k1-plan.md`): its window controller, and its checks standalone, in the shell and in the browser |
| `packaging/macos/` | `build-app.sh` and `Info.plist` for `BikeCraft.app` |
| `packaging/icon/` | The app icon (`icon.svg`, and `icon-small.svg` for 16 to 48 px) and `build-icons.sh`, which renders it for macOS, Windows, Linux, the Online tab and the iOS home screen |
| `web/`, `build-web.sh` | The WebAssembly build |

Own `[workspace]`, `Cargo.lock` and toolchain (Rust 1.100.0, egui/eframe 0.38.0), so
the product workspace at the repository root and its CI are untouched. The engine
comes from the shared crates `bikecraft-core` and `bikecraft-presentation`;
project files, revisions, undo history and the `.bcad` and bikegeocalc imports
from `crates/bikecraft-host` (root workspace, written so Online can adopt it).

## What works in U0

- **Start page**: new blank project, starters from the core (`project.presets`),
  open, import (bikegeocalc file or share link through `import.bikegeocalc`; `.bcad`
  explains it comes in U2), recent projects (native), three bundled examples.
- **Two-level top bar** (Q83): workspace tile Progetto · Disegno · 3D (⌘1–⌘3), then
  the tabs and command groups of the plan's §3.1–§3.3. Groups narrow, collapse and
  overflow into » on narrow windows. Command search (S) finds any command.
- **Full-bleed canvas** (§3.7 rule 0, user decision of 2026-12-09): the drawing
  canvas and its grid fill the work area edge to edge, from the ribbon to the status
  bar. The tree, the parameter panel, the view bar and the opened bottom tables lie
  over it (shadow, rounded corners, slightly translucent panel colour). Opening,
  closing, collapsing, widening or re-docking a panel never moves the view; only
  **Fit view** (⌘0, View menu, the button in the view bar) refits the frame into the
  uncovered area, as does opening or creating a project or changing the UI scale.
  In the 3D view Fit view refits the visible bodies, and ⌘+ / ⌘− zoom the 3D
  camera around its pivot. Tree rows can carry an eye (the 3D Bodies group) that
  shows or hides the item without opening its panel.
- **Floating panels** (Q85, §3.7): tree 240 pt (200–320), parameter panel 280 pt
  (248–360), 8 pt from the edges; at least 55 % of the work-area width stays uncovered
  (narrow to minimum widths, then tree to a 48 pt rail, then the parameter panel
  docks as a sheet); collapse (⌘B tree, ⌘E parameters, Esc closes); resize by the
  inner edge (a grip shows where); move by the header (see **Docking** below), so
  a panel only uses the room the 55 % rule leaves and is clamped back on screen
  after a window resize. Windows (studies, wizard, Settings) move by their
  header and resize by their side edges (560–960 pt, at most 85 %), always on
  screen. Width, side, collapsed state and moved positions are remembered per
  workspace and size class (compact < 1280 pt, regular, wide ≥ 1800 pt) in the
  settings file on native and in browser storage on Online; Settings → Layout →
  Reset layout. One parameter panel at a time:
  opening another command with typed changes asks Apply / Discard / Cancel.
- **Progetto**: the core's side drawing (fitted into the uncovered area with a 24 pt
  margin when the view is fitted), the draggable top-tube dimension (a value the
  solver cannot reach keeps the last valid one), and the primary-dimensions panel (reach, stack,
  head and seat angles, chainstay, BB drop) with a lettered schematic; Apply, Done,
  Cancel; every change is an undo step. Disegno and 3D show placeholders; the 2D/3D
  switch (Q92) is in the view bar.
- **Bottom bar** (Q86): history chips (click to go back or forward), wheelbase,
  trail, BB height and the review warnings; opens upward (≤ 35 %) into the tables,
  over the canvas.
- **Settings**: language (it/en), theme (light, dark, follow system), accent, UI
  scale 100/125/150 %, length units (mm/in), layout reset. Stored by eframe.
- **Drawing colours**: the sheet, grid, bike, dimensions, handles and selection take
  their colours only from the theme's drawing tokens (`Tokens::drawing`: `bg`,
  `grid`, `frame`, `frame_muted`, `wheel`, `guide`, `dimension`, `handle`,
  `handle_ink`, `selection`, `centerline`), in light and dark. The core still paints
  its SVG in Studio's green-grey palette; `raster::themed` maps each of those colours
  to a role at render time (unknown colours fall on the sheet-to-frame ramp by
  lightness). No decorative green: handles and selection follow the accent; green
  stays only where it means "OK". Exports (PDF, SVG) keep their white paper.
- **Files**: Open, Save, Save as through native dialogs; macOS menu bar with File,
  Edit, View and the app menu.

## What U1 adds

- **Document tabs** in the app bar: Start, one tab per open project (name, a dot
  when changed, × on hover or when selected, middle click closes), » lists the tabs
  that do not fit, + opens Start. ⌃Tab / ⌃⇧Tab switch, ⌘W closes. Each project keeps
  its own history, drawing, view and open panel. Closing a changed project asks
  Save / Don't save / Cancel; quitting with changed projects asks too (window close
  button, ⌘Q, the app menu). Opening a file that is already open switches to it.
- **Command table** (`commands.rs`): 23 app commands and 101 ribbon commands, each
  once. The ribbon tabs and groups, the command search, the macOS menus and their
  accelerators, the keyboard shortcuts, the quick actions in the app bar and
  Settings › Shortcuts are all built from it; enabled states come from the table
  (needs a project, can undo, can redo, several projects).
- **Command search** (S or the field in the app bar): commands, ribbon tabs and
  Settings pages; matches in the current language, in English and on the command
  id, accents ignored; arrows and Enter; shows where a command lives and its
  shortcut; commands that need a project are listed but disabled.
- **Settings** persist across restarts: on macOS in
  `~/Library/Application Support/BikeCraft/app.ron`, in the browser in
  `localStorage` (both through eframe storage, written when a value changes).
  Theme light / dark / follow system. New pages: Navigation (what the wheel does)
  and Shortcuts. Toasts for created, opened, saved and errors (4 s, errors 8 s,
  countdown ring, × closes).
- **Six languages** (it, en, de, es, fr, pt): the language button in the app bar,
  Settings › General and View › Language. Studio's tables (4 780 keys each) are
  ported unchanged; the shell's own keys (333 in U2) are in `shell.json`, checked in tests
  for every language and placeholder. Starter projects take their localised names
  (Road, Straße, Route…). The web build embeds only the Italian tables. `build.rs` writes one `lang.<code>.json` for
  each other language (every shell table merged plus Studio's table, about 78 KB
  brotli), which `build-web.sh` puts in `i18n/` next to the page. When the active
  language (the address's `?lang=`, else the saved setting, else Italian) is not
  Italian, the page fetches its file while the module downloads and the app installs
  it before the first frame. Picking another language fetches its file (one request,
  parsed in 1–3 ms), with English when loaded or Italian until it arrives.
  Failed downloads show a toast and fall back to English, then Italian. Native embeds all six.
- **Canvas navigation**: the wheel zooms around the pointer (or pans, Settings ›
  Navigation); trackpad two-finger scroll pans and pinch zooms around the pointer;
  middle-button drag and Space + drag pan; ⌘+ / ⌘− zoom around the centre of the
  uncovered area; ⌘0 fits. Gestures over a panel, the view bar or a popup never
  reach the canvas. The view stays where it is when panels change.
- **Dimension pill at 150 %**: the pill no longer covers the head-tube handle; it
  moves sideways, then up, to the first place clear of both drag handles (checked
  for every size and scale in `ergonomics.rs`).
- **macOS app**: `packaging/macos/build-app.sh` builds `BikeCraft.app` (bundle name,
  menu title and Dock name BikeCraft, placeholder icon), unsigned;
  `--universal` builds arm64 + x86_64.
- **Web build**: `build-web.sh` runs `wasm-opt -Oz` and writes `.gz` / `.br` copies.

## What U2 adds

U2a (files, imports, undo through `bikecraft-host`):

- **Open and save** use `bikecraft_host::project`: Studio's size limit, error keys
  and messages, the same normalisation on open, and Studio's file bytes on save
  (`JSON.stringify(doc, null, 2)` + newline, JavaScript number printing). A saved
  file reopens identical; every example and three files saved by Studio open and
  save byte-identical, and Studio opens the app's files byte-identical (27/27).
- **Undo/redo** is `bikecraft_host::history`: every edit is a step named in the
  bottom-bar chips, revisions are SHA-256 ids of the canonical JSON (the same ids
  as Online's archive), and "changed" means the current revision differs from the
  saved one, so undoing back to the file clears the dot.
- **Imports** (`.bcad` with a preset, bikegeocalc file or link) go through the Rust
  ports, reviewed in a dialog before they open as an unsaved project; the `.bcad`
  port matches the Python adapter on 18 fixtures.
- **Web**: Open uses a file input, Save starts a download, and leaving the page
  with unsaved projects asks (`beforeunload`).

U2b (tree, drawing, direct edit):

- **Standard readings** on the side drawing, from
  `bikecraft_presentation::standard_dimensions` (Studio's
  `standard-dimensions.js`, shared with the exports): WB, Stack, Reach, BBD, FC,
  CS, ETT, TT, ST, HT, LHS, A-C, Rake, Trail, SA, HA, with the same lanes, kinds,
  collision search, decimal mark per language, angle labels on the arc and the
  document's pinned lanes (`dimension_layout`). Dragging a reading's dimension
  line moves it to another lane within its reachable steps (one undo step); the
  tree's reset button next to the dimensions' eye puts every reading back. They show the posed (ground)
  values, as Studio's default reference. Labels are placed only on the canvas no
  panel covers, clear of the tubes, the node handles and each other; a reading
  with no room is left out (the tree says so). Colours come from the drawing
  tokens. While the readings are on, the core's own BB-drop dimension is hidden,
  as in Studio.
- **Direct edit**: clicking a reading opens the parameter panel on its field (A–F
  in the lettered panel, any other reading in a one-field panel; results such as
  wheelbase and trail open read-only). Dragging an editable reading scrubs it
  (0.5 mm per drawing millimetre, 0.1° per 2 pt), dragging a node moves it through
  the core's `direct_edit` with the active controls, as Studio's handles do. Each
  gesture is one undo step; a value the solver cannot reach keeps the last valid
  one and says so once.
- **Edits like Studio's panel**: a posed reading is set through `project.geometry`
  ground targets on the frame's drivers, an active control as a solver value, a
  member length (TT, ST, HT) through the side-dimension edit.
- **Project tree**: Geometry (A–F), Dimensions with one eye for all and one per
  reading (remembered in the settings), the frame's tubes (click selects and
  highlights the tube and opens its dimension), Components (U3). Clicking a tube
  on the drawing selects it too.

U2c (Telaio and Tubi panels, `forms.rs`):

- **Fifteen panels** replace their stubs. Telaio: Carro posteriore, Riferimenti,
  Topologie, Aggiungi tubo, Blocca telaio, Modi di calcolo, Importa geometria,
  Fonti delle quote. Tubi: Tubi da catalogo, Profilo e curve, Sezioni, Manicotti,
  Foderi verticali, Foderi orizzontali, Carro (forcellini). Labels, choices and
  messages are Studio's own keys.
- **Same edits as Studio**: geometry fields go through `project.geometry` (posed
  readings as ground targets on the drivers, active controls as solver values,
  the rest as changes); modes and locks through its constraints; topology presets
  through `project.special_frame.apply`; sources through `project.evidence`; stay
  sections and per-side stays through the drawing card's `tube_bend` edit; the
  dropouts' seed through `project.rear_triangle`; tube profiles as Studio's
  `tube_overrides`. Every Apply, choice, lock or button is one undo step named
  after the panel.
- **Studio's checks first**: the ranges of `geometry-limits.js` (open or closed,
  Studio's message) are refused before solving; a measured, imported or catalogue
  source needs its reference; while the frame is locked its fields are read-only
  (the reference, the lock and the sources stay open).
- **Fields**: only the active driver of a paired set (chainstay or horizontal
  rear, BB drop or height) is typed, the others are shown as results, as in
  Studio. Selectors (which tube, which side, which field) rebuild the panel;
  modes, locks, per-side stays and the reference act at once; the rest is applied
  with Apply, Done or Enter.
- **Lettered schematic of the real frame**: panels that edit geometry show a small
  side view drawn from the solved frame's ground points (wheels, ground line,
  members as built, missing tubes left out), the members they edit in the accent,
  and the letters of their fields; a letter focuses its field.
- **Ground or frame reference** in Dimensioni principali (and in Riferimenti):
  reach, stack, angles and the other reference fields read and edit on the ground
  (default) or on the frame's own axes; it goes back to the ground when a project
  opens, as in Studio. The project tree follows it.

## U3 (`docs/u3-split-plan.md`)

Merged so far on this branch: package 0 (the per-tab panel registry), v1.6.0,
P2 Componenti (front end, seating, wheels, brakes, accessories, catalog and parts
library), P3 Trasmissione (wizard, chainrings, cranks, chain, chainline,
derailleurs, pedals, lab, gear table, compatibility), P4 Ciclista and Verifiche,
P5 Studi with the window host, the Rust port of the Beam study, P6 (component
handles and rider outline on the drawing, history and measurements in the bottom
bar, 52 BikeCraft icons) and P1 (tube stations, material per tube, special
frames, cable guides and routing with the steering sweep and boss access).

Shared pieces added while merging (package 0 follow-ups):

- **Project tree**: every group header (triangle or text) collapses and expands
  its group; the state is kept per project tab.
- **Windows**: a form with `window: true` (studies, wizard, lab, catalog, parts
  library, check reports) opens as a centred §3.7 window and takes no side-panel
  room, so Fit view and the dimension labels use the whole work area.
- **Panel files**: `BikeCraftApp::pick_panel_file(key)` opens the native dialog or
  the browser's file chooser; the picked JSON comes back to the panel's action
  `key` through `take_panel_file()`. `io::export_file(name, bytes)` saves a file
  that is not the project (native dialog, or a browser download).
- **Rider layer**: the SVG import tags the paths of presentation's rider groups
  (`Prim::rider`), so Show rider hides exactly the rider, not other paths of the
  same colour.
- **Charts**: `Kind::Plot` draws read-only line series (axis titles, ranges,
  legend, the nearest point's values on hover).
- **Beam** (`beam-study.js`): the window opens a beam JSON document
  (`beam.document.load`) or creates one from the project (`beam.document.create`),
  lists the modeled bodies, the rear-axle datum and the plate connections, saves
  the document, and compiles the SolidCraft plan (`beam.compile`) to a file. The
  project and its history never change. Studio's self-hosted page builds the CAD
  through a local SolidCraft service; here the plan is opened in SolidCraft.
- **Drivetrain lab files**: Open uses the panel file hook on every platform (the
  browser's file chooser replaces P3's pasted JSON), exports go through
  `io::export_file`, and the results show Studio's cable-position chart (target,
  then pull, release and detent moved by the offset; missing values skipped) above
  the tables.
- **Drawing text**: text in a transformed SVG group (the cable tags `guida-1`,
  `percorso-1`) keeps its place and size; usvg leaves the outlines of a text at
  identity, so the import now applies the text's own transform.
- **Tables**: a results table fits the side panel's width. Columns keep their
  natural width when they fit, otherwise give room down to their longest word and
  wrap; only then does the table scroll sideways, with its bar always shown and
  each cell's text on hover.
- **Cable points**: Move up / Move down (Studio's) reorder a line's points in the
  panel, typed values following their point; Apply saves the order as one step.
- **High-DPI web**: eframe sizes the canvas from ResizeObserver's
  `devicePixelContentBoxSize`, so at DPR 2 the backing store is twice the CSS size
  and egui draws at 2 pixels per point. The 2x enlarged, blurry frame seen in
  headless runs came from Chromium's `deviceScaleFactor` emulation, which reports
  that box in CSS pixels; real browsers report device pixels, and Safari (no such
  box) takes eframe's CSS size x DPR path. `tools/dpr-check.cjs` checks DPR 1 and 2
  (backing store, same layout, more detail than an enlarged DPR 1 frame) with the
  emulation's box hidden.

## U4 (`docs/u4-split-plan.md`)

All of U4 is on this branch. Package 0 laid the frame: a second panel table
(`forms::OUTPUT`) with one module per package (`tavola`, `quote`, `confronta`,
`officina`, `esporta`, `modello`, `genera`), their tree hooks
(`forms::output_tree_groups`), the Disegno and 3D canvases in `sheet.rs` and
`model3d.rs` with per-tab state (`Doc::sheet`, `Doc::model`), eframe's wgpu state
for the 3D view (`BikeCraftApp::wgpu`), `Engine::query` for core results that are
not documents, the `bikecraft-sheet-pdf` encoders, and one `shell-<group>.json` per
package. Progetto's tables are untouched, so the kinematics tab (K1) shares the
registry (the plan's "Sharing the registry with K1"). The packages:

- **P1 sheet and views**: paper, scale and views on the Disegno sheet; the drawing
  can open in a separate native window that follows edits live.
- **P2 dimensions, notes, compare**: dimensions and notes placed on the sheet
  (a point pick belongs to the panel that asked for it and is cancelled when
  another panel opens; `Pick::Point` is in model mm, z up); Compare overlays a
  project, a geometry or a photo, calibrated from two clicked points (A, B) and a
  template (P2b), JPG and PNG.
- **P3 workshop**: miter templates and the frame bag, each with its preview.
- **P4 exports**: PDF, SVG, PNG/JPG/BMP and DXF sheets, CSV, BOM, component and
  report files, each drawing export with a preview of the file it makes; the new
  icons. What each platform offers today: **Exports** below.
- **P5 3D view**: the wgpu model view (orbit, section, Fit view and zoom on the
  camera, an eye per body in the tree).
- **P6 Generate, Export 3D, Open in**: the Rust CAD plan (C1–C4) builds the bodies;
  OBJ meshes everywhere (no STL). Online Studio hides native-only CAD commands and
  opens 3D directly on Vista; packaged Self-hosted Studio keeps the 3D ribbon and
  provides server-side STEP/FreeCAD export through **Archivio e CAD**; the native
  executable builds STEP locally through OCCT and shows Open in SolidCraft or
  FreeCAD only when the program is installed.
- **Appearance**: the 2D canvas paints frame, fork and decals with the project's
  colours in both themes.

U4 integration gate (2026-12-10, on `be252643` plus the gate fixes): §3.7
ergonomics at the six sizes, both workspaces and themes (≥ 55 % canvas
uncovered); the four timed walk-throughs at 1440 × 900 and 1024 × 768, 100 and
150 % (16/16, 56–412 ms headless); native Metal orbit of 53 856 triangles at
1650 × 962: 206 fps mean at 1 px/pt, 109 fps at 2 px/pt (target 60); browser orbit
120 fps on WebGPU and on WebGL2 in both themes (target 30); browser PDF (one A4
landscape page, reopened); 36/36 output commands in the browser with no console
errors; Compare calibrated from real browser clicks; Open in hidden with the CAD
paths empty. **Not met:** the wasm is 4.67 MB brotli, 484 545 bytes over the U4
budget of 4.19 MB (see Measurements); the split is U5's work (since done: the
encoders run in a lazy worker, see **Exports**).

## Exports (Online Studio, packaged Self-hosted Studio, and native executable)

Checked against `forms/esporta.rs`, `forms/genera.rs` and the U5 worker.
Online Studio is the static WebAssembly build; packaged Self-hosted Studio serves
the same WebAssembly UI with `selfhost-tools.js` (**Archivio e CAD**); the native
executable links OCCT locally.

| Where | Control | File | Online Studio | Packaged Self-hosted Studio | Native executable |
| --- | --- | --- | --- | --- | --- |
| Disegno › Export › SVG | Download SVG | sheet or view SVG | yes | yes | yes |
| Disegno › Export › DXF | Download DXF | `bikecraft-<view>.dxf` (editable linework, mm) | yes, worker | yes, worker | yes |
| Disegno › Export › PNG/JPG | Image format PNG, JPG or BMP | raster of the sheet or view | yes, worker | yes, worker | yes |
| Disegno › Export › PDF | single, multi-page or zip | PDF or zip | yes, worker | yes, worker | yes |
| Disegno › Export › Construction table | Download CSV | the picked construction fields | yes | yes | yes |
| Disegno › Export › Components only | Download SVG; Download component BOM (CSV) | the picked parts' drawing; `bikecraft-components.csv` | yes | yes | yes |
| Disegno › Export › Bill of materials | Mass bill of materials: Download CSV | `bikecraft-distinta.csv` | yes | yes | yes |
| Disegno › Export › Bill of materials | Tube purchasing: Download tube list (CSV) | `bikecraft-tubes.csv` (#208: one line per tube to buy with diameter, wall and butting, material, developed length plus the end allowance, catalogue stock and what is still missing) | yes | yes | yes |
| 3D › Export › Preview mesh | Download preview mesh (OBJ) | `bikecraft-preview-<revision>.obj`, one object per body, mm | yes | yes | yes |
| 3D › Export › Individual bodies | Download body mesh (OBJ); Download body STEP | `<body>.obj`; `<body>.step` | OBJ only | OBJ only | OBJ and STEP |
| 3D › Export › Reports | Mass report; Bill of materials CSV; Verification report | `mass-report.json`; `BOM.csv`; `validation.json` | mass report and BOM | mass report and BOM | all three |
| 3D › Export › STEP | Download STEP | `frame.step` | hidden | disabled (use **Archivio e CAD → STEP**) | yes, after Generate |
| 3D › Generate | Generate STEP; Open in SolidCraft / FreeCAD | STEP build, then the external program | hidden (3D opens on Vista) | disabled (use **Archivio e CAD**) | yes (Open in only when installed) |
| Tubes › Rear triangle | Export plates DXF (1:1, mm) | `<project>-dropout-plates.dxf` | yes | yes | yes |

The two CSV families live in different panels on purpose: Components only
exports the BOM of the picked parts, Bill of materials the whole bike's mass BOM
and the tube purchasing list; 3D › Reports offers the whole-bike BOM again as
`BOM.csv` next to the mass report.

**Export worker** (U5, `docs/u5-export-worker.md`). Online and packaged
Self-hosted Studio load the PDF, PNG/JPG/BMP, sheet DXF, zip and GIF encoders
in `export-worker.js` with the `export/` module and DejaVu faces. This includes
single wrap PDFs and DXFs, all-templates PDFs, tube shop sheets and bag PDFs.
The worker starts on demand and shows a progress card with Cancel. SVG, CSV,
JSON, OBJ and the plate DXF run on the main thread. Native tests call the
encoders directly.

**My parts module** (#311). Online, Parts › My parts, the My tubes list of the
tube picker and the Update/Keep/Add buttons of a pinned part load on first use:
`build-web.sh` moves every function whose name holds `my_parts` into
`parts/bikecraft_parts_bg.<hash>.wasm` with binaryen's `wasm-split` (the hash
keeps a tab of an older build from linking a newer module), and the texts of
`shell-mine.json` go to `i18n/parts.<code>.json`. Only
`app/src/forms/componenti/deferred.rs` may call into `my_parts`; the build fails
on any other caller. Until both files are there the view says it is loading; a
failed download shows Try again. Projects that use a part open without them: the
pinned copy is in the project. Native builds link everything in.
`app/tests/parts-web.cjs` checks this in the browser.

**Panel drawings** (RULE ZERO). The dimension drawing of a panel, its datum captions and the
code that draws them are not in the startup WASM: `build-web.sh` moves every function whose path
holds `panel_diagram` (`app/src/forms/panel_diagram.rs`) into the same second module as My parts
and the plan view, and `build.rs` puts the texts of `shell-diagram*.json` into
`i18n/parts.<code>.json`. The first panel with a drawing loads both; until then a framed note
stands in at any panel height (Try again after a failed download, announced to a screen reader;
opening the panel again tries again) and the form works. Only the door, `forms::diagram::show`,
calls the widget. Natively everything is linked in.
A panel with a drawing sets `Request::params_drawing` (`form_ui::panel_has_drawing`), so it may
use the free height instead of stopping at 70 %: the drawing and all its fields are in view
together (1650x962 shows Primary whole). Only a window too short for that folds the drawing into
a strip button (chevron, `aria-expanded`) with the letters as chips under it; the choice is kept
in `Settings::flags["diagram_open"]`. A closed strip or a note reports `Shown::stand_in`, so the
panel stays as tall as it would be with the drawing and the drawing can open again.
To add a drawing: put `diagram.<id>.svg` and `diagram.<id>.marks` (under `"*"`) and one
`diagram.<id>.<field key>` text per field in a `shell-diagram-<panel>.json` (also list it in
`shell_files!`, `i18n.rs`), tag the lines of each field with `data-d="<field key>"`, give the SVG
root `fill="none" stroke="#657568" stroke-width="1.3"`, and call `diagram::show` from the form
(the doc of `app/src/forms/diagram.rs` has the `Kind` arm for panels built from fields).

The chainstay plan view (#269, `chainstay_plan`) moves to the same module, to
keep the startup module under its budget. It needs no texts of its own: the
first time Project shows the plan view, `app/src/workspace/plan_door.rs` starts
the module's load and shows a note until it is here (a failed download says so;
clicking the note tries again). Only `plan_door.rs` may call into
`chainstay_plan`.

Revision and photo comparison, deltas, and the drivetrain configurator also load
from this module on first open. Their guarded doors show loading and retry states;
functions shared with startup stay in the primary module. Native builds link them
normally. `app/tests/deferred-panels-web.cjs` checks retry and panel actions.

## K1 suspension kinematics (`docs/planning/k1-plan.md`)

Project › Studies › Other › **Suspension kinematics** (`kinematics`, also found
by the command search in all six languages) opens the study in the shared window
frame. The window is not a `forms` panel: `ParamPanel::study` holds P1's
`StudyWindow` and the saved study it opened against, and `form_ui` hosts its
body and footer. Scrubbing the travel slider or the plots and editing the
dimensions stay in the window's draft. **Apply to project** sends only a draft
that solves through `project.kinematics.apply` and commits the result as one
undo step (`BikeCraftApp::apply_kinematics`); when the core refuses it the
document, and so the saved bytes, stay as they were and the window keeps the
draft and shows the reason. Undo, redo or another edit that changes the saved
study reopen the window against it; unrelated edits keep the draft. Cancel, ×,
Esc and opening another command ask first (Apply, Discard, Cancel) while the
draft has edits. ⌘S saves the project with the applied study, and a project that
carries one lists it in the tree under Studies.

## Build, run, test

The native app links OCCT 8.0.2 for STEP export. Plain `cargo build` and
`cargo test` use the SHA-256-pinned cadrum prebuilt archive. The macOS
packaging recipe builds OCCT from checksum-pinned source, caches it under
`$CARGO_TARGET_DIR/occt-source` and ships the licence, corresponding source and
relink instructions in the bundle. It requires a macOS C++ toolchain and CMake.
The web build runs without OCCT. See the [native STEP build guide](../../docs/deploy/native-step-occt.md).

```sh
export CARGO_TARGET_DIR=/Volumes/Workspace/Archivio/ghostex-prove/egui-u2/target
cd apps/bikecraft-egui
cargo run --release                      # native window, 1650 x 962
cargo test                               # kit + app + ergonomic checks
cargo clippy --all-targets
BIKECRAFT_SHOTS=/tmp/shots cargo test --test ergonomics --test shell --test drawing   # also writes screenshots
cargo test --test esporta export_sheet_walk_through -- --nocapture   # U4 gate walk-through and its times
BIKECRAFT_SHOTS=/tmp/shots cargo test --test kinematics_shell   # K1 shell checks and the study shots
NODE_PATH=<node_modules with playwright> node app/tests/kinematics-web.cjs http://127.0.0.1:8795/ /tmp/shots
packaging/macos/build-app.sh --verify-step # Source build and native export tests
packaging/macos/build-app.sh               # Package from a clean commit into $CARGO_TARGET_DIR/macos/BikeCraft.app
PATH=<wasm-bindgen 0.2.130>/bin:$PATH ./build-web.sh       # -> $CARGO_TARGET_DIR/web-dist
(cd $CARGO_TARGET_DIR/web-dist && python3 -m http.server 8795) &
NODE_PATH=<node_modules with playwright, sharp> node tools/dpr-check.cjs http://127.0.0.1:8795/
```

Environment switches (native) or page parameters (web): `BIKECRAFT_THEME=dark|light`,
`BIKECRAFT_LANG=it|en|de|es|fr|pt`, `BIKECRAFT_SCREEN=work`, `BIKECRAFT_WORKSPACE=0|1|2`,
`BIKECRAFT_PANEL=<command id>`, `BIKECRAFT_SCALE=1.25`, `BIKECRAFT_SIZE=1366x768`,
`BIKECRAFT_DIR=<default folder for dialogs>`; in the browser `?theme=dark&lang=en`.

## Measurements (U1, 2026-12-09, Apple Silicon)

| What | Value |
| --- | --- |
| Clean release build of `BikeCraft.app` (fresh target, `build-app.sh`) | 2 min 25 s (U0: 1 min 41 s for the binary) |
| `BikeCraft.app` | 23.7 MB (stripped arm64 binary, 123 KB icon) |
| wasm, U0 (no wasm-opt) | 15.39 MB raw, 4.81 MB gzip, 3.37 MB brotli |
| wasm, U1 before (no wasm-opt, full DejaVu) | 17.52 MB, 5.36 MB gzip, 3.75 MB brotli |
| wasm, U1 with `wasm-opt -Oz` | 14.53 MB, 4.99 MB gzip, 3.62 MB brotli |
| wasm, U1 with `wasm-opt -Oz` and the DejaVu subset | 14.02 MB, 4.74 MB gzip, 3.42 MB brotli |
| First frame of Start, local server | 176 ms (init 83 ms) before and after |
| First frame of Start, 20 Mbit/s and 40 ms simulated | 1 804 ms before, 1 687 ms after (U0: init done at 1 553 ms; U0 had no first-frame mark) |

U2 (2026-12-09): wasm with `wasm-opt -Oz` 14.13 MB raw, 4.79 MB gzip, 3.45 MB
brotli (+0.11 MB raw over U1 for `bikecraft-host`, the readings and the tree).
Dragging the head node solves in about 3 ms (release, native).
U2c: 14.28 MB raw, 4.85 MB gzip, 3.49 MB brotli (+0.15 MB raw for the panels).
After merging v1.6.0 (U3 step 0.1): 15.64 MB raw, 4.97 MB gzip, 3.57 MB brotli
(+1.36 MB raw, +0.08 MB brotli: the 1.6 core and catalogue, 117 more Studio messages).
U3 with P2–P6 and Beam merged: 16.46 MB raw, 5.29 MB gzip, 3.78 MB brotli
U3 complete (P1–P6, Beam, follow-ups): 16.67 MB raw, 5.36 MB gzip, 3.82 MB brotli
U3 with on-demand web languages (it/en embedded): 15.22 MB raw, 4.99 MB gzip, 3.59 MB brotli
(+0.82 MB raw, +0.21 MB brotli over the 1.6 merge).
U4 with P1 (sheet and views) and P4 (exports, icons, preview) merged: 18.56 MB raw,
6.43 MB gzip, 4.50 MB brotli (P4 alone measured 4.49 MB). **Over budget:** the U4
budget is U3 + 0.6 MB brotli (4.19 MB), so this is 0.31 MB over; splitting the
wasm is U5's work (done since, see U5 below).
With P3, P5 (3D view), C3 (STEP off in the app) and the sleeved-chainstay CAD
plan: 18.78 MB raw, 6.53 MB gzip, 4.57 MB brotli (0.38 MB over the U4 budget).
With P6 (Generate, Export 3D, Open in; STEP stays native-only): 18.86 MB raw,
6.55 MB gzip, 4.59 MB brotli (0.40 MB over).
With P2 (dimensions, notes, compare): 19.14 MB raw, 6.67 MB gzip, 4.66 MB
brotli (0.47 MB over).
With P2b (photo calibration, clickable photo points): 19.18 MB raw, 6.69 MB
gzip, 4.68 MB brotli (0.49 MB over).
U4 complete, with the gate fixes: 19.18 MB raw, 6.69 MB gzip, 4.67 MB brotli
(4 674 597 bytes, 484 597 over the 4 190 000-byte U4 budget; the gate report
measured 4 674 545 with wasm-bindgen 0.2.130).
With K1 P2 (the kinematics study in the shell): 19.25 MB raw, 6.72 MB gzip,
4.70 MB brotli (4 697 002 bytes, 507 002 over).
U5 (export encoders in a lazy worker, `docs/u5-export-worker.md`): 4 069 950 bytes
brotli, back under the U4 budget.
Wave 1 issue fixes and the drivetrain configurator: 17.39 MB raw, 5.87 MB gzip,
4 182 384 bytes brotli.
Wave 2 (rider wizard and sizes, CSV import with Settings search and the tube list,
revision archive, encrypted sharing and templates): 17.66 MB raw, 5.97 MB gzip,
4 253 634 bytes brotli (+32.0 KB CSV import, Settings and tube list; +13.4 KB wizard;
+26.8 KB archive, sharing and templates, of which the AES-GCM crates are 2–3 KB).
**Budget raised to 4.26 MB (4 260 000 bytes)** for wave 2 by the user's decision
(2026-12-10): 6 366 bytes left. The next large item that could leave the module is
the embedded component catalogue (2.49 MB raw, about 84 KB brotli).
Wave 3 audit fixes, with the catalogue and Studio's English table out of the module
(`catalog.json` and `i18n/lang.en.json`, fetched beside it): 14.85 MB raw, 5.77 MB
gzip, 4 119 009 bytes brotli (−134 831; 140 991 bytes left). The catalogue is
84 197 bytes brotli and each fetched language file about 77 KB; an Italian start
fetches only the catalogue. The DejaVu subset stays in the module: the first frame
draws with it (symbols in the interface, the drawing of a project opened at start).
Wave 3 B1 (`86335877`): 4 231 387 bytes brotli. Wave 3 B2 G3 (frame features in the
native CAD plan and STEP, holes on the miter templates with drill wraps and the hole
table, the seat slot, gussets): +39 207 bytes (#231 +8.1 KB, #230 +14.2 KB, #243
+3.9 KB, #244 +13.0 KB), 4 272 457 bytes measured against a 4 233 250-byte local
build of `86335877`. **Budget raised to 4.30 MB (4 300 000 bytes)** for wave 3 B2 by
the user's decision (2026-12-11).
#311 My parts: 4 291 229 bytes brotli with it in the module. Split into its own
module on first use (`parts/`, 43 669 bytes brotli, and 3 198 of Italian texts),
the startup module is 4 269 295 bytes (−21 934; the moved code alone was 19.4 KB
of the optimised module).
`tools/check-startup-size.sh` fails the build above the budget.

Browser figures: headless Chromium (Playwright, ANGLE on Metal), median of three
runs, brotli served by a local static server. U1 grows by the six message tables
(about 0.5 MB gzip); wasm-opt and the font subset take back more than that.

## Ergonomic checks (`app/tests/ergonomics.rs`)

- Eight window sizes (1024 × 768 to 2560 × 1440) × UI scale 100/125/150 % × the three
  workspaces: the canvas is full width; uncovered area ≥ 55 % of the work width;
  panels never overlap each other or the view bar and stay inside the window; on a
  freshly fitted view no panel covers the drawing; no panel ever covers a
  standard reading, readings stay on the canvas, off the view bar, clear of the
  node handles and of each other, and at least 12 of the 16 find room after Fit
  view at every size and scale.
- The view never moves when panels close, open, widen to their maximum, collapse or
  re-dock, or when the bottom tables open; Fit view refits it.
- Every accessibility label reference resolves (a dangling one crashed accesskit when
  an accessibility client read the window).
- Preferences: a re-docked, widened panel survives save/load, is kept per
  workspace and size class, and comes back after a resize to another class.
- One parameter panel at a time, and the Apply/Discard question on pending changes.
- Every registered panel (all U3 tabs) at every window size, at 100 and 150 %: the
  same rules hold with the panel open (it scrolls when it does not fit); a window
  form takes no side-panel room; results tables fit the side panel's width.
- Timed walk-throughs (U3 gate) at 1440 × 900 and 1024 × 768, 100 and 150 %:
  change stack and reach (4 actions), swap a tube section (6), set up the
  drivetrain (8); the rules hold after every action, so no panel is moved by hand.
  Headless, each task takes 15–120 ms. U4 adds "export a sheet" in
  `esporta.rs: export_sheet_walk_through` (Disegno, paper A3, scale 1:5, export
  PDF: 6 actions) at the same sizes and scales.
- Screenshots (`BIKECRAFT_SHOTS`): the plan's six sizes (1280 × 800, 1440 × 900,
  1650 × 962, 1920 × 1080, 1024 × 768, 1366 × 1024) and 1440 × 900 at 125 and
  150 %, light and dark.
- `drawing.rs`: all 16 readings on the sample at 1366 × 768, the eye toggles,
  scrubbing (one step, undo, the solver limit), clicking a reading, dragging a node,
  selecting a tube. `project.rs`: open, edit, undo/redo, save and reopen, refused
  files, `.bcad` and bikegeocalc reviews. `forms.rs`: every panel builds on every
  openable example (numbers parse back, letters unique, nothing pending, an empty
  Apply adds no step) and draws; one edit per panel is one undo step; range checks;
  ground and frame reference.

## Deviations from the plan, with reasons

U2:

- **No revisions inside the file**: the history's revisions are ids kept in the
  session (equal to Online's archive ids); the file stays exactly Studio's, so
  both open each other's files unchanged.
- **Study documents**: 27 examples (old studies and frames without a seat tube)
  are refused on open, by Studio too; the round-trip proof covers the 27 that open.
- **Web save** counts as done when the browser starts the download.
- **Readings on the uncovered canvas**: Studio places them on the whole drawing;
  here a panel never hides one, so opening a panel can move a label (never the
  view).
- **Drag on a reading**: Studio's readings are not interactive (its scrub is the
  member dimension of a selected tube); here every editable reading can be clicked
  and dragged, as the plan asks.
- **Component nodes** (fork, headset, wheels) are not shown as handles yet; they
  come with their panels in U3.
- **The primary panel shows posed values** (Studio's default "Ground" reference),
  where U1 showed frame values; U2c adds the ground/frame switch.
- **Materiale** moves to U3: Studio has no material panel yet (#181 is not merged)
  and its sections are read-only there.
- **Profilo e curve** edits one uniform section per tube (two stations) and up to
  three bends; Studio's station-by-station editor and its bend diagram come later.
  The panel offers the top, down and seat tube, as Studio's tube editor does.
- **Aggiungi tubo** edits extra tubes (hosts, positions, diameter, wall); joints
  between them stay as the file has them.
- **Stays of a schematic yoke**: the core refuses stay sections on a legacy yoke;
  the panel says to choose two tubular stays first instead of failing on Apply.
- **Reading eyes in the tree** got their own ids: they shared one (same icon and
  tooltip), which egui flags as an id clash; the tests now catch it.

U1:

- **Start without a project**: the app opens on Start with no project tab; U0
  opened a sample. A tab now always stands for a real project.
- **Untouched projects close without asking**: a new or just-opened project that was
  not changed closes silently; the question comes only for real changes.
- **Wheel in the browser**: browsers do not say whether a scroll comes from a mouse
  wheel or a trackpad. Line-based or large notched deltas count as a wheel, small
  pixel deltas as a trackpad; Settings › Navigation lets the wheel pan instead,
  for mice that send pixel deltas.
- **Ad-hoc signature**: the bundle is not signed with an identity; `codesign -s -`
  only restores the linker's ad-hoc signature after `strip`, without which Apple
  Silicon refuses to start the binary.

U0:

- **Panel height on short work areas**: below 640 pt of work-area height the parameter
  panel may use the whole height instead of 70 %, and the schematic gives way to the
  fields when they would not all fit. At 1366 × 768 and 150 % the 70 % rule left room
  for the schematic only; the panel sits beside the drawing, so the extra height
  costs the drawing nothing.
- **Kit scope**: SolidCraft's widgets are large and tied to its patched egui 0.37
  and widget registry. U0 copies the tokens, the style mapping and the ribbon
  overflow rule, and rewrites the rest in a reduced form with the same metrics.
- **`.bcad` import**: decoding and the import run in Rust (`crates/bikecraft-host`,
  `bcad.rs`); the review window picks the preset that fills the missing dimensions.
- **Docking** (`workspace.rs: header_drag`): a panel moved by its header follows
  the pointer and, when released, docks to the side edge nearer its centre, so
  dropping it past the middle of the work area switches sides; the tree always
  takes the edge opposite the parameter panel. Released within 24 pt
  (`panels::SNAP`) of that edge it snaps flush (the usual 8 pt gap); farther in it
  keeps its inset from the edge, limited to the room the 55 % rule leaves. A
  floating parameter panel also keeps its distance from the top. There is no
  free placement elsewhere on the canvas.
- **Fallback font**: the Plex subset lacks ⌘, ⇧ and small triangles; the app passes
  the DejaVu Sans face it already bundles for the drawing as a fallback.
