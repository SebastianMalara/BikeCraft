# BikeCraft 1.6.0 release verification

**The release gate is red.** SolidCraft 0.59.0 rejects multiple STEP round trips. The same failures reproduce with 1.5.0 and the same executable. The integration candidate remains local. The user preview endpoints still report 1.5.0.

The integration branch is `ghostex/81294737`. Its baseline is `7dd436f661a163611d92f3241b5815eae733d263`. The final product source for both editions is `33aeaadcab15fd8acb5dea068bb9f6f65c8f1205`. The preceding full verification used `cdc5caeff3ef25e0b215d7b0045cdb3ec0e86362` (Online) and `cb46acc2bf20c1cf66fcccd821f1a76a927f49cd` (Self-hosted). The later product change compacts the shared stylesheet on short landscape screens. The later test-only commits update interactions with the collapsed drawer and asynchronously populated wizard. The verification report commit can be resolved with `git log -1 --format=%H -- docs/verification/release-1.6.0.md`. The evidence index is in the Ghostex evidence store under `bikecraft-1.6/integration-gate/index.md`. The bulk archive is `ghostex-prove/bikecraft-1.6-gate`. Artifact and log names below are relative to that archive.

## Integration

| Branch tip | Merge | Resolution |
| --- | --- | --- |
| `c547e136` | `8048f5e7` | Resolved the three conflicts in `studio_floating_panels_smoke.cjs`, `studio_panel_chooser_smoke.cjs` and `studio_ux_smoke.cjs`. The floating-panel smoke keeps the 1.5.0 clamp calculations, keyboard grow/shrink checks and headset touch target. The chooser keeps drawing size before and after opening a panel plus evidence captures. The main UX smoke preserves the accepted SVG and preview sequence assertions and takes the full-window gestures from the branch. |
| `05c4b025` | `66b7d74b` | Moved the authored-section notes from the conflicting changelog into the new release entries. In `panels/stay-section.js`, retained explicit hidden and disabled updates for required stay-profile fields so their UI state and form validation agree. |
| `34651aa5` | `3af2bc14` | Combined the full-window and component export changes in `studio-ux.md`. In `studio_ux_smoke.cjs`, retained the component export, import review and pointer smoke entry points. In `index.html`, placed the individual-body STEP controls in the relocated 3D results under the drawing disclosure. |
| `c4355c38` | `90678f58` | Clean merge. The Project chooser exposes six archetypes in sizes S, M and L. |
| `43f2361d` | `c5c78278` | Clean merge. Added the epic plan and the Alfine 11 single-cable study. |
| `a673461f` | `62a9b9f6` | Clean merge. Applied neutral .bcad file labels while preserving saved identifiers. |
| `fa32ee63` | `434d45f4` | In `core-worker.js`, kept both the picker and lab operations. In `drivetrain-wizard.js`, review retains the Alfine lab entry and treats compatibility findings as advisory. The picker remains busy while its requests finish. In `studio.css`, kept both panel styles and the wider wizard for fit details. |
| `1062bcad` | `8e3ee7d3` | In the conflicting `options()` and `gearStep()` paths of `drivetrain-wizard.js`, kept specifications, selected out-of-spec parts and the toggle. Gear options are sorted by speed and range inside localized speed groups. Revealed incompatible entries keep their speed grouping. Both SQLite snapshots were rebuilt from the combined catalog JSON. |

Both SQLite snapshots passed integrity and foreign-key checks. Each matches the JSON projection of 1,463 component records, 197 tube records and 636 sources. The catalog contains 353 cassettes, 402 chainring sets and 159 rear derailleur records. The 340 added cassettes and 397 added crankset and chainring records link to 255 distinct official sources, with a cited tooth specification for every addition. `examples/` is byte-identical to 1.5.0. The second catalog pass at `ebc957fa` arrived after verification began and remains outside this candidate. The two egui application workstreams were excluded.

## Corrections during verification

- `1b5a91ce` applies Rust formatting to two merged lines.
- `02cddaf4` places the Online edition notice above the workspace. Its former insertion anchor moved inside the normally collapsed drawing details. The first Online smoke reproduced the hidden notice.
- `b756f5f3` checks the portrait rotate prompt before exercising the cross-section editor after rotation.
- `f9e6af8d` preserves the accepted geometry, SVG and preview sequence assertions while allowing the headset hit target to resize with the viewport. The Online language smoke checks that the reachable panel stays above the notice wherever the rectangles overlap.
- `325f63be` includes the legacy cranksets in the Online core bootstrap, matching Self-hosted.
- `668f8e69` selects the documented legacy frame by ID in catalog schema tests so the assertions keep their original fixture after catalog reordering.
- `b2a966de` documents the picker and three lab operations in the core inventory. Three picker cases join the parity scenarios.
- `e74fd3b4` reaches the completed 3D results through the drawer's review link and compares the underlying accepted SVG, document and preview sequence when tube-profile validation rejects an edit.
- `a043d3d7` gives the Alfine diagram and results table distinct accessible names in all six languages. Real Chrome 200% zoom revealed that the two landmarks shared a name when both were visible.
- `d41f29d2` lets the native and STEP FreeCAD workers verify exact section lofts with independent five-minute deadlines. Studio allows both stages to finish.
- `652f2646` removes the obsolete sticky drawing-board stacking context, keeps a detached rider editor out of the first render, and gives the landscape drivetrain panel space for both gear groups. A floating palette previously intercepted drawing flyout clicks. The rider editor intercepted clicks on the Guide link when JavaScript was disabled.
- `ffe97133` requires the local gate's own Studio child to announce readiness before probing HTTP. The port-collision witness refuses a pre-existing server and accepts the intended listener.
- `d88ba2ac` updates the advisory-fit browser assertions and adds the 1366 × 768 and portrait-to-landscape picker runs.
- `780a7ebe` accounts for the Online notice in the drawing witness and validates the separate lab dictionary with the other Studio translations. The standalone contract verified all 79 lab keys in all six languages.
- `cb46acc2` neutralizes two plain-prose references to a geometry calculator in public docs, retaining its command identifiers.
- `4a22339c` makes the Rust parity fixtures and benchmark respect the native binary selected by the CAD driver. The isolated driver's binary is built under its evidence directory. All 136 affected cases passed after the fixture change.
- `f1b2a7da` dismisses the notice again on reload before asserting how many dimension labels fit.
- `d2b0b145` waits for the asynchronous compatibility checks before advancing the wizard in older smoke helpers.
- `a0e9aa1e` verifies that the full-window drawing occupies its stage and keeps the same bounds when a panel opens.
- `6fc629ec` compares recovered drawing geometry independently of screen-fitted dimension overlays in the worker recovery smoke.
- `99466b40` compacts the Online notice on short screens. In the first Italian landscape viewport, the visible drawing grew from about 30 to 90 CSS pixels with the notice open and reached 132 CSS pixels after dismissal.
- `cdc5caef` checks the same camera centre and pixel scale across localized reflow. The responsive viewport is allowed to expose a different vertical extent.
- `937437e9` accounts for fractional layout when checking the minimum drawing height. `4a8b69d9` checks the real portrait rotate prompt and closes the drawing flyout before switching panels in the visibility smoke.
- `3608cdb4` reopens the drawing visibility controls after switching to the drivetrain panel. `02ea5c23` and `23512748` close a covering palette before selecting a rear dropout or cable guide with a real pointer. The tests still require those selections to open the corresponding controls.
- `33aeaadc` keeps translated header links on one line and tightens project chrome in short landscape viewports.
- `08df5df1` opens the drawing drawer before interacting with SolidCraft results, including after reload and in a new tab. Real SolidCraft reopened nine closed bodies at both landscape sizes.
- `cb59579e` waits for compatibility before advancing the legacy grid smoke and scrolls the drag handle clear of the sheet tools at 200% zoom. It keeps both the real pointer hit and the exact drivetrain document assertions. `229bb7f3` measures the removal drop target after scrolling the gear ruler. The 200% zoom and catalog replay passed on both final editions.

## Catalog source spot-checks

| Verified value | Manufacturer source |
| --- | --- |
| Shimano CS-M9200-12 9–45T progression | [2026–2027 Specifications Handbook v3.0, PDF page 56](https://productinfo.shimano.com/pdfs/product/thisyear/2026-2027_Specifications_v030_en.pdf#page=56) |
| microSHIFT CS-G110 11–25T 11-speed progression | [CS-G110 specification](https://www.microshift.com/models/cs-g110-11-25t/) |
| Garbaruk 13-speed GEN2.0 XPLR 10–52T progression | [Garbaruk product specification](https://global.garbaruk.com/shop/13-speed-gen2-0-cassette-for-xplr-xd-xdr-freehub-2162) |
| Campagnolo Super Record 13 55/39T | [Super Record 13 crankset combinations](https://www.campagnolo.com/si-en/super-record-13-crankset/CFCSUPERRECORD13.html) |
| SRAM Rival FC-RIV-D1 48/35T | [Rival crankset specifications](https://www.sram.com/en/sram/models/fc-riv-d1) |

The native picker retained **14 of 159** rear derailleurs for the 10-speed 11–36T cassette with 40/24T rings. Seven runs on the full 353-cassette candidate set took a median of 143.5 ms and seven on the rear derailleur set took 130.9 ms, including native process startup and catalog parsing. At 1366 × 768 and 844 × 390, opening the currently applicable cassette list took 128 and 101 ms in Online and 103 and 109 ms in Self-hosted. The rear derailleur picker took 63 and 68 ms in Online and 65 and 71 ms in Self-hosted. These browser samples and their axe results are in `browser/header-exact-packages/` under each edition’s `catalog/test.log`.

## Automated and packaging results

| Gate | Recorded result |
| --- | --- |
| Rust | Formatting and Clippy passed. Workspace tests passed 160 of 160. Native release and WASM builds succeeded. |
| Python 3.11.13 | The full pass at `1b5a91ce` ran 3,126 cases, with 2,750 passes, 369 skips and seven failures. Four catalog tests, two operation inventory tests and the build provenance test passed on replay with their fixes or the matching artifact. The reconciled result is 2,757 passes and 369 skips across these runs. |
| Python 3.12.12 | The same 3,126 cases yielded 2,908 passes, 211 skips and the same seven initial failures. The catalog and inventory replays passed, and the provenance test passed with the candidate bundle explicitly selected. The reconciled result is 2,915 passes and 211 skips across these runs. The focused feature suite passed 175 cases. |
| WASM parity | 1,170 cases, 328 previews, 15 sheets, 13 PDF pages and five raster images. The replay consumed the generated reference fixtures and kept all comparisons. |
| Self-hosted packaging | `33aeaadcab15fd8acb5dea068bb9f6f65c8f1205` is the package revision for macOS arm64, Linux arm64 and Linux amd64. The final archives are 86,520,292, 85,268,879 and 90,964,484 bytes. Checksums passed for 11 release files. Packaged Studio, JSON and SVG export, OCP STEP, CLI, MCP, restart and backup/restore passed. |
| Self-hosted migration | All 12 combinations passed across macOS arm64, Docker arm64 and Docker amd64 on the final archives, with fresh and copied 1.5.0 data in single-user and multi-user modes. Each of the six multi-user runs verified two accounts and private project isolation. |
| Installed native wheel | Nine package asset and integrity checks passed. |

The initial Python provenance failure compared the source checkout to a newer Online bundle. Both interpreters passed with the artifact and its source commit matched.

The complete Online driver passed on final product build `2d608d615f73b03c978e` at `33aeaadc`, as well as the preceding builds `50d971649216cc046c41` and `052963c8f7a7066d596e`. The last Online rebuild changed only `studio.css` among 134 fingerprinted Studio assets. Both WASM files and all other 131 assets were byte-identical to the preceding build. It verified 170 files against the manifest, ran 41 bundle checks with one conditional skip, passed the Studio, language, privacy and guide smokes, matched 520 host answers and completed the Wrangler dry run. The primary browser smoke observed 139 same-origin GETs, zero API requests and zero third-party requests. The Guide passed 16 sections in six languages, the no-JavaScript link and index, responsive layout and keyboard navigation.

## Targeted acceptance criteria

- The [full-window drawing contract](../specs/studio-ux.md) covers a normally collapsed bottom panel, expansion in place, a frameless workspace, pointer and keyboard lane editing, undo, reset, save and reopen, and drawings exported in the saved lane layout.
- [User-authored cross-sections](../specs/advanced-tubing.md) cover round and non-round controls, authoring and validation, serialization, and verified CAD reopen.
- [Component-only exports](../specs/studio-ux.md) keep only selected bodies in supported drawing formats and bills of materials. Self-hosted also offers individual STEP bodies and the viewer's OBJ. The preview download limit is **32 MiB** and the size rejection remains tested.
- [Metal starter projects](../specs/metal-starters.md) offer six brand-neutral families in three sizes with 18 corresponding STEP files.
- The [Alfine 11 lab](../planning/epic-183-drivetrain-lab.md) checks required versus available travel. A 24 mm pulley works with sufficient usable travel, and reserve travel can remain unused. The click plate locates the gear for the friction shift. The +7% yellow margin applies to derailleurs only.
- The .bcad file wording applies to project import and review while preserving project format identifiers.
- The [drivetrain catalog](../specs/drivetrain-catalog.md) supplies prefiltered choices with specifications and speed groups. The toggle can reveal incompatible choices. Required values, component limits and severity remain visible during review. Apply remains available when the review shows warnings or errors.

## Gate method

- The [local gate](../../scripts/verify-local.sh) was run with `--browser-first` and uses Rust 1.93.0, Python 3.11.13 and 3.12.12, Node 22 and Playwright 1.62.1. The native and browser tests used loopback servers. The WASM proof includes accepted and rejected edits, solved drawings, dimension layout, custom tubes and the drivetrain picker and lab operations.
- The [Online release driver](../../scripts/release_online.py) was invoked with `--no-deploy --privacy-final`. Browser tests use the generated static host and the WASM core. They compare its host answers with the native Self-hosted service. The privacy configuration is final and declares hosting logs disabled.
- The [Self-hosted release driver](../../scripts/release_selfhost.py) completed with `--no-publish --linux arm64 amd64`. The real install checks use the macOS arm64 archive plus Debian arm64 and amd64 under OrbStack. The account-migration replay clones test data from 1.5.0 and exercises fresh and migrated stores for each platform.
- Browser checks run serially. Desktop is 1366 × 768 and phone landscape is 844 × 390. The 390 × 844 phone check expects the rotate prompt. Where an axe report says 200%, Chrome's actual browser zoom doubled the device pixel ratio and approximately halved the CSS viewport width.

### Browser evidence

| Workflow | Recorded proof |
| --- | --- |
| Full-window Studio and saved dimension layout | Both editions exercised the collapsed initial state, expansion, dragging, keyboard adjustment, undo, reset, save, reopen and export. The panel chooser passed all six languages and all three tested widths. |
| Authored sections | Online and Self-hosted passed 1366 × 768 and 844 × 390 and showed the rotate prompt at 390 × 844 before resuming the editor. |
| Selected component exports | Both editions passed the drawing and fabrication-sheet selection checks and axe. Self-hosted also downloaded a real single-body STEP, verified the OBJ against the viewer's mesh bytes, retried a failed mesh request and checked stale and updated revisions. |
| Metal starters | All 18 presets opened, saved and reopened at desktop and landscape sizes in both editions. The picker axe checks passed, and the CAD archive backs each size. |
| Alfine 11 | The study ran at both landscape sizes and through the portrait rotation scenario in both editions. It exercised travel verdicts, override validation, saved studies and reopening. |
| .bcad file wording | Import and English review passed at both landscape sizes in each edition. The release language smoke covered all six interface languages. |
| Catalog wizard | Both editions passed prefiltering, the incompatible toggle, warning and error application, undo, redo and reopening. The standard derailleur picker lists 342 cassettes across six speed groups. Eleven catalog cassettes are for the separate Powershift choice. The 10-speed 11–36T witness retained 14 of 159 rear derailleurs. |
| Real Chrome 200% zoom | Both editions returned zero axe findings across five scoped states covering the drawing disclosure, dimension lanes, Alfine lab, cassette picker and rear derailleur picker. Chrome doubled DPR from 2 to 4 as CSS width changed from 1,800 to 900 pixels. |
| Saved 1.5.0 browser state | The exact saved project and both palette position and open state reopened successfully in both editions at both landscape sizes. The witness used actual stored values from the 1.5.0 sessions and preserved the default collapsed bottom panel. |

## CAD

The real runtimes used were FreeCAD 1.1.4, SolidCraft CLI 0.59.0 and OCP 8.0.1.1. OCP exported and validated 18 metal starter STEP files. FreeCAD and SolidCraft also validated all six medium-size starters. The [authored-section and CAD tests](../../tests/test_tubing_cad.py) verified the authored section fixture through OCP and SolidCraft. The SolidCraft component export reopened two separate named STEP bodies, matching their geometry, placement and millimetre units. The [front](../../tests/test_front_derailleur.py) clamp, braze-on and direct-mount cases reopened four, four and five closed STEP bodies, respectively, in SolidCraft. The [rear derailleur](../../tests/test_rear_derailleur.py) also passed the SolidCraft native and STEP round trip. FreeCAD and direct OCP accept the frame and wheel scope for assemblies with drivetrain components. The bulk archive contains the 18 validated OCP exports and their 18 editable projects in `metal-starters-1.6.0.zip`.

| Starter archetype | Closed solids in OCP, FreeCAD and SolidCraft for size M |
| --- | ---: |
| Endurance road | 9 |
| Aluminium gravel | 11 |
| Trail hardtail | 11 |
| City diamond | 9 |
| Steel bikepacking | 11 |
| Loaded touring | 11 |

The custom stock-profile regression failed when SolidCraft reopened its own STEP and marked `top_tube` and `seat_tube_CUSTOM` open. In both revisions, the native model reopened closed and independent OCP inspection of the exported STEP returned ten valid solids and zero free shells. The two miter regressions also reproduced on 1.5.0. The failing tests are `test_miter_jobs_verify_exports_revisions_and_option_snapshot`, `test_oval_cuts_survive_native_and_step_reopen[down]` and `test_custom_frame_three_sections_two_bends_and_native_revision`. Their logs are `miter-baseline.log`, `cad-baseline-repro.log` and the corresponding candidate CAD logs. The complete FreeCAD Studio replay also passed real FCStd creation and download on desktop, at 844 × 390, and at browser zoom 200%. It checked previous revisions, unsupported geometry, and recovery after an unavailable response. The three-tube authored-section FreeCAD case reached the 120-second native worker limit twice. An instrumented replay took 270.91 seconds in the native worker and 104.80 in the STEP worker. A retry with only the native limit extended then hit the 120-second STEP limit. With 300 seconds per worker and a browser deadline of 615 seconds, the original integration test passed all geometric assertions in 538.21 seconds including independent OCP section measurements. The atomic publication test and two existing custom-profile STEP cases also passed. A frame with one user-authored tube reopened with nine solids in all three backends, with an independent section error of 0.000038 mm across eleven slices.

The full CAD run at `1b5a91ce` completed 3,126 cases with 2,964 passes, 17 skips, nine failures and 136 fixture setup errors in 5,114.39 seconds. The 136 Rust parity witnesses passed with the same native binary after correcting its fixture path. Six catalog and inventory failures also passed on replay. The combined result is 3,106 passes, 17 skips and three unresolved SolidCraft failures. The full run and the targeted matrix used real FreeCAD, SolidCraft and OCP. At `cb46acc2`, the dedicated CAD smoke passed two native Studio build and download cases and the five-housing SolidCraft and STEP witness.

## Legacy measurements, source neutrality and transfer size

The paired native witness compared 117,097 existing numeric values across 54 supported examples and studies, with zero changed or removed values. Three non-project fixtures were outside its supported solve and study paths. Two SQLite snapshots and the authored reconstruction are documented in the [catalog contract](../specs/drivetrain-catalog.md) and [advanced tubing contract](../specs/advanced-tubing.md).

The neutral-names scan found zero user-facing matches in the README, docs and Studio labels. A separate review found no product feature comparisons in that copy. The saved identifiers and implementation references remain valid. The final Online bundle increased from 22,488,525 to 24,550,151 bytes excluding its manifest. The two catalog projections account for 1,518,535 of the 2,061,626 added bytes, or 73.66%.

The exact loopback cold-load witness ran seven alternating pairs at 1366 × 768. Median first drawing moved from 460.2 to 543.9 ms (+18.2%). Cold resource transfer moved from 5,304,646 to 6,990,121 bytes and reload transfer from 1,730,239 to 3,253,019 bytes. Both WASM files returned the expected MIME type and one-year immutable caching. The superseded fingerprint returned HTTP 404. See `browser/performance-header-final/results.json` and `bundle-size-online-header-final.json`.

## Extended browser checks

The six-language header stress smoke initially measured 75.25 CSS pixels of drawing in Online German, French and Portuguese at 844 × 390, or 117.25 after dismissing the notice. The Self-hosted Italian review state left 126 pixels. On the exact final artifacts, each edition passed the six-language header, drawing tools and portrait rotation sequence. The drawing is 90 CSS pixels with the Online notice open, 132 after dismissal and 130 in the short landscape review and wrapped-status states. The Self-hosted first visit reaches 132 pixels and the review and wrapped-status states reach 130. The command audit passed 580 checks per edition on the same artifacts.

The browser-first wrapper reached the general Studio smoke on isolated runs. Its early failures came from a reused loopback port, a disabled wizard Next button, an incomplete translation fixture and assertions that assumed fixed viewport geometry or ignored an open drawing flyout. The complete general Studio smoke on the exact Self-hosted package then passed with the corrected driver, including its no-browser-error and no-server-solve assertions. The general Online mode also passed its editing and saved-project round trip at 1366 × 768 and desktop-class 390 × 844. See `browser/final-broad-complete/test.log` and `browser/final-broad-online-edition/test.log`. The complete verification evidence combines the wrapper runs with independent browser, Python and WASM replays. The wrapper produced no single uninterrupted `PASSED` marker. The remainder of its ordinary browser suite ran independently. The Self-hosted replay recorded 32 direct passes. The two initial failures, SolidCraft result navigation and the gear-grid interaction at 200%, passed their corrected replays. All five additional Online runs passed. The full Online grid passed desktop, 844 × 390 landscape, narrow desktop and true 200% zoom. See `browser-legacy-tail.log` and the corrected exact package witnesses in `browser/header-exact-regressions/` and `browser/grid-online-final/`.

## Verification boundaries

The Online build used local static hosting and a Wrangler dry run. The Self-hosted image and archive runs stayed on the local macOS and OrbStack hosts. Remote DNS, a production rollout, physical phone hardware and non-matrix installers were outside this verification. Full-assembly derailleur export through FreeCAD or the direct OCP export path is outside those backends’ supported scope.

Both user preview endpoints on ports 39880 and 39881 were checked after the gate work and still reported version 1.5.0 at `af4e6d53fee0faa81791b6552d9d1514fdd1040b`. The branch and all candidate artifacts remain local.
