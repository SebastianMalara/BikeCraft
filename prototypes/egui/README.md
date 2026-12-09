# Phase 0 prototype (a'): BikeCraft side view in egui / eframe

The same prototype as `prototypes/gpui`, built with egui 0.38.0 / eframe 0.38.0
(wgpu renderer), for **native macOS and the browser (wasm)** from one source.
Scope update (9 Dec 2026): BikeCraft goes egui only, so the web build is the
future Online edition and is measured as seriously as native.

Reuses `../gpui/adapter` (engine -> paths) unchanged through a path dependency.
Own `[workspace]`, pinned `Cargo.lock`, toolchain 1.100.0 + wasm32 target.

## What it does

- Window 1650x962: dark project bar (wordmark, project name, "Prototipo nativo · egui" tag,
  Open/Save, IT|EN toggle, light/dark button), 300 px left column ("Geometria" card with the Reach
  field and its mm suffix, top-tube value in the accent colour; "Valori risultanti" card), "Vista
  laterale" panel with the drawing on a light sheet (#f7faf6 + 25 mm grid) in both themes, status
  line with timings (engine, SVG -> path, paint, whole step) and messages.
- Draggable dimension pill above the top tube, scrubbing through `Engine::set_dimension`
  (0.5 mm steps, last valid drawing kept, engine message shown on error).
- Reach field: Enter or leaving the field applies (`Engine::set_reach`, 100-700 mm).
- Italian / English for all strings and the drawing; light / dark theme.
- Open / Save: `rfd` dialogs (native on macOS; file chooser / download in the browser). Default
  folder from `BIKECRAFT_PROTO_DIR`, else `$HOME`.
- Native menu bar on macOS through **`muda`** (File: Open/Save, View: light-dark, Italiano/English
  with check marks, app menu: Quit; cmd-O / cmd-S / cmd-Q). Titles are re-localised in place.
  egui has no menu bar of its own; muda is the crate the Tauri team maintains and what eframe
  users pick. The web build has no menu bar (the project bar already has Open/Save/IT/EN/theme);
  ctrl/cmd-O and -S are handled by egui there.
- Env switches for tests: `BIKECRAFT_PROTO_THEME=dark`, `BIKECRAFT_PROTO_LANG=en`,
  `BIKECRAFT_PROTO_LOG=1` (per-step timings on stderr), `BIKECRAFT_PROTO_BENCH=<steps>` (scripted
  drag, prints averages and exits). In the browser: `?theme=dark&lang=en`.

## Build and run

```sh
export CARGO_TARGET_DIR=/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes/target-egui CARGO_BUILD_JOBS=4
cd prototypes/egui
cargo run --release                       # native
# web (needs wasm-bindgen-cli 0.2.130 = the version in Cargo.lock):
cargo install wasm-bindgen-cli --version 0.2.130 --locked --root /Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes/tools
PATH=<tools>/bin:$PATH ./build-web.sh     # -> $CARGO_TARGET_DIR/web-dist (index.html, .js, _bg.wasm)
python3 -m http.server 8895 -d $CARGO_TARGET_DIR/web-dist
```

Not installed here: `wasm-opt` (binaryen) and clippy (profile `minimal`), so the wasm is not
wasm-opt'ed and the code was not run through clippy; `cargo build` is warning-free.

## Design decisions

- **Drawing renderer: tiny-skia (CPU) into one texture, not epaint meshes and not vello.**
  epaint only fills convex polygons (the drawing has concave glyph outlines with holes), has no
  round/square line caps (the tubes need them), and eframe's web runner has no MSAA, so a mesh
  route would be aliased in the browser. tiny-skia gives exact SVG semantics (even-odd/non-zero,
  caps, joins, dashes) with analytic AA, identical native and web (same crate the adapter's usvg
  already uses). vello 0.12.1 matches wgpu 30 and would be GPU-fast, but needs compute shaders:
  WebGPU only, no WebGL2 fallback, much larger wasm; not tried. Cost: CPU raster per drag step
  (3.5 ms native, ~9 ms wasm at 1280x676 px) plus a texture upload.
- **Theme: SolidCraft's, ported by hand.** SolidCraft's `solidcraft-theme` crate is
  MIT OR Apache-2.0 but is a workspace crate built on its vendored egui 0.37 fork (two egui
  versions cannot share `Color32`/`Style`), with 2400 lines of tokens, tab accents and theme
  files. Copied only what a screen like this needs: light/dark token values (panel, panel_header,
  border, text, text_dim, accent, accent_soft, hover, field, app_bar), the `visuals()` mapping,
  radii (2/3 px widgets, 6 px windows), spacing (6x4, button padding 6x3), type sizes (14/13/12.5/11),
  and the IBM Plex Sans face (instanced to Regular/Medium/SemiBold, Latin + arrows subset,
  3 x 30 KB). See `src/theme.rs`. No visual design work beyond that.
- Panels, cards, pill, bar buttons and the IT|EN toggle are plain egui drawing code.

## Attribution (NOTICE)

`src/theme.rs` and `assets/IBMPlexSans-*.ttf` are adapted from
https://github.com/tangency-labs/solidcraft at commit
`2d0d3d4b5f709086ff4c8095a037c50bc3634f92` (crates/theme/src/palettes.rs, crates/theme/src/lib.rs,
crates/look/fonts/ibm-plex-sans). Copyright (c) 2026 SolidCraft contributors, licensed MIT OR
Apache-2.0; IBM Plex Sans is Copyright IBM Corp., SIL Open Font License 1.1
(`assets/OFL-IBMPlexSans.txt`). SolidCraft's name, logo, app icon and icon artwork are under a
separate brand licence (LICENSE-BRAND) and are **not** used.

## Measured (M1 Pro 16 GB, other builds running in parallel, CARGO_BUILD_JOBS=4)

| What | Number |
|---|---|
| Cold debug build (all deps, native) | 46 s |
| Cold release build (thin LTO, native) | 90 s |
| Incremental after `touch src/main.rs`: debug / release / wasm (fat LTO, opt-level s) | 3 s / 39 s / 65 s |
| Cold wasm build (first, deps incl.) | ~2 m 53 s |
| Release binary | 22.3 MB, 18.3 MB stripped |
| Idle app (macOS, window open, no input) | RSS 113 MB, 0.1 % CPU (reactive repaint) |
| Native scripted drag, 300 steps | engine 0.28 ms, SVG->path 0.19 ms, raster+upload 3.5 ms (max 7.6), whole step incl. layout avg 10.9 ms (max 24), frame CPU avg 12 ms |
| UI source (excl. adapter) | 1248 lines in `src/` (main 788, theme 162, raster 141, io 81, menu 76) |

Web (Chromium 149 via Playwright, real GPU, `channel: chromium`; brotli q11 from a local server):

| What | Number |
|---|---|
| wasm raw / gzip -9 / brotli q11 | 13.20 MB / 4.15 MB / 2.94 MB |
| JS glue raw / gzip / brotli | 160 KB / 23 KB / 19.7 KB |
| fonts | embedded in the wasm (3 x 30 KB) |
| Total transfer (brotli) | ~2.96 MB, 2 requests |
| Navigation -> first frame, localhost, cold (3 runs) | 242 / 147 / 146 ms |
| Navigation -> drawing + pill live, localhost, cold | 315 / 195 / 194 ms |
| Warm cache (3 runs) first frame | 154 / 138 / 139 ms (transfer 0) |
| Throttled 50 Mbit/s, 20 ms RTT, cold, first frame | 653 / 633 / 635 ms |
| Throttled 9 Mbit/s, 170 ms RTT, cold, first frame | 3298 / 3319 / 3303 ms |
| Online Studio today (same method), cold | load 555-684 ms (unthrottled), 592-847 ms at 50 Mbit/s; 124 requests, 1.10 MB transferred (5.3 MB decoded); warm 257-353 ms with 114 KB revalidation |
| Scripted drag of the pill (200 mouse moves) | 30 fps (frame p50 33.7 ms, p95 50, max 100); changed-frame step avg 29 ms (engine ~1 ms, raster ~9.3 ms, rest egui layout/upload); software-GL headless is far worse (75 ms frames) |

Studio's figure is page load only (its engine loads later, not measured); the egui figure is the
whole app including the engine, so they are not like for like.

## Browser behaviour

- Rendering: wgpu picks WebGPU when the browser has it, WebGL2 otherwise (headless Chromium
  without GPU used WebGL2/SwiftShader and worked, slowly).
- Text input in the Reach field: typing, Backspace, select-all, shift-arrows, Enter-to-apply work.
  eframe keeps a hidden `<input>` for the keyboard. Copy/paste work with the platform modifier
  (Meta on a Mac user agent; Ctrl-V does nothing there, as in native apps). IME: a composition
  sent through CDP (`imeSetComposition` + `insertText`) committed correctly into the field; the
  pre-edit text was not checked visually.
- Accessibility: **none on the web.** eframe 0.38 has AccessKit only on native; the DOM is a
  `<canvas>`, a hidden `<input>` and a script (no roles, no aria labels; the ARIA snapshot only sees
  the hidden input's text). Native macOS is good: the AX tree exposes the buttons, the IT/EN
  toggles with selected state, the Reach text field with its label and value, the pill as a slider
  ("Tubo orizzontale 532.8 mm"), the menu bar.
- Browser zoom 200 % (emulated as 640x360 CSS px at DPR 2): text and drawing stay crisp (canvas
  is re-sized to device pixels), but the layout is not responsive and the project bar overlaps.
- 390 px width: not usable as is. The 300 px side column leaves ~90 px for the drawing and the bar
  overlaps; a narrow layout (stacked cards, bar menu) would have to be designed.
- Open/Save in the browser: `rfd` web (file chooser / download) compiles and is wired; not
  exercised in the harness (native file chooser). No native menu on the web (by design).

## Native verification (macOS, cua-driver)

Real drag on the pill (532.8 -> 653.3 mm), typing 400 + Enter in the Reach field (top tube 550.3 mm,
identical to the GPUI prototype), File/View menu items by AX menu invoke (Italiano/English,
light/dark), cmd-O and cmd-S open the Open/Save panels, a file chosen in the Open panel loaded
("Albarda prova apertura", reach 430), Save wrote `egui-save-test.json`; an invalid document shows
the engine's message in the status line. Panels open in `BIKECRAFT_PROTO_DIR`. Open panel
screenshots were not taken (sidebar shows private folders).

## API stability (egui CHANGELOG)

Releases every 2-5 months (0.28 Jul 2024, 0.29 Sep, 0.30 Dec, 0.31 Feb 2025, 0.32 Jul, 0.33 Oct,
0.34 Mar 2026, 0.35 Jun, 0.36 Aug, 0.37, 0.38 Dec 2026), each with a "Breaking changes" section and
an MSRV bump roughly yearly (1.76, 1.80, 1.85, 1.88, 1.92, 1.95). Hit while writing this against
0.38: `App::update` -> `App::ui(&mut Ui, ..)`, `TopBottomPanel`/`SidePanel` -> `Panel::top/left`,
`CentralPanel::show_inside` -> `show`, `Id::new` deprecated (`Id::unique` / `IdSalt`),
`WidgetType` -> `Role` (AccessKit), `Context::style` -> `global_style`, `default_fonts` no longer a
default feature, `TextEdit::horizontal_align` -> `align(Align2)`. Style is stored per theme: the
dark palette must be applied after `ctx.set_theme(Dark)` or text vanishes (found the hard way).
Expect an hour or two of mechanical fixes per upgrade for a small app; a large one more.

## Known gaps

- Not responsive (no narrow layout); no web accessibility; wasm not wasm-opt'ed or SIMD
  (`-C target-feature=+simd128` would speed tiny-skia); 13 MB wasm (engine + wgpu + usvg + fonts).
- Raster is CPU per step: fine natively (3.5 ms), ~30 fps in the browser; options are lower
  resolution while dragging, simd128, or a GPU path (vello needs WebGPU).
- Open panel default folder honoured; typing a full path into "Go to folder" via synthetic input
  did not work under the driver (a driver limit, not checked by hand).
- Save in the browser downloads `frame.json`; no recent-files or dirty-state handling.
- Hit-testing of the pill uses egui interaction only (no keyboard drag).
