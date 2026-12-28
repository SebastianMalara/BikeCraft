# U3 split plan: Progetto complete, in parallel

U3 in `docs/planning/ui-solidcraft-style.md` (§5): the Progetto tab reaches
Studio parity for editing. That means Componenti, Trasmissione (with the lab,
#183), Ciclista, Verifiche and Studi; the rest of Telaio and Tubi (Materiale,
the station-by-station Profile and bends editor, Special frames, Cable routing);
catalogs and the parts library; the bottom bar (history and key measurements);
about 40 BikeCraft icons; and the §3.7 checks on every tab.

The work is split into a small shared package 0 and six packages, P1 to P6.
Each package owns its own files, so they can be built at the same time on top
of branch `ghostex/u2-progetto-core-egui`.

## Package 0: shared pieces (done, commit "egui app U3 package 0")

Package 0 is implemented and committed on this branch. It changed only two
things users can see: the live Telaio and Tubi commands lost a stale "U2"
phase tooltip, and two new commands (Pump and Pedals, below) appear with a
"U3" badge. All 76 app tests pass, and clippy is clean on native and wasm.

- **Per-tab panel registry.** `app/src/forms.rs` became `app/src/forms/`:
  - `mod.rs` holds the model (`Field`, `Kind`, `Form`, `Ctx`, `Draft`) and the
    registry.
  - There is one module per ribbon tab: `telaio.rs`, `tubi.rs`,
    `componenti.rs`, `trasmissione.rs`, `ciclista.rs`, `verifiche.rs` and
    `studi.rs`.
  - Each module exports `PANELS: &[Panel]`. Each `Panel` holds:
    - `cmd`: the command id;
    - `frame_lock`: whether the frame lock freezes its geometry fields;
    - `build(&Ctx) -> Form`;
    - `apply(&Draft) -> Outcome`;
    - `instant(app, key, value) -> Outcome`;
    - `action(app, key) -> Outcome`.

    `Outcome` is `Result<Option<new document>, message>`. Every
    `Some(document)` becomes exactly one undo step, with the changed letters as
    its history detail.
  - A command shows as live, with no "U3" badge, as soon as its row is in a
    `PANELS` table (`Command::phase()` asks the registry). The ribbon, search,
    menus and the ergonomics test `every_form_panel_keeps_the_rules` pick up
    new panels with no other edit.
  - Each module also exports `tree(app) -> Vec<TreeGroup>`. These are the
    groups it adds to the project tree; clicking a row opens `cmd` with its
    selector values. The "components (U3)" placeholder stays until
    `componenti::tree` returns something.
- **UI files split out of `workspace.rs`:**
  - `form_ui.rs`: drawing a form panel, the primary and one-reading forms, and
    `content_height`;
  - `tree.rs`: the project tree;
  - `bottom.rs`: the bottom bar.
- **New form kinds:**
  - `Kind::Table { columns, rows }`, drawn as a striped grid that scrolls
    sideways. It holds results such as the gear table, check reports and the
    mass list.
  - `Form.window`: the panel asks to open as a §3.7 window. It still draws in
    the side panel until P5 adds the window host, so no package waits on P5.
- **Engine helpers.** Packages never edit `engine.rs`:
  - `Engine::geometry_edit(document, scene, changes, frame, extra)` sends
    `project.geometry` with Studio's extra payload keys. These are
    `wheel_changes`, `front_end_changes`, `seating_changes`,
    `drivetrain_changes`, `brake_changes`, `mass_properties_changes` and
    `ground_targets`, all as in Studio's `previewPayload` in `studio.js`.
  - `Engine::operation(op, payload)` runs any other core operation:
    `assembly.*`, `component.*`, `project.fit`, `project.rider`,
    `project.steering`, and so on.
  - `scene()` keeps every preview key (brakes, drivetrain, fenders,
    front_end, mass_properties, seating, …). Panels read their current
    values from the scene, the same way Studio does.
  - The drawing parses component nodes (`Node.component`,
    `Drawing.component_nodes`).
- **View switches:** `Settings.flags: BTreeMap<String, bool>`, for example
  `show_rider`. Packages never add fields to `Settings`.
- **Translations:**
  - Each package has its own `assets/i18n/shell-<group>.json`, with the same
    shape as `shell.json`.
  - All the files are merged at load. A key that appears in two files fails
    the tests.
  - The font-subset test reads every file.
- **Command table:** Package 0 added the two commands the plan lists but the
  table lacked, Pump (Accessori) and Pedals (Trasmissione), with their labels.
  No package needs to edit `commands.rs` for a new command.

## Step 0.1: sync with `origin/main` (done, merge commit "Merge origin/main (v1.6.0)")

`origin/main` (v1.6.0 plus 4 commits, `9fe4ed4f`) is merged into this branch,
with no conflicts. The Studio messages are re-ported (4 897 keys, 117 new,
none removed); tests, clippy, the host round-trip and the web build pass; the
wasm is 15.64 MB raw, 3.57 MB brotli (+0.08 MB brotli). The notes below say
why the sync was needed.

The branch was 70 commits behind `origin/main`, which holds v1.6.0.

v1.6 changes inputs that U3 parity depends on:
- the per-node sections and material in `tubing.rs` and Studio's
  `tube-sections.js`, for P1;
- the drivetrain lab (`drivetrain_lab.rs`, `drivetrain_catalog.rs`) and its
  Studio side, for P3;
- `component_export.rs` and `projects.rs`;
- `catalog.json`, which grew by about 110k lines;
- Studio's message tables.

Before the packages start, `origin/main` should be merged into this branch:
1. Add new Studio messages to `studio.<lang>.json` by hand (the port script is retired).
2. Re-run the app tests, both clippy runs, the host round-trip and the web
   build.
3. Record the new wasm size. The larger catalogue is the main risk to the
   size budget; if it grows too much, load the catalogue lazily on the web.

P2, P4, P5 and P6 could start without the merge. P1 (Materiale) and P3 (lab)
need it.

## Rules for every package

- **Branching.** Branch from this branch after step 0.1. Work in your own
  worktree with your own `CARGO_TARGET_DIR`, and run no more than two Rust
  builds at once across the swarm.
- **Shared files are frozen.** Only package 0's owner edits these:
  - `app.rs`, `engine.rs`, `forms/mod.rs`, `settings.rs`, `i18n.rs`,
    `commands.rs` and `assets/i18n/shell.json`;
  - `tree.rs`;
  - `form_ui.rs`, except P5;
  - `workspace.rs` and `bottom.rs`, except P6;
  - `README.md`;
  - the crates outside `apps/bikecraft-egui/`.

  If a package needs a change in one of these files, it says so in its
  report. The change lands as a small package-0 follow-up; the package does
  not make it itself.
- **No Studio or core changes.** Do not touch the JS Studio, `static_demo`,
  the Online and Self-hosted editions, `examples/` or the Python package. If
  a package finds a gap in the core, it reports it; it does not work around
  it.
- **Edits go through the core, the same way Studio sends them.** Use the same
  operation and the same payload keys that Studio's module sends; cite the
  Studio function in a comment. One Apply, one instant change or one button
  press makes one undo step.
- **Labels.**
  - Use Studio's own message keys (`ctx.t("…")`) wherever Studio has the text.
  - New keys go in the package's own `shell-<group>.json`, in all six
    languages.
  - No text is hard-coded.
- **Panel size.** Panels keep §3.7: width 248–360, rows 28 pt, and no text
  truncated without a tooltip. Long results go in a `Kind::Table`, or in a
  window (`form.window = true`).
- **Tests.** Each package's tests go in its own file:
  `app/tests/<group>.rs`. Screenshots are written only when `BIKECRAFT_SHOTS`
  is set, like `u2c_screenshots`.

### Acceptance tests (all packages)

1. Every new panel builds on every openable file in `examples/`. Every number
   it shows parses back. Letters are unique.
   `every_panel_builds_on_every_openable_example` already loops over
   `forms::commands()`, so new panels are covered once registered.
2. Every new panel draws at UI scale 100 % and 150 %, light and dark, inside
   the §3.7 limits. `every_panel_draws` and the ergonomics check
   `every_form_panel_keeps_the_rules` cover this automatically.
3. Parity: for at least one edit per panel, the operation and payload are the
   ones Studio sends for the same change. The resulting document matches the
   one the core returns for Studio's payload.
4. One edit is one undo step: undo restores the previous document byte for
   byte, and redo brings the edit back.
5. Errors from the core show in the panel and leave the document unchanged.
6. Light and dark screenshots of every panel at 1440 × 900, attached to the
   package's report.
7. `cargo test --workspace` passes, and clippy is clean on native
   (`--workspace --all-targets -D warnings`) and wasm
   (`-p bikecraft-egui --target wasm32-unknown-unknown -D warnings`).
   The web build still loads.
8. The host round-trip is unchanged: the root-workspace tests of the shared
   crates stay green.

## P1: Telaio and Tubi, the rest

**Difficulty:** hard (the station editor and Materiale).

**Goal.** Finish the two U2 tabs:
- **Materiale (#181):** sections at nodes and per-tube material, from 1.6's
  `tube-sections.js` and the mass records' material in `studio.js` (~2856).
- **Profile and bends:** the station-by-station editor. It follows Studio's
  `sectionFields`, `tubeStationRow`, `tubeDraft` and `applyTubeDraft`
  (`studio.js` 3659–3830). It shows one row per station (position, outer size,
  wall, ovalisation), can add and remove stations, and applies as one edit.
  This replaces today's start/end-only profile fields.
- **Special frames:** `project.special_frame.catalog/resolve/apply`, plus
  `special-frames.js`, `topology-preset-ui.js` and `step-through.js`.
- **Cable routing:** `cables.js`, `boss-access.js` and `cable-steering.js`,
  through `assembly.cables`, `project.boss_access` and
  `project.cable_steering`.
- Miters stay in U4.

**Owns:**
- `app/src/forms/telaio.rs`
- `app/src/forms/tubi.rs`
- `app/assets/i18n/shell-telaio.json`
- `app/tests/telaio.rs`
- `app/tests/forms.rs`, its existing U2c tests only

**Must not touch:** the frozen files above, and the other `forms/*.rs`
modules.

**Depends on:**
- step 0.1, for the 1.6 sections and material;
- `Kind::Table`, for the station rows, if a grid fits better than one field
  per value;
- `Engine::operation`.

**Acceptance tests (besides the common ones):**
- The station editor round-trips Studio's `tubeDraft`: editing one station
  changes only that station.
- Adding and removing stations keeps the tube's ends.
- Material changes update the mass reading.
- Each special frame preset applies and the drawing solves.
- The cable routing applies.

## P2: Componenti, catalog and parts library

**Difficulty:** hard (breadth, plus the catalog and library flows).

**Goal.** All of Componenti:
- **Avantreno:** fork, headset, stem and handlebar, via
  `geometry_edit(.., extra = front_end_changes)`.
- **Seduta:** saddle and seatpost, via `seating_changes`.
- **Wheels:** via `wheel_changes`, including the front and rear selector.
- **Brakes:** via `brake_changes`.
- **Accessori:** bottles, fenders, pump, rack and bags. These use
  `assembly.accessories`, `assembly.fenders`, `assembly.pump`,
  `assembly.rack` and `assembly.cargo`, with Studio's `accessories.js`,
  `fenders.js`, `pump.js`, `rack.js`, `cargo.js` and `front-cargo.js`.
- **Catalogo:**
  - From catalog: `component.catalog_apply`, `component-catalog.js`.
  - Parts library: `component.library`, `component.place` and
    `component.extract`, `component-library.js`.

  Both open as windows (`form.window = true`).
- **Inspector:** `component.inspect` and `component.validate` in each
  component panel, as in `component-inspector.js` and
  `compact-part-card.js`.
- **Tree:** the Components group in `componenti::tree`. It lists one row per
  present component with its reading (for example "Fork · 410 mm"), and a row
  opens its panel with the right selector.

**Owns:**
- `app/src/forms/componenti.rs`
- `app/assets/i18n/shell-componenti.json`
- `app/tests/componenti.rs`

**Must not touch:** the frozen files, and the other `forms/*.rs` modules.
Drawing the component nodes belongs to P6.

**Depends on:**
- `Engine::geometry_edit` with `extra`, and `Engine::operation`;
- the scene's `front_end`, `seating`, `brakes`, `fenders`, `rack`, `pump`,
  `cargo` and `accessories` previews;
- `TreeGroup`;
- `Form.window`, which works in the panel until P5 lands.

**Acceptance tests (besides the common ones):**
- For each payload kind (front end, seating, wheels, brakes), one edit sends
  the same key and value Studio's `previewPayload` builds.
- A catalog part applies and is undone in one step.
- A library part places and extracts.
- The Components tree group matches the components in the scene.

## P3: Trasmissione, with the lab

**Difficulty:** hard (wizard, lab and gear table).

**Goal.** All of Trasmissione:
- **Configure:** the wizard (`drivetrain-wizard.js`, `drive-sizing.js`), as a
  window.
- **Chainrings and cogs, Cranks, Chain or belt, Chainline, Derailleurs and
  Pedals:** via `drivetrain_changes`, following `drivetrain-grid*.js`,
  `front-derailleur.js` and `rear-derailleur.js`.
- **Lab (#183):** from 1.6's `drivetrain-lab.js` and the core
  `drivetrain_lab.rs`, as a window. The #183 epic is still open, so match
  what 1.6 ships, no more.
- **Gear table:** a `Kind::Table`, ratios and development by gear.
- **Compatibility:** the core's checks, shown as a table of problems.
- **Tree:** a Drivetrain group in `trasmissione::tree`, with one row per
  chainring, cassette, crank and chain.

**Owns:**
- `app/src/forms/trasmissione.rs`
- `app/assets/i18n/shell-trasmissione.json`
- `app/tests/trasmissione.rs`

**Must not touch:** the frozen files, and the other `forms/*.rs` modules.

**Depends on:**
- step 0.1, for the lab and the 1.6 drivetrain catalogue;
- `geometry_edit` with `drivetrain_changes`, and `Engine::operation`;
- `Kind::Table` and `Form.window`.

**Acceptance tests (besides the common ones):**
- The wizard's result equals Studio's for the same answers.
- Editing a chainring changes the gear table.
- The chainline value equals the scene's.
- A known incompatible setup shows its problems.
- The lab opens on every example and returns 1.6's numbers.

## P4: Ciclista and Verifiche

**Difficulty:** hard (fit and the check reports).

**Goal:**
- **Ciclista:**
  - Profile, Posture and pedalling, and Shoes and cleats: `project.rider` and
    `assembly.rider`, with `rider.js`, `rider-profile.js`,
    `rider-anthropometry.js` and `pedal-fit.js`.
  - Assisted fit: `project.fit` and `project.fit.apply`, `fit.js`.
  - Show rider: `settings.flags["show_rider"]`. The rider outline on the
    drawing is drawn by P6, from the flag.
  - A Rider group in `ciclista::tree`.
- **Verifiche:**
  - Mass and loads (`mass-support.js`, `mass_properties_changes`);
  - Support tolerances;
  - Steering (`project.steering`);
  - Lean clearance (`project.lean`);
  - Fork travel (`project.fork_travel`, `project.fork_steering_envelope`);
  - UCI (`project.uci`);
  - Project checks (the `project_review` and `constraints` previews);
  - Connections report (`project.connectivity`).

  Results show as `Kind::Table` with pass and fail per row. Long reports open
  as windows.

**Owns:**
- `app/src/forms/ciclista.rs`
- `app/src/forms/verifiche.rs`
- `app/assets/i18n/shell-ciclista.json` (Verifiche keys go here too)
- `app/tests/ciclista.rs`
- `app/tests/verifiche.rs`

**Must not touch:** the frozen files, and the other `forms/*.rs` modules.

**Depends on:**
- `Engine::operation`, and `geometry_edit` with `mass_properties_changes`;
- `settings.flags`, `Kind::Table` and `Form.window`.

**Acceptance tests (besides the common ones):**
- Assisted fit proposes, then applies in one step, and the result equals
  Studio's.
- Each check's table matches the core's report on two examples, including at
  least one failing row.
- Toggling Show rider changes only the flag, not the document, and makes no
  undo step.

## P5: Studi and the window host

**Difficulty:** hard.

**Goal:**
- **Window host.** In `form_ui.rs`, a form with `window = true` opens as a
  §3.7 window: width 720 (560–960), at most 85 % of the window, centred, with
  the same footer (Apply and Cancel); Esc means Cancel. There is one window
  at a time, and it replaces the side panel's content while it is open.
- **Studies:**
  - Long John: `project.bakfiets`, `bakfiets.js`;
  - Longtail: `project.longtail` and `project.longtail.apply`,
    `longtail*.js`;
  - Tandem: `project.tandem`, `tandem.js`;
  - Power unit and gearbox: `project.power_unit`, `power-unit.js`;
  - Beam: `beam-study.js`.

  Each is a window with its inputs and a `Kind::Table` of results; "Apply to
  project" makes one undo step where Studio has one.

**Owns:**
- `app/src/forms/studi.rs`
- `app/src/form_ui.rs` (the window host only)
- `app/assets/i18n/shell-studi.json`
- `app/tests/studi.rs`

**Must not touch:** the other frozen files, and the other `forms/*.rs`
modules.

**Depends on:** `Form.window`, `Kind::Table` and `Engine::operation`.

**Acceptance tests (besides the common ones):**
- Every `window = true` form, from any package, opens as a window within the
  §3.7 limits at 1280 × 800 and 1920 × 1080, scale 100 % and 150 %.
- Esc cancels.
- The view does not move.
- Each study returns Studio's numbers on its example.
- Longtail apply is one undo step.

Land P5 early. The other packages' windows then show up as windows when they
merge.

## P6: Drawing nodes, bottom bar and icons

**Difficulty:** hard for the component nodes, simple for the bottom bar and
the icons.

**Goal:**
- **Component nodes on the side drawing:**
  - Draw them from `Drawing.component_nodes`: at least fork, headset and
    wheels, plus whatever else the core marks with `component`.
  - They are draggable where Studio allows it: `drawing-handles.js`,
    `direct-edit-messages.js` and `Engine::move_node`.
  - Hover shows a tooltip.
  - A click opens the matching Componenti panel. The table from the node's
    `component` to a command id and selector lives in `workspace.rs`.
  - The rider outline is drawn when `settings.flags["show_rider"]` is on.
- **Bottom bar:** history plus key measurements. It is 32 pt collapsed and
  opens into tables (history list, measurement table) up to 35 % of the work
  area (§3.7).
- **Icons:** about 40 BikeCraft icons (Q88) in `kit/assets/icons` and
  `kit/src/icons.rs`. They replace the stand-ins (`bike`, `spline`, `cog`, …)
  in the icon column of `commands.rs`. This is the only edit in
  `commands.rs`, and it is allowed for P6.

**Owns:**
- `app/src/workspace.rs`
- `app/src/bottom.rs`
- the `kit/` icon files
- the icon column of `app/src/commands.rs`
- `app/assets/i18n/shell-vista.json`
- `app/tests/drawing.rs`
- `app/tests/vista.rs`

**Must not touch:** the other frozen files, and every `forms/*.rs` module.

**Depends on:**
- `Drawing.component_nodes` and `settings.flags`;
- P2's panels for the click target. Until P2 merges, the click opens the
  command, which still shows its "U3" badge.

**Acceptance tests (besides the common ones):**
- Component nodes draw on every example.
- Dragging a node is one undo step and matches Studio's move.
- Clicking a node opens its panel.
- The bottom bar opens and closes without moving the view (§3.7 rule 2).
- Every command's icon exists in the kit (`ids_are_unique_and_icons_labels_exist`).
- Icons are legible at 16 and 20 pt, light and dark.

## Order and merging

1. Step 0.1 (sync with 1.6), once the coordinator agrees.
2. P1 to P6 in parallel. Merge P5 first if it is ready; any order works, since
   the files are disjoint.
3. After each merge, the P0 owner runs the full suite, updates `README.md`
   (layout and U3 measurements) and makes any shared-file follow-ups the
   packages asked for.
4. The U3 gate (§3.7 checks on every tab):
   - the ergonomics screenshots at the six sizes;
   - the timed walk-throughs, including "swap a tube section" and "set up the
     drivetrain";
   - a web build and browser smoke;
   - one Live page with light and dark screenshots.
