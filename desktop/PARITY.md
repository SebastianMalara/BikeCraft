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
| New project from preset (blank, road, gravel, rigid MTB, minivelo 406/451, longtail) with name | `#new-project` dialog, `project.new` | done: named New dialog, localized presets/help/default name, trim/nonempty/core validation, wizard launcher and guarded creation; all seven choices tested, including material longtail through the existing family apply; new/import/wizard projects remain unsaved; native Italian/English, invalid-name and longtail windows checked | core |
| Open JSON, Save JSON | header buttons | done (native file dialogs; Save as too) | — |
| Unsaved-changes guard | `project.discardConfirm` | done (modal on New, Open, replace, close) | — |
| Undo/redo, 50 steps, gesture = one step | `#undo-edit`, `#redo-edit` | done | — |
| Project name field | `#field-name` in Progetto panel | done: core edit, trim/nonempty validation, grouped undo, JSON round trip; live rename/undo captured in `build/area5/proof/` | — |
| Status line with core errors and recovery | `#status`, `#retry-core`, `#geometry-recovery` | done: rejected geometry drafts advertise their exact field/error to the shell; status correct/restore/retry routes preserve the last valid document/history, and linked-core restart redraws without edits; display-only redraws retain invalid drafts; real egui recovery/restore and Italian/English windows pass | — |
| Studio tasks dialog ("Vai a un’attività") | `#studio-tasks-dialog` | done: four Studio tasks route to the owning geometry mode, bare/mounted wheels, steering and drawing export controls, with invalid-preview gates; F6/Shift-F6 drawing/editor focus navigation; real button/keyboard, six-language and native-window checks pass | `Request::Open` exists |
| Floating palettes, panel launcher dock | `palettes.js` | done: ten independent palettes, dock open/bring-front/close, cascade, clamped positions, front/focus order, preserved scroll/state, header drag/grip reset, Alt+arrows/Shift/Home and Escape cancellation/close; session layout storage and <=760 px single-sheet switcher tested; real wide/narrow windows checked | — |
| Preferences: UI language, sheet language, start view, sheet defaults, import/export/reset | `#preferences-dialog`, `preferences.js` | done: native persistent Studio preferences and canvas defaults; documents consumes applied preferences::current(ctx).sheet_defaults() without rereading files; raster DPI stays separate; live A3/portrait/inch proof and six-language/default-change tests pass | `I18n::set_language`, `Project::set_drawing_language` exist |
| Six languages (it, en, de, es, fr, pt) | `messages*.js`, `i18n.js` | done for the catalogue: Studio keys bundled at build time, including new special-frame, minivelo and automatic-brake texts | — |
| Project checks / review list | `#project-checks`, `#review-project-checks` | done: translated count/scope and all nine finding kinds with supported subjects route to exact existing fork/fender/rack/cargo/cage/rear/gap controls; selected rear clearances scroll/focus into view, and the fork axle can be declared at the mounted nominal diameter; live resolution/Undo, six-language and native review windows pass | core `project_review` in preview |
| Online edition: local wizard/archive, CSV/BCAD imports and study documents on WASM | `static_demo/adapter.js`, `host-imports.js`, `host-studies.js` | n/a: browser edition; desktop uses the local host for the same flows | area 5 tracks host parity |
| Edition capability model (area 5): hide CAD/build/download/3D entry points when unavailable; gate study-document controls with an explanation | `studio.js` `applyHostCapabilities`, `studio.css` `[data-host-cad]`, bootstrap `capabilities` | done: explicit-false bootstrap declarations hide native CAD/build/download entry points, family study-save controls are gated with the Studio explanation; missing declarations retain local capabilities; unit tests and live family window checked in build/area5-next/proof/ | absent declarations mean complete self-hosted/desktop service; online declares `cad: false`, `study_documents: true` |

### Drawing and documents (area 4)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Side view | `drawing-view.js` | done | core preview |
| Rear-triangle plan view | same | done | core preview |
| Cockpit plan view | same | done: mounted-front-end gate and core drawing tested; real window shows width/stem dimensions (`build/documents-parity/screenshots/cockpit.png`) | core preview |
| Rider view tab | `#open-rider-view` | done: drawing-bar Request::Open("rider") reaches area 2's mounted rider view; real egui button-to-window routing preserves document/history; native shell-launched rider-view screenshot in build/desktop-contract-integration/screenshots/ | area 2 rider |
| Zoom, pan, fit | `#drawing-view-tools` | done: cameras, pan/fit/scale math and unsmoothed Alt-wheel/pinch events tested; real window verified ±, fit, cross-view scale lock and camera restoration (`build/documents-parity/screenshots/camera-restored.png`); keyboard/drag interactions not manually exercised | — |
| Visible parts and saved visibility presets | `drawing-parts.js` | done: all existing groups, wheel details, profiles and defaults retained; CanvasView publishes the final filtered SVG as Arc<str> and its presentation revision to all picking overlays; component/drivetrain, equipment and tube caches consume it. Hidden ancestors yield no component hits and root viewBox bounds are converted to model millimetres; cache/coordinate/history tests and real hidden-stem/crankset window pass | core `preview_switchable`; filtered SVG/revision for area 2 picking |
| Plan chainline dimensions | `#plan-chainline` | done: active/mean readouts and dimensions, language/grid/wheel preference composition without project edits tested; both references captured in the real window (`build/documents-parity/screenshots/chainline-{active,mean}.native.png`) | core `preview_in_language(..., chainline)` |
| Ground metrics block | `#ground-metrics` | done: all five readouts/help retained; real egui UCI/lean button requests reach area 2's actual windows without project edits, with applied-family gating; real-window ground/UCI/lean captures in build/desktop-contract-integration/screenshots/ | area 2 UCI/lean handlers |
| Detached drawing window | `detached-drawing.js` | done: one independent read-only native viewport follows framing, projection, language and visibility; show/close/reopen and safe SVG-copy logic tested; real child-window capture `build/documents-parity/screenshots/detached-child.detached.png` | egui deferred viewport |
| Annotations (dimensions and notes, pick on drawing) | `annotations.js`, `#annotation-dialog` | done: six kinds, edit/remove, fixed/datum anchors, missing-datum labels, limits/errors, picker and click-to-edit through core `project.annotations`; undo/atomic-error/40-item/coordinate-rounding and real rendered-note click tests pass; live editor/picker `build/documents-parity/screenshots/annotations{,-picker}.native.png` | core `project.annotations` |
| Comparison: revisions, history, photo overlay with calibration, differences, evidence, morph GIF | `drawing-comparison.js`, `#comparison-dialog` | done: revision capture/JSON import, read-only session undo history, four alignment anchors, opacity, dimensions/CSV, translated evidence and morph GIF; local JPEG/PNG/WebP (including EXIF orientation), A/B picking, datum/manual X/Z calibration and SHA-256-matched templates with Studio limits/atomic failures implemented and tested. Six-language photo forms and live `build/documents-parity/screenshots/comparison-{history,photo,photo-picker,photo-fields,photo-template}.native.png`; archive comparison now consumes area 5's existing one-shot handoff and returns through the archive handler | presentation `comparison`, `calibrate_photo`, `morph`; `Project::undo_documents`; sheet-pdf GIF |
| Sheet to scale: paper, scale, title block, grid, PDF, image, multi-project PDF, ZIP batch | `drawing-sheet.js`, `#sheet-dialog` | done: paper/orientation/auto or explicit scale/units/title/subtitle/language/font/grid and preference defaults; SVG/PDF/raster, immutable ordered collection, shallow JSON folders, atomic imports/20-page limit and cancelled writes implemented/tested. Six-language modal tests and live settings/three-project collection (`build/documents-parity/screenshots/sheet-{settings,batch}.native.png`); Poppler verifies three PDF pages/text, ZIP CRC passes | presentation `sheet` + `bikecraft-sheet-pdf` (rlib) |
| Drawing export: SVG, DXF, PNG/JPG/BMP | `drawing-export.js` | done: modal, immutable snapshots, whole/viewport limits, all encoders and six-language UI tested; close/reopen discards stale writes; real-window dialog and disabled over-limit export captured (`build/documents-parity/screenshots/export{,-limit}.native.png`) | presentation `dxf_source`, sheet-pdf `dxf`, `raster` |
| Construction table CSV (choose columns, other projects) | `construction-export.js` | done: column groups/defaults/preferences, current/additional projects, shallow folders, English locale order, file/count/byte limits, translated file/field errors and cancelled-write protection tested; real window captured columns and a three-project CSV export, independently checked as header + three rows × ten columns (`build/documents-parity/screenshots/construction-{fields,files}.native.png`) | presentation `construction` |
| Steering and rider animation GIFs | `steering.js`, `rider.js` | done: area 2 sends its unsaved document/configuration/phase or steering analysis/range plus encoder settings through OpenWith; area 4 validates and freezes that snapshot, owns cancellable encoding and refuses source changes; real shared GIF tests and shell-launched rider/steering draft windows in build/area5-contracts/proof/ | presentation `steering_animation`, `rider_animation` + sheet-pdf `animation` |
| Resolved special-family drawing (area 4): full tandem member graph (including paired mixte rails and translated attachment labels) and long-john topology, including omitted tubes, bent seat tube, extra members and cargo booms | `bikecraft-presentation/src/special.rs`, `bakfiets.js` `bakfietsFrameStrokes` | done: applied and standalone unsaved family drawings use resolved graph strokes, including mixte rails, omitted tubes, seat bends, extra members and cargo booms; live StudyDraft results/actual steering pose refresh the read-only side/plan viewer and SVG export, with source/close invalidation; core/render tests and tandem/bakfiets-study-drawing.png native checks pass | `project.special_frame.resolve`, resolved graph; graph-based strokes keep beams visible over the bucket |
| Applied tandem/long-john drawing/export availability (area 4): side view/SVG remain available; ordinary other views, sheets, annotations, comparison and parts controls disabled | `studio.js` `viewForProject`, `syncControls` | done for current entry points: native side-only view gates, help, parts/overlay and UCI/lean gates; all 12 applied family/variant combinations tested; tandem, long-john and ordinary longtail captured in the real window (`build/documents-parity/screenshots/{tandem-final,long-john-side,longtail-side}.native.png`). Sheet/annotation/comparison/GIF entries use the ordinary-project gate; the family drawing remains available | family study views/exports; material longtail keeps ordinary drawings/sheets |

### Frame and construction (area 1)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Geometry fields: position group (15 keys), rear group (13), seat (4), wheels (7), head (6), tubes (2) | `studio.js` `groups` | done: all 47 fields in Studio's homes (Geometria; Tubi: carro e forcellini, piantone, sterzo with taper, catalogue, BB shell; Cockpit: fork; Ruote: tyres, hidden with mounted wheels), Studio labels with unit and indicator, input validation, full-precision tooltip, Studio error texts | core `project.geometry` |
| Control modes: reach/stack, ETT/stack, ETT/angle, front-centre/head-length, handlebar XY, bar distances, hand polar; rear mode; BB mode | `studio.js` `modeOptions` | done: all selectors, availability/help and full-precision active values; hand-mode link opens the native grip-point editor (drop positions and X/Z offsets), through core edits/Undo; regression tests and live link/edit/save check | core `project.geometry` (`mode`, `values`, `constraints`) |
| Locks: per-field locks, frame lock | `#lock-frame` | done (frame lock button sits at the top of the Geometry panel, not in an inspector header) | core `constraints` |
| Drag head-tube top and rear axle in the side view | `studio.js` drag | done: Studio's `canDrag` and mode mapping (ETT, rear horizontal, axle-seat modes, rear x ≥ 0 refused); applied live as one undo step | — |
| Derived results (wheelbase, trail, standover, …) | inspector | done: calculated dimensions per section, derived-change list, board metrics and ground dimensions | — |
| Topology presets (diamond, step-through, …) | `topology-presets.js`, `topology-preset-ui.js` | done: four canonical presets, current/default comparison, descriptions and ordered host/lock blockers; atomic core edits and Undo; regression tests and real-window apply/Undo check | core |
| Shared special-frame catalogue from Topology (area 1): tandem, long john and longtail, each diamond/step-through/mixte/branched; beam/power-unit cards explicitly study-only | `special-frames.js`, `#special-frames`, `data/special_frames.json` | done: all 12 catalogue applications and study-only cards retained; tandem/bakfiets launchers reach standalone or matching persisted family controls without edits and block a different active family; core/route tests and native family-launchers.png in build/area5-contracts/proof/ | `project.special_frame.catalog`, `project.special_frame.apply`; replace name/geometry, one Undo, atomic assembly/lock refusals; same operation as area 5 wizard |
| Applied tandem/long-john frame controls (area 1): reference dimensions read-only, no drag/mode/topology/tube edits, explanatory text | `studio.js` `frameFieldLocked`, `syncControls`, `#applied-special-help` | done: ordinary reference fields, field/frame locks, modes, topology and tube editors gated by applied family; `special.catalog.active` help; longtail stays editable; family regression tests and real-window screenshots | persisted `special_frame`; material longtail keeps ordinary tools |
| Longtail edit guards and localized recovery (area 1): rear tyre/deck clearance and allowed deck position | `studio.js` `geometryErrorMessage`, `longtail.edit.clearance`, `longtail.edit.position` | done: retained invalid drafts, localized deck-position and tyre-clearance errors, focus/correction window and restore of last valid dimensions without history changes; regression tests for both guards and live invalid/blur/focus/restore check | `geometry.longtail`, `project.geometry` |
| Configure topology (extra tubes) | `frame-topology.js`, `#topology-dialog` | done: omitted top/down tubes, up to eight extra members and eight XYZ/member-hosted joints, dependencies, missing/omitted/rear hosts, original fraction precision, validation, atomic Apply/Cancel; regression tests and live node/tube editing | core |
| Nominal connectivity report | `frame-connectivity.js` | done: core report with nominal groups, proxy badges, abstract anchors and non-material envelopes; pending/retry and revision/generation/close invalidation; core regression tests and live report/reopen check | core `frame.connectivity` |
| Tube profiles and bends (round, oval, rectangular, aero; stock, stations, trim, reverse, roll) | `#tube-editor`, `studio.js` tube.* | done: all four kinds, stock/source, up to sixteen stations and three bends, trim/reverse/roll, catalogue reset, Studio validation/error texts and atomic Apply/Cancel; core regressions and live shape/apply/save check | core `project.geometry` tube payloads |
| Catalogue tube choice | inspector tubes group | done | catalogue in `core.rs` resources |
| Tube section inspector | `cad-section.js` | done: core outer/inner section contours, per-tube station selection, dimensions, stock/offcuts, wall minima/bounds with Studio precision; actual tube picking/highlight; regression tests and real-window section/report check | — |
| Seat sleeves (upper, lower) | `seat-sleeve.js` | done: independent upper/lower editors, length/wall/setback/radial gap, resolved bore/clearance summary, remove, Studio bounds/errors and Undo; core regressions and live edit/remove/save check | core |
| Rear triangle editor (dropouts, hood surfaces, stays, flange, offsets, bends, bridges) and study clearances | `rear-triangle.js`, `#rear-triangle-editor` | done: fixed/slider dropouts, independent references/hoods, four stays/flanges/XYZ offsets/bends, both bridges/oval/drill/nut/curvature, locked-frame slider, localized errors/reveal, part picking/highlight, nominal clearance intervals/witnesses and plan overlay; core round-trip/Undo tests and live edit/save/plan-pick plus native capture | core `project.rear_triangle` |
| Miter study and 1:1 template (head options, pre-cut, apply miters to 3D) | `#miter-dialog`, `studio.js` | done: all joints, head/pre-cut and physical SVG/PDF/DXF controls retained; selected joints dispatch an immutable BuildFrameWithMiters snapshot to SolidCraft, preserving retry/update options; explicit analysis dimensions, stale/omitted/unavailable joints and undeclared dropout walls are refused; real host and native miter-build.png checks pass | core `frame.miter`; host build options |
| Miter CNC simulation (one/both ends, drill, G-code, JSON report) | `miter-cnc.js` | done: single/paired ends, native profile import, plot/program selection, drilling, G-code/JSON/example exports, localized validation and result invalidation; core regressions and live import/paired calculation; indexed-angle text checked in all six languages and native shell-launched single-end English/paired-end Italian captures | core `frame.miter_cnc` |
| Workshop: fixture setup, cut list, per-tube stock and miters | `workshop.js` | done: fixture origin/tilt/extensions/reset/recalculate, point/settings tables, cut list/member stock/miters/finished spans, exact CSV exports and stale-result policy; core/setup/CSV tests and real-window captures of both tabs | core `frame.workshop` |
| Frame appearance (colours, marks, logos) | `frame-appearance.js` | done: base/eight part colours, up to twelve text/vector marks, normalized JSON logo import, dimensions/position/rotation/colour, limits and atomic Apply/Cancel; assembly/save/reopen/Undo regressions and real-window capture | core `project.appearance` |
| Frame evidence (sources of dimensions) | `frame-evidence.js` | done: Studio numeric-field selector and five provenance bases, per-field drafts, required source references, note, atomic source-only Save/Cancel, stale-project guard and one Undo; assembly/lock/geometry/save/reopen regressions and native valid/invalid-reference captures | core `project.evidence` |
| BCAD/CSV assumptions review | `#bcad-assumptions` | done: pre-adoption and persisted-default reviews share area 1's eight-digit localized formatter with text/code fallbacks; real host reports/persisted keys/save/reopen tested; BCAD and CSV review windows checked in Italian and English through isolated native fixture runs (build/area5-contracts/proof/) | area 5 import |

### Mounted components and rider (area 2)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Wheels and brakes: front/rear selection, tyre, rim, hub, visibility, ground info | `studio.js` `#panel-wheels` / `wheelsPanel` (renamed Wheels and brakes) | done: all mounted-wheel fields, front/rear selection, drawing visibility and ground readouts; no duplicate frame tyre controls/hint; native tests and real-window checks | core `project.geometry` `wheel_changes` |
| Fork and cockpit: add, fork type and suspension, headset, stem, flat/drop handlebar with hand positions | `studio.js` `frontEndGroups` | done: all fork/headset/stem/flat/drop fields, suspension, hand contacts and hand-contact request; Studio validation texts, native tests and real-window checks | core `assembly.front_end`, `project.geometry` `front_end_changes` |
| Steering study (clearances, mounted inputs, GIF) | `steering.js`, `#steering-dialog` | done: toe/front/mounted modes, per-side hand/lever validation, pose/sweep/worst controls, diagrams and native GIF encoder; core/UI tests and real mounted sweep/worst window checks | core `project.steering` |
| Fork travel and fork-steering domain | `fork-travel.js` | done: configured compression, fixed travel, worst-sample jump/playback, full steering/compression domain with limits and stale-result invalidation; core/UI tests and real 45-pose domain window check | core `project.fork_travel`, `project.fork_steering_envelope` |
| Seating: add saddle and post (rigid/dropper), full-extension position, references, fit reference | `#seating-panel` | done: all saddle/post fields, remembered dropper settings, full-extension controls, reference offsets, independent fit datum/restore; native tests and real-window checks | core `assembly.seating` |
| Drivetrain grid (chainrings and cogs by drag) | `drivetrain-grid.js`, `drivetrain-grid-model.js` | done: fixed 8–100-tooth rulers, drag/add/move/remove, keyboard and focus, presets, clear/restore drafts and atomic history; native pointer tests plus real preset/drag/save/undo/redo | core `assembly.drivetrain` |
| Rear derailleur, front derailleur, pedals, shoes left/right | `rear-derailleur.js`, `front-derailleur.js`, `pedal-fit.js` | done: all rear/front mounting, cage/pulley and pedal fields, independent platform/clipless shoes under Rider, toe/heel conversion and drawing picking; core/UI tests and real-window checks | core `assembly.drivetrain` |
| Drive sizing, chainline, gear table | `drive-sizing.js` | done: chain/single-speed/belt settings and candidates, active/mean chainlines, envelopes/bolt heads and all gear metrics/combinations; native tests and real-window checks | core |
| Brakes (rim, disc, mounts, rotors), now below wheel editors; drawing click opens Wheels and brakes | `brakes.js`, `studio.js` `bindBrakes(wheelsPanel)` / brake picking | done: disc/rim fields, mounts, envelopes and rear-bridge hardware; registered below wheels and reached by drawing picking; native tests and real-window checks | core `assembly.brakes` |
| Automatic disc-caliper placement (area 2): follow fork/stay mount by default, optional manual angle | `brakes.js` `#brake-{side}-automatic`; `brake.automaticPlacement`, `brake.automaticHelp` in six languages | done: automatic/null default, resolved angle read-only, manual toggle retains the resolved angle and Studio help; mount matrix tests plus live save/undo/redo JSON verification | `assembly.brakes`, null/omitted `caliper_angle_deg`; front fork, rear flat on chainstay, post/IS on seatstay; generic pose, no claim of real fit |
| Applied tandem/long-john mounted-tool availability (area 2): disable ordinary wheels/components, steering/travel, rider/fit/UCI/lean | `studio.js` `syncControls` | done for area 2: persisted-marker gates on its panels, toolbar, drawing picking and tool requests with Studio help; 12 family/variant tests and real tandem/long-john/ordinary-longtail windows | `special_frame`, family controls in area 5; material longtail is an ordinary frame |
| Rider: profile, measurements, postures, avatar, shoes, rider mass | `rider.js`, `rider-profile.js` | done: independent profile/body/provenance/posture, explicit avatar drafts/save/remove, shoes, shared rider mass records, native view/cycle/GIF/JSON; core/UI tests plus real full-precision avatar/profile saves and window checks | core `project.rider`, `assembly.rider` |
| Fit (scheme, formulas, origins, apply) | `fit.js` | done: bike/rider targets, measurements/estimates, custom scheme import/export/reset, origins and explicit undoable applications; native tests and real apply/save check | core `project.fit`, `project.fit.apply` |
| UCI checks with missing-measure inputs | `uci.js` | done: both pinned 2026 profiles, grouped optional overrides, validation, missing checks, stale-report invalidation and JSON report; native tests and live October/11-spoke result | core `project.uci` |
| Lean study | `lean.js` | done: side/phase, angle/slider, conservative plot, clearances, analytic first-contact jump, retry and drivetrain link; native tests and live contact check without edits | core `project.lean` |


Area 2 → area 4 picking integration is landed (uncommitted coordinator work):
`CanvasView::source_svg: Arc<str>` and `source_revision: u64` carry the final
filtered projection and its presentation token. Area 4 publishes them after all
local filters; unchanged SVG retains its Arc/token, camera reset does not reset
the token, and visibility-only changes do not create document history. Both area
2 consumers now use this source/token. Equipment and frame tube overlays also
used the pre-filter source, so their cache reads were migrated as part of the
same boundary. Hidden component ancestors and nonzero root viewBox coordinates
are covered by regression tests. No project JSON/core change is needed.

### Accessories, masses and library (area 3)

| Studio feature | Studio module | Native | Needs |
| --- | --- | --- | --- |
| Accessory mounts (patterns on tubes) | `accessories.js`, `#accessory-dialog` | done: all fields, 24 patterns, six hosts with availability, default/custom orientation, cage alignment, add/edit/remove/Undo and drawing selection; native tests and real-window audit pass | core `assembly.accessories` |
| Boss access and tool orientation | `boss-access.js` | done: per-mount/boss tool direction, unit/outward validation, bottle/frame/rack pairs and bounds, missing-obstacle and stale-result states; native tests and real-window audit pass | core `project.boss_access` |
| Cable guides, routes, cable steering and bottle clearance | `cables.js`, `cable-steering.js` | done: guide/stop/port fields, ordered free/guide-channel waypoints, list limits and reference guards, temporary steering selection with bottle bounds and stale-result protection, drawing selection; core/egui tests and real-window audit pass | core `assembly.cables`, `project.cable_steering` |
| Cargo: frame bag (with 1:1 PDF template), panniers, rack loads | `cargo.js`, `#frame-bag-dialog`, `#rack-load-dialog` | done: generated/custom convex bag outlines and area scaling, rack loads, both panniers with measurement copy and clearance/shoe summaries, SVG and exact-scale single-page/A4 PDF templates; core/egui/export tests and real-window audit pass | core `assembly.cargo`, `project.frame_bag_template`; sheet-pdf bag PDF |
| Rear rack | `rack.js` | done: all platform/mount/stay controls, percentage conversion, load dependency, clearance summaries and drawing selection; native tests and individual real-window audit pass | core `assembly.rack` |
| Frame pump | `pump.js` | done: all host/stroke/orientation controls, omitted-tube fallback, three clearance stages and drawing selection; native tests and individual real-window audit pass | core `assembly.pump` |
| Fenders | `fenders.js` | done: independent front/rear shells, optional fixed radius and stays, clearance summaries and shape-aware drawing selection; native tests and both real-window audits pass | core `assembly.fenders` |
| Mass analysis: items, editor, reconfirm, support tolerances, CoG and ground reactions, extra loads, CSV/JSON reports | `mass-support.js`, `#mass-panel`, `#mass-editor` | done: measured/declared/calculated evidence, provenance/quantity/uncertainty/centres, inventory/stale/orphan states, rider-only load editing in Ciclista, support tolerances and reaction bounds, CSV/JSON reports; core/egui tests and real-window audit pass; CSV and report metadata match Studio | core `assembly.mass_properties` |
| Component library: presets, vendor references (read-only), filters, extract, save, apply, import/export library | `component-library.js`, `#component-library` | done: all preset families and dynamic targets, review/confirm with one Undo, parameter evidence and warnings, extract/save/import/export, conflict-safe personal storage and original-file recovery, read-only vendor filters and sources; native tests and real-window audit pass | core `component.*` |
| Applied tandem/long-john equipment availability (area 3): accessories, boss access, cables, cargo, rack/pump/fenders, mass and library controls disabled | `studio.js` `syncControls`, `syncMassControls` | done: one area gate covers every equipment tool, UI, Open requests, active dialogs and drawing selection; both families/all variants tested, tandem/long-john disabled and material-longtail enabled in real windows | `special_frame`; ordinary longtail keeps its mounted-tool workflows |

### Project, studies and 3D (area 5)

| Studio feature | Studio module / host route | Native | Needs |
| --- | --- | --- | --- |
| Project wizard (preset, wheels, geometry, review, draft) | `project-wizard.js`, `/api/project-wizard` | done (portable host draft, all four steps, back/skip, JSON resume/export, guarded confirmation; current-host test and native form captured in `build/area5/proof/`) | host |
| Bike wizard (use, topology, rider, avatar, posture, review), including special-family choices | `bike-wizard.js`, `/api/project-wizard` version 2 | done: version 2 host catalogue/draft, all five steps, body/provenance/avatar and explicit profile copy, posture/review, guarded confirmation, portable resume/export; all family variants and both minivelo sizes tested; real rider/review/create windows captured in build/area5-next/proof/ | core + host wizard; shared catalogue supplies uses/variants |
| Special-frame wizard application (area 5): same 3 families × 4 variants as Topology, apply the complete model on confirmation, persisted JSON/reopen and Undo | `bike-wizard.js`, `project_wizard.py` version 2, `special_frames.json` | done: shared 3-family × 4-variant catalogue, canonical confirmation, persisted JSON/reopen and family-configuration Undo tests; live tandem confirmation opens its family controls (build/area5-next/proof/tandem-wizard-applied.png) | `project.special_frame.apply`; area 1 owns the Topology entry point |
| Longtail wizard configuration (area 5): wheels/tyres, deck geometry, frame geometry and optional load envelope; validation focus, review member count/clearance, portable drafts | `longtail-wizard.js`, `#bike-wizard-longtail`, `bike-wizard.js` | done: exact wheel/tyre/deck/frame/optional-load fields and limits, invalid-field focus, material member/clearance review, portable draft resume; all four variants tested; live form/scroll/review captured in build/area5-next/proof/ | shared longtail study field limits, `project.longtail.apply`, canonical family apply; no structural assessment |
| Minivelo 406/451 defaults and review (area 5): wheel-specific geometry, BB height and analytic full-revolution crank/pedal ground clearance | `bike-wizard.js`, `#bike-wizard-minivelo`, `data/minivelo_presets.json`; New preset picker | done: both wheel-specific defaults and clearance summaries tested through the host; BB height, full-revolution minimum clearance and Studio assumptions shown in native review; live creation captured in build/area5-next/proof/minivelo-review.png | `project.crank_sweep`; 170 mm cranks, 90 × 90 × 18 mm pedals, required 50 mm clearance; actual components/lean require a new check |
| Family configuration applied back to the active project (area 5): tandem/long-john dialogs load persisted configuration; explicit apply plus separate study save/CAD; unsupported/stale results block save/build | `tandem.js`, `bakfiets.js`, `#tandem-apply-project`, `#bakfiets-apply-project` | done: persisted active configuration/apply/Undo, graph-based side/plan study plots (including paired mixte members and cargo steering pose), translated front connectivity, separate portable study import/save and guarded family CAD; core/host tests and real native windows in build/area5-m3/proof/ | `project.special_frame.apply`, family solve/connectivity and CAD preflight |
| Import CSV with mapping preset and row choice | `#csv-dialog`, `/api/import-csv` | done (mapping JSON, one-based row selection, mapped/ignored/assumed review, guarded adoption; current-host test and native window captured in `build/area5/proof/`) | host |
| Import BCAD with preset | `/api/import-bcad` | done (preset, strict UTF-8 and size validation, frame preview, mapped/assumed review; current-host test and native window captured in `build/area5/proof/`) | host |
| Project archive: save, search, open revision | `project-archive.js`, `/api/archive/*` | done: save/search/pagination/open/download, exact-revision encrypted sharing and comparison return preserving query/page; native/core/host tests and populated archive/exact-share windows checked in build/area5-group2/proof/ | host |
| Shared archive (relay) and public archive (publish, manage, unpublish) | `/api/shared-archive/*`, `/api/public-archive/*` | done: configured startup relay availability, token/title search, encrypted fetch/decrypt/guarded adoption, public search/open and exact-content review with PUBLIC confirmation, owner publish/revoke and credential clearing; real isolated relay tests, six-language forms and native windows in build/area5-group2/proof/ | Existing host routes; launcher accepts shared_archive_relay in settings.json or BIKECRAFT_SHARED_ARCHIVE_RELAY |
| Encrypted share export/import (AES-GCM) | `studio.js` `#encrypted-share-dialog` (WebCrypto) | done: interoperable bundled CLI AES-GCM export/import, separate key, authentication, size limits and explicit guarded adoption; tamper/wrong-key/archived-revision tests and real native window in build/area5-m3/proof/ | existing `private_share.py` via bundled CLI; no new dependency |
| Templates: export from project, apply | `project-templates.js` | done: all nine kinds round-trip real files and reach their owning core/view reducer; atomic invalid-view/sheet recovery clears the candidate and retains live settings/history; native template and live sheet/visibility windows checked | core `project.template.*`; advertised view-settings provider |
| Generate 3D: SolidCraft with job status, cancel, retry, fresh build, update from a verified source, miter options | `#build-dialog`, `/api/build/*` | done: native job window, status/cancel/retry/fresh/update, canonical miter selection, persistent verified source references; real cancel/retry/miter/update/restore tests and live results screenshots | host |
| FreeCAD FCStd and STEP | `/api/freecad-build` | done: FCStd and FreeCAD STEP, independent downloads and stale snapshots; real exports and native window verified | host |
| Direct STEP (OCP) | `/api/step-build` | done | host |
| 3D results: manifest, validation report, mass report, BOM CSV, update report, source files | `#downloads` | done: all ten Studio artifact links, source files, revision/staleness and update summary; real files downloaded, restored and displayed | host download links in job status |
| 3D model preview with section plane and vertex measurement | `cad-preview.js`, `cad-section.js` | done: pinned verified-job mesh, native software depth renderer, drag/keyboard orbit/zoom/reset, exact axis sections/reverse/outline and whole/per-body extreme-vertex coordinates/deltas/distance; Studio mesh/section equivalence, six-language UI, real host and Italian/English window checks pass in build/area5-group3/proof/ | existing same-session host mesh download; no renderer dependency |
| Special studies: tandem, long-john/bakfiets, separate longtail study and beam (document, solve, connectivity and supported family CAD/FreeCAD) | `tandem.js`, `bakfiets.js`, `longtail.js`, `beam-study.js`; Topology study launchers | done: standalone family/longtail/beam workflows, graph plots/connectivity and supported CAD; failed longtail import preserves the previous valid study, exact input ranges/focus and stale exports tested; loaded abstract/rear-support beam windows checked in Italian/English in build/area5-group2/proof/ | core `project.tandem`/`bakfiets`/`longtail`; host `/api/*-document`, `/api/beam-build` |
| Power-unit study (area 5), now under Drivetrain instead of Fork/cockpit: housing, mounts, output, battery and study JSON | `power-unit.js`, `studio.js` `drivetrainInspector.append(powerUnitEntry)` | done: full Drivetrain study, fields/plots/clearance/placement, portable document save/load and built-in/personal housing/battery bindings; native/core/host tests and loaded study/binding windows checked in build/area5-group2/proof/ | `project.power_unit`, `/api/power-unit-document`; study-only family, not a complete bicycle preset |
| Applied tandem/long-john project/export scope (area 5): family controls/CAD remain, ordinary templates and generic 3D/STEP builds disabled; archive/open/save remain available | `studio.js` `syncControls`, `syncBuild`, `special.catalog.active` | done: applied tandem/long-john retain family controls/plots/CAD; generic builds and templates disabled with Studio explanation; archive/open/save retained; material longtail retains ordinary scope; tests and native family windows in build/area5-m3/proof/ | family-study build routes; material longtail retains frame CAD/workshop |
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

Current five-area contract integration (2026-11-17, macOS arm64):

- Exactly five merge commits: `c0cfdd7` (df02e9e), `b73cfaf` (0c5595f),
  `f28bd09` (f3b6053), `13cfd00` (5b124de), `5155688` (exactly 58015b0).
  PARITY note conflicts retain each area's own latest rows/notes. Native-message
  conflict retains all area-3 library and area-5 keys in contiguous blocks. A
  merge-only CoreFoundation bool/u8 declaration conflict is resolved to u8 in
  the last merge commit; no warnings are suppressed. Contract work is uncommitted.
- Fast release profile: `CARGO_BUILD_JOBS=4 CARGO_PROFILE_RELEASE_LTO=false
  CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`.
  Release build, all-target clippy with `-D warnings`, rustfmt and whitespace
  checks pass. The default native suite has 304 passed, 10 ignored; explicitly
  running all ignored tests serially adds 10 passed, including real SolidCraft,
  FreeCAD, family exports, wizards/import/archive and frame-assumptions tests.
  Combined: 314 passed, no failures. By area: frame 70, components 58,
  equipment 48, documents 58, project 39, shared 41.
- Desktop smoke passes against the existing merged-main Python runtime
  (`build/desktop-main-merge/runtime`, source 8fb3759; host/core sources have not
  changed in these native-only checkpoints). Edited STEP export, session guard,
  persistence, normal shutdown and forced-exit cleanup pass. Working directory
  checks precede explicit process stops. No push/deploy, installers or signing.
- New real-window PNGs are in `build/desktop-contract-integration/screenshots/`:
  visible parts, rider view, ground metrics/UCI/lean, applied sheet preferences
  and the archive-reference comparison. Each launches the built binary directly
  from the shell with `BIKECRAFT_NATIVE_SCREENSHOT` and its own config/data/log
  directories. No open command, app bundle, Cua or permission dialog was used.
  The screenshot hook now retries a pending capture after a missed framebuffer
  event; the initial lean capture missed its one-shot request and was closed
  through the smoke quit hook after its cwd was checked.
- Counts by inventory section: area 1 **19 done / 3 partial / 0 missing**;
  area 2 **15 / 0 / 0**; area 3 **10 / 0 / 0**; area 4 **15 / 2 / 0**;
  area 5 **12 / 3 / 6**. Shared shell rows are separate: **7 / 3 / 2**, plus
  one online-only n/a row. Counts preserve area-5's checkpoint statuses rather
  than claiming its unfinished branch work. Detailed evidence is in
  `build/desktop-contract-integration/summary.json` and adjacent logs.
- Deferred: the four contracts requiring area-5 work listed below; full native
  Linux/Windows builds, macOS permission flows and physical printing remain
  unverified. The full Python/web suites were not rerun for native-only changes.

Historical main-merge verification (2026-11-17, macOS arm64):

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

### Integrated contracts (group 1 checkpoint)

This supersedes the deferred contract proposals in the historical area notes.
The user authorized a single writer across all native areas for this integration.
Merge `a34926d` combines `ce752bd` and `4657ff3`; every area's inventory rows and
handover notes were retained. It is the only commit created during this turn.

- **Area 1 → 5, selected miters:** `Request::BuildFrameWithMiters { document,
  miter_joints }` carries the immutable click-time snapshot. The receiver validates
  that snapshot and canonical joint availability/exclusivity, starts the ordinary
  tracked SolidCraft job and keeps those options for cancel/retry/update/download.
  It never substitutes a later active document. The additive
  `Client::export_solidcraft_with_miters` helper uses the existing session/core,
  status and artifact paths; ordinary `Client::export` callers are unchanged.
  The previous `handoff::BuildRequest` + Open("export3d") path remains compatible.
- **Area 1 → 5, family controls:** Open("tandem") and Open("bakfiets") load the
  matching persisted family configuration or a standalone ordinary-frame study;
  a different active family blocks them. Open("family-controls") targets the
  active family; "long_john" aliases "bakfiets". Separate study IDs remain
  "longtail", "beam-study" and "power-unit" (under Drivetrain).
- **Areas 2/5 → 4, unsaved studies:** `Request::OpenWith { id, payload }` routes
  "rider-gif" with `{document, configuration, phase_deg}` and "steering-gif"
  with `{document, analysis, from_deg, to_deg}`. An optional `encoder` carries
  frames/width_px/delay_ms/repeat/boomerang. Area 4 validates, freezes and exports
  that snapshot without an edit; source replacement/change cancels pending work.
  Area 2's GIF controls now use this route rather than a second worker/file picker.
- **Area 5 → 4, family drawings:** OpenWith("family-drawing") carries
  `{family, document, configuration, result, handlebar_deg}`. The receiver validates
  through the linked core and follows a matching live `handoff::StudyDraft`,
  including the actual unsaved cargo steering pose; close/dirty/failed/stale
  drafts disable the viewer/export. Standalone routed snapshots are also supported.
  The graph-based `study_plot::svg` projection is shared, not a neutral project SVG.
- **StudyDraft API:** `handoff::study(ctx, kind)` retains exact document,
  configuration/result, handlebar_deg/optional bucket_wall_mm and source/generation.
  Consumers check `is_current` before use. IDs are tandem, bakfiets, longtail,
  beam and power_unit; consumers respect an unsolved cargo state.
- **Area 4 settings/archive:** sheets consume applied `sheet_defaults()` with
  separate raster DPI. Comparison consumes the one-shot archived revision and
  returns through Open("archive-return"), preserving the archive query/page.
  Documents publishes current validated "sheet"/"visibility" settings; template
  application validates atomically through the owning reducer and leaves project
  history untouched. Invalid templates reopen the candidate with its exact error.
- **Area 3 → 5 personal power presets:** the library publishes validated battery
  and power_housing revisions from its existing storage even while closed.
  Power-study choices combine them with built-ins and update without reopening;
  portable binding preflight stays on `/api/power-unit-document`. Manual parameter
  changes still drop obsolete bindings. Applied-family library gates are retained.
- **Proof hooks:** smoke `open.json` accepts the existing string ID or `{id,
  payload}`. A `capture-hold` file delays capture while a fixture import runs;
  the area writes `proof-result.json` and the runner releases it. All runs launch
  the binary directly with isolated data/config/log directories and
  BIKECRAFT_NATIVE_SCREENSHOT; no foreground tools, pickers or consent prompts.
- **Remaining relay contract (group 2):** the desktop launcher does not pass
  shared_archive_relay yet. Shared/public archive startup availability and UI
  remain to be completed. No Studio assets or Python host/core were changed here.

Verification: 321 default tests and all 14 explicit host tests pass (335 total);
strict all-target release clippy, fast release build and desktop smoke pass.
ffprobe independently decodes the unsaved rider GIF as three frames. Native
CSV proofs show 392,37512345 (it) / 392.37512345 (en); BCAD assumed defaults
show 73,5° / 73.5° without adopting the candidate.
The initial merged assumptions-test attempt needed BIKECRAFT_FRAME_FIXTURES;
its isolated rerun passed. Native proofs, fixtures and logs are under
`build/area5-contracts/`; tests use four Cargo jobs with LTO off.

Newly completed rows: area 1 special catalogue/family launchers, selected-miter
build, and BCAD/CSV assumptions; area 4 unsaved GIF context and family-study pose.
Area 1 now has 22/22 done rows; area 4 has 17/17. Areas 2 and 3 retain all done
rows. Area 5's remaining workflow audits and shared-shell work are the next groups.
No dependency/message keys were added and no other agents were used.

### Area 5 workflow audit (group 2 checkpoint)

Completed the five group-2 rows: local archive, shared/public archive, templates,
special studies and power-unit study. Area 5 is now **20 done / 0 partial /
1 missing**; the remaining row is the native 3D preview (group 3). Shared-shell
work remains group 4. Areas 1–4 retain their done rows.

- The desktop launcher forwards the optional startup relay from
  `settings.json` (`shared_archive_relay`) or `BIKECRAFT_SHARED_ARCHIVE_RELAY`
  (environment wins), validated by Studio's existing relay URL policy. Without
  it the remote archive controls stay hidden. No Studio host/assets/core changed.
- The native relay client retains Studio's same-origin check, Studio token and
  desktop launch-session guard. Public publication sends exactly the explicitly
  reviewed snapshot; an intervening edit refuses publication. Revoke requires
  the selected ID, owner credential and an explicit confirmation. Shared fetch
  uses the existing bounded base64 decoder and interoperable AES-GCM CLI, then
  the normal import confirmation and unsaved-project guard.
- Tokens/keys are masked, kept in dialog state and cleared on close/replacement/
  archive comparison or sharing transitions. Public search results persist across
  owner-state clearing as in Studio. Result lists disable when empty.
- All nine template kinds round-trip files and reach their actual reducers.
  Invalid sheet/visibility templates reopen the template dialog with its owning
  error and clear the invalid candidate (correcting the group-1 candidate
  retention). Settings and project/history remain unchanged on rejection.
- Standalone longtail import is atomic, preserving the last valid study/export
  on invalid input. Validation opens/focuses the rejected field and retains the
  last valid plot. Power plots now use Studio's outline/fill/marker conventions;
  loaded personal housing/battery bindings and source documents are visible.
- Native date presentation uses macOS's locale/system time zone (all six UI
  languages). Linux/Windows are not verified; their date fallback currently shows
  the epoch value, so the platform-specific date formatter needs a later port.
- Smoke requests can load `beam-study`, `longtail`, `power-unit`,
  `project-templates`, `archive`, `public-archive` and `shared-archive` fixtures
  through OpenWith. These do not auto-publish, revoke or adopt a fetched project.
  The screenshot-only `BIKECRAFT_NATIVE_PROJECT_DETAILS` opens the audited
  sections; public management uses the normal scroll area's bottom anchor.

Verification (isolated config/data/log/temp folders throughout):

- `CARGO_BUILD_JOBS=4`, release LTO off, opt-level 0, codegen-units 256:
  **327 default tests + all 15 explicit host tests pass (342 total)**;
  strict all-target clippy, fast release build and full desktop smoke pass.
- Python launcher/relay/public suites: **43 passed**. Their subprocess helper
  checks child working directories before signalling. The root native core CLI
  was built locally because these tests deliberately strip BIKECRAFT overrides.
- Relay writes were exercised only against an isolated loopback fixture with
  disposable credentials, encrypted file and SQLite database. No external relay
  or user's archive was touched; private fixture files have mode 0600.
- Real-window captures use the binary directly, with no foreground automation,
  file pickers or consent prompts. Evidence/logs/runners are under
  `build/area5-group2/`; captures include `beam-loaded-{it,en}.png`,
  `beam-rear-{it,en}.png`, `longtail-loaded.png`,
  `power-personal-{housing,battery,study}.png`, `template-geometry.png`,
  `archive-local-populated.png`, `archive-exact-share.png`,
  `shared-search.png`, `public-search-{it,en}.png` and
  `public-review-complete-{it,en}.png` in its `proof/` directory.

Files outside area 5: `areas/frame/mod.rs` exposes its existing strict decoder
crate-wide; `areas/documents/mod.rs` keeps exact template errors/atomic recovery;
shared `service.rs` adds the relay-only Origin header. The desktop launcher and
`tests/test_desktop_host.py` carry startup configuration/validation tests.
No dependencies, Cargo files, messages or other inventory rows changed. No other
agents were used; no commit, push, PR or deployment was made in this group.

### Area 5 native CAD preview (group 3 checkpoint)

The last area-5 row, 3D preview/section/measurement, is complete: **21/21 done**.
The five shared-shell rows (three partial, two missing) remain group 4. Previous
checkpoint notes above/below are historical where they list area-5 work as pending.

- `cad_mesh.rs` ports Studio's OBJ subset, 450,000-face limit, bounded finite
  vertices/normals, Float32 referenced extrema and first-vertex tie semantics.
  Global bounds retain unreferenced vertices, as Studio does. Object occurrences
  remain separate, including duplicate and unnamed bodies. Numeric token handling
  retains Studio's Number() integral decimal/exponent/prefixed-index acceptance.
- `cad_raster.rs` implements the orthographic camera, materials/normal lighting,
  depth buffer, per-fragment section clipping and depth-biased intersection lines
  in native Rust. Section construction retains exact classification (no epsilon),
  tangent/coplanar/degenerate rules and shared-edge duplicates. It makes no filled
  section or exact-CAD-dimension claim, matching Studio's existing texts.
- `cad_preview.rs` provides loading/failure/retry, pinned name/revision/staleness,
  drag and arrow-key orbit, pitch/zoom limits, +/−/0/reset, axis/bounds/midpoint,
  reverse and outline recomputation on slider commit. Measurements select six
  extrema over the whole mesh or either body independently, with duplicate-name
  indices, XYZ/delta/distance and all six localized catalogues. The canvas keeps
  Studio's viewport-based sizing and accessible label.
- Mesh loading and rasterization run outside the UI thread; a single render is
  in flight, obsolete frames are ignored, and close/retry/reopen cancels/discards
  old work, textures and selection state. The generated source stays pinned while
  the active project changes. No project edit/history or new host route is used.
- `export3d.rs` exposes the preview from completed results and the toolbar even
  when only a completed job was restored. It consumes Open("cad-preview"); the
  existing OpenWith hook can resolve a verified `job_id` with optional section,
  point and body selections for isolated proofs. Capability revocation closes the
  preview. FreeCAD/direct STEP/beam result types retain their existing scope.

Verification (own `build/area5-group3/` config/data/log/temp folders):

- Fast release (four Cargo jobs, LTO off, opt-level 0): **339 regular tests + all
  16 explicit host tests pass (355 total)**; strict all-target clippy, release
  binary build and complete desktop smoke pass. Existing groups remain green.
- A new real-host test builds and verifies a SolidCraft job, fetches its mesh,
  sections/measures/renders it and reopens the pinned source as stale after an
  active-project edit. It also checks refusal of a missing mesh capability.
- `compare_studio.cjs` imports the unchanged Studio parser/section helper in Node.
  On the real 46,944-triangle, nine-body OBJ, native/Studio bounds, every body and
  whole-mesh extremum, and **all three complete section segment arrays match
  exactly**. Native 900 × 400 section rasterization measured about 0.1 seconds in
  the unoptimized proof profile; this is one model, not a maximum-size benchmark.
- Unit witnesses cover invalid/oversize meshes and indices, Float32 ties, duplicate
  bodies, crossings/in-plane edges/tangencies/degeneracy/no epsilon, cube section
  perimeters, depth ordering/reversal/cancellation, real egui pointer/keyboard
  controls, six-language forms, lifecycle cleanup and capability gating.
- Direct-binary native window captures (no foreground automation, pickers or
  consent prompts): `proof/cad-section-{it,en}.png`,
  `proof/cad-measure-{it,en}.png`, `proof/cad-reverse.png` and
  `proof/cad-whole-model.png`. Fixtures include the real OBJ, measured JSON,
  section raster and replay request. `final_checks.sh` records the final checks;
  `proof/studio-match.log` records the exact comparison and render timing.

Only area-5 project files and this row/notes changed: three new CAD modules,
registration, export integration and the catalogue test scanner (which now scans
production code before test-only fixture strings). No other-area/shared Rust
files, messages, manifests, dependencies, Studio assets, Python host/core or
workflows changed. No agents, commits, pushes, PRs or deployments were used.
Linux/Windows, maximum-size interactive performance and GPU/WebGL pixel equality
are not verified; this implementation uses the permitted native software renderer.

### Shared shell completion (group 4, current)

All five remaining shell rows are done. The current inventory has **no partial or
missing native rows**; browser-only online deployment remains n/a. Area 5 remains
21/21 done. Historical unfinished lists below are superseded by the current rows
and group-1 through group-4 verification notes.

- `shell/creation.rs` prepares immutable, named candidates through the linked
  core, with Studio defaults, preset descriptions, blank-name/core errors, Cancel,
  wizard launch and explicit discard text. All six core presets and material
  longtail are supported. The latter uses `project.special_frame.apply` because
  the shared core does not have a `project.new("longtail")` preset. Confirmation
  uses the existing unsaved-project guard; no host/core change was required.
- `Request::ReplaceProject` now carries explicit `unsaved: bool`. New/import/CSV/
  BCAD/project-wizard/bike-wizard results need saving and retain the close guard;
  local/public archive and encrypted-share opens retain Studio's saved state.
  This corrects the earlier shell's clean-state interpretation of generated
  replacements. Every native caller and the guarded shell receiver is updated.
- `shell/workbench.rs` routes the four Studio tasks to existing owners without
  document edits. Invalid geometry disables the steering/export task entries.
  F6 focuses the drawing; Shift-F6 restores the last editor control or its palette.
  Focused text edits retain their own Undo handling.
- Geometry publishes a transient `EditorRecovery` through the shared context.
  The status line exposes exact-field correction, restoration of the last valid
  values, and retry of the rejected draft. Core restart reconstructs the linked
  resources and redraws the same valid project without changing history/dirty
  state (there is no browser worker to restart). Display-only revision changes
  no longer discard an invalid geometry draft.
- `shell/checks.rs` mirrors Studio's finding labels and destinations, including
  per-cargo-part, per-mount and rear-member selection. The review list/count follows
  every valid preview and Undo. The fork-axle destination opens and focuses the
  existing optional field; declaring it starts at the mounted wheel's nominal
  diameter, avoiding the previous rejected 1 mm default. Rear review reveals the
  exact member's clearance header and scrolls/focuses it immediately.
- `shell/palettes.rs` owns independent open/front order, six-slot cascade, user/
  placed positions, scroll and the dock. Headers have keyboard focus/tooltip,
  4 px drag threshold, grip double-click reset, 16/64 px Alt-arrow movement,
  Alt-Home reset, drag cancellation on Escape/pointer loss, and focused-palette
  Escape close. Modal editors keep their own Escape behavior. Open/placed/moved
  state is stored atomically in isolated `config/palettes.json`; malformed storage
  falls back to memory. Closing/reopening and resize preserve the other palettes.
- At <=760 px only the front palette is displayed above the reachable bottom
  dock, with an open-palette selector; switching back retains wide placement and
  scroll. Native minimum width is 560 px. Shared toolbar text and the grouped GIF
  menu wrap as whole controls instead of becoming clipped vertical text.

Verification, entirely under this worktree's `build/area5-group4/`:

- **356 regular tests + all 16 explicit host tests pass (372 total)**. Strict
  release all-target clippy, fast release build, complete desktop smoke and
  `git diff --check` pass. Four Cargo jobs, LTO off, opt-level 0, 256 codegen units.
- New witnesses use the real egui frame and events: creation validation/button/
  unsaved guard, all seven presets, task buttons, draft correction/retry/restore,
  review routes and live fork-axle resolution/Undo, rear clearance reveal, palette
  ordering/layout reload/malformed storage/narrow selection/scroll, header move/
  reset/drag-cancel/Escape, F6 focus return and six-language narrow menu bounds.
- Fifteen direct-binary native framebuffer captures in `proof/`:
  `new-named-{it,en}.png`, `studio-tasks-{it,en}.png`,
  `geometry-recovery-{it,en}.png`, `project-review-{it,en}.png`,
  `new-invalid.png`, `new-longtail.png`, `geometry-restored.png`,
  `palettes-wide.png`, `palettes-narrow.png`, `task-geometry.png`, `task-export.png`.
  The last two reach the actual owner controls. The narrow proof is a real
  650 × 900 window. Representative final captures across all five rows were inspected; no foreground automation,
  file picker or macOS consent prompt was used. The initial narrow capture stalled
  on toolbar wrapping; the corrected layout and final rerun pass.
- Config/data/log/temp and relay credentials were isolated. The disposable local
  relay exercised the full existing host suite and is stopped after verification.
  No user archive/config, external relay, other worktree or CI workflow was changed.

Shared files: `area.rs` adds recovery advertisement and replacement save state;
`project.rs` adds explicit unsaved marking and linked-core retry; `shell.rs` wires
creation/navigation/palettes/status, whole-control toolbar wrapping, input Undo
and narrow window bounds. New shell implementation/tests live in
`shell/{creation,checks,palettes,workbench,tests}.rs`.

Other-area changes: `frame/geometry.rs` exposes recovery/task/field routes and
retains invalid drafts across display redraws; `frame/rear.rs` reveals selected
review clearances; `components/{mod,cockpit,controls}.rs` exposes/focuses the fork
axle and supplies its valid nominal default; `documents/{mod,canvas}.rs` supplies
drawing focus and grouped-menu wrapping. Area-5 files: `project/mod.rs` exposes
existing file helpers crate-wide; imports/wizard/bike_wizard set unsaved=true;
archive/remote/share set unsaved=false. No dependency, manifest, message,
Studio asset, Python host/core or workflow change. No other agent was used, and
no commit, push, PR or deployment was made. Linux and Windows remain unverified.

### Historical area 5 checkpoint 3 verification and outstanding work

- Local isolated commands: `build/area5-m3/cargo.sh test --release` (135 passed,
  13 deliberately ignored); all 13 ignored host/CAD tests ran serially and passed.
  The archive-share revision regression also passed after its final extension.
  Release build, clippy `--all-targets -- -D warnings`, and real desktop smoke
  pass. Proof/config/data/log/temp directories are all under `build/area5-m3/`.
- Native screenshot flag captures: `proof/tandem-native.png`,
  `bakfiets-native.png`, `longtail-native.png`, `power-unit-native.png`,
  `encrypted-share-native.png`; live expanded graph: `front-connectivity-live.png`;
  templates: `project-templates-live.png` (all under `build/area5-m3/`).
- Area 1's quantity patch was reviewed read-only. Its frame formatter is absent
  on this branch, so imports use area 5's existing localized number formatter
  at eight decimal places, preserving text/tube codes. Mapped and assumed values
  have tests in all six languages, including Italian comma and English point.
  The requested real Italian/English pre-import review remains unverified:
  native file selection did not deliver a file, and foreground automation was
  refused because a system consent prompt was present. No prompt was answered.
- Remaining integration: area 4 sheet defaults, comparison and sheet/visibility
  template consumers; area 3 personal power/battery presets; shared/public archive
  relay startup availability. The corresponding contracts are above.
- Remaining area work: shared/public archive UI, loaded beam and localized import
  review interactive proof, complete personal-preset integration, and native 3D
  preview/section/vertex measurement. No renderer dependency was added.
- Header New has no core `longtail` preset (`project.new` rejects it); material
  longtail creation works through the v2 family wizard/canonical apply. A header
  preset addition is an area 1/core integration, not an area 5 host edit.
- Shared source files, manifests, locks and message blocks were not changed.
  No other agents were used; no commit, push or PR was made.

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

- **Area 1 — frame (37fe7d1 checkpoint plus current work):** geometry,
  modes/locks/drag, topology/connectivity, tubes/sections/sleeves, rear triangle,
  workshop and appearance are registered and verified. The focused hand-contact
  editor is owned here and handles `Request::Open("hand-contact")`. Evidence and
  the CNC recheck are complete in the current checkpoint; imported-default
  review is implemented but blocked on the small area-5 locale correction below.
  Area 1 now has 19 done rows, 3 partial and no missing rows. The two feature
  integrations below remain deliberately deferred; keep their inventory rows
  partial until their receivers are merged and tested. Current verification:
  158 tests passed (70 frame, all 5 runtime tests explicitly enabled), strict
  release clippy, rustfmt and the release app build, using two Cargo jobs and
  the no-LTO iteration profile. Logs, fixtures and native framebuffer captures
  are in this worktree's `build/frame-m4/`.

  **BCAD/CSV assumptions audit:** area 5 already renders the pre-adoption
  `#bcad-assumptions` equivalent, CSV default-field names, mapped fields and
  guarded adoption. Area 1 now provides the persisted assumed-field list and
  evidence editor after adoption; real-host regressions compare its sorted keys
  with both import reports and verify Save/reopen. A remaining area-5 formatting
  defect prevents claiming full pre-adoption parity: `imports.rs::quantity`
  hard-codes decimal points and does not take the UI locale. Studio uses
  `number(value, 8)` for mapped and assumed dimensions in every language.
  The compatible formatter is available without a shared-file edit:

  ```rust
  use crate::areas::frame::assumptions::format_quantity;
  // Signature: fn(&serde_json::Value, &str) -> String
  let display = format_quantity(value, cx.tr.language());
  ```

  During integration, area 5 should replace its local `quantity` formatter and
  its two call sites with this helper, passing `cx.tr.language()`. It returns
  a bare localized eight-digit number, a literal string/catalogue code, or `—`;
  the caller still supplies the existing Studio unit texts. The frame-owned
  full-list `quantity` additionally supplies degrees/mm for its read-only list.
  An exact, unapplied patch is staged as an artifact, not in Git:
  `build/frame-m4/area5-import-quantity.patch` (`git apply --check` passes).
  Recheck the actual pre-import BCAD and CSV review in Italian and English after
  the call sites are integrated; the assumptions row remains partial meanwhile.
  No area-5 or shared Rust source was edited in this checkpoint.

  **Area 1 → area 5: selected-miter SolidCraft build contract.** The coordinator
  adds this variant to `area.rs::Request` (types below use existing imports):

  ```rust
  BuildFrameWithMiters {
      document: serde_json::Value,
      miter_joints: Vec<String>,
  },
  ```

  Area 1's `frame::miter::Miter` emits it from `miter.build.start` and closes its
  modal. `document` is the immutable active-document snapshot at the click;
  `miter_joints` contains the selected raw joint IDs from
  `frame/miter_model.rs::JOINTS`, with no duplicates and never both `down_bb`
  and `down_bb_seat`. Empty selections, explicit analysis-only head diameters,
  unavailable/omitted joints and dropout targets without a declared flange wall
  do not enable this action. Selection is native study state, not a project edit.

  Area 5's `project::export3d::Export3d::handle` owns this request, chooses the
  SolidCraft destination and starts/follows the job using that supplied snapshot
  and joint list (never a later `cx.project.document()`). Add an additive service
  method, leaving `Client::export` and existing requests compatible:

  ```rust
  pub fn export_solidcraft_with_miters(
      &self,
      document: &serde_json::Value,
      miter_joints: &[String],
      destination: &std::path::Path,
  ) -> Result<crate::service::Exported, String>;
  ```

  It obtains `core` and the session token through the existing client/session
  path, then posts `/api/build/start` with `{document, core, miter_joints}`;
  retains the options for retry/update; follows status and downloads the same
  SolidCraft/STEP outputs as the ordinary SolidCraft export. It uses the normal
  `Cx` notices and `Event::Exported` result; no callback to area 1 is needed.
  The host already accepts `miter_joints`; no host/core edit is requested.

  **Area 1 → area 5: family-control launcher contract.** Reuse the existing
  `Request::Open(String)` type; no new shared enum or document state is needed:

  ```rust
  // Area 1 catalogue family "tandem":
  Request::Open("tandem".to_owned())
  // Area 1 catalogue family "long_john":
  Request::Open("bakfiets".to_owned())
  ```

  Area 5 registers exactly these IDs on its tandem and long-john study areas.
  The receiver reads `cx.project.document()` at dispatch: with matching
  `special_frame.family`, it initializes the dialog from
  `special_frame.configuration` and the persisted variant and enables the
  separate explicit apply-to-active-project action; on an ordinary frame it
  opens the standalone family study with its normal defaults. The request
  itself neither applies a catalogue variant nor changes the document. A
  different applied family blocks the launcher, as Studio's catalogue does.
  Area 1 enables these two currently disabled buttons only after the handlers
  are merged; it hides them for longtail, beam and power-unit cards. Area 5
  retains ownership of solve/stale validation, family apply/Undo, study save
  and family CAD. Applying a catalogue card remains area 1's atomic core edit.

- **Area 2 — components/rider:** all 15 inventory rows are done, with core/UI
  tests and real-window checks. Steering and rider use in-process core queries
  and the shared Rust GIF encoder; body profiles, avatar studies and mass records
  retain Studio's separate persistence. The native suite passes 145 tests
  (57 area-2 tests), with four staged-runtime tests ignored; clippy and the fast
  release build pass. Evidence: `build/desktop-components-round4/` (screenshots,
  JSON fixtures, GIF decoder checks and logs). No shared code or dependency change.
  The picking handoff is now integrated with the final rendered SVG; the new
  hidden-ancestor/viewBox regression passes alongside all existing area-2 tests.
- **Area 3 — equipment:** all ten inventory rows are done on macOS arm64.
  Accessories/boss tools/rack/pump/fenders retain the previous checkpoint;
  cables/routes/steering/bottle clearance, cargo/custom bags/panniers/templates,
  mass/CoG/support/rider loads/reports and the component library are complete.
  Native suite: 141 passed, 4 existing staged-host tests ignored; equipment:
  48 passed (23 new witnesses). Clippy and the fast release build pass with two
  Cargo jobs, LTO off, opt-level 1 and 16 codegen units. Reproduce with
  `python3 build/equipment-next/verify_native.py` in this worktree (ignored proof
  script); logs, current-core fixtures, real-window screenshots and export
  evidence are in `build/equipment-next/`. The mass CSV is byte-for-byte equal
  to Studio's formatter for the fixture, and JSON metadata matches the host.
  Bag SVG has a 100 mm ruler; the exact-size PDF and nine-page A4 example have
  checked physical page dimensions. Native Save/Cancel/Remove/Apply/Undo flows
  and all six languages have egui tests. The library stores personal presets in
  `config_dir/component-library-v1.json`, locks and compares original bytes
  before replacing it; corrupt originals stay exportable and external changes
  are never overwritten.
  Only area files, these area-3 rows/notes and five six-language native keys in
  the contiguous `desktop.equipment.library.*` block changed. No Cargo contract,
  host/core, Studio asset or other-area changes. Native locale comparison uses
  the existing macOS CoreFoundation framework; non-macOS collation fallback and
  Linux/Windows remain unverified. The full packaged-host/CAD smoke, four ignored
  runtime tests, physical printing and file-dialog selection were not rerun.
- **Area 4 — documents:** 15 of 17 rows are now done after coordinator integration. Views with mounted-cockpit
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
  Remaining partial rows: unsaved-study GIF context and family-study pose.
  Visibility picking, rider view and ground-metric destinations are now done. The relevant
  cross-area contracts are below; no additional independent panels remain.
  Independent export evidence from the previous checkpoint is under
  `build/documents-parity/third-exports/` (Poppler PDF render/text, ZIP CRC and
  ffprobe GIF frame counts). No CI, CAD-host smoke or staged-runtime tests ran
  in this round; the native proof runs report `runtime_missing` and do not need
  a host for these linked-core tools.

  Implemented coordinator projection contract (uncommitted): the final SVG and
  presentation token are direct `CanvasView::source_svg: Arc<str>` and
  `source_revision: u64` fields (rather than the earlier nested DrawingProjection
  proposal). Both component pickers, equipment and tube overlays consume them.
  Display-only changes invalidate picking without modifying project history.
  Hidden ancestor groups are excluded and component bounds undo the SVG root's
  viewBox transform before `CanvasView::to_screen`. Real egui tests route the
  rider and ground-metric buttons into the merged rider/UCI/lean windows.

  Implemented shared history boundary:
  `Project::undo_documents(&self) -> Vec<serde_json::Value>` returns cloned undo
  states, newest first, excluding the current state and redo branch, capped at
  the existing history limit. Area 4 calls it when opening comparison and uses
  a selected document only as a read-only reference; tests cover gesture grouping,
  rejected edits, undo/redo and the history bound.

  Rider and ground-metric routing is now implemented and verified through the
  existing `Request::Open(String)` IDs "rider", "uci" and "lean". Applied
  preferences are consumed through `preferences::current(ctx).sheet_defaults()`;
  sheet payloads exclude DPI, and the separate raster DPI uses the applied value.

  Still deferred this round (no shared implementation):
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
  Archive comparison uses the existing area-5 handoff instead of the proposed
  OpenWith route: documents advertises `comparison_ready`, consumes
  `take_comparison` on Open("comparison"), validates the reference, forces revision
  mode and shows `comparison.archiveReference` with 12 revision characters.
  Closing sends Open("archive") without adopting the reference. That existing
  handler reloads and clears its search filter; preserving that filter requires
  a later area-5 change. The archive row remains partial for encrypted sharing.

- **Area 5 — project:** preferences, named wizards/family creation, import,
  project name, local archive/share, core templates, guarded CAD/results and
  native special/power-study UIs are implemented. Remaining: area 4 sheet/
  comparison/view-template consumers, area 3 personal-study presets, shared/public
  archive relay/UI, loaded beam/localized import interactive proof, and native
  3D preview/section/measurement. See checkpoint 3 notes and the owned rows above.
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
