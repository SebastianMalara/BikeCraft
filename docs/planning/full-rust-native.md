# Full Rust and a native app (Rust + GPUI): study and plan

Status: decided 9 December 2026 (answers below, §6), updated the same day
with Q81 (two editions: Online and the native app) and Q82 (GPUI and egui
compared in Phase 0); Phase 0 prototypes in progress. Research and planning only: nothing here changes the product. Baseline: BikeCraft 1.5.0 (`7dd436f6`, equal to `main`).
Decision page (Italian): Live page `bikecraft-rust/plan` (questions Q73–Q80).

## Short answer

| Question | Answer | Why |
| --- | --- | --- |
| Can BikeCraft be entirely Rust? | **Mostly yes.** All of *our* code can be Rust. STEP export still needs Open CASCADE (C++) underneath, called from Rust. | The domain engine, drawings, PDF and DXF are already Rust. Python is left only for the host, MCP, CAD drivers, imports and the reference engine used by tests. No pure-Rust kernel writes reliable STEP today. |
| A native app with Rust + GPUI, no server, no browser? | **Yes, with risks.** GPUI runs on macOS (Metal), Linux (wgpu) and Windows (Direct3D 11) and has what a 2D CAD editor needs. | It has no stable release and changes every week; docs are thin. A two-week prototype should confirm it before the full build. |
| The same Rust UI on the web? | **Partly, not yet for production.** GPUI has an experimental web target on Zed's `main`. "Topcoat" is a different thing: a server-rendered Rust web framework that needs a server. | Keep today's web Studio (JavaScript UI + Rust WebAssembly engine) for Online and revisit GPUI web at a later gate. |

A native Rust app without a web view has been built once already: the egui
desktop app of PR #124 (about 49,000 lines of Rust, merged 18 November 2026,
removed 24 November 2026 when the product kept only Online and Self-hosted).
This plan re-opens a third edition, which conflicts with the current 1.0 goal
("two editions, desktop abandoned"). That is decision Q73.

Why the egui app was removed (from the user, 9 December 2026): it looked
plain, and the product was not finalised yet, so patching a second interface
here and there made no sense. Both reasons shape this plan: the native app
must look like a finished, polished product (judged in Phase 0 next to the web
Studio), and its full construction waits until the product's features are
stable.

## 1. Inventory of today's code (measured on `7dd436f6`)

### Lines per language

| Area | Files | Lines | Notes |
| --- | --- | --- | --- |
| Rust, 6 crates | 105 `.rs` | 54,789 | `bikecraft-core` 41,313 (76 files), `bikecraft-presentation` 11,638, `bikecraft-sheet-pdf` 935 (+178 WASM glue), `bikecraft-core-cli` 568, `bikecraft-wasm` 157 |
| Python `src/bikecraft` | 116 `.py` | 32,076 | Breakdown below |
| Python tests | 228 | 44,278 | 47 test files use the Python reference engine as an oracle |
| Studio UI (JS) | 125 `.js` | 56,184 | Of which 23,316 are message tables (6 languages: it, en, de, es, fr, pt) |
| Studio UI (HTML / CSS) | 9 / 5 | 5,642 / 3,153 | `index.html` declares 55 dialogs |
| Online adapters (`static_demo/`) | 5 | 2,642 | Answer Studio's `/api/…` calls inside the page |
| Scripts | 135 | 41,045 | 106 Playwright smokes (`.cjs`), build and release tooling |
| Leptos pilot (`pilot/leptos`) | — | 506 Rust | Opt-in; not adopted (decision on #53, 9 Nov 2026) |

Python, grouped by role (approximate, by module name):

| Role | Lines | Main modules |
| --- | --- | --- |
| CAD drivers and STEP | ~10,100 | `step_ocp` (OCP/Open CASCADE), `solidcraft`, `freecad_plan`, `freecad_worker`, `*_cad`, `section_loft`, `build_jobs`, `brake_evidence`, `reference_mount` |
| Host, HTTP, MCP | ~6,700 | `server` (FastMCP, 163 tools), `studio` (HTTP, ~32 routes), `multiuser*`, `share_relay*`, `project_archive`, `native_runtime`, `core_contract` |
| CLI, imports, catalog, study documents | ~3,500 | `cli`, `project_wizard`, `presets`, `importers`, `bcad`, `catalog*`, `tandem/bakfiets/power_unit_document` |
| Reference engine | ~11,700 | `drawing`, `rear_triangle`, `drivetrain`, `tubing`, `geometry`, … — parallel implementations kept for parity tests; production calculations already run in Rust (`native_runtime`: "Domain calculations stay in Rust") |

### What Rust already does

- All domain calculations: geometry, tubes and mitres, rear triangle, front
  end, seating, drivetrain, brakes, cables, cargo/longtail/bakfiets/tandem,
  mass properties, component library, catalog (`catalog.json` loaded as
  resources), `bikegeocalc` import, CNC templates (about 58 named core operations).
- All drawings: `bikecraft-presentation` builds the side view, dimensions,
  direct edit (`direct_edit.rs`, `side_dimensions.rs`), sheets, DXF source;
  `bikecraft-sheet-pdf` writes PDF with krilla and rasters with resvg.
- The Online edition already runs with **no Python at all**: every 2D feature
  uses the WebAssembly core; only CAD and shared archives are missing
  (`docs/deploy/online.md`).

### What is still Python or JavaScript only

| Feature | Today | Note for porting |
| --- | --- | --- |
| Studio UI (tabs, panels, dialogs, drag, i18n) | JavaScript | The largest piece to rewrite for a native app |
| HTTP host, project archive, relay/sharing, multi-user | Python | Native app does not need HTTP; archive and sharing logic does move |
| MCP server (163 tools) | Python FastMCP | Most tools are thin wrappers over core operations |
| CLI | Python `cli.py` (+ small Rust `bikecraft-core-cli`) | |
| Imports `.bcad` (XML), CSV presets, project wizard | Python, duplicated in Online JS adapters | The XML parser `roxmltree` is already a Rust dependency |
| Study documents (tandem, bakfiets, power unit, beam) | Python, duplicated in Online JS | Already call core operations |
| CAD body plan (`freecad_plan`) and STEP (`step_ocp`) | Python + OCP | Needs a kernel: see §2.4 |
| SolidCraft and FreeCAD builds, 3D preview mesh | Python drivers to external apps | External programs, not libraries |
| SQLite catalog | `data/components-v0.*.sqlite` is an *export* of `catalog.json` | Not on the runtime path |

### Hard-to-port dependencies

1. **Open CASCADE (OCP)** for STEP solids: revolutions, sweeps along
   line/arc, lofts, booleans (`BRepAlgoAPI_Fuse/Cut`), `STEPControl_Writer`.
2. **FreeCAD** and **SolidCraft**: separate applications driven over their own
   interfaces; they cannot be "ported", only called or dropped.
3. **MCP**: needs a Rust SDK (available, §2.5).
4. **Cloudflare**: Online is static assets only (no Worker code), so it is not
   a porting problem.

### Parity checklist for a native app

Core editing: project bar, compact tabs, side drawing with draggable
dimensions and direct edit, collapsible bottom panel, undo/redo, locks and
modes, 6 languages, keyboard use.
Data: catalogs (tubes, stays, components, drivetrain), presets, templates,
component library, appearance/palettes, rider and fit.
Files: save/open projects, project archive with revisions, encrypted copy,
imports (`.bcad`, bikegeocalc, CSV), shared/public archives (if kept).
Exports: SVG, PDF sheets, DXF, images, mitre templates and CNC, BOM CSV,
component-only exports (#175), STEP and preview mesh.
Studies: tandem, bakfiets, power unit, beam, longtail, UCI, steering, cables,
brakes, metal starter projects (#182), tube cross-sections at nodes (#181),
drivetrain lab (#183).
3D: CAD preview with section and measurement.
Integrations: CLI, MCP.

The retired egui app's `desktop/PARITY.md` (in git at `84656804`) already
holds a 97-row inventory of this kind; reuse it as the starting checklist.

## 2. Research (sources checked 9 December 2026)

### 2.1 GPUI

- **Distribution.** The official `gpui` crate on crates.io stopped at 0.2.2
  (22 Oct 2025) [1]. Weekly snapshots of Zed's `main` are published as
  `gpui-pre` (0.3.16, 7 Dec 2026) [2]; the gpui-component project points users
  to it [3]. Who publishes `gpui-pre` was not verified. Plan to pin an exact
  snapshot or a Zed git revision.
- **Licence.** Apache-2.0 (`crates/gpui/Cargo.toml`) [4].
- **Platforms.** Zed's repo has `gpui_macos`, `gpui_linux`, `gpui_windows`,
  `gpui_d3d11`, `gpui_wgpu`, `gpui_web` and `gpui_ios` crates [5]. macOS draws
  with Metal; Linux moved from Blade to wgpu in PR #46758 (13 Feb 2026) [6];
  Windows uses Direct3D 11 and DirectWrite.
- **What a CAD editor needs.**
  - Vector paths: `PathBuilder` with fill and stroke options
    (`path_builder.rs`, examples `painting.rs`, `paths_bench.rs`) [5].
  - Custom painting through the `canvas` element.
  - Text input: present in examples and as `Input` in gpui-component.
  - File dialogs: `prompt_for_paths` / `prompt_for_new_path` in `app.rs` [5].
  - Menus: `set_menus` (example `set_menus.rs`) [5].
  - Accessibility: AccessKit support merged 27 May 2026 (#56065), with a
    guide in `_accessibility.rs` [7].
  - Printing: none found; generate PDF (already done by krilla) and hand it
    to the system viewer.
  - 3D: no built-in 3D view. Options: draw the preview mesh with GPUI paths
    (enough for a shaded wire preview), or share a wgpu surface (needs work
    inside GPUI's renderer; unverified).
- **Ecosystem.** gpui-component / "GPUI Kit" (Longbridge): Apache-2.0, 0.13.0
  on 7 Dec 2026, weekly releases, 75+ components (forms, data tables, virtual
  lists, dock layout, tree, charts, code editor) [3][8]. Used outside Zed by
  Longbridge Pro (commercial) and Loungy (launcher) [8][9].
- **Stability.** Frequent breaking changes; docs point to the Zed source as the
  reference. Budget a few hours per snapshot upgrade, and upgrade on purpose,
  not continuously.

### 2.2 GPUI on the web, and "topcoat"

- `crates/gpui_web` exists on Zed `main`: 70 commits from 26 Feb to 4 Dec 2026
  (last: "gpui: Make window creation asynchronous", #66285) [5]. Modules
  include `canvas_text`, `ime_mirror` (text input through a hidden field),
  `keyboard`, `viewport`. The published snapshot `gpui-pre-web` 0.3.3
  (3 Sep 2026) describes WebGPU with WebGL2 fallback, one canvas and one
  top-level window [10]; GPUI Kit's WebAssembly builds need the nightly
  toolchain [3]. A community fork (Glass-HQ/gpui) also claims a web
  platform [11]. No official Zed post announces GPUI web as ready.
- **"Topcoat" is most likely `tokio-rs/topcoat`**, announced on the Tokio blog
  on 22 July 2026 [12][13]: an *entirely server-rendered* Rust web framework
  that deliberately avoids WebAssembly; MIT; "early-stage and experimental".
  It has no link to GPUI. It does not fit Online (a static site with the
  engine running in the visitor's browser) and does not fit the native app
  (no server).
- **Honest assessment.** GPUI on the web draws the whole UI on one canvas.
  That costs browser features BikeCraft relies on today: native text
  selection, browser zoom and find, form autofill, screen readers through the
  DOM, the 390 px and 200 % zoom smokes. It is a fit for a later gate, not for
  replacing Online now.

### 2.3 One-codebase alternatives (short)

Only the eframe row was verified in this study; the others are summaries to
check before relying on them.

| Toolkit | Native | Web | Fit for BikeCraft |
| --- | --- | --- | --- |
| egui / eframe | Yes | Yes, WebGPU/WebGL2 [14] | Most proven native+web route. BikeCraft already built a full app with it (PR #124). Immediate-mode look; less polished text and layout. |
| iced | Yes | Experimental | Elm-style, canvas widget; web is secondary. |
| Slint | Yes | Demo-grade WASM | Own markup language; GPL or royalty-free/commercial licence. |
| Makepad | Yes | Yes | Own DSL and shader-based styling; small community. |
| Dioxus | Desktop uses a web view (excluded by "no browser"); native renderer Blitz is experimental | Yes (DOM) | Web-first; native without a web view is not ready. |
| Xilem / Vello / Masonry | Alpha | Alpha | Strong 2D vector renderer (Vello); UI layer not ready. |
| Floem | Yes | No | Native only. |
| Leptos | No | Yes (DOM) | Already piloted (#53, not adopted). |

Bottom line: GPUI is a good choice for the **native** app. For **one codebase
on both native and web today**, egui is the only proven option; GPUI web is
the bet to watch.

### 2.4 3D and STEP in Rust

| Option | STEP | Booleans / sweeps | Web | State |
| --- | --- | --- | --- | --- |
| truck (ricosjp) | `truck-stepio` reads/writes; AP coverage not stated | `truck-shapeops` booleans | `truck-js` | Apache-2.0, no releases [15] |
| Fornjot | No | — | — | **Archived 19 Jun 2026** [16] |
| opencascade-rs | Import yes, export unconfirmed | Via OCCT | No | LGPL-2.1, "work in progress" [17] |
| **cadrum** | `read_step` / `write_step` | Booleans, sweep, loft, revolve, fillet, shell | Yes (static OCCT for wasm32) | MIT wrapper over OCCT 8.0.2, pre-1.0 [18] |
| occt-wasm | AP203/214/242 | Full set | Browser/Node | MIT/Apache wrapper, OCCT inside [19] |
| csgrs | No (mesh CSG) | Mesh only | Yes | MIT [20] |

Conclusion: no pure-Rust kernel can replace OCP today for the STEP files
BikeCraft writes (swept and lofted tubes, booleans, plates with holes).
Realistic routes, in order of preference:

1. **cadrum (Rust API over Open CASCADE)** in a `bikecraft-cad` crate, fed by a
   body plan ported from `freecad_plan.py`. Same kernel as today, one binary,
   and a WebAssembly build exists (could give Online STEP later).
2. **Optional OCP sidecar**: keep `step_ocp.py` as a separate helper program
   called by the app. Lowest risk, but keeps Python.
3. truck: re-evaluate when it has releases and stated AP214 coverage.

Licence: Open CASCADE is LGPL-2.1 with an exception. BikeCraft is MIT/Apache
and publishes its source, so users can rebuild and relink; that satisfies the
usual LGPL concern of static linking. Confirm with a quick review before the
first signed binary.

SolidCraft and FreeCAD are external applications. In Rust they can still be
driven: SolidCraft through its MCP interface with the `rmcp` client, FreeCAD
as described in §5.1. Both stay optional (Q77); the main path is cadrum.

### 2.5 Other building blocks

- **2D export:** already Rust — krilla 0.8.2 + krilla-svg for PDF, usvg/resvg
  0.47 for SVG and raster, own DXF writer (`bikecraft-sheet-pdf/src/dxf.rs`).
  `dxf` (IxMilia) is available if DXF *import* is ever needed [21].
- **Fonts and text:** GPUI has its own text system; PDF embeds fonts through
  krilla. No new crate needed.
- **SQLite:** `rusqlite` with `bundled` (also wasm32 via `sqlite-wasm-rs`) [22].
  Only needed if the SQLite catalog export is kept; the runtime catalog is
  JSON.
- **MCP:** official `rmcp` SDK 3.12.1 (2 Dec 2026), stdio server transport,
  macros for tools [23].
- **CLI:** `clap` (de facto standard; not re-verified here).

## 3. Target architecture

```
crates/
  bikecraft-core           (exists)  geometry, documents, catalog, studies
  bikecraft-presentation   (exists)  drawings, dimensions, direct edit
  bikecraft-sheet-pdf      (exists)  PDF, SVG raster, DXF
  bikecraft-host           (new)     project archive, revisions, imports (.bcad, CSV,
                                     bikegeocalc), wizard, study documents, settings —
                                     everything Python and the Online JS adapters do
                                     today, with no HTTP and no file-system assumptions
  bikecraft-cad            (new)     body plan (from freecad_plan.py), STEP via cadrum/OCCT,
                                     preview mesh; optional feature
  bikecraft-cli            (new)     one binary: `bikecraft` CLI (clap) + `bikecraft mcp`
                                     (rmcp stdio); replaces cli.py and server.py; shipped
                                     inside the native app bundle (no server)
  bikecraft-wasm           (exists)  grows to expose bikecraft-host to the web Studio
apps/
  bikecraft-native         (new)     native app (GPUI or egui, chosen in Phase 0, Q82),
                                     own workspace so the root workspace still builds
                                     without GPU libraries
web/ (today src/bikecraft/studio_assets + static_demo)
                                     web Studio stays JS + WASM until the web gate (Phase 6);
                                     its static folder is also the "host it yourself" download
```

Editions (Q81, 9 December 2026): **Online** (Cloudflare, static assets plus
WebAssembly) and the **native app**. There is no server edition any more:
anyone who wants to host BikeCraft downloads Online's static folder and puts
it on any web server. CLI, MCP and CAD (STEP) live in the native app.

Rules: the core stays UI-free; the native app and the web Studio call the
same `bikecraft-host` functions, so behaviour cannot drift; every phase keeps
Online releasable, and today's Self-hosted keeps working until its own
removal phase (Phase R).

## 4. Phased migration

Sizes, with agent-assisted work: **S** ≤ 1 week, **M** 2–4 weeks, **L** 1–3
months, **XL** > 3 months.

| Phase | Content | Ships | Size | Main risks |
| --- | --- | --- | --- | --- |
| **0. Prototypes and gates** | (a) GPUI window on macOS (+ `cargo check` for Linux and Windows): side drawing from `bikecraft-presentation`, one draggable dimension, one number field, open/save dialog, menu, Italian/English, light/dark, polished look. (a′) The same prototype with egui/eframe (Q82). (b) The same drawing in a browser with `gpui_web` and with eframe's web runner. (c) cadrum: export one complete frame to STEP and compare solids and volumes with `step_ocp` (≤ 0.1 %), plus the Open CASCADE licence check. Go/no-go: GPUI vs egui side by side (screenshots, smoothness, lines of code, build times, binary size, web maturity, API stability). | Nothing to users; a decision record | S–M | GPUI snapshot churn; Windows/Linux builds; cadrum build size |
| **1. Host logic in Rust** | `bikecraft-host`: archive/revisions, imports, wizard, study documents, settings. Online adapters call it through WASM instead of JS copies; Python calls it through the native CLI. | Online (and today's Self-hosted) with less duplicated logic | M | Byte-for-byte parity with Python outputs; localStorage limits |
| **2. CLI and MCP in Rust** | `bikecraft` binary: CLI commands and all 163 MCP tools with the same names and JSON. Golden tests compare Rust and Python answers tool by tool. | A standalone `bikecraft` binary (CLI + MCP) for early users; later bundled in the native app | M | Tool-by-tool parity; MCP clients' expectations |
| **3. CAD in Rust** | `bikecraft-cad`: body plan + STEP via cadrum + preview mesh. OCP stays as test oracle until every body type matches. Decide SolidCraft/FreeCAD (Q77). | STEP without Python in the `bikecraft` binary; native app ready to use it | L | OCCT build on 3 OSes; numerical differences; loft approximations |
| **4. Native app** (GPUI or egui per Phase 0; starts only when the product's features are stable) | 4a shell + drawing + save/open + undo (alpha). 4b frame, tubes, components, catalogs, presets, imports. 4c exports, sheets, 3D preview. 4d studies and the newer features (#175, #181, #182, #183). Each step is a downloadable preview build; the web Studio stays the reference. | Desktop previews, then 1.0 of the native app | XL (≈ 4–6 months) | UI scope (125 modules, 55 dialogs); keeping two UIs in step; toolkit breaking changes; a plain look (the reason the egui app was dropped) |
| **5. Packaging** | macOS signing and notarisation, Windows signing, Linux AppImage or Flatpak, updates, CI matrix. | Signed installers | M | Certificates and costs; Linux GPU drivers |
| **6. Web gate** | Re-measure GPUI web (accessibility, zoom, text input, size, start time). Either move Online to the GPUI app on the web, or keep the JS Studio on the shared WASM host. | Online either unchanged or on GPUI | M–L if moving | Canvas-only UI loses browser features |
| **7. Retire Python** | Freeze the Python reference results as JSON fixtures, port the 47 oracle tests to Rust, remove `src/bikecraft` Python, pydantic and FastMCP. | Repo with no Python at runtime or in tests | M | Losing an independent oracle; fixture maintenance |
| **R. Retire Self-hosted** (own phase, Q81) | Offer Online's static folder as a download with a short "put it on any web server" note and one smoke that serves it from a generic static server. Then remove the Python HTTP host, Docker Compose, the Self-hosted package, its docs and its separate release checks. | One web edition plus the native app | S–M | Today Self-hosted is the only place with MCP, CLI and CAD: removing it before Phases 2–3 ship the `bikecraft` binary leaves those users without them, so the code removal follows Phases 2–3 (the static download can ship at any time) |

Phases 1–3 are useful even if the native app is cancelled: they remove
duplicated logic and Python from the existing editions.

**Order (decided 9 December 2026).** The shared core comes first (Phases 1–3,
needed anyway); the full native interface (Phase 4) starts only when the
product's features are stable, so that changes are not chased on two
interfaces at once. Until then the native work is limited to the Phase 0
prototype and, if useful, keeping it compiling against new snapshots.

## 5. What is dropped and what is kept

| Item | Plan |
| --- | --- |
| Python package (`src/bikecraft`) | Shrinks in Phases 1–3, removed in Phase 7 |
| Python reference engine and its tests | Frozen into fixtures, then removed (Q79) |
| OCP / `step_ocp.py` | Test oracle until cadrum matches, then removed or kept as optional sidecar (Q76) |
| FreeCAD driver | Kept as an optional integration, outside the main path (Q77, §5.1) |
| SolidCraft driver | Kept as optional, through MCP from Rust (Q77) |
| Online on Cloudflare | Kept; moves to the shared WASM host in Phase 1; UI decided in Phase 6 (Q75); its static folder is the self-hosting download (Q81) |
| Self-hosted (archive / Docker) | Retired as an edition (Q81): no server, Docker or dedicated package; code removed in Phase R |
| Web Studio (JS) | Kept as reference until the native app reaches parity, and on Online until Phase 6 |
| SQLite catalog export | Kept only if someone uses it; `rusqlite` if so |
| Leptos pilot | Removed once a decision on the web UI is taken |

### 5.1 Optional FreeCAD integration without Python on the main path

FreeCAD is more mature than SolidCraft, so the option stays even though the
main STEP path is cadrum over Open CASCADE. BikeCraft ships no Python runtime
for it; FreeCAD brings its own.

1. **Open in FreeCAD (no extra code).** The app writes the STEP file with
   cadrum and asks the system to open it with the FreeCAD the user installed.
   Works for every body type cadrum can write.
2. **Native FreeCAD document (`.FCStd`), optional.** The Rust app writes the
   resolved body plan as JSON (the same plan `freecad_plan.py` builds today,
   ported to `bikecraft-cad`) and starts FreeCAD's own command-line
   interpreter (`freecadcmd`, or the path in `BIKECRAFT_FREECAD_PYTHON`) with
   one worker script shipped as a data file (today's `freecad_worker.py`,
   trimmed to read the plan and save the document). The script runs inside
   FreeCAD's interpreter, not in a BikeCraft Python. Same timeout, atomic
   write and "FreeCAD not found" message as today.
3. **Contract and tests.** The plan JSON is versioned; a test with FreeCAD
   installed rebuilds a reference frame and compares solid volumes with the
   cadrum STEP (≤ 0.1 %). Without FreeCAD the test is skipped and the
   command is hidden, as today.

## 6. Decisions (answered 9 December 2026)

| Tag | Question | Decision |
| --- | --- | --- |
| Q73 | Start a native desktop edition after 1.5? | Yes, after the Phase 0 prototypes and their go/no-go |
| Q74 | UI framework for the native app | GPUI, confirmed by the Phase 0 prototype; reopened by Q82 as a GPUI vs egui comparison |
| Q75 | Online's UI | Keep the web Studio (JS + WASM); re-evaluate GPUI web at the Phase 6 gate |
| Q76 | STEP without Python | cadrum over Open CASCADE |
| Q77 | SolidCraft and FreeCAD | Both kept as optional integrations; the main path stays cadrum / Open CASCADE. FreeCAD is kept because it is far more mature than SolidCraft (§5.1) |
| Q78 | Self-hosted edition | ~~Kept, rebuilt as one Rust program~~ — replaced by Q81 |
| Q79 | Python reference engine and tests | Freeze its results into reference files, then remove Python |
| Q80 | Platform order | macOS first, then Windows and Linux (they still compile from day one) |
| Q81 | Editions (replaces Q78) | Two editions: Online (Cloudflare) and the native app. Self-hosted is no longer an edition with its own server: only Online's static folder is offered for download, to put on any web server (no Docker or dedicated package, no separate Self-hosted release checks; at most one smoke that the folder works from a generic static server). Removing Self-hosted from the code is its own phase (Phase R) |
| Q82 | Toolkit comparison | Phase 0 builds the same prototype with egui/eframe (wgpu, optionally vello for 2D, as SolidCraft does with egui + winit + wgpu + vello) and on the web; the go/no-go compares GPUI and egui side by side: screenshots, smoothness, lines of code, build times, binary size, web maturity, API stability. Exact egui version pinned |

Further guidance from the user (9 December 2026):

- **Look and feel is a gate criterion.** The native app must look like a
  polished application (typography, spacing, light and dark theme, proper
  components such as gpui-component), not a technical demo. Phase 0's
  go/no-go judges visual quality explicitly, with screenshots side by side
  with today's web Studio.
- **Timing.** Phase 4 (the full native app) starts only when the product's
  features have stabilised; the shared Rust core is ported first.
- **iOS and iPadOS** come later, after macOS (GPUI has an iOS platform crate;
  eframe's iOS support is to be checked then). Until then iPad users use
  Online.

## Sources

1. docs.rs, `gpui` crate, 0.2.2 (22 Oct 2025): https://docs.rs/crate/gpui/latest
2. docs.rs, `gpui-pre`, 0.3.16 (7 Dec 2026): https://docs.rs/crate/gpui-pre/latest
3. GPUI Kit, getting started (checked 9 Dec 2026): https://gpui-kit.com/docs/getting-started/
4. Zed, `crates/gpui/Cargo.toml` on `main`: https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml
5. Zed repository, `crates/` (gpui_web commit history 26 Feb – 4 Dec 2026; `path_builder.rs`, `app.rs`, `examples/`): https://github.com/zed-industries/zed/tree/main/crates
6. Zed PR #46758, Linux renderer on wgpu (merged 13 Feb 2026): https://github.com/zed-industries/zed/pull/46758
7. Zed PR #56065, "gpui: Accesskit support" (27 May 2026): https://github.com/zed-industries/zed/pull/56065
8. longbridge/gpui-component, 0.13.0 (7 Dec 2026): https://github.com/longbridge/gpui-component · https://docs.rs/crate/gpui-component/latest
9. Loungy: https://github.com/MatthiasGrandl/Loungy
10. docs.rs, `gpui-pre-web` 0.3.3 (3 Sep 2026): https://docs.rs/crate/gpui-pre-web/0.3.3
11. Glass-HQ/gpui (community web fork): https://github.com/Glass-HQ/gpui
12. Tokio blog, "Announcing Topcoat" (22 Jul 2026): https://tokio.rs/blog/2026-07-22-announcing-topcoat
13. tokio-rs/topcoat: https://github.com/tokio-rs/topcoat
14. docs.rs, eframe 0.35: https://docs.rs/eframe/=0.35.0/
15. ricosjp/truck: https://github.com/ricosjp/truck
16. hannobraun/fornjot (archived 19 Jun 2026): https://github.com/hannobraun/fornjot
17. bschwind/opencascade-rs: https://github.com/bschwind/opencascade-rs
18. lzpel/cadrum: https://github.com/lzpel/cadrum
19. andymai/occt-wasm: https://github.com/andymai/occt-wasm
20. timschmidt/csgrs: https://github.com/timschmidt/csgrs
21. IxMilia/dxf-rs: https://github.com/IxMilia/dxf-rs
22. rusqlite: https://github.com/rusqlite/rusqlite
23. docs.rs, `rmcp` 3.12.1 (2 Dec 2026): https://docs.rs/crate/rmcp/latest
