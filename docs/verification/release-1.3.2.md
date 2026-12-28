# BikeCraft 1.3.2 release verification

**Gate is green without reservations.**

## Candidate

The integrated 1.3.2 commit is `cf31c50c63c72e10c559bce47f0e887d0e5c62bc`, based on the published 1.3.1 commit `e0010c8085892b9373500d194fceb979f8191c2d`. The tested product commit and both preview builds use `e8fe78d164a4bee9d35f8462d15cf8c1d1f0c8e7`. The final branch commit adds this report. Its SHA is available with `git log -1 --format=%H -- docs/verification/release-1.3.2.md`. The [1.3.1 verification](release-1.3.1.md) covers the unchanged catalog, onboarding, security and localization work.

Logs, screenshots and exported files are indexed at `bikecraft-1.3.2/gate/index.md` in the Ghostex evidence store. Evidence filenames below are relative to that index. Repository links point to the checked-in runners and specifications.

## Gate results

| Gate | Result |
| --- | --- |
| General | Rust formatting, Clippy and all 120 Rust tests passed. The general verification and its continuation completed 37 browser and comparison stages. Python 3.11 recorded 2,456 passed, 356 skipped and 14 subtests passed in 488.72 s. Python 3.12 with Rust recorded 2,610 passed, 202 skipped and 14 subtests passed in 662.83 s. The 100-iteration benchmark passed. The native and WebAssembly comparison covered 1,027 cases, 311 previews, 12 sheets, 11 PDF pages, 5 raster images and 3 construction rows. |
| Online | `release_online.py --no-deploy --privacy-final` passed in 205.78 s. Build `ec2a6992974a96891dc0` identifies 1.3.2 and the tested commit. All 158 files and their hashes matched. Four browser proofs passed. The native host and Online adapter returned 444 identical answers. Wrangler 4.168.0 passed the deployment dry-run. The release runner passed 41 tests and skipped the optional wheel check. The independent rerun with the assembled macOS wheel and the final privacy configuration passed all 42 tests. |
| CAD | The full suite passed 2,791 tests with 17 optional skips and no failures. Pytest took 1,877.04 s. The run used FreeCAD 1.1.4, SolidCraft CLI 0.48.1 and pinned `cadquery-ocp-novtk==8.0.1.1.0` installed in Python 3.12 site-packages. The passing cases include 149 FreeCAD-named cases, 38 SolidCraft-named cases and all 48 tests in the OCP module. The export subprocess returned JSON and refused a second write. The optional skips covered LinuxCNC, independent DXF reopening and artifact-only cases verified separately where applicable. |
| Self-hosted archive | The macOS arm64 run of the archive release driver with `--no-publish --linux` passed in 202.82 s. The 85,432,622-byte archive installed in a fresh directory, displayed English guidance for a missing Python interpreter, exposed 161 MCP tools and restored the saved revision. An independently opened 146,977-byte STEP contained nine solids. All delivery checksums matched. |
| Browser | All 12 targeted series passed, six per edition. The three separate Self-hosted timeout reruns passed at 1366 × 768 and 390 × 844. The equipment series also passed at 1650 × 962. The recovery and privacy proofs passed on the final runtime and notice respectively. |
| Portable evidence links | All nine link tests passed. |

The first general run and the full CAD runner used the formatted source at `5d09089614860a44cc9febe71c3e8c25b27219bd`. Rust and the installed Python runtime code are identical to the product candidate. The final Online and native archive release runners exercised `e8fe78d1` directly. Issue-specific browser rehearsals and the measured cache run used `9b8b2d74e9b45dfb384ae44933ada73c394ed2d2`. All 122 Online runtime files and 139 Self-hosted Studio assets match the final artifacts byte-for-byte. The only changed installed Studio assets are the two privacy notice files. The adapted recovery tests then resolved their modules from the active Studio entry. [General runner](../../scripts/verify-local.sh) · [CAD runner](../../scripts/verify-cad-local.sh) · [Online release runner](../../scripts/release_online.py) · Self-hosted release runner

## Project safety and workshop exports

- **#138.** Both editions accepted Save JSON with downloads disabled, cleared the unsaved indicator and stored a copy without showing an immediate restore offer. Opening an older project offered the newer copy. The smoke restored the same document and found no offer after a successful JSON round trip, a fresh start after reopening the saved file or a new project. Download-start refusal and unavailable storage preserved the unsaved state and left Download again and Copy JSON available. With downloads disabled, a separate run changed nominal reach from 390 to 397 mm, saved, closed the tab and opened a new tab in the same browser context. Restoring produced the same complete document in both editions (SHA-256 `f131f7316d22f160d27f8bdbe18f87c0a653bc7b69fa197a7094475ae13ebc1b`). [Project safety smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_project_safety_smoke.cjs)
- **#142.** The Online smoke blocked the import module with a dirty project open. The dialog preserved the project, explained the browser error and retried the selected .bcad file in place. With the main-thread engine chunk blocked, Keep the project and reload reopened the edited document as unsaved. Both editions also recovered that way from a terminated Worker and a missing WASM asset. The expanded recovery runner passed all eight scenarios on each edition. The Self-hosted guarded transaction runner passed its cancellation, stale result, lock, history, save and Worker recovery checks. [Recovery smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_worker_recovery.cjs)
- **#139.** Both editions and both viewport sizes exported 16 selected dimensions from the starter project. DXF label entities went from 14 to 268 when the choice was enabled. Separate Albarda A4 downloads verified **15** selected readings when Reach was hidden. The drawing reported HA as 68.9° and Stack as 604.2 mm. The PDF reported 68.87° and 604.19 mm. Reach was listed as excluded and was absent from the SVG and PDF. Turning off the choice removed the standard readings from both formats while preserving 1:10. The standalone SVG retained its title and description and contained zero editor button roles or tab stops. SVG metadata scaled 1899.674 × 1092.751 mm to 189.9674 × 109.2751 mm on the sheet. At 170 dpi, the independently rendered PDF’s 50 mm ruler measured 50.2 mm. [Workshop smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_workshop_export_smoke.cjs)
- **#140.** Both Albarda browser downloads were identical and retained ten unchanged legacy columns. Six appended columns label their coordinate basis. The nominal head angle was `69.5` (`frame`), while reach `375.333791`, stack `604.192474` and BB drop `80.441055` were `ground`. The drawing’s ground head angle was 68.865647° before rounding. The pitched, unequal-tyre fixture independently reconstructs the values in the frame and ground coordinate systems. Existing CSV column names, positions and values are preserved. Consumers that enforce an exact column count must accept the appended fields. [Construction table specification](../specs/construction-table.md) · [Coordinate reference tests](../../tests/test_construction_table.py)
- **#147.** The mounted panels runner checked 530 commands per edition. It clicked real, topmost painted parts, verified each inspector and demonstrated that an overlapping overlay blocks the pointer hit. The scripted event routing witness ran separately. Both Self-hosted STEP walks stopped within 12 Tabs and reported the focused element when the action was unavailable. The test continued through the yoke explanation to a successful OCP STEP download. Online confirmed the unavailable action and the same bounded diagnostic. Both edition witnesses passed at 1366 × 768, 390 × 844 and the runner’s 720 px reflow viewport. [Mounted components smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_mounted_panels_smoke.cjs) · [STEP smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/studio_step_smoke.cjs)

## Privacy notice

The final Online notice describes the one local safety copy, its replacement and deletion, and the session-only reload flag. All six locales label both kinds of storage. The privacy smoke created a real JSON download and safety copy, observed zero uploads, external requests or cookies, showed only the key name and size, and removed just the copy using the keyboard. The local archive remained until the separate clear-all action. The final notice rendered all six distinct translations at 1366 × 768 and 390 × 844 without horizontal overflow of the page. [Storage policy](../deploy/privacy.md) · [Privacy smoke](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/scripts/static_privacy_smoke.cjs)

## Cache and existing projects

Online Chromium at 1366 × 768 used a fresh persistent profile and the bundled static server on loopback. The probe counted bytes on the connection, including Worker requests, through 850 ms after Save JSON became available. The cold load transferred **10,423,897 bytes in 118 requests**. The second load transferred **447,490 bytes in two requests**, the entry page and bootstrap, a **95.7% reduction**. Changing only the transitive `project-recovery.js` in a disposable build changed the runtime fingerprint from `d063ad7b…` to `616d9528…`. The same browser loaded the changed bytes at the new address. A forced request to the previous address returned 404. Local Wrangler independently served both WASM files as `application/wasm` and emitted exactly one `Cache-Control: public, max-age=31536000, immutable` value on versioned resources. The entry page, version and bootstrap returned `no-cache`. Evidence is in `cache-browser.log` and `wrangler-headers.jsonl`. [Online hosting policy](../deploy/online.md)

The installed Self-hosted archive served the fingerprinted runtime with `private, max-age=31536000, immutable`. The entry point used `private, no-cache` and returned an empty 304 for its ETag. `/api/project` retained `no-store`. The integration run at `cf31c50c` already measured reuse across reloads and invalidation after changing a transitive asset. Evidence for the archive is in `selfhost-cache-headers.json`. [Self-hosted cache tests](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/tests/test_selfhost.py)

`git diff --stat 49cc902f..HEAD -- examples` is empty. The native engines from 1.3.1 and the 1.3.2 candidate matched all **278** numeric fields in the three shipped Albarda examples, with a maximum absolute difference of **0**.

| Project | Fields compared | Wheelbase (mm) | Ground head angle (°) | Reach (mm) | Stack (mm) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `albarda-custom-assembly.json` | 104 | 1049.341506 | 69.135440 | 378.174633 | 602.418415 |
| `albarda-custom-m.json` | 88 | 1049.341506 | 69.135440 | 378.174633 | 602.418415 |
| `albarda-m.json` | 86 | 1043.794175 | 68.865647 | 375.333791 | 604.192474 |

## Gate fixes

| Commit | Change |
| --- | --- |
| `5d090896` | Formatted the construction field definitions after the general runner stopped at `cargo fmt --check`. |
| `9b8b2d74` | Applied the missing Online runtime fingerprint and cache policy. The Online bundle structure now gives Studio CSS, modules, workers and WASM one content-addressed directory. The manifest and release checks use the emitted asset paths. The detached drawing resolves its print stylesheet from that same directory. |
| `ab9d1499` | Resolved the detached-drawing smoke import from the active Studio script while retaining its sanitization and isolation assertions. |
| `edb3b279` | Made the recovery and guarded transaction smokes use the active modules to avoid requesting the legacy path or instantiating a second Studio. |
| `e8fe78d1` | Disclosed the recovery copy and session reload flag in all six Online notice languages. Extended the privacy smoke to exercise real Save JSON and selective deletion. |

The general runner completed Rust and 30 browser stages before the legacy absolute module URL in the guarded transaction smoke loaded a second Studio instance. The browser failed while binding controls. The already-corrected runner passed when resumed on `e8fe78d1`. The continuation ran the remaining stages without repeating the completed stages or changing their assertions.

The integration reported Self-hosted timeouts for drawing display, language and equipment at a load average of about 85. The archive reruns had one browser and one-minute load averages of 11.30, 8.59 and 8.50, with CPU idle of 64.17%, 64.33% and 62.35%. The three series passed in 22.15 s, 26.34 s and 23.25 s. The equipment witness included reopening Rider from Activity and injecting the old close event.

The first cache probe exhausted its outer timeout while waiting for the browser lock. The repeat acquired the lock before starting the timer and passed. The independent final notice probe initially expected `pt` in the HTML root. It passed with the edition’s declared `pt-PT` locale. Neither rerun changed the product or weakened the behavioral checks.

## Previews

| Edition | Local version endpoint | Version | Build |
| --- | --- | --- | --- |
| Online, final privacy | `http://127.0.0.1:39880/version.json` | 1.3.2 | `ec2a6992974a96891dc0` |
| Self-hosted, macOS arm64 archive | `http://127.0.0.1:39881/version.json` | 1.3.2 | `f018de69885ab78a3f712b40bd1eeb057cb2ccd7b5ea939a040458082166d110` |

Both endpoints returned 1.3.2 and tested commit `e8fe78d164a4bee9d35f8462d15cf8c1d1f0c8e7`. The Online bundle served the final privacy notice. The Self-hosted version endpoint uses the archive SHA-256 as the build identifier.

## Scope

The integration gate built and exercised the Linux arm64 and amd64 archives and images locally at `cf31c50c`. This gate reused that coverage and rebuilt the macOS archive. A Cloudflare deploy, Linux artifact rebuild of the final product commit, native amd64 hardware, optional LinuxCNC tests, physical phones and the unchanged 1.3.1 manual checks were outside this gate.
