# BikeCraft egui app (U1 shell)

The new BikeCraft interface in egui, one UI for the native app and Online
(WebAssembly), in the visual style of SolidCraft. Plan:
`docs/planning/ui-solidcraft-style.md` (decisions Q83–Q92, panel rules §3.7);
technical base: `docs/planning/full-rust-native.md` and `prototypes/egui`.

U0 was the skeleton (shell, panel rules, one real view); U1 adds document tabs,
the command table, six languages, canvas navigation, the packaged macOS app and
the measured web build. Most commands still open a stub panel that names the
phase bringing their interface.

## Layout

| Path | What |
| --- | --- |
| `kit/` (`bikecraft-ui-kit`) | Tokens (light and dark, accent presets), IBM Plex Sans, icons (Lucide, ISC), the two-level ribbon with SolidCraft's overflow rule, the floating-panel rules (`panels.rs`), widgets, bottom bar, start page parts |
| `app/` (`bikecraft-egui`, binary `bikecraft`) | Start page, Progetto · Disegno · 3D, parameter panel, side drawing, history, Settings, native dialogs (`rfd`) and macOS menus (`muda`) |
| `app/src/commands.rs` | The command table: every command once (id, label key, icon, environment, tab, group, shortcut, enabled state); ribbon, search, menus, shortcuts and Settings › Shortcuts read it |
| `app/assets/i18n/` | `shell.json` (the app's own keys, six languages) and `studio.<lang>.json` (Studio's message tables, ported by `tools/port-messages.mjs`) |
| `app/tests/ergonomics.rs`, `app/tests/shell.rs` | egui_kittest checks on the real frame (see below) and the screenshot runs |
| `packaging/macos/` | `build-app.sh`, `Info.plist` and the placeholder icon for `BikeCraft.app` |
| `web/`, `build-web.sh` | The WebAssembly build |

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
  ported unchanged; the shell's own 323 keys are in `shell.json`, checked in tests
  for every language and placeholder. Starter projects take their localised names
  (Road, Straße, Route…).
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

## Build, run, test

```sh
export CARGO_TARGET_DIR=/Volumes/Workspace/Archivio/ghostex-prove/egui-u1/target
cd apps/bikecraft-egui
cargo run --release                      # native window, 1650 x 962
cargo test                               # kit + app + ergonomic checks
cargo clippy --all-targets
BIKECRAFT_SHOTS=/tmp/shots cargo test --test ergonomics --test shell   # also writes screenshots
packaging/macos/build-app.sh             # -> $CARGO_TARGET_DIR/macos/BikeCraft.app
PATH=<wasm-bindgen 0.2.130>/bin:$PATH ./build-web.sh       # -> $CARGO_TARGET_DIR/web-dist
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

Browser figures: headless Chromium (Playwright, ANGLE on Metal), median of three
runs, brotli served by a local static server. U1 grows by the six message tables
(about 0.5 MB gzip); wasm-opt and the font subset take back more than that.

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

U1:

- **Start without a project**: the app opens on Start with no project tab; U0
  opened a sample. A tab now always stands for a real project.
- **Untouched projects close without asking**: a new or just-opened project that was
  not changed closes silently; the question comes only for real changes.
- **Wheel in the browser**: browsers do not say whether a scroll comes from a mouse
  wheel or a trackpad. Line-based or large notched deltas count as a wheel, small
  pixel deltas as a trackpad; Settings › Navigation lets the wheel pan instead,
  for mice that send pixel deltas.
- **No leave-page question on the web**: closing the browser tab does not yet ask
  about unsaved projects (needs a `beforeunload` hook; U2 with web saving).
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
- **`.bcad` import**: decoding lives in the Python host adapter; the Rust port is U2.
- **Docking**: panels always snap to the nearer edge (no free-floating position);
  the tree takes the edge opposite the parameter panel.
- **Fallback font**: the Plex subset lacks ⌘, ⇧ and small triangles; the app passes
  the DejaVu Sans face it already bundles for the drawing as a fallback.
