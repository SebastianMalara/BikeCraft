# BikeCraft 1.5.0 release verification

**The release gate is not green without reservations.** The browser-first driver and broader browser matrix are still open.

This is a local release candidate. The integration started at 1.4.0, `e49ce57e6ddffbc4f49bc776ec381e1b2c3d692f`. The catalog, project measurements and artifacts were checked against this baseline. The current candidate is `af4e6d53fee0faa81791b6552d9d1514fdd1040b`. It adds the approved example naming changes to the runtime previously built at `d5d484f4`. The report commit can be read with `git log -1 --format=%H -- docs/verification/release-1.5.0.md`.

Browser captures and commands are indexed in the Ghostex evidence store under `bikecraft-1.5/integration-gate/index.md`. The corresponding bulk archive is named `ghostex-prove/bikecraft-1.5-gate`. Log and artifact names in this report are relative to that archive.

## Integration

| Integrated branch tip | Merge | Resolution |
| --- | --- | --- |
| `187b1c00` | `d71ad2a2` | Clean merge. Retained the saved format identifiers and neutral import labels. |
| `32bd704f` | `d74ec510` | Kept both changelog entries plus the neutral-reference note. |
| `0b64dd17` | `89edf189` | Added the derailleur, internal-drive and provenance changelog entries to the existing notes. |
| `a661bced` | `c66e10b9` | Combined changelog entries and the drivetrain catalog contract. Merged the catalog JSON by stable record ID and regenerated both SQLite snapshots. Both bootstrap resource projections include cassette records and third-party sources. The Rust and Python solvers share the union of frame-fit declarations and preserve the applicable fit checks, gear convention, derailleur bindings and provenance. The Self-hosted search description lists both sets of kinds. Studio keeps the ratio evidence mark and fallback gear display. |
| `2e4a368b` | `c62af491` | Kept the changelog entries and combined the new grid and wizard with the earlier resolved gear metric, including unknown gearing. |
| `1217accc` | `4317ba1e` | Kept both rider entries and the accumulated changelog. |
| `2a2d9b16` | `328e8967` | Combined changelog entries and orientation and provenance labels in all translation catalogs. |
| `abb68801` | `384316bb` | Retained the Drawing settings verification instructions and the Step-through editor contract in the Studio UX specification, along with both changelog entries. |

The drivetrain resolution in `c66e10b9` covered `assembly.rs`, `drivetrain.rs`, `drivetrain_catalog.rs`, `lib.rs`, both SQLite files, the catalog specification, `build_static_bundle.py`, `catalog.py`, `catalog_schema.py`, `catalog.json`, Python `drivetrain.py`, `server.py` and `studio.js`. The wizard resolution in `c62af491` covered `drivetrain-grid.js` and `studio.js`. The five translation conflicts in `328e8967` covered `messages.js` and the German, Spanish, French and Portuguese catalogs.

Both SQLite snapshots passed SQLite integrity checks and matched the JSON projection for all 723 component rows and 197 tube rows. The merged catalog has 379 source records. The remaining-reference scan found zero public competitor-name hits in the README, docs and Studio labels. Saved legacy format identifiers remain supported. `examples/` has an empty diff from the approved `269b75a0` tree.

## Fixes found during the gate

- `23958abe` uses the shared frame-fit type in the Schlumpf solver.
- `a55f36a9` uses real catalog teeth and part numbers in the wizard, applies integrated Schlumpf ring counts and supports the single-sprocket Powershift variant. `236eb974` keeps belt declarations in the draft and marks unofficial computed gear ratios in the wizard.
- `72123527` moves touch workflows to landscape while keeping narrow desktop checks where their layout is the subject.
- `f23e09ee`, `6a0cc75a` and `9191d288` resolve format and Clippy failures. Rider field names in saved JSON retain their serialized spelling.
- `50652cde` points the six Studio guides and the UX specification to the Drawing settings label and groups.
- `1b2f7f4c` isolates stay-profile draft validation from unrelated frame edits. The Online bundle smoke reproduced the defect after importing a project that had no individually configured stays.
- `e67e09f2` restores the touch Guide target to 44 CSS pixels in landscape. `e8b858df` clamps saved palettes that exceed the current viewport while retaining the stored placement.
- `3f4c301b` adds marked and cited catalog values to Studio CSV and JSON reports in both editions. The pre-fix Online CSV test showed only inventory rows for an unofficial-ratio hub.

## Catalog source spot-checks

| Value checked | Source |
| --- | --- |
| Official Shimano RD-R9250 total capacity, 37T | [Shimano 2026–2027 specifications v3.0, printed p. 103](https://productinfo.shimano.com/pdfs/product/thisyear/2026-2027_Specifications_v030_en.pdf#page=106) |
| Official Classified HUB-C142-D27-A-00 rear spacing, 142 mm | [Classified hub selection, rear hub spacing](https://support.classified-cycling.cc/hc/en-us/articles/33839899826333-Selecting-the-correct-Powershift-Hub) |
| Official Schlumpf Speed Drive geared ratio, 1.65 | [Schlumpf Speed Drive, Technical Data](https://www.drive-mobility.com/en/shop/speed-drive-988) |
| Unofficial Shimano Nexus Inter 4 fourth gear, 1.843 | [Sheldon Brown and John Allen, Gear range](https://www.sheldonbrown.com/nexus4.html) |
| Unofficial SRAM Automatix second gear, 1.36 | [John Allen, SRAM Automatix ratio table](https://www.sheldonbrown.com/automatix.html) |

## Targeted CAD

| Case | OCP | FreeCAD 1.1.4 | SolidCraft |
| --- | --- | --- | --- |
| Oval Dedacciai MPO240C2024 | 11 solids | 11 solids | 11 closed native and 11 reopened STEP solids |
| Bent seat-stay crimp and chainstay dimple | 11 solids | 11 solids | 11 closed native and 11 reopened STEP solids |
| Step-through with bridge | 10 solids | 10 solids | 10 closed native and 10 reopened STEP solids |
| Gates CDX study | 15 frame and wheel solids | 15 frame and wheel solids | 22 closed native and 22 reopened STEP solids in the full nominal assembly |

OCP independently measured a 3.000 mm dimple with a 0.900 mm wall and a 2.000 mm crimp with a 0.800 mm wall in each backend's STEP file. Relative volume errors against the model were at most 7.06 × 10⁻⁶ and the bounding boxes agreed. The first FreeCAD STEP attempt reached the 120-second worker limit. The isolated retry ran the same import and geometric revalidation and finished the STEP worker in 73.35 seconds.

OCP and FreeCAD support the frame and wheels from the Gates study. Their direct assembly export returns the existing explicit unsupported-drivetrain error. The verified study copy retained the identical frame and wheels, while the full nominal drivetrain assembly was built and reopened with SolidCraft.

## Legacy measurements

The candidate and 1.4.0 made identical measurements on all 45 supported examples and studies. The numerical comparison covered 146,510 values with zero differences. Ten examples remained unavailable through the preview entry points used by the witness. The same three Albarda projects and all measured example documents remain byte-identical.

The approved `269b75a0` cherry-pick landed as `af4e6d53`. It updates the example readme and renames the vertical CSV and mapping preset to `vertical-export-it-numeric.csv` and `vertical-export-it.json`. The CSV bytes and all mapping fields match the former files. The preset's descriptive name changes. Three Python vertical-import checks passed using the new paths.
The existing Italian and English Studio import flows passed on both editions at 1366 × 768 and 844 × 390. The Italian flow checked recovery, save and reopen of the geometry import and previewed the renamed vertical CSV. The English flow checked malformed mapping recovery, the renamed preset and the vertical preview before canceling without changing the open project.

## Verification completed before shutdown

- Rust formatting and Clippy passed. The Rust workspace passed 145 tests. The browser-first driver stopped at the Power Unit smoke because the test tried to activate a control inside the closed advanced topology group. The focused replay passed with the group opened. The smoke fix is `e757858c`.
- The [WASM parity runner](../../scripts/wasm_parity.cjs) passed 1,095 cases, 327 previews, 12 sheets, 11 PDF pages and five raster images. The focused Python 3.12 feature suite passed 187 tests.
- Python 3.11 completed 2,668 passing tests and 366 skips. One initial privacy test expected the draft notice against a final-notice bundle. The focused replay with that notice explicitly configured passed 32 bundle, guide and release tests with one skip.
- Online build `32364c11bc12ea024fd9` reported version 1.5.0 and verified 166 files against the manifest. The release driver passed 41 bundle checks with one skip, the primary Studio smoke, the localized notice and the privacy browser smoke. The primary browser smoke observed 135 static GETs, zero API requests and zero external requests. The driver was interrupted before the guide result, host parity and Wrangler dry-run.
- An earlier Self-hosted candidate, `1b2f7f4c`, completed the local release command for macOS arm64, Linux arm64 and Linux amd64. At product revision `3f4c301b`, the macOS archive passed the offline install and single-user edit, JSON, SVG and real OCP STEP smoke. Linux arm64 built and started in OrbStack. The latest Linux packaging driver was interrupted. Fresh and 1.4.0-migrated multi-user checks passed on the current macOS archive and Linux arm64 image, including migrated revision visibility for the administrator and isolation from the second account. Latest Linux amd64 packaging and its fresh and migrated account checks remain.
- The [full CAD driver](../../scripts/verify-cad-local.sh) ran on integration revision `23958abe` with real runtimes and reached 2,374 passes, 12 skips and one old guide-catalog failure before interruption. The current guide passed its bundle replay after the fix. The four targeted CAD cases above were independently verified with the actual runtimes.
- The drivetrain wizard completed 28 browser workflows across both editions and both landscape sizes. The tested variants were derailleur, internal-gear hub, Pinion, Powershift cassette, Powershift 9-spline, Schlumpf and Gates. Studio displayed the unofficial SRAM ratio and both editions exported the localized mark, ratio and source link in both CSV and JSON.
- Both editions passed the orientation witness for six phone languages, a tablet, a narrow desktop and Android with a fine pointer. Both passed Drawing settings at 1366 × 768 and 844 × 390, plus real Chrome 200% zoom. The focused 200% axe audit found zero violations in four states per edition covering the drivetrain wizard, rider and stays. The Online audit found zero violations in 76 states. The full browser matrix remains open, including the Self-hosted broad axe run.
- A project and palette state saved by 1.4.0 reopened in Online and Self-hosted at 1366 × 768, 844 × 390 and desktop-class 390 × 844. The migrated document was identical in all six runs.
- The bundle, excluding its manifest, increased from 20,143,329 to 22,487,776 bytes. The browser-observed resource transfer for the loopback cache witness was 3,569,703 bytes on 1.4.0, 5,303,273 bytes on cold 1.5.0 and 1,729,665 bytes on the 1.5.0 reload. The same-origin upgrade fetched a different immutable fingerprint and returned HTTP 404 when revalidating the old one. Both WASM files returned the expected MIME type and SHA-256. Seven alternating cold loads per version on the latest bundle gave median first drawing times of 800.8 ms and 684.5 ms respectively. The earlier rehearsal gave 409.3 ms and 530.3 ms under different concurrent build load.

The Python 3.12 full run, final browser-first rerun, final Online and Self-hosted release drivers, full CAD matrix and browser acceptance matrix were interrupted. The resume procedure is in the evidence index. Ports 39880 and 39881 were left untouched. No publication or deployment was performed.

## December 8 release replays

- The [Online release command](../../scripts/release_online.py) completed with `--no-deploy --privacy-final`. Build `8c36db27299d8100fe64` reports 1.5.0 at `3f4c301b`. The driver verified 166 files, 41 bundle checks with one skip, the Studio, language, privacy and guide smokes, 474 identical host answers and a successful Wrangler dry run. The browser observed 135 static GETs, zero API requests and zero external requests. The final notice lists the local browser storage used by Studio. Its privacy configuration declares hosting logs disabled.
- The same-origin cache replay on that build measured 5,303,273 bytes transferred cold and 1,729,665 bytes on reload. The old fingerprint returned HTTP 404 and the current assets declared a one-year immutable cache. The candidate bundle is 22,487,776 bytes excluding the manifest, up from 20,143,329 bytes on 1.4.0. In seven alternating cold loads per version, the median first drawing took 438 ms on 1.4.0 and 717 ms on 1.5.0. The comparison ran during other local gate work. Both artifact builds have identical SHA-256 values for all 130 fingerprinted Studio files.
- The [Self-hosted release command](../../scripts/release_selfhost.py) completed with `--no-publish --linux arm64 amd64` on OrbStack. The checksums passed for all three archives and their release files. The packaged single-user browser smokes edited reach, reopened JSON and exported SVG and verified STEP with real OCP on macOS arm64, Docker arm64 and Docker amd64. Fresh and 1.4.0-migrated account checks passed on all three. In each migrated store the administrator could open the 1.4.0 revision and the second account could not view it.
- Python 3.12 collected 3,035 tests and initially reported 2,896 passes, 138 skips and one bundle provenance mismatch after smoke-only commits advanced the worktree HEAD during the suite. Python 3.11 collected 3,035 tests and initially reported 2,668 passes, 366 skips and one bundle provenance mismatch when the rebuild replaced the artifact during the suite. The single provenance check passed on each runtime with the exact current product commit and bundle explicitly configured, giving 2,897 and 2,669 pass results respectively. The rider CLI and MCP test passed in the full Python 3.12 replay.
- The pre-fix Self-hosted orientation witness reproduced a blocked reach edit because ten hidden stay-profile fields belonged to the main geometry form. The fix in `1b2f7f4c` gives the fields their own validation form. The exact product passed six phone languages, a tablet, a narrow desktop and Android with a fine pointer. Smoke commit `9055832d` makes the rotation smoke show the underlying form error, verifies the City wizard's twin tubes and requires the Step-through smoke to see the portrait modal.
- Standard-dimension overlays relayout when an error opens the input's palette. Smoke commits `5f45079f` and `506e0bdb` compare the underlying SVG, accepted preview and preview sequence across the rejected edit. The driver passed that assertion on replay. The retry on port 39748 failed because another listener held the port at launch. The subsequent driver started on its own free loopback port.
- The Power Unit document smoke timed out before it sent a calculation request. It tried to activate the inner disclosure with the advanced topology group collapsed. Smoke commit `b85bb544` opens both disclosures and requires the launcher to be visible and enabled. The complete focused study passed in both editions at desktop, desktop-class portrait, reflow and 844 × 390, including preset provenance, error recovery, save and reopen. The earlier Online broad smoke exits before this scenario, so its pass alone did not exercise the same workflow.
- Real Chrome at 200% zoom passed six focused axe states in each edition, including the opened stay sections and deformations, with zero violations. The Step-through study passed its real-zoom workflow in both editions.
- The broader axe audit passed 115 Online and 118 Self-hosted states with zero violations. It included 1366 × 768 and 844 × 390, narrow desktop and the portrait rotate dialog. Both editions exported the marked and cited Shimano Nexus and SRAM Automatix ratios through CSV and JSON at both landscape sizes. The eight catalog provenance workflows passed.
- The full CAD run collected 3,035 cases with FreeCAD 1.1.4, SolidCraft CLI 0.48.1 and OCP 8.0.1.1.0 enabled. It passed 2,890 cases, skipped nine and reported 136 Rust fixture setup errors because those fixtures read the standard `target/release` location. Exposing the exact driver-built binary at that location and rerunning the affected modules passed all 136 cases. The combined XML reports 3,026 passes, nine skips and zero failures. The skips cover six optional LinuxCNC cases, one independent DXF verification and two wheel-context tests. The CAD code and cases are identical across the two product revisions.
- Language switching failed after completing the drivetrain wizard in both editions. The hidden wizard heading retained a translation callback that accessed the discarded wizard draft. Product commit `7dde1bf6` captures the step and total while the draft is live. Both editions passed the focused Preferences replay after applying a drivetrain. Comparing the Online bundles showed that 129 fingerprinted files are byte-identical and only the wizard module changed. The new Online build is `9a9b3850b8ce2c3f7710`.

## Final candidate artifacts

- The Online no-deploy driver passed for `9a9b3850b8ce2c3f7710`, including 474 identical host answers and the Wrangler dry run. The same-origin cache and seven paired cold starts passed on that exact build. The bundle is 22,487,799 bytes against 20,143,329 bytes on 1.4.0, an 11.6% increase. Cold transfer was 5,303,296 bytes against 3,569,703, and the 1.5.0 reload transferred 1,729,665 bytes. Median first drawing was 393.4 ms against 302.8 ms during the final local measurement.
- The Self-hosted no-publish driver passed for macOS arm64, Linux arm64 and Linux amd64. Both OrbStack images exercised offline install, Studio, CLI, MCP, restart and restore. Each browser smoke reopened the edited project and verified a nine-solid OCP STEP result. The final images and the final macOS archive also passed both account modes tested with two accounts, from fresh data and from the archived 1.4.0 revision. Both optional wheel-context tests from the CAD suite passed on the final macOS wheel. The remaining seven skips cover six LinuxCNC cases and the independent DXF verification with ezdxf.
- The exact artifact suite used Python 3.11.13 and 3.12.12, Rust 1.93.0, Node 22.23.4, Playwright 1.62.1 and OrbStack Docker 29.8.2. The CAD evidence uses FreeCAD 1.1.4, SolidCraft CLI 0.48.1 and OCP 8.0.1.1.0.
- After the Mac restarted, both preview listeners were restored from the artifacts recorded in the [1.4.0 verification report](release-1.4.0.md). Both version endpoints returned 1.4.0 at `bbd29b62a04298ae04e7ceb16161ab03b585f426`. The 1.5.0 artifact checks use separate loopback ports.
- The narrow Online artifact replay passed the complete Studio workflow at 844 × 390. The smoke closes the Project palette after reopening the archived revision, before starting another wizard. It observed 135 static GETs, no API requests and no external requests. The cable-routing replay passed in both editions after applying a drivetrain and opening its advanced settings before testing the shortcut.

## Short landscape layout

- The mounted-panels smoke measured only 19 CSS pixels of drawing on the first 844 × 390 Self-hosted visit. `d4a10b5b` compacts project and status chrome and shows the drawing before its secondary controls in short landscape windows. The language replay exercised the initial, dirty and wrapped-feedback states, and opened the camera, drawing parts, More and drawing export controls. Trial measurements ranged from 140 to 162 CSS pixels of drawing. The full browser driver and the Online and Self-hosted artifact rebuilds on this change are still open.
- The Online build `12d663f545f5926096f0` identifies `d4a10b5bbf678092ce68403d96154e2c12a61291`. It contains 22,488,991 bytes excluding the manifest. Compared with the previous candidate it changes only `studio.css` among the 130 fingerprinted Studio files. All 18 Self-hosted header runs passed on the updated stylesheet, covering six languages on desktop, phone landscape and desktop-class portrait.
- At 844 × 390, the pinned tube card intercepted the click on the camera flyout's zoom control. `fa5a847f` raises the open camera controls above the pinned card in short landscape windows. The Online browser replay passed the zoom click and all 25 selected-part clearance checks at that size. The resulting build `1e3bea06246d01574e31` reports 1.5.0 and adds 158 bytes. Only `direct-edit.css` differs among the 130 fingerprinted Studio files.
- The updated mounted-panels smoke verifies that the complete gearing grid fits and that its settings button focuses the crank controls. It scrolls to the drawing component before testing the actual pointer hit. The updated Longtail smoke verifies that Power Unit belongs to the study group. The Online Longtail replay passed desktop, 844 × 390 and the reflow viewport.
- The Self-hosted panel command audit found that both Rider shortcut lists used an obsolete identifier for the cockpit panel. `e1ba0015` targets the current cockpit panel. The Rider smoke now opens all three destinations from both lists and checks that the destination receives the foreground palette.
- The `d4a10b5b` Online release driver verified all 474 host parity answers and completed the Wrangler dry run. The same-origin cache run measured 5,304,488 cold transfer bytes and 1,729,665 warm bytes. In seven paired cold loads per version, median first drawing on the 1.4.0 baseline was 305.4 ms and on this 1.5.0 build it was 398.2 ms.
- The `d4a10b5b` Self-hosted release driver completed for macOS arm64, Linux arm64 and Linux amd64. Eleven release file checksums passed. Fresh and 1.4.0-migrated account checks passed for both users on all three platforms.
- The Python 3.12 rerun pinned the `fa5a847f` Online manifest for the entire collection. It passed 2,826 tests with 209 skips and zero failures in 16 min 41 s. This rerun enabled Rust integration and left the separate FreeCAD and SolidCraft integration flags off. The remaining CAD proof is recorded in the full native CAD run above.
- Both editions passed the Rider profile smoke at the current product revision, including all six missing-component shortcuts. The complete Online mounted-panels smoke passed and exercised 578 panel commands. The Self-hosted overlay smoke on `fa5a847f` passed 25 selections per landscape viewport, including the formerly blocked camera control.
- Build `84de30d9e2462d267af8` reports 1.5.0 and contains 22,489,147 bytes excluding its manifest, compared with 20,143,329 bytes for 1.4.0. Its cold and warm cache runs transferred 5,304,644 and 1,729,665 bytes respectively. Seven paired cold loads per version measured median first drawings of 296.2 ms for 1.4.0 and 387.1 ms for 1.5.0. Revalidation of the old asset URL returned HTTP 404. The new fingerprint declared immutable caching and both WASM files matched the manifest.

## Release drivers on `e1ba0015`

- The Online no-deploy driver passed 41 bundle checks with one skip, all four browser proofs, 474 matching host answers and the Wrangler dry run. The browser saw 135 static GETs, zero API requests and zero external requests. The final privacy notice matched the observed local storage keys and declared hosting logs disabled.
- The Self-hosted no-publish driver completed with macOS arm64, Linux arm64 and Linux amd64 archives and both OrbStack images. The archive sizes were 86,080,120, 84,829,285 and 90,519,898 bytes respectively. All 11 release file checksums passed. Real OCP reopened nine STEP solids on each platform. Both Linux images passed restart and restore with the project revision. All six fresh and 1.4.0-migrated account scenarios passed across the archive and the two images, including administrator access to the migrated revision and its isolation from the second account.
- The Python 3.11 run used the exact Online manifest throughout. It passed 2,669 tests with 366 skips and zero failures in 14 min 52 s. The browser-first Rust phase passed 145 tests, formatting and Clippy. The standalone Rust benchmark ran 100 iterations on each of six fixtures.
- The Self-hosted command audit also passed 578 checks on this revision. Both editions passed the panel chooser smoke at 720 × 500, 844 × 390 and 1366 × 768 in all six languages. The updated smoke checks the existing 280 px minimum drawing height at the smallest size and verifies its bounds after the selection.

## FreeCAD export follow-up

- The browser-first driver passed the complete Studio UX, direct editing, Drawing settings, mounted controls, tandem geometry and the real SolidCraft export. It stopped when the FreeCAD smoke waited for a tapered oval bend to be rejected. FreeCAD now exports that geometry as a loft. Two focused native checks verified the plan and the generated solid against the calculated tube volume.
- `7e16e424` updates the CAD export scope in all six Studio languages. The revised smoke verifies actual FCStd downloads for the constant and tapered bends, then checks the HTTP 422 refusal for a legacy chainstay yoke. It retains the previous file and checks recovery from unavailable FreeCAD and a delayed response for a previous revision. The first run verified both exports and the control flow at both landscape sizes and real 200% zoom. It recorded one page error without a stack at zoom. The focused real-zoom replay passed, and the full replay now records the origin and stack of page errors.
- The complete re-run passed desktop, 844 × 390 and real 200% zoom with the actual FreeCAD backend. The browser error listener starts after leaving Chrome Settings and records the page and stack for each application error.

## Stay profile validation follow-up

- The reproduction from before `1b2f7f4c` found ten empty required inputs in the geometry form and a blocked reach edit. Both `e040cddf` and `7e16e424` already apply the reach edit because `1b2f7f4c` gives the drafts their own validation form. The hidden inputs in those candidates were still enabled. The new regression reported zero disabled inputs when it expected ten.
- `d5d484f4` ports only the hidden-input handling from `05c4b025`. The #181 feature remains outside the release. All ten fields are disabled when stays are absent. Round and oval drafts disable dimensions they do not use. Required validation and edit recovery still apply to the visible dimensions. The Self-hosted replay passed at both landscape sizes, including a real geometry edit and the transition from a configured stay to a road project.
- `7513df7c` closes the Topology palette before opening language preferences, so the pointer test reaches the intended button. `309578be` adds 844 × 390 with touch to the tube catalog workflow and keeps the desktop-class portrait and reflow cases.

## Release artifacts on `d5d484f4`

- The Online no-deploy command completed with the final privacy notice. Build `1d0332b363a239cc3a19` reports 1.5.0 and the full candidate SHA in `version.json`. The driver passed 41 checks with one conditional skip, the Studio, language, privacy and guide smokes, 474 matching host answers and a Wrangler dry run. The browser observed 135 static GETs, zero API requests and zero external requests. The notice covers the observed local storage keys and declares hosting logs disabled.
- The candidate bundle is 22,488,525 bytes excluding its manifest, compared with 20,143,329 bytes on 1.4.0. The loopback cache witness measured 3,569,703 bytes on cold 1.4.0, 5,304,072 bytes on cold 1.5.0 and 1,729,665 bytes on the 1.5.0 reload. The obsolete fingerprint returned HTTP 404. The replacement assets declared a one-year immutable cache and both WASM hashes and MIME types passed. Seven alternating cold loads per version measured median first drawings of 297.9 ms and 405.3 ms.
- The Self-hosted no-publish command completed for macOS arm64, Linux arm64 and Linux amd64. The three archives were 86,079,550, 84,828,605 and 90,519,984 bytes respectively. All 11 release files passed their checksum checks. Real OCP produced nine verified solids on each platform's single-user edit and reopen workflow. Both OrbStack images passed offline installation, CLI and MCP checks, restart and restore. The exact macOS wheel passed all nine asset and installed-package tests.
- All six fresh and 1.4.0-migrated multi-user scenarios passed on the exact native archive and the two OrbStack images. Twelve account checks covered both accounts in each scenario. In every migrated store the administrator could see the original revision and the second account could see none.
- The packaged Online bundle and macOS archive each passed Studio at 1366 × 768 and 844 × 390. The packaged Self-hosted replay exported nine real OCP solids at both sizes. Chrome at actual 200% zoom passed six focused axe states in each edition with zero violations.
- The exact full CAD driver collected 3,035 cases with FreeCAD, SolidCraft and OCP. It passed 3,025 cases and hit one stale assertion that expected a removed phrase in the direct STEP help. Smoke-only commit `7e5e9ad3` checks the current notice's direct OCP route and its dependency. The nine-test STEP module passed the replay. The combined result is 3,026 passes and nine skips. The exact macOS wheel supplied both skipped package-context witnesses, giving 3,028 passes and seven optional skips.
- The complete pinned Python 3.11 collection passed 2,669 tests with 366 skips. Python 3.12 with Rust integration passed 2,826 tests with 209 skips. Both used the `d5d484f4` bundle and the corrected STEP test, with zero failures. The full CAD run supplied the separate opt-in CAD coverage.

## Acceptance witnesses by issue

| Issue | Both Studio editions | Additional evidence |
| --- | --- | --- |
| #166 | Applied the published Dedacciai oval and compared independent left and right sections, custom orientation, invalid draft recovery and save/reopen at both landscape sizes. | Matching real CAD solids and cavities. |
| #167 | Applied a left chainstay dimple and a seatstay crimp, verified the edited outlines, rejection, undo and save/reopen at both landscape sizes. | Real CAD and independent STEP section measurements. |
| #168 | Verified both installed sets, keyboard and drag targets, column selection, narrow presentation, touch and undo. | Chrome 200% panel replay. |
| #169 | Verified the portrait pause and restored geometry and dialog focus across six phone languages, tablet and narrow desktop. | Focused Self-hosted recovery replay and axe audit. |
| #170–#171 | Selected derailleur, internal-gear hub and Pinion records, reviewed fit and reopened the saved configuration. | Shared catalog, SQLite and host parity. |
| #172–#174 | Verified Powershift cassette and 9-spline, Schlumpf and Gates variants, with compatibility, gearing or sizing and save/reopen. | Gates frame study and nominal SolidCraft assembly. |
| #176 | Verified the grouped, localized dimension choices, overrides and drawing export. | Desktop, phone landscape and Chrome 200%. |
| #177–#178 | Verified the avatar, side view and missing-component routes, height/sex autofill, marked estimates and retained manual overrides. | Shared native and WASM results and profile provenance. |
| #179 | Verified the empty state, real catalog selections, compatibility review, apply, undo, cancel and reopen. | 28 workflows, plus the language-switch regression. |
| #180 | Verified City’s twin defaults, the Step-through preset, edited joins and bridge, No top tube, undo and legacy reopening. | Matching views and CAD for the upper tube and bridge. |

## Verification scope

The Online network and cache witnesses use loopback and the generated bundle. Production Cloudflare routing, caching and logging were outside this gate. OrbStack ran the Linux images on macOS and the browser emulated the phone and tablet. Physical touch devices, separate Linux hardware, Windows and macOS Intel packages were outside this gate. The desktop CAD witnesses ran the actual FreeCAD, SolidCraft and OCP runtimes from the test drivers. The SolidCraft navigation smoke simulates launching the external editor.
