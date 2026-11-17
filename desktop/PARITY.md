# Desktop: 1:1 parity with Studio and handover

Target, in the user's words: **"voglio 1:1"**. The native desktop editor must
offer everything the self-hosted Studio offers (`src/bikecraft/studio_assets/`
plus the Python host in `src/bikecraft/studio.py`): every tool, view, dialog,
wizard, import/export, sheet, special study, catalogue, archive and language.

The interface is native **egui**, with no web technology (confirmed by the user:
no WebView, no Qt). Translations come from Studio's own catalogue.

This file has three parts:

1. Inventory: Studio features and their status in the native app.
2. Proposed split into five parallel work areas.
3. Handover notes for an agent without previous context.

The inventory comes from `index.html` (dialogs, panels, controls),
`studio.js` (panel wiring, core calls), the module list in `studio_assets/` and
the routes in `studio.py`. It is complete at the level of dialogs and panel
sections. It does **not** list every field inside each section: before porting
a feature, read its JS module (named in the table) for the exact fields and
behaviour.

Status: **done** = same behaviour as Studio, **partial** = present but
reduced, **missing** = absent.

## Rules for every area

- **No GitHub Actions.** The repository is private and has no CI budget.
  `.github/workflows/desktop.yml` exists but must not be relied on or
  extended; it was never run. Linux and Windows builds need a local route
  (a Linux VM or container, a Windows machine); none exists yet.
- **No new HTTP for editing.** Edits and drawing use the Rust core linked
  into the app (`cx.project.edit(...)`). The bundled Python host is used only
  where Studio itself needs Python: CAD export, imports, archive and sharing,
  some study documents.
- **Same texts.** Use Studio's message keys through `cx.t(key)` /
  `cx.tr.f(key, values)`. Strings only the app needs go into
  `desktop/native/messages-native.json` with the `desktop.` prefix, in all six
  languages: the build fails if a language is missing.
- **Same files.** Projects are the same JSON as Studio, CLI and MCP.
- Do not edit Studio assets, `scripts/build_static_bundle.py` or the web
  workflow: another worker owns them. Report needed host changes first.
- No commit or push unless the coordinator asks.

## 1. Inventory

Updated against Studio at `origin/main` `0271a69` (PR #123 engine/UI fixes and
online edition), merged by `8fb3759`. Area numbers on new rows identify the
native owner; a merged core operation does not imply that its native UI exists.
Tandem/long-john active projects and material longtail projects have different
capabilities: only tandem/long john carry `special_frame` and lock ordinary tools.

### Shell, files, history, languages

| Studio feature | Where in Studio | Native | Needs |
| --- | --- | --- | --- |
| New project from preset (blank, road, gravel, rigid MTB, minivelo 406/451, longtail) with name | `#new-project` dialog, `project.new` | partial: preset only, no name field, no dialog | core |
| Open JSON, Save JSON | header buttons | done (native file dialogs; Save as too) | — |
| Unsaved-changes guard | `project.discardConfirm` | done (modal on New, Open, replace, close) | — |
| Undo/redo, 50 steps, gesture = one step | `#undo-edit`, `#redo-edit` | done | — |
| Project name field | `#field-name` in Progetto panel | missing | core (`project.geometry` name) |
| Status line with core errors and recovery | `#status`, `#retry-core`, `#geometry-recovery` | partial: status line only; no "go to field to correct" or "restore valid values" | — |
| Studio tasks dialog ("Vai a un’attività") | `#studio-tasks-dialog` | missing | `Request::Open` exists |
| Floating palettes, panel launcher dock | `palettes.js` | missing (egui side panel with collapsing sections instead) | — |
| Preferences: UI language, sheet language, start view, sheet defaults, import/export/reset | `#preferences-dialog`, `preferences.js` | partial: native picker, persistent validated Studio JSON, grid/text/start-view defaults; sheet defaults exposed, awaiting documents-area consumption | `I18n::set_language`, `Project::set_drawing_language` exist |
| Six languages (it, en, de, es, fr, pt) | `messages*.js`, `i18n.js` | done for the catalogue: Studio keys bundled at build time, including new special-frame, minivelo and automatic-brake texts | — |
| Project checks / review list | `#project-checks`, `#review-project-checks` | partial: findings listed in the Geometry panel | core `project_review` in preview |
| Online edition: local wizard/archive, CSV/BCAD imports and study documents on WASM | `static_demo/adapter.js`, `host-imports.js`, `host-studies.js` | n/a: browser edition; desktop uses the local host for the same flows | area 5 tracks host parity |
| Edition capability model (area 5): hide CAD/build/download/3D entry points when unavailable; gate study-document controls with an explanation | `studio.js` `applyHostCapabilities`, `studio.css` `[data-host-cad]`, bootstrap `capabilities` | partial: native host exposes full local capabilities; no native edition/capability presentation layer | absent declarations mean complete self-hosted/desktop service; online declares `cad: false`, `study_documents: true` |

### Drawing and documents (area 4)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Side view | `drawing-view.js` | done | core preview |
| Rear-triangle plan view | same | done | core preview |
| Cockpit plan view | same | done: mounted-front-end gate and core drawing tested; real window shows width/stem dimensions (`build/documents-parity/screenshots/cockpit.png`) | core preview |
| Rider view tab | `#open-rider-view` | partial: native drawing-bar button uses `rider.view`, forwards `Request::Open("rider")` and is disabled for applied special frames; area 2's rider panel/handler is still absent on this branch | area 2 rider |
| Zoom, pan, fit | `#drawing-view-tools` | done: cameras, pan/fit/scale math and unsmoothed Alt-wheel/pinch events tested; real window verified ±, fit, cross-view scale lock and camera restoration (`build/documents-parity/screenshots/camera-restored.png`); keyboard/drag interactions not manually exercised | — |
| Visible parts and saved visibility presets | `drawing-parts.js` | partial: all groups/parts, wheel details, frame/reset presets, separate plan/cockpit profiles and saved defaults implemented/tested; real-window proof in `build/documents-parity/screenshots/parts*.native.png`; canvas/export/detached filters compose with shared wheel/grid preferences without document edits. Component picking still reads the unfiltered shared preview; needs a coordinated display-projection contract before this row is done | core `preview_switchable`; filtered SVG/revision for area 2 picking |
| Plan chainline dimensions | `#plan-chainline` | done: active/mean readouts and dimensions, language/grid/wheel preference composition without project edits tested; both references captured in the real window (`build/documents-parity/screenshots/chainline-{active,mean}.native.png`) | core `preview_in_language(..., chainline)` |
| Ground metrics block | `#ground-metrics` | partial: all five readouts/help tested and captured (`build/documents-parity/screenshots/ground-final.native.png`); UCI/lean use `Request::Open("uci"/"lean")`, disabled for applied specials; destination handlers still missing in area 2 | area 2 UCI/lean handlers |
| Detached drawing window | `detached-drawing.js` | done: one independent read-only native viewport follows framing, projection, language and visibility; show/close/reopen and safe SVG-copy logic tested; real child-window capture `build/documents-parity/screenshots/detached-child.detached.png` | egui deferred viewport |
| Annotations (dimensions and notes, pick on drawing) | `annotations.js`, `#annotation-dialog` | done: six kinds, edit/remove, fixed/datum anchors, missing-datum labels, limits/errors, picker and click-to-edit through core `project.annotations`; undo/atomic-error/40-item/coordinate-rounding and real rendered-note click tests pass; live editor/picker `build/documents-parity/screenshots/annotations{,-picker}.native.png` | core `project.annotations` |
| Comparison: revisions, history, photo overlay with calibration, differences, evidence, morph GIF | `drawing-comparison.js`, `#comparison-dialog` | done: revision capture/JSON import, read-only session undo history, four alignment anchors, opacity, dimensions/CSV, translated evidence and morph GIF; local JPEG/PNG/WebP (including EXIF orientation), A/B picking, datum/manual X/Z calibration and SHA-256-matched templates with Studio limits/atomic failures implemented and tested. Six-language photo forms and live `build/documents-parity/screenshots/comparison-{history,photo,photo-picker,photo-fields,photo-template}.native.png`; archive comparison launcher remains area 5's separate integration task below | presentation `comparison`, `calibrate_photo`, `morph`; `Project::undo_documents`; sheet-pdf GIF |
| Sheet to scale: paper, scale, title block, grid, PDF, image, multi-project PDF, ZIP batch | `drawing-sheet.js`, `#sheet-dialog` | done: paper/orientation/auto or explicit scale/units/title/subtitle/language/font/grid and preference defaults; SVG/PDF/raster, immutable ordered collection, shallow JSON folders, atomic imports/20-page limit and cancelled writes implemented/tested. Six-language modal tests and live settings/three-project collection (`build/documents-parity/screenshots/sheet-{settings,batch}.native.png`); Poppler verifies three PDF pages/text, ZIP CRC passes | presentation `sheet` + `bikecraft-sheet-pdf` (rlib) |
| Drawing export: SVG, DXF, PNG/JPG/BMP | `drawing-export.js` | done: modal, immutable snapshots, whole/viewport limits, all encoders and six-language UI tested; close/reopen discards stale writes; real-window dialog and disabled over-limit export captured (`build/documents-parity/screenshots/export{,-limit}.native.png`) | presentation `dxf_source`, sheet-pdf `dxf`, `raster` |
| Construction table CSV (choose columns, other projects) | `construction-export.js` | done: column groups/defaults/preferences, current/additional projects, shallow folders, English locale order, file/count/byte limits, translated file/field errors and cancelled-write protection tested; real window captured columns and a three-project CSV export, independently checked as header + three rows × ten columns (`build/documents-parity/screenshots/construction-{fields,files}.native.png`) | presentation `construction` |
| Steering and rider animation GIFs | `steering.js`, `rider.js` | partial: native range/analysis/frame/width/delay/repeat/boomerang controls, mounted-rider readiness and cancellable file export implemented; real GIF encoder tests plus ffprobe decode pass for steering/rider (and comparison morph); live dialogs `build/documents-parity/screenshots/gif-{steering,rider}.native.png`. Current entry points use stored project configuration; unsaved study configuration/phase must be supplied by area 2 through the documented request contract | presentation `steering_animation`, `rider_animation` + sheet-pdf `animation` |
| Resolved special-family drawing (area 4): full tandem member graph (including paired mixte rails and translated attachment labels) and long-john topology, including omitted tubes, bent seat tube, extra members and cargo booms | `bikecraft-presentation/src/special.rs`, `bakfiets.js` `bakfietsFrameStrokes` | partial: applied-family read-only side/long-john plan viewer and translated member/attachment report implemented; canonical graph/topology/finite-bounds/label tests pass; live `build/documents-parity/screenshots/family-{labels,plan}.native.png`. Area 5's separate unsaved family-study result/pose is not yet routed to this viewer; plan currently uses the applied neutral configuration | `project.special_frame.resolve`, resolved graph; graph-based strokes keep beams visible over the bucket |
| Applied tandem/long-john drawing/export availability (area 4): side view/SVG remain available; ordinary other views, sheets, annotations, comparison and parts controls disabled | `studio.js` `viewForProject`, `syncControls` | done for current entry points: native side-only view gates, help, parts/overlay and UCI/lean gates; all 12 applied family/variant combinations tested; tandem, long-john and ordinary longtail captured in the real window (`build/documents-parity/screenshots/{tandem-final,long-john-side,longtail-side}.native.png`). Sheet/annotation/comparison/GIF entries use the ordinary-project gate; the family drawing remains available | family study views/exports; material longtail keeps ordinary drawings/sheets |

### Frame and construction (area 1)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Geometry fields: position group (15 keys), rear group (13), seat (4), wheels (7), head (6), tubes (2) | `studio.js` `groups` | done: all 47 fields in Studio's homes (Geometria; Tubi: carro e forcellini, piantone, sterzo with taper, catalogue, BB shell; Cockpit: fork; Ruote: tyres, hidden with mounted wheels), Studio labels with unit and indicator, input validation, full-precision tooltip, Studio error texts | core `project.geometry` |
| Control modes: reach/stack, ETT/stack, ETT/angle, front-centre/head-length, handlebar XY, bar distances, hand polar; rear mode; BB mode | `studio.js` `modeOptions` | partial: three selectors with availability and help, rear-gap hint; edits send all active values with full precision. The "edit grip point" link sends `Request::Open("hand-contact")`, which nothing handles until area 2 adds the cockpit grip control | core `project.geometry` (`mode`, `values`, `constraints`) |
| Locks: per-field locks, frame lock | `#lock-frame` | done (frame lock button sits at the top of the Geometry panel, not in an inspector header) | core `constraints` |
| Drag head-tube top and rear axle in the side view | `studio.js` drag | done: Studio's `canDrag` and mode mapping (ETT, rear horizontal, axle-seat modes, rear x ≥ 0 refused); applied live as one undo step | — |
| Derived results (wheelbase, trail, standover, …) | inspector | done: calculated dimensions per section, derived-change list, board metrics and ground dimensions | — |
| Topology presets (diamond, step-through, …) | `topology-presets.js`, `topology-preset-ui.js` | missing | core |
| Shared special-frame catalogue from Topology (area 1): tandem, long john and longtail, each diamond/step-through/mixte/branched; beam/power-unit cards explicitly study-only | `special-frames.js`, `#special-frames`, `data/special_frames.json` | missing native catalogue/apply UI; canonical core is merged | `project.special_frame.catalog`, `project.special_frame.apply`; replace name/geometry, one Undo, atomic assembly/lock refusals; same operation as area 5 wizard |
| Applied tandem/long-john frame controls (area 1): reference dimensions read-only, no drag/mode/topology/tube edits, explanatory text | `studio.js` `frameFieldLocked`, `syncControls`, `#applied-special-help` | partial: core rejects ordinary edits; native controls still need special-project gating and `special.catalog.active` help | persisted `special_frame`; material longtail keeps ordinary tools |
| Longtail edit guards and localized recovery (area 1): rear tyre/deck clearance and allowed deck position | `studio.js` `geometryErrorMessage`, `longtail.edit.clearance`, `longtail.edit.position` | partial: merged core validates edits; native error mapping/recovery still missing | `geometry.longtail`, `project.geometry` |
| Configure topology (extra tubes) | `frame-topology.js`, `#topology-dialog` | missing | core |
| Nominal connectivity report | `frame-connectivity.js` | missing | core `frame.connectivity` |
| Tube profiles and bends (round, oval, rectangular, aero; stock, stations, trim, reverse, roll) | `#tube-editor`, `studio.js` tube.* | missing | core `project.geometry` tube payloads |
| Catalogue tube choice | inspector tubes group | done | catalogue in `core.rs` resources |
| Tube section inspector | `cad-section.js` | missing | — |
| Seat sleeves (upper, lower) | `seat-sleeve.js` | missing | core |
| Rear triangle editor (dropouts, hood surfaces, stays, flange, offsets, bends, bridges) and study clearances | `rear-triangle.js`, `#rear-triangle-editor` | missing | core `project.rear_triangle` |
| Miter study and 1:1 template (head options, pre-cut, apply miters to 3D) | `#miter-dialog`, `studio.js` | missing | core `frame.miter`; host build options |
| Miter CNC simulation (one/both ends, drill, G-code, JSON report) | `miter-cnc.js` | missing | core `frame.miter_cnc` |
| Workshop: fixture setup, cut list, per-tube stock and miters | `workshop.js` | missing | core `frame.workshop` |
| Frame appearance (colours, marks, logos) | `frame-appearance.js` | missing | core `project.appearance` |
| Frame evidence (sources of dimensions) | `frame-evidence.js` | missing | core `project.evidence` |
| BCAD/CSV assumptions review | `#bcad-assumptions` | missing | area 5 import |

### Mounted components and rider (area 2)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Wheels and brakes: front/rear selection, tyre, rim, hub, visibility, ground info | `studio.js` `#panel-wheels` / `wheelsPanel` (renamed Wheels and brakes) | partial: native editor implemented; all area tests pass after the uncommitted scanner fix; full field audit pending | core `project.geometry` `wheel_changes` |
| Fork and cockpit: add, fork type and suspension, headset, stem, flat/drop handlebar with hand positions | `studio.js` `frontEndGroups` | partial: native editor implemented; all area tests pass after the uncommitted scanner fix; full field audit pending | core `assembly.front_end`, `project.geometry` `front_end_changes` |
| Steering study (clearances, mounted inputs, GIF) | `steering.js`, `#steering-dialog` | missing | core `project.steering` |
| Fork travel and fork-steering domain | `fork-travel.js` | missing | core `project.fork_travel`, `project.fork_steering_envelope` |
| Seating: add saddle and post (rigid/dropper), full-extension position, references, fit reference | `#seating-panel` | partial: native editor implemented; all area tests pass after the uncommitted scanner fix; full field audit pending | core `assembly.seating` |
| Drivetrain grid (chainrings and cogs by drag) | `drivetrain-grid.js`, `drivetrain-grid-model.js` | missing | core `assembly.drivetrain` |
| Rear derailleur, front derailleur, pedals, shoes left/right | `rear-derailleur.js`, `front-derailleur.js`, `pedal-fit.js` | missing | core `assembly.drivetrain` |
| Drive sizing, chainline, gear table | `drive-sizing.js` | missing | core |
| Brakes (rim, disc, mounts, rotors), now below wheel editors; drawing click opens Wheels and brakes | `brakes.js`, `studio.js` `bindBrakes(wheelsPanel)` / brake picking | partial: native editor implemented but still registered under Drivetrain, not Wheels and brakes; all area tests pass after the uncommitted scanner fix; full field audit pending | core `assembly.brakes` |
| Automatic disc-caliper placement (area 2): follow fork/stay mount by default, optional manual angle | `brakes.js` `#brake-{side}-automatic`; `brake.automaticPlacement`, `brake.automaticHelp` in six languages | partial: merged Rust core supplies automatic placement; native checkbox, resolved angle and help missing; brake editor still under Drivetrain | `assembly.brakes`, null/omitted `caliper_angle_deg`; front fork, rear flat on chainstay, post/IS on seatstay; generic pose, no claim of real fit |
| Applied tandem/long-john mounted-tool availability (area 2): disable ordinary wheels/components, steering/travel, rider/fit/UCI/lean | `studio.js` `syncControls` | partial: core refusals retained; native availability/help needs parity | `special_frame`, family controls in area 5; material longtail is an ordinary frame |
| Rider: profile, measurements, postures, avatar, shoes, rider mass | `rider.js`, `rider-profile.js` | missing | core `project.rider`, `assembly.rider` |
| Fit (scheme, formulas, origins, apply) | `fit.js` | missing | core `project.fit`, `project.fit.apply` |
| UCI checks with missing-measure inputs | `uci.js` | missing | core `project.uci` |
| Lean study | `lean.js` | missing | core `project.lean` |

### Accessories, masses and library (area 3)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Accessory mounts (patterns on tubes) | `accessories.js`, `#accessory-dialog` | missing | core `assembly.accessories` |
| Boss access and tool orientation | `boss-access.js` | missing | core `project.boss_access` |
| Cable guides, routes, cable steering and bottle clearance | `cables.js`, `cable-steering.js` | missing | core `assembly.cables`, `project.cable_steering` |
| Cargo: frame bag (with 1:1 PDF template), panniers, rack loads | `cargo.js`, `#frame-bag-dialog`, `#rack-load-dialog` | missing | core `assembly.cargo`, `project.frame_bag_template`; sheet-pdf bag PDF |
| Rear rack | `rack.js` | partial: full native editor and core summaries; tests/clippy green; merged shell captured; individual editor runtime audit pending | core `assembly.rack` |
| Frame pump | `pump.js` | partial: full native editor and core summaries; tests/clippy green; merged shell captured; individual editor runtime audit pending | core `assembly.pump` |
| Fenders | `fenders.js` | partial: full native editors and core summaries; tests/clippy green; merged shell captured; individual editor runtime audit pending | core `assembly.fenders` |
| Mass analysis: items, editor, reconfirm, support tolerances, CoG and ground reactions, extra loads, CSV/JSON reports | `mass-support.js`, `#mass-panel`, `#mass-editor` | missing | core `assembly.mass_properties` |
| Component library: presets, vendor references (read-only), filters, extract, save, apply, import/export library | `component-library.js`, `#component-library` | missing | core `component.*` |
| Applied tandem/long-john equipment availability (area 3): accessories, boss access, cables, cargo, rack/pump/fenders, mass and library controls disabled | `studio.js` `syncControls`, `syncMassControls` | partial: core safeguards merged; native rack/pump/fender gates and future equipment tools must respect the same scope | `special_frame`; ordinary longtail keeps its mounted-tool workflows |

### Project, studies and 3D (area 5)

| Studio feature | Studio module / host route | Native | Needs |
| --- | --- | --- | --- |
| Project wizard (preset, wheels, geometry, review, draft) | `project-wizard.js`, `/api/project-wizard` | done (portable host draft, all four steps, back/skip, JSON resume/export, guarded confirmation) | host |
| Bike wizard (use, topology, rider, avatar, posture, review), including special-family choices | `bike-wizard.js`, `/api/project-wizard` version 2 | missing native bike wizard (the existing native project wizard is the separate version 1 flow) | core + host wizard; shared catalogue supplies uses/variants |
| Special-frame wizard application (area 5): same 3 families × 4 variants as Topology, apply the complete model on confirmation, persisted JSON/reopen and Undo | `bike-wizard.js`, `project_wizard.py` version 2, `special_frames.json` | missing native bike wizard/apply flow; core is merged | `project.special_frame.apply`; area 1 owns the Topology entry point |
| Longtail wizard configuration (area 5): wheels/tyres, deck geometry, frame geometry and optional load envelope; validation focus, review member count/clearance, portable drafts | `longtail-wizard.js`, `#bike-wizard-longtail`, `bike-wizard.js` | missing native controls; merged core persists actual tail/deck/support members in `geometry.longtail` | shared longtail study field limits, `project.longtail.apply`, canonical family apply; no structural assessment |
| Minivelo 406/451 defaults and review (area 5): wheel-specific geometry, BB height and analytic full-revolution crank/pedal ground clearance | `bike-wizard.js`, `#bike-wizard-minivelo`, `data/minivelo_presets.json`; New preset picker | partial: new presets automatically available from native core; bike-wizard summary/help missing | `project.crank_sweep`; 170 mm cranks, 90 × 90 × 18 mm pedals, required 50 mm clearance; actual components/lean require a new check |
| Family configuration applied back to the active project (area 5): tandem/long-john dialogs load persisted configuration; explicit apply plus separate study save/CAD; unsupported/stale results block save/build | `tandem.js`, `bakfiets.js`, `#tandem-apply-project`, `#bakfiets-apply-project` | missing native family dialogs and active-project apply controls | `project.special_frame.apply`, family solve/connectivity and CAD preflight |
| Import CSV with mapping preset and row choice | `#csv-dialog`, `/api/import-csv` | done (mapping JSON, one-based row selection, mapped/ignored/assumed review, guarded adoption) | host |
| Import BCAD with preset | `/api/import-bcad` | done (preset, strict UTF-8 and size validation, frame preview, mapped/assumed review) | host |
| Project archive: save, search, open revision | `project-archive.js`, `/api/archive/*` | partial: native save/search/pagination/open/download; comparison and encrypted-share launchers pending | host |
| Shared archive (relay) and public archive (publish, manage, unpublish) | `/api/shared-archive/*`, `/api/public-archive/*` | missing | host; relay URL is a host start option (`--shared-archive-relay`), not passed by the desktop launcher yet |
| Encrypted share export/import (AES-GCM) | `studio.js` `#encrypted-share-dialog` (WebCrypto) | missing | Rust crypto or host `private_share.py` |
| Templates: export from project, apply | `project-templates.js` | missing | core `project.template.*` |
| Generate 3D: SolidCraft with job status, cancel, retry, fresh build, update from a verified source, miter options | `#build-dialog`, `/api/build/*` | partial: SolidCraft job runs to completion and saves `.solidcraft` + `.step`; no cancel/retry/update/source files/downloads list | host |
| FreeCAD FCStd and STEP | `/api/freecad-build` | partial: FCStd only; FreeCAD STEP format missing | host |
| Direct STEP (OCP) | `/api/step-build` | done | host |
| 3D results: manifest, validation report, mass report, BOM CSV, update report, source files | `#downloads` | missing | host download links in job status |
| 3D model preview with section plane and vertex measurement | `cad-preview.js`, `cad-section.js` | missing | host mesh download; native 3D rendering (egui + wgpu or a software renderer) |
| Special studies: tandem, long-john/bakfiets, separate longtail study and beam (document, solve, connectivity and supported family CAD/FreeCAD) | `tandem.js`, `bakfiets.js`, `longtail.js`, `beam-study.js`; Topology study launchers | missing native study UIs; separate studies remain distinct from applied family projects; longtail study stays 2D without CAD | core `project.tandem`/`bakfiets`/`longtail`; host `/api/*-document`, `/api/beam-build` |
| Power-unit study (area 5), now under Drivetrain instead of Fork/cockpit: housing, mounts, output, battery and study JSON | `power-unit.js`, `studio.js` `drivetrainInspector.append(powerUnitEntry)` | missing native study UI; move its future entry to Drivetrain | `project.power_unit`, `/api/power-unit-document`; study-only family, not a complete bicycle preset |
| Applied tandem/long-john project/export scope (area 5): family controls/CAD remain, ordinary templates and generic 3D/STEP builds disabled; archive/open/save remain available | `studio.js` `syncControls`, `syncBuild`, `special.catalog.active` | partial: core rejects generic builds; native project/export availability and family CAD paths need parity | family-study build routes; material longtail retains frame CAD/workshop |
| Diagnostics (desktop only): host, CAD programs, folders, MCP config | — | done | host probe |

## 2. Proposed split

Five areas that can proceed in parallel. Each one owns one folder under
`desktop/native/src/areas/` and registers its modules in that folder's
`mod.rs`, so areas never edit the same files.

| # | Area | Owns | Starts from |
| --- | --- | --- | --- |
| 1 | Telaio e costruzione | `src/areas/frame/` | `geometry.rs` (10 fields, drag handles) |
| 2 | Componenti montati e ciclista | `src/areas/components/` | empty |
| 3 | Accessori, masse e libreria | `src/areas/equipment/` | empty |
| 4 | Disegno e documenti | `src/areas/documents/`, `src/drawing.rs` | `canvas.rs`, view tabs |
| 5 | Progetto, studi e 3D | `src/areas/project/` | `export3d.rs`, `diagnostics.rs` |

### Shared files

Each area registers panels, toolbars, windows and tests through its existing
`src/areas/<area>/mod.rs` and the `Area` trait; do not add per-area branches to
`shell.rs` or reorder another area's registration. Several areas may contribute
to the same `Panel`: the shell calls every claimant, so keep both contributors
(for example frame geometry plus mounted components in Cockpit and Wheels).

Project document fields stay in core payloads edited by the owning area. New
native-only state belongs to the area's struct. If a shared `Project` field or
method is unavoidable, put it in a clearly delimited `Area N` block and have the
coordinator land that contract before areas resume. The merged display pipeline
composes area 2 wheel visibility and area 5 grid visibility, and retains area 4's
drawing-language getter; neither display preference changes document history.

Native message additions use one contiguous key-prefix block per area, following
the existing `desktop.project.*` block for area 5; reserve `desktop.frame.*`,
`desktop.components.*`, `desktop.equipment.*` and `desktop.documents.*` for areas
1–4. Keep all six languages per key; do not reformat or sort another block.
`area.rs`, `project.rs`, `shell.rs`, `smoke.rs`, `core.rs`, `service.rs`, `i18n.rs`,
`main.rs`, both Cargo manifests/locks and shared message-block boundaries have
one writer at a time: the coordinator integrates requested contract changes.
The PDF encoder stays separate from `bikecraft-sheet-pdf-wasm`: native eframe
uses its own compatible wasm-bindgen resolution, while web remains =0.2.106.

Order that makes sense:

1. First, area 4 should add `bikecraft-sheet-pdf` as a dependency and
   area 1 the geometry control modes and locks. Most other features need
   either the export path or the full geometry fields.
2. Areas 2 and 3 can start at once on any panel: they only need
   `cx.project.edit("assembly.…", payload, group)`.
3. Area 5 should do Preferences early, because it brings the language picker
   (`I18n::set_language`, `Project::set_drawing_language`), then imports,
   archive and wizards. Leave special studies and the 3D preview last: they
   are the largest pieces.
4. The Studio tasks dialog and the "go to field" recovery come last, once
   the panels exist.

## 3. Handover notes

### Where things are

- Worktree `/Volumes/Workspace/Repos/BikeCraft-8d3e6e8b`, branch
  `ghostex/desktop-parity-inventory-and-modules`; five checkpoint branches are
  merged here. Use this base for the next round; do not use the stale main checkout.
- `desktop/native/` is the app: a separate Cargo workspace, so the root
  workspace builds without window libraries.
- `desktop/host/bikecraft_desktop_host.py` is the launcher the app uses to run
  the bundled Python host, the MCP server and the CLI.
- `desktop/scripts/` holds the builders: `build_runtime.py`, `build_app.py`,
  `smoke_app.py`.
- `docs/deploy/desktop.md` is the user guide, in Italian. Its verification
  section still names the CI workflow: ignore that part, per the rule above.
- Tests: `tests/test_desktop_host.py`, `tests/test_desktop_runtime_builder.py`,
  `tests/test_file_lock.py`.
- Shared host change: `src/bikecraft/file_lock.py`, plus `build_jobs.py` now
  uses it instead of `fcntl`, for Windows. The web worker S48:P6fvk:G4ad8 was
  told.
- An archived abandoned WebView shell is at
  `build/desktop/archive/tauri-webview-shell-20261116.tar.gz`. It is not part
  of the product.

### Architecture of `desktop/native/src`

- `main.rs`: modes. No argument or a file opens the window; `mcp`, `cli …`
  and `probe` replace the process with the bundled launcher.
- `shell.rs` draws:
  - The project bar: preset, new, open, save, save as, undo, redo, then the
    area toolbars.
  - The left inspector, with Studio's ten panels in order.
  - The drawing bar and the canvas.
  - The status line.
  - The unsaved-changes modal.
- `area.rs` is the contract:
  - `trait Area` methods: `panels`/`panel`, `toolbar(Bar)`, `windows`,
    `canvas` overlay, `poll`, `project_replaced`, `handle(Request)`, `exit`.
  - `Cx` gives an area `project`, `tr`, `host`, `egui`, `notify`/`fail`/
    `report`, `request`, `emit`.
  - `Pending<T>` runs work off the window thread.
  - `CanvasView` maps frame millimetres to the screen.
- `project.rs` is the document and history:
  - `edit(operation, payload, group)` adds the current document to the
    payload, runs a core operation and adopts the returned `document`.
  - A change is drawn first; if the core refuses it, the project stays
    unchanged.
  - Same `group` in a row means one undo step; call `end_gesture()` when the
    gesture ends.
  - Also: `query` (read-only operations), `replace`, `open`, `save`, views.
- `core.rs`: the Rust core in-process (`run`, `preview`, `presentation`).
- `i18n.rs`: the catalogue, built by `build.rs` from Studio's `messages*.js`
  plus `messages-native.json`.
- `service.rs`: the host client, plus `HostService` (start, stop, state,
  probe, `client(tr)`).
  - `Client::json`, `post`, `download` and `session` are there for imports,
    archive and studies.
  - `host.rs` is the process supervisor; `runtime.rs` and `paths.rs` locate
    the runtime and the per-user folders.
- `drawing.rs`: SVG → pixels with `resvg`, plus the `Camera` that keeps the
  view stable while dragging.
- `smoke.rs`: test hooks driven by environment variables (see below).

### Build, run, test (macOS arm64, the only verified platform)

Prerequisites:

- Rust 1.93.0 with the `wasm32-unknown-unknown` target.
- `wasm-bindgen` 0.2.106, here at `build/tools/bin/wasm-bindgen` (gitignored;
  install with
  `cargo install wasm-bindgen-cli --version 0.2.106 --locked --root build/tools`).
- `uv` at `~/.local/bin/uv`.
- Python 3.12 at `~/.local/bin/python3.12`.
- A dev venv at `.venv` (created with
  `uv venv --python 3.12 .venv && uv pip install --python .venv/bin/python -e '.[dev]'`).
- A native core for the Python tests:
  `cargo build --release --locked -p bikecraft-core-cli`.

```sh
cd desktop/native && cargo test --release && cargo clippy --release --all-targets --locked -- -D warnings
cd desktop/native && cargo run --release          # uses build/desktop/runtime if staged
python3.12 desktop/scripts/build_runtime.py       # about 10 min first time; build/desktop/runtime, 336 MB
python3.12 desktop/scripts/build_app.py --dmg     # build/desktop/dist/BikeCraft.app and .dmg
python3.12 desktop/scripts/smoke_app.py build/desktop/dist/BikeCraft.app [--cad freecad,solidcraft]
.venv/bin/python -m pytest -q tests/test_desktop_host.py tests/test_file_lock.py tests/test_desktop_runtime_builder.py
```

Test hooks:

- `BIKECRAFT_NATIVE_SCREENSHOT=/path.png` saves a picture of the window after
  a few frames and quits.
- `BIKECRAFT_DESKTOP_SMOKE_DIR` lets a test drive exports, open diagnostics
  and quit (see `smoke.rs`).
- `BIKECRAFT_DESKTOP_{DATA,CONFIG,LOG}_DIR` isolate a run from the user's
  folders. Always set them in tests: the bundle identifier is
  `io.github.sebastianmalara.bikecraft`.

Local CAD programs on this Mac: SolidCraft (`/opt/homebrew/bin/solidcraft-cli`,
from `SolidCraft.app`) and FreeCAD 1.1.4 (`/Applications/FreeCAD.app`). Both
were used by the `--cad` smoke run.

Current main-merge verification (2026-11-17, macOS arm64):

- Merge `8fb3759` has parents `6765e83` and `0271a69`. No textual conflicts;
  `scripts/build_static_bundle.py` automatically keeps main's online metadata
  and the split WASM adapter producer. All main Studio/core/brake/host source
  changes survive. The scanner fix and this handover remain uncommitted.
- Native release build and clippy (`--all-targets -- -D warnings`) pass.
  Default suite: 104 passed, 4 ignored; all four ignored runtime tests were
  explicitly run serially against the newly rebuilt runtime and passed.
  Combined: 108 passed, no failures. By area: frame 20, components 16,
  equipment 11, documents 7, project 13, shared 41. The original catalogue
  test is green; the added regression covers escaped SVG, raw literals,
  decoded key escapes and an unknown real key that must still be checked.
- Root workspace Rust suite: 76 passed (62 core, 7 presentation, 3 PDF
  encoder, 4 PDF adapter). Targeted Python regression groups: 495 passed /
  29 skipped and 126 passed / 3 skipped; the latter explicitly enables the
  Rust integration witnesses. Online bundle tests: 9 passed. Combined Python:
  630 passed, 32 optional CAD integrations skipped; not the full Python suite.
- The supplied `BIKECRAFT_WASM_BINDGEN` binary is 0.2.106; the web lockfile
  retains =0.2.106. API signatures, 11 encoded-output cases and 10 error cases
  match both unsplit `0271a69` and the earlier pre-split base. The local online
  build passes the prescribed remapped-path scan and bundle tests. Its browser
  smoke passes with only static GET requests; all 405 online host answers
  match the self-hosted reference (including the special-family matrix).
- A fresh platform-wheel runtime, Python 3.12.13, was built from `8fb3759`
  with the two intentional uncommitted changes. Runtime verification and
  desktop smoke pass: edited STEP export, host-session isolation, persistence,
  normal exit and forced-exit cleanup. Working directories were checked with
  `lsof -a -p <pid> -d cwd` before stopping the controlled processes.
- Cargo used at most four jobs. Evidence is in `build/desktop-main-merge/`
  (logs, `summary.json`, online browser screenshot, smoke output/STEP). No
  push, deployment, installer build or signing. Linux/Windows, optional CAD
  integrations and an exhaustive native UI parity audit remain unverified.

Historical checkpoint verification before the main merge (2026-11-17, macOS arm64):

- `CARGO_BUILD_JOBS=4 cargo build --release --locked` and native clippy with
  `--all-targets -- -D warnings`: pass. Area 5's redundant `&& true` was
  removed inside its merge commit; no functional editor behaviour was dropped.
- Native default suite: 102 passed, 1 failed, 4 ignored (107 registered).
  All four ignored staged-runtime tests were then explicitly run serially:
  4 passed. Combined: 106 passed, 1 pre-existing area 2 scanner failure.
- Per area: frame 20 passed; components 14 passed / 1 failed; equipment 11
  passed; documents 7 passed; project 13 passed (including 4 runtime tests);
  shared infrastructure 41 passed, including the wheel/grid merge regression.
- Sheet-PDF Rust tests: 3 passed. Python PDF/build-isolation tests: 14 passed;
  sheet/batch/DXF/morph tests: 25 passed. The supplied 0.2.106 wasm-bindgen
  binary built both web modules; API signatures, 11 encoded output cases and
  10 error cases match a `31fceaf` pre-split source snapshot byte for byte.
- Documented `smoke_app.py` logic against the rebuilt release executable and
  existing staged runtime: passed (edited STEP export, session isolation,
  persistence, orderly shutdown and forced-exit cleanup). Before stops,
  `lsof -a -p <pid> -d cwd` confirmed this worktree. Optional FreeCAD and
  SolidCraft exports were not rerun; no installer was built.
- Live-window screenshot: `build/desktop-integration/merged-live.png` (all five
  area entry points visible). Logs and browser comparison evidence are in
  `build/desktop-integration/`; smoke host logs and STEP are also copied there.
- The staged Python runtime predates the checkpoints (its manifest records
  source `9a4d838`, dirty); these checkpoints change native UI and split the
  PDF crate, not Python host logic. The native tests use current Rust sources.
- Historical full Python suite before the module split: 2106 passed,
  329 skipped. The entire Python suite was not rerun for this integration.

### Linux and Windows

Not built, not run. There is no local route yet, and GitHub Actions is out.

- Linux needs a container or VM with the GTK/X11/Wayland development
  libraries listed in `.github/workflows/desktop.yml`, used only as a list,
  plus `xvfb` for the smoke test.
- `hatch_build.py` cannot tag Linux x86_64 or Windows wheels.
  `build_runtime.py` therefore refuses unless `--wheel-mode overlay` is
  passed. That mode drops the wheel's integrity check on the bundled
  engines. Extending `hatch_build.py` is the proper fix, and it is a shared
  file.
- On Windows the Python host has never run. `fcntl` is gone, but other
  POSIX-only code may remain.

### Pitfalls met

- egui 0.35 needs Rust ≤ 1.93 compatibility; eframe 0.36 and later require
  Rust 1.95. Panels are `egui::Panel::left/top/bottom(...).show(ui, …)` inside
  `App::ui`.
- Re-fitting the camera on every edit makes a dragged point run away from the
  pointer. The camera is fitted once (`drawing::Camera`), and re-fitted only
  on view change, "Adatta" or double-click.
- `cargo fmt` uses `desktop/native/rustfmt.toml` (width 120). Python
  `str.replace` patches written against unformatted code stop matching
  after formatting.
- The cockpit plan view needs more than `assembly.front_end` on a bare frame
  (the core says "Cockpit view requires a mounted front end"). Check what
  Studio sends before enabling it by default.
- Driving the live window with cua-driver:
  - A window on another macOS Space receives no background input.
  - The native Open panel sometimes stops exposing its controls to
    accessibility.
  - Save, typing, drag and undo/redo were verified live; choosing a file in
    the Open panel was not.
- The host launcher must read standard input with `os.read`, not the buffered
  reader: otherwise SIGTERM made the interpreter abort.
- A build check must not create the user's real application folders. Pass
  the three `BIKECRAFT_DESKTOP_*_DIR` variables.

### Unfinished

Merged checkpoint state (2026-11-17); inventory "partial" still means further
parity work, even when the implemented subset builds and passes tests:

- **Area 1 — frame:** all 47 geometry fields, control selectors, field/frame
  locks, catalogue choices, derived metrics and drag/undo are implemented.
  `construction.rs`, `topology_model.rs`, `topology.rs`, `profile.rs` and
  `tubes.rs` remain unregistered checkpoint drafts. Still missing: topology
  presets/editor/connectivity, profiles/bends/section inspector, seat sleeves,
  rear-triangle editor, miter/templates/CNC, workshop, appearance and evidence.
  The hand-contact request has no handler yet; BCAD assumptions review is in
  area 5's import review, without completing frame evidence.
- **Area 2 — components/rider:** wheel/tyre/rim/hub controls and visibility,
  fork/cockpit, seating and brakes editors, drawing picking and their tests
  are implemented. Still missing: steering and fork-travel/envelope studies,
  drivetrain grid/derailleurs/pedals/shoes/sizing/gears, rider/profile/avatar,
  rider view, fit, UCI and lean. Ground-metrics UCI/lean requests therefore
  remain unhandled. The catalogue scanner now reads complete escaped/raw string
  literals; the six-language check and its new real-key regression both pass.
  The scanner fix remains uncommitted for the coordinator. New Studio automatic
  brake controls and the Wheels/brakes panel move still need native UI work.
  No full interactive field-by-field parity audit yet.
- **Area 3 — equipment:** rack, pump and fenders editors, core summaries,
  validation and undo tests are implemented; modal shortcut guard survives.
  Still missing: accessories/boss access, cables/routes/steering, cargo/bags/
  templates/rack loads, mass/CoG/support/load editors and reports, and the
  component library.
- **Area 4 — documents:** 12 of 17 rows are done. Views with mounted-cockpit
  gate, per-view camera, zoom/pan/fit/scale, chainline dimensions, detached
  viewport, annotations, drawing/CSV exports, sheets/PDF/raster/batch ZIP and
  standalone revision/history/photo comparison have tests and real-window proof.
  The PDF encoder/browser-adapter split is kept. Local fast-release checks:
  151 tests pass, 4 runtime tests ignored, build/clippy pass. Evidence is under
  `build/documents-parity/screenshots/`; direct shell-child launches with
  `BIKECRAFT_NATIVE_SCREENSHOT` work (two initial automatic captures stalled,
  Cua captured those windows; subsequent direct launches saved native PNGs and
  exited normally). No copied app bundles or LaunchServices were used.
  Export close/reopen discards stale writes; sheet defaults consume preferences.
  Comparison now includes local JPEG/PNG/WebP decoding with original-byte
  SHA-256 identity, EXIF orientation, two-point datum/manual calibration,
  matching import/export templates and a bounded read-only undo-history snapshot.
  Photo failures preserve the prior image/calibration/template/opacity; closing
  during decode ignores the late result. English and five other languages are
  tested. Photo proof uses a generated local raster fixture, not a real camera
  photograph. `comparison-{photo,photo-picker,photo-fields,photo-template,history}.native.png`
  show the real controls. The native arrow glyph issue is fixed by appending the
  existing DejaVu font as a fallback, without replacing installed UI fonts;
  `family-labels.native.png` shows both attachment arrows and connectivity arrows.
  Shared changes in this round are only the approved marked image/sha2 manifest
  block, five lockfile dependency lines (no package/version changes), and the
  marked `Project::undo_documents` getter. No message catalogue changes.
  Remaining partial rows: visibility picking, rider view, ground-metric UCI/lean
  destinations, unsaved-study GIF context and family-study pose. The relevant
  cross-area contracts are below; no additional independent panels remain.
  Independent export evidence from the previous checkpoint is under
  `build/documents-parity/third-exports/` (Poppler PDF render/text, ZIP CRC and
  ffprobe GIF frame counts). No CI, CAD-host smoke or staged-runtime tests ran
  in this round; the native proof runs report `runtime_missing` and do not need
  a host for these linked-core tools.

  Pending area-4/area-2 integration contract (not implemented in shared files):
  add `DrawingProjection { svg: std::sync::Arc<str>, revision: u64 }` in `area.rs`
  and `CanvasView::projection: std::sync::Arc<DrawingProjection>` (remove `Copy`
  if present; retain `Clone`). Area 4 constructs/publishes this value in
  `Canvas::show`, after composing the core SVG, drawing language, chainline,
  wheel/grid preferences and visibility profiles, before calling each
  `Area::canvas(&CanvasView, ...)`. Its `revision` is an area-4 monotonic cache
  token, advanced whenever the final SVG changes, including local presentation
  changes without project edits; unchanged SVG retains its token. Area 2 reads
  `canvas.projection.svg.as_ref()` in `components::canvas` instead of
  `cx.project.preview()["svg"]`, and keys its hit cache by
  `canvas.projection.revision` instead of `Project::revision()`. Hidden SVG
  groups must yield no hit targets (including `display="none"` on ancestors).
  usvg absolute bounding boxes include the SVG-root viewBox transform: area 2
  must invert that transform back to model millimetres before using
  `CanvasView::to_screen`; area 4's rendered-note click regression exercises
  this mapping against a nonzero root viewBox origin.
  No change to project JSON, dirty state, undo or the core is required. The
  coordinator owns the shared type/constructor migration; area 4 owns publishing
  the final projection; area 2 owns consuming it and the hidden-target regression.

  Implemented shared history boundary:
  `Project::undo_documents(&self) -> Vec<serde_json::Value>` returns cloned undo
  states, newest first, excluding the current state and redo branch, capped at
  the existing history limit. Area 4 calls it when opening comparison and uses
  a selected document only as a read-only reference; tests cover gesture grouping,
  rejected edits, undo/redo and the history bound.

  Other pending documents integration boundaries (no shared implementation here):
  Area 2 handles IDs
  `"rider"`, `"uci"`, `"lean"` through the existing `Request::Open(String)`;
  the area-4 callers already exist.
  For unsaved study exports, add one routed request
  `Request::OpenWith { id: String, payload: serde_json::Value }`: area 2 sends
  `id="rider-gif"` with `{document, configuration, phase_deg}` or
  `id="steering-gif"` with `{document, analysis, from_deg, to_deg}`; area 4 owns
  the GIF settings/encoder and must use that snapshot without applying an edit.
  Area 5 sends `id="family-drawing"` with `{family, document, result}` from its
  current tandem/bakfiets study (including unsaved configuration and pose).
  Area 4 owns the read-only drawing and refreshes it from that source, without
  adopting a special project. Until this route lands, GIFs use the stored project
  and the family viewer uses the applied project's resolved graph only.
  Area 5's archive comparison launcher also needs the routed request:
  `Request::OpenWith { id: "comparison".into(), payload: {reference: Value,
  revision: String} }`. Area 5 fetches the chosen archived project and sends it;
  area 4 validates it with the linked comparison core, forces revision mode and
  shows `comparison.archiveReference` with its 12-character revision. Closing
  must return to the existing archive window, without adopting the reference
  project. This does not block the standalone comparison inventory row; the
  archive launcher remains tracked by area 5's archive row.
- **Area 5 — project:** preferences/languages/grid/start view,
  portable named project wizard/drafts, CSV/BCAD import/review and local archive
  save/search/open/download are implemented. Still missing: bike wizard,
  archive comparison/share launchers, shared/public archive, encrypted share,
  templates, standalone project-name editing, build cancel/retry/update/source/miter controls and results list,
  FreeCAD STEP, native 3D preview/section/measurement, all special-study UIs.
- **Shared shell:** tasks dialog, floating palettes/dock and recovery links/
  restore-valid-values remain missing; New in the header still has only a
  preset picker (the separate wizard provides a named multi-step creation).
- **Verification:** see `build/desktop-integration/` for merged release test,
  build, clippy, host smoke and browser byte-parity evidence. A live screenshot
  proves the shared shell and entry points, not all unfinished Studio behaviour.
- **Platforms:** Linux and Windows remain unbuilt/unrun; only macOS arm64 is
  exercised by this integration.

- Signing and notarisation: the app is unsigned. Signing must happen before
  the runtime wheel is built, because it changes hashed files.
- The app icon is a placeholder (`desktop/assets/app-icon.svg`).
- `docs/deploy/desktop.md` describes the earlier single-module layout in its
  feature list and mentions the CI workflow; update it when areas land.
