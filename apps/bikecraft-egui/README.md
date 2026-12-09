# BikeCraft egui app (U0 skeleton)

The new BikeCraft interface in egui, one UI for the native app and Online
(WebAssembly), in the visual style of SolidCraft. Plan:
`docs/planning/ui-solidcraft-style.md` (decisions Q83–Q92, panel rules §3.7);
technical base: `docs/planning/full-rust-native.md` and `prototypes/egui`.

U0 is a skeleton: the shell, the panel rules and one real view. Most commands
open a stub panel that names the phase bringing their interface.

## Layout

| Path | What |
| --- | --- |
| `kit/` (`bikecraft-ui-kit`) | Tokens (light and dark, accent presets), IBM Plex Sans, icons (Lucide, ISC), the two-level ribbon with SolidCraft's overflow rule, the floating-panel rules (`panels.rs`), widgets, bottom bar, start page parts |
| `app/` (`bikecraft-egui`, binary `bikecraft`) | Start page, Progetto · Disegno · 3D, parameter panel, side drawing, history, Settings, native dialogs (`rfd`) and macOS menus (`muda`) |
| `app/tests/ergonomics.rs` | egui_kittest checks on the real frame (see below) and the screenshot run |
| `web/`, `build-web.sh` | The WebAssembly smoke build |

Own `[workspace]`, `Cargo.lock` and toolchain (Rust 1.100.0, egui/eframe 0.38.0), so
the product workspace at the repository root and its CI are untouched. The engine
comes from the shared crates `bikecraft-core` and `bikecraft-presentation`.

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
- **Floating panels** (Q85, §3.7): tree 240 pt (200–320), parameter panel 280 pt
  (248–360), 8 pt from the edges; at least 55 % of the work-area width stays uncovered
  (narrow to minimum widths, then tree to a 48 pt rail, then the parameter panel
  docks as a sheet); collapse (⌘B tree, ⌘E parameters, Esc closes); resize by the
  inner edge; drag the header to dock on the other side; width, side and collapsed
  state remembered per workspace and size class (compact < 1280 pt, regular, wide ≥
  1800 pt); Settings → Layout → Reset layout. One parameter panel at a time:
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

## Build, run, test

```sh
export CARGO_TARGET_DIR=/Volumes/Workspace/Archivio/ghostex-prove/egui-u0/target
cd apps/bikecraft-egui
cargo run --release                      # native window, 1650 x 962
cargo test                               # kit + app + ergonomic checks
cargo clippy --all-targets
BIKECRAFT_SHOTS=/tmp/shots cargo test --test ergonomics   # also writes screenshots
PATH=<wasm-bindgen 0.2.130>/bin:$PATH ./build-web.sh       # web smoke -> $CARGO_TARGET_DIR/web-dist
```

Environment switches (native) or page parameters (web): `BIKECRAFT_THEME=dark|light`,
`BIKECRAFT_LANG=it|en`, `BIKECRAFT_SCREEN=work`, `BIKECRAFT_WORKSPACE=0|1|2`,
`BIKECRAFT_PANEL=<command id>`, `BIKECRAFT_SCALE=1.25`, `BIKECRAFT_SIZE=1366x768`,
`BIKECRAFT_DIR=<default folder for dialogs>`; in the browser `?theme=dark&lang=en`.

## Ergonomic checks (`app/tests/ergonomics.rs`)

- Eight window sizes (1024 × 768 to 2560 × 1440) × UI scale 100/125/150 % × the three
  workspaces: the canvas is full width; uncovered area ≥ 55 % of the work width;
  panels never overlap each other or the view bar and stay inside the window; on a
  freshly fitted view no panel covers the drawing or the dragged dimension.
- The view never moves when panels close, open, widen to their maximum, collapse or
  re-dock, or when the bottom tables open; Fit view refits it.
- Every accessibility label reference resolves (a dangling one crashed accesskit when
  an accessibility client read the window).
- Preferences: a re-docked, widened panel survives save/load, is kept per
  workspace and size class, and comes back after a resize to another class.
- One parameter panel at a time, and the Apply/Discard question on pending changes.

## Deviations from the plan, with reasons

- **Panel height on short work areas**: below 640 pt of work-area height the parameter
  panel may use the whole height instead of 70 %, and the schematic gives way to the
  fields when they would not all fit. At 1366 × 768 and 150 % the 70 % rule left room
  for the schematic only; the panel sits beside the drawing, so the extra height
  costs the drawing nothing.
- **Kit scope**: SolidCraft's widgets are large and tied to its patched egui 0.37
  and widget registry. U0 copies the tokens, the style mapping and the ribbon
  overflow rule, and rewrites the rest in a reduced form with the same metrics.
- **`.bcad` import**: decoding lives in the Python host adapter; the Rust port is U2.
- **Docking**: panels always snap to the nearer edge (no free-floating position);
  the tree takes the edge opposite the parameter panel.
- **Fallback font**: the Plex subset lacks ⌘, ⇧ and small triangles; the app passes
  the DejaVu Sans face it already bundles for the drawing as a fallback.
