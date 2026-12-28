# New BikeCraft UI in the style of SolidCraft (egui): study and plan

Status: decided 9 December 2026 (Q83–Q92 answered, §7). Plan only: nothing
here changes the product, and implementation does not start before the
outcome of Rust plan Phase 0 (egui prototype and cadrum STEP prototype).
Decision page (Italian): Live page `bikecraft-rust/ui`.

Builds on `docs/planning/full-rust-native.md` (the Rust plan). The user has
since decided: **egui only, for both the native app and Online
(WebAssembly), one UI everywhere**, as SolidCraft does. That replaces the
GPUI branch of Q74/Q82 and the "keep the JS Studio on Online" part of Q75;
Phase 0's egui prototype (`prototypes/egui`, eframe 0.38, branch
`ghostex/804b99cd`) stays the technical base and is not duplicated here.

Sources read:

- SolidCraft 0.59.0 installed app, walked on 9 December 2026 (Start page,
  Design and Drawing workspaces, a command panel, Preferences, Appearance).
- SolidCraft source at commit `2d0d3d4b` (9 Dec 2026),
  github.com/tangency-labs/solidcraft: `crates/ui-egui`, `crates/ui-kit`,
  `crates/theme`, `crates/look`, `docs/ui-kit.md`,
  `docs/design/ui-architecture.md`, licence files.
- Today's Studio: branch `ghostex/studio-branch-previews` (worktree
  `BikeCraft-baf5d260`, HEAD `c547e136`) plus the feature branches for #175,
  #181, #182 and #183.

## 1. SolidCraft UI anatomy

From top to bottom, in a 1650 × 962 window:

| Area | What it is | Source |
| --- | --- | --- |
| Application bar (dark, ~30 pt) | Brand, Home, File menu, Save, Undo, Redo, document tabs with `+`, then search, feedback, Settings, Help, version | `ui-kit/src/app_bar.rs` (`AppBar`), `ui-egui/src/toolbar.rs::app_bar` |
| Workspace tile | Big icon + workspace name + "Workspace ⌄". Opens a menu: Design ("Sketch, model, assemble and inspect"), Drawing ("2D drawings with views, dimensions and title blocks"), Render. Each entry lists its tabs and has a coloured stripe | `ui-egui/src/workspace.rs` |
| Ribbon | One row of tabs for the active workspace (Design: Model, Surface, Assemble, Insert, Inspect, Annotate, Manage, View, + specialty tabs; Drawing: Layout, Annotate, Parts & Tables, Review). Under it, commands as 24 pt icon + label, in named groups whose caption opens a drop-down with the rest. "Search commands (S)" at the right | `ui-kit/src/ribbon.rs`, `workspace.rs` (`TABS`, `DRAWING_TABS`, `SECTIONS`, `visible_tabs()`) |
| Browser (left, floating card) | Tree of the document with disclosure chevrons, icons and eye toggles; header with search, `⋯`, collapse | `ui-egui/src/browser.rs`, `ui-kit/src/tree.rs` |
| Viewport | Gradient background, grid, view compass top-right, floating view bar bottom-centre (orbit, pan, zoom, fit, look at, home, visual style) | `viewport.rs`, `ui-kit/src/nav_bar.rs`, `view_compass.rs` |
| Command panel (right, floating card) | Opens with a command: title with icon and ×, label–field rows (selection field, drop-downs, length fields with units), collapsible "OPTIONS", Name, footer Cancel · Apply · Done | `ui-egui/src/dialogs*.rs`, `tool_form/`, `ui-kit/src/panel.rs` |
| History bar (bottom) | Playback controls and a strip of feature chips with a rollback marker | `timeline.rs`, `ui-kit/src/history_bar.rs` |
| Start page | Replaces the work area under the app bar. Blue left rail (Back to <doc> Esc; Start, New ⌘N, Open ⌘O, Recover; Save, Save As, Export, Properties; Preferences ⌘,, Keyboard shortcuts, Crash reports, About). Main area: "Start", tiles for New/Open/Import, Recent (thumbnail, name, path, date, kind), Samples | `ui-egui/src/home.rs`, `ui-kit/src/start_page.rs`, `file_view.rs` |
| Preferences | Modal window with search (⌘F), grouped page list (General; Look: Appearance, Layout, Graphics; Work: Design, Security, Sketch, Tools; Input: Navigation, 3D mouse, Pen & Touch, Shortcuts; Extend: Assistant, Plugins, Privacy), profile picker, uppercase collapsible sections, label left / control right, footer Restore page defaults · Cancel · Apply · OK | `ui-egui/src/prefs.rs`, `ui-kit/src/prefs_window.rs` |
| Appearance | 27 themes, "One theme / Follow system", day and night theme cards, filters, accent swatches, viewport background, interface font | `ui-kit/src/theme_files.rs`, `crates/look/themes/*.json` |

Design tokens (`crates/theme/src/palettes.rs`):

| Token | Light | Dark |
| --- | --- | --- |
| app bar | `#343840` | `#1c1f26` |
| toolbar / panel | `#f6f7f9` / `#fafbfc` | `#272b34` |
| border | `#d0d4dc` | `#3f4552` |
| text / dim | `#262a32` / `#6e7480` | `#dee2e8` / `#949ba8` |
| accent / soft | `#2678da` / `#d6e6fa` | `#3a88ee` / `#2a466e` |
| viewport | `#f0f3f7` → `#cbd2dd` | `#2e3440` |

Radii 4/6/8/10 pt, controls 28 pt high, form card 264 pt wide, body text
12 pt, ribbon buttons 54–76 pt wide. Font IBM Plex Sans (400–700) and IBM
Plex Mono, embedded.

How the context-dependent toolbar works: commands are static specs
(`CommandSpec`: id, label, tab, panel, icon, shortcut, `enabled(&Session)`);
the ribbon layout is plain data (`SECTIONS`: ordered command ids per tab and
group, with a "promoted" count; `TAB_ACCENTS`); `visible_tabs(app)` returns
the tabs for the active workspace plus a contextual tab (Sketch) while one is
being edited. Groups shrink automatically when space runs out (narrower
buttons, then collapsed, then a » menu).

## 2. Today's BikeCraft Studio, in numbers

- Shell: dark top bar (brand, Go to a task, Preferences), project bar (New,
  Wizard, Open JSON, Import geometry, Import, Save JSON, Generate 3D, ?),
  component strip with **18 floating palettes in 4 families** (Frame;
  Steering and seating; Wheels and drivetrain; Equipment and project), board
  header with **4 view tabs** (Side, Chainstay plane, Seatstay plane, Cockpit
  plan) + Rider, 2 popovers (Zoom and pan, Visible parts), 4 board actions +
  More, the 2D drawing, and the collapsible **"Measurements and results"**
  bottom bar.
- About **58 modal dialogs** (editors, studies, exports).
- Missing compared with SolidCraft: recent files, autosave, theme switch,
  About, command search (the closest is "Go to a task").
- Pending features on their own branches: #175 component-only exports,
  #181 user tube sections and per-tube material, #182 metal starters,
  #183 drivetrain lab (Alfine 11 cable sequence).

## 3. Proposed information architecture

Decided split (Q83 "two levels"): three **workspaces**, each with its own tabs, as
SolidCraft does. Every function of today's Studio has a home; the table maps
palettes and dialogs to tabs and ribbon groups.

### 3.1 Workspace "Progetto" (project) — the main editor

Centre: the 2D side drawing with draggable dimension lanes and direct editing
(today's drawing, from `bikecraft-presentation`). Left: the project tree.
Right: the parameter panel with its lettered schematic.

| Tab | Ribbon groups → commands | Today |
| --- | --- | --- |
| Telaio (Frame) | Geometria: Primary dimensions, Rear, References · Forma: Topology presets, Special frames, Add tube · Vincoli: Lock frame, Solve modes · Dati: Import geometry, Dimension sources | Primary dimensions, Topology and special frames, Lock frame, Import geometry, frame evidence |
| Tubi (Tubes) | Tubi: catalog pickers, Profile and bends, Sections (#181), Sleeves · Carro: Seatstays, Chainstays, Rear triangle · Materiale (#181) · Officina links: Miters, Cable routing | Tubes and construction, Seatstays, Chainstays, Tube profile, Configure rear triangle |
| Componenti (Components) | Avantreno: Fork, Headset, Stem, Handlebar · Seduta: Saddle, Seatpost · Ruote e freni: Wheels, Brakes · Accessori: Bottles, Fenders, Pump, Rack, Bags and loads · Catalogo: From catalog, Parts library | 11 component palettes, component catalog, parts library |
| Trasmissione (Drivetrain) | Impianto: Configure (wizard), Chainrings and cogs, Cranks · Trasmissione: Chain or belt, Chainline, Derailleurs, Pedals · Laboratorio: Lab (#183), Gear table · Verifica: Compatibility | Cranks and drivetrain palette, drivetrain wizard, drivetrain lab |
| Ciclista (Rider) | Profile, Posture and pedalling, Shoes and cleats, Assisted fit, Show rider | Rider palette and dialogs |
| Verifiche (Checks) | Mass and loads, Support tolerances, Steering, Lean clearance, UCI, Fork travel, Project checks, Connections report | Mass palette, study dialogs, project checks |
| Studi (Studies) | Tandem, Long John, Longtail, Power unit and gearbox, Beam | Special-frame studies |

Project-level commands live on the Start page and in the File menu: New,
Wizard, Templates, Use variant, Open, Import (`.bcad`, CSV, geometry
calculator, share link), Save, Save as, Project archive and revisions,
Encrypted sharing, Colours and decals (also reachable from the 3D workspace).

### 3.2 Workspace "Disegno" (drawing and output)

Centre: the sheet (paper, title block, views). Same left tree (sheets and
their content) and right panel (sheet properties).

| Tab | Commands | Today |
| --- | --- | --- |
| Tavola (Sheet) | Paper and scale, Title block, Multi-project sheets | Scaled drawing sheet |
| Viste (Views) | Side, Chainstay plane, Seatstay plane, Cockpit plan, Separate window | Board view tabs, Open separate view |
| Quote e note (Dimensions and notes) | Standard dimensions (16), Reset layout, Add dimension, Add note, Visible parts, Drawing settings | Drawing settings, Dimensions and notes, Visible parts |
| Confronta (Compare) | Against a revision, Against a photo, Deltas | Compare dialog |
| Officina (Workshop) | Cut list, Miter templates, CNC, Frame-bag template | Workshop and fabrication |
| Esporta (Export) | SVG, DXF, PNG/JPG, PDF, Construction table CSV, Components only (#175), BOM | Export drawing, sheet exports |

### 3.3 Workspace "3D"

Generate (cadrum STEP on native, optional SolidCraft and FreeCAD), View
(orbit, section, measure), Export (STEP, individual bodies #175, preview mesh,
reports), Appearance (colours and decals). On Online the workspace shows the
preview mesh only when one exists; STEP stays native until cadrum's
WebAssembly build is proven (Rust plan §2.4). Decided (Q92): the 3D workspace
plus a 2D/3D switch in the view bar of Progetto, to glance at the frame in 3D
without changing workspace.

### 3.4 Panels, dimensions and drawing

- **Project tree (left).** Replaces the 18 launchers and the Visible parts
  popover: groups (Geometry, Tubes, Components, Drivetrain, Rider, Dimensions)
  with key values on the right and eye toggles for visibility. Clicking a row
  selects the part in the drawing and opens its panel.
- **Parameter panel (right, floating; Q85, sizing rules in §3.7).** SolidCraft's command panel,
  carrying BikeCraft's lettered schematic on top: letters A, B, C in the
  schematic match the fields; clicking a letter focuses its field (today's
  Primary dimensions behaviour). Footer Cancel · Apply · Done; Undo covers
  every Done.
- **Drawing.** Dimension lanes stay draggable; clicking a dimension opens the
  same panel on that field; dragging a node or a dimension value edits in
  place (today's direct editing and floating part card become the panel).
- **Bottom bar (Q86).** Left: history (undo steps as chips, as SolidCraft's
  History). Right: key measurements (wheelbase, trail, BB height) and a
  warnings count; it opens upward into today's "Measurements and results"
  tables.
- **Command search.** "Cerca comandi" (S) replaces "Go to a task" and indexes
  every command, tab and setting.
- **Dialogs.** Most of today's 58 dialogs become right-panel commands; the
  big ones (wizard, studies, compare, archive) open as SolidCraft-style
  windows.

### 3.5 Start page ("Inizio"; Q84 "as SolidCraft")

Rail: Back to <project> (Esc), Start, New ⌘N, Open ⌘O, Import, Recover;
Save, Save as, Export, Revisions; Settings ⌘,, Shortcuts, Guide, About.
Body: "New" tiles (Empty frame, With the wizard, Open…, Import…), "Recent"
(thumbnail of the side view, name, path, date, kind), "Starter projects"
(#182 metal starters plus today's presets). On Online, Recent lists projects
kept in browser storage (IndexedDB), and Open/Save use the browser file
dialogs.

### 3.6 Settings (themes: Q89)

SolidCraft's Preferences window with BikeCraft pages:

| Group | Pages |
| --- | --- |
| — | General: language (6), on startup, autosave, recovery, updates |
| Aspetto (Look) | Theme and fonts (light/dark/follow system, accent, larger text); Layout (panel positions, reset) |
| Lavoro (Work) | New projects (default preset, units, materials); Drawing and dimensions (arrow style, text height, decimals, lanes, default paper, projection, title block); Catalogs (tube, component and section catalogs, parts library); Export (defaults per format, dpi) |
| Input | Navigation (zoom and pan gestures); Shortcuts |
| Estendi (Extend) | CAD and STEP (native only: cadrum, FreeCAD and SolidCraft paths); Privacy |

Themes at 1.0: light and dark following the system, plus an accent colour
(Q89). More themes, custom accents and theme files are backlog item BC-023
(`BACKLOG.md`), after the 1.0 UI ships.

Persistence follows SolidCraft: one serde struct with defaults, stored by
eframe (`ron` file on native, `localStorage` on the web). Today's preferences
JSON import/export becomes "profiles".

### 3.7 Floating panels: size, position and docking rules

The user's condition on Q85: panel sizes must make sense and views must stay
ergonomic. These rules are part of the kit (U0) and of every screen.

**Sizes (logical points, at 100 % UI scale)**

| Panel | Default width | Min | Max | Height |
| --- | --- | --- | --- | --- |
| Project tree (left) | 240 | 200 | 320 | Fills the work area; scrolls inside |
| Parameter panel (right) | 280 | 248 | 360 | Fits its content up to 70 % of the work-area height, then scrolls; footer always visible |
| Lettered schematic in the panel | Panel width − 24 | — | — | 96–140 (keeps aspect ratio) |
| Windows (wizard, studies, compare, archive, Settings) | 720 | 560 | 960 | ≤ 85 % of the window, centred |
| Bottom bar | Full width | — | — | 32 collapsed; opens up to 35 % of the work area |

Label column 96–120 pt, value fields ≥ 96 pt with the unit inside, rows
28 pt (SolidCraft's dense form); text never truncated without a tooltip.

**Position and docking**

0. **Full-bleed canvas (user decision, 2026-12-09).** The drawing canvas, grid
   included, fills the whole work area edge to edge, between the ribbon and the
   status bar, with no inner sheet rectangle or frame. The grid runs on under
   the panels. The tree, the parameter panel, the 2D/3D switch and the opened
   bottom tables lie **over** the canvas (front layer, shadow, rounded corners,
   the theme's panel colour slightly translucent where it stays readable), as
   in SolidCraft.
1. Panels float **along the edges** of the work area, never over its centre:
   the tree anchors top-left, the parameter panel top-right, both 8 pt from
   the edges, under the ribbon and above the bottom bar.
2. **The view stays put.** Opening, closing, collapsing or widening a panel
   never pans or zooms the view (this replaces the earlier rule "the view pans
   and zooms out into the free area"). Only **Fit view** (⌘0, View menu, the
   button in the view bar) fits the frame's bounding box into the area the
   panels leave uncovered (24 pt margin); a new or opened project starts
   fitted the same way. Panels never cover the dimension being edited at the
   moment it is fitted.
3. **Minimum uncovered area.** At least 55 % of the work-area width stays
   uncovered by panels. Below that (narrow windows, tablets) the tree collapses
   to a 48 pt icon rail first, then the parameter panel docks as a sheet under
   the ribbon; never two panels side by side over the drawing.
4. **Collapsible.** Every panel has a collapse control (to its header, or to
   an icon rail for the tree) and a keyboard shortcut; Esc closes the
   parameter panel (= Cancel).
5. **Remembered.** Width, collapsed state and a user-moved position are
   remembered per workspace and per window size class (compact, regular,
   wide): on native in the settings file, on Online in browser storage.
   "Reset layout" in Settings → Layout restores the defaults.
6. **Draggable within limits.** Panels move by their header and snap to the
   left or right edge within 24 pt; they can never end up off-screen or partly
   outside the window, also after a window resize.
7. **One parameter panel at a time.** Opening another command replaces the
   panel's content (asking Apply/Cancel if changes are pending) instead of
   stacking panels as today's palettes do.

**Ergonomic checks (gate of U0, U2, U3, U4 and U5)**

- Screenshots at 1280 × 800, 1440 × 900, 1650 × 962 and 1920 × 1080 (native),
  and at 1024 × 768 and 1366 × 1024 (tablet, Online), light and dark: the
  whole frame and its active dimension lanes visible after Fit view with the
  tree and the parameter panel open; one shot with both panels at their
  maximum width and the drawing unchanged.
- Automated checks (egui_kittest): the canvas fills the work area; uncovered
  area ≥ 55 % of the work-area width; opening, closing and widening panels
  leaves the view unchanged; after Fit view no panel covers the frame or the
  edited dimension; no panel outside the window after a resize; remembered
  sizes restored.
- Timed task walk-throughs: change stack and reach, swap a tube section, set
  up the drivetrain, export a sheet; no step needs moving a panel by hand.
- The same rules hold at UI scale 100 %, 125 % and 150 %.

## 4. Reusing SolidCraft code

Licence facts (from `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`,
`LICENSE-BRAND`, `ATTRIBUTION.md`):

| Item | Licence | May we use it? |
| --- | --- | --- |
| All Rust code: `ui-kit`, `theme` (all token values), `look/src` (glyph and icon code, font loading), `ui-egui`, `panel-layout`, `window-gpu` | MIT OR Apache-2.0 | **Yes.** Keep "Copyright (c) 2026 SolidCraft contributors" and the licence text in our THIRD-PARTY notice; under Apache also mark changed files and carry the relevant `NOTICE` lines. Files have no per-file headers to keep |
| Built-in theme JSONs (`crates/look/themes`) | MIT OR Apache-2.0; palettes adapted from Nord, Catppuccin, Gruvbox, Solarized, etc. | Yes, crediting those palette authors too |
| Files adapted from CADCraft, VectorCraft, GridCraft (`ATTRIBUTION.md`) | MIT OR Apache-2.0 | Yes, same credit |
| Vendored egui 0.37 with ~50 patches | MIT OR Apache-2.0 | Yes, if we choose to vendor it |
| IBM Plex Sans / Mono | SIL OFL 1.1, reserved name "Plex" | Yes, unmodified, with the OFL text; a subset must be renamed |
| Interface icon SVGs (499 of 563 masters) | **SolidCraft Brand Licence** | **No** (written permission needed). The 64 MIT/Apache masters are allowed but mixing them invites confusion |
| Name, logo, app icon, `glyphs::brand_mark*` | Brand Licence; no trademark grant | **No.** We may write "UI derived from SolidCraft (MIT)" in About and NOTICE, nothing more |

Decided reuse (Q87 "chosen copy"): copy into a new crate `crates/bikecraft-ui-kit`
(MIT OR Apache, like BikeCraft):

1. `theme`: `Tokens`, `light()`/`dark()`, `visuals()`/`apply()`.
2. Widgets from `ui-kit/src`: `ribbon.rs`, `app_bar.rs` (tabs part),
   `start_page.rs` + `file_view.rs`, `prefs_window.rs`, `fields.rs`
   (`length_field`, `angle_field`, `number_field`, `dropdown`), `layout.rs`
   (`row`, `section`, `card_section`), `choice.rs` (`segmented`), `tree.rs`,
   `history_bar.rs`, `toast.rs`, `confirm.rs`, `menu.rs`, `search.rs`,
   `actions.rs` (footer buttons).
3. The pattern, not the code, for commands: a static command table
   (id, label, tab, group, icon, shortcut, enabled) plus layout tables per
   workspace and a `visible_tabs()` function.

Not copied: `ui-egui` itself (706k lines, CAD-specific), `ui-registry`,
`ui-text`, `panel-layout` (dock/float of every panel; BikeCraft needs fixed
positions first), the own winit runner (`window-gpu`; eframe is enough until
pop-out windows are needed), icons, brand.

Icons (Q88 "open set, then ours"): an open set first (Lucide, ISC; or Tabler, MIT), drawn through
the kit's host-supplied `IconSet`, then about 40 BikeCraft-specific icons
(tubes, dimensions, fork, dropouts, drivetrain, rider, sheet) drawn in the
same two-tone role style.

## 5. Implementation phases

On top of the Rust plan; sizes as there (S ≤ 1 week, M 2–4 weeks, L 1–3
months). U-phases replace Phase 4 (native app) and Phase 6 (web gate) of the
Rust plan, because one egui UI now serves both editions.

| Phase | Content | Size | Depends on | Ships |
| --- | --- | --- | --- | --- |
| U0. Kit | `bikecraft-ui-kit` with SolidCraft theme, tokens, fonts and the widgets of §4, ported to the egui version pinned by Phase 0 (0.38); the panel rules of §3.7; a gallery binary for native and web; NOTICE/THIRD-PARTY entries; first open icon set | M | Phase 0 outcome (egui prototype and cadrum) | Screenshots side by side with SolidCraft (visual gate) and the §3.7 checks on the gallery |
| U1. Shell | App bar with document tabs, Start page, workspace tile and ribbon from command tables, command search, Settings window with persistence, toasts, light/dark/follow system, 6 languages wired (message tables ported from JS) | M | U0 | Internal preview, native + web |
| U2. Progetto core | Project tree, side drawing from `bikecraft-presentation` with dimension lanes and direct edit, parameter panel with lettered schematics, undo/redo, open/save/import, Telaio and Tubi tabs | L | U1, Rust plan Phase 1 (`bikecraft-host`) | First usable alpha; passes the §3.7 checks |
| U3. Progetto complete | Componenti, Trasmissione (incl. lab #183), Ciclista, Verifiche, Studi; catalogs and parts library; bottom bar (history + key measurements); ~40 BikeCraft icons | L | U2 | Feature parity for editing; §3.7 checks on every tab |
| U4. Disegno and 3D | Sheet editor, views, dimensions and notes, compare, workshop, all exports (incl. #175); 3D workspace with preview mesh, section, measure, and the 2D/3D switch in Progetto; STEP on native | L | U2, Rust plan Phase 3 for STEP | Parity for output; §3.7 checks with the sheet and the 3D view |
| U5. Quality | Keyboard and AccessKit, IME and text input on web, UI scale 100–150 %, tablet layout and the phone open/view/export page (Q91), autosave and recovery, performance (start time, wasm size), test suite on `egui_kittest` replacing the DOM Playwright smokes, including the §3.7 automated checks | M | U3, U4 | Release candidate |
| U6. Switch | Online moves to the egui build when parity with today's Studio is reached (Q90); the JS Studio and `the retired Online adapter` adapters are retired; native app signed (Rust plan Phase 5) | S–M | U5 | One UI on both editions |

Total ≈ 4–6 months of agent-assisted work, the same envelope as the Rust
plan's Phase 4 (which now also covers Online). The order rule of the Rust plan
still holds: nothing starts before the Phase 0 outcome (egui prototype and
cadrum), and U2 onward starts when the product's features are stable.

## 6. Risks

1. **Online becomes a canvas.** egui draws everything on one WebGPU/WebGL2
   canvas: no browser find, text selection or page zoom; screen-reader support
   on the web is weaker than the DOM; the 390 px and 200 % smokes no longer
   apply as they are. Mitigation (Q91): the full app from tablet width, a
   simple open/view/export page on phones; AccessKit on native, our own UI scale setting.
2. **Tests.** 106 Playwright smokes drive the DOM and cannot see inside a
   canvas. They must be rewritten with `egui_kittest` (and a few pixel smokes
   in the browser). Budgeted inside U5 but larger than it looks.
3. **egui version drift.** SolidCraft runs a vendored egui 0.37 with ~50
   patches; Phase 0 pins 0.38. Copied widgets may rely on those patches
   (text rasterising, tooltips). Mitigation: port widget by widget in U0 and
   check each in the gallery; vendor egui only if a patch proves essential.
4. **Size and start time on the web.** egui + wgpu + fonts + the core in one
   wasm will be several MB; first paint must stay acceptable on Cloudflare.
   Measure in U1; split fonts (CJK on demand, as SolidCraft does).
5. **Scope.** 18 palettes and ~58 dialogs of behaviour to re-host; the
   six-language message tables (~23k lines of JS) must move to Rust.
6. **Icons.** We cannot ship SolidCraft's icons; an open set looks generic
   until the ~40 BikeCraft icons land in U3 (Q88).
9. **Panel ergonomics.** Floating panels can hide the drawing on smaller
   screens; §3.7 sets the limits and the checks that gate U0 and U2–U5.
7. **Moving target.** SolidCraft changes weekly. We copy once at a known
   commit (`2d0d3d4b`) and pull improvements on purpose, never automatically.
8. **Two UIs during the transition.** Until U6 the JS Studio stays the
   reference on Online; every feature added meanwhile must be done twice or
   frozen.

## 7. Decisions (answered 9 December 2026)

| Tag | Question | Decision | User note |
| --- | --- | --- | --- |
| Q83 | How to split contexts in the top bar | **Two levels**: workspaces (Progetto · Disegno · 3D) and the tabs of each, as SolidCraft | — |
| Q84 | Start page layout | **As SolidCraft**: New tiles, Recent, Starter projects | — |
| Q85 | Where parameters live | **Floating panel** on the right with the lettered schematic | "Watch the size of these panels; views must make sense and be ergonomic" → rules and checks in §3.7 |
| Q86 | Bottom bar | **History and measurements**: history on the left, key measurements and warnings on the right, opening upward | — |
| Q87 | How much SolidCraft code to copy | **Chosen copy**: theme and a dozen widgets, adapted to our egui, with attribution | — |
| Q88 | Icons | **Open set, then ours**: an open set now, ~40 BikeCraft icons in U3 | — |
| Q89 | Themes | **Light and dark** following the system, plus an accent colour | "OK to start, then put theme evolution in the backlog" → BC-023 in `BACKLOG.md` |
| Q90 | When Online switches to egui | **At parity** with today's Studio | — |
| Q91 | Phones on Online | **Tablet and up**: full app from tablet width; open, view and export on phones | — |
| Q92 | Where the 3D preview lives | **Workspace and switch**: its own 3D workspace plus a 2D/3D switch in the view bar | — |

Defaults taken without a question: IBM Plex Sans as the UI font (as
SolidCraft; OFL), eframe as the runner, workspace names Progetto · Disegno ·
3D.

Next step: none until the Phase 0 outcome of the Rust plan (egui prototype and
cadrum). If Phase 0 confirms egui, U0 starts with the kit and the §3.7 rules.
