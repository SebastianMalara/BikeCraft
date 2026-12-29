# BikeCraft 1.3.1 release verification

The archived Self-hosted gate below used the release driver from the recorded
historical checkout. In those commands, `LEGACY_SELFHOST_RELEASE` points to
that checkout's release driver.

**The BikeCraft 1.3.1 gate is green without reservations.**

## Candidate

The release gate ran on 2026-11-30 on `ghostex/53ce469d`. The worktree started at `4fccd799c735ddfd9bde136f97d9522fdd605aa8` (1.3.0) and fast-forwarded to the integrated 1.3.1 at `a191a96ccc7a9f72b06e7b256be63730bc261c01`. The last Online release, `49cc902f7cdb2f5d25dba525c731490ee5c21faf` (1.2.0), is the migration and performance baseline.

The full CAD suite and initial browser matrix used `379abe0f09519db6909309f3524212ac8481087e`. The product candidate is `8391f0b6802abe969347698436aae1beff4b1fb9`. It adds catalog source locators, larger source-link targets, reliable Rider reopening and a follow-up for MCP validation. Rust source is identical to `379abe0f`. Affected catalog, accessibility, Rider, CAD and MCP checks ran again on revisions containing their respective fixes. The report commit adds this document. `git log -1 --format=%H -- docs/verification/release-1.3.1.md` identifies it. [1.2 gate](release-1.2.md)

| Commit | Change |
| --- | --- |
| `8c6314b3` | Applied the Rust formatter to the localized starter test because the general gate stopped at `cargo fmt --check`. |
| `08b54c61` | Resolved Clippy's type-complexity and boolean-simplification errors in the catalog code. |
| `379abe0f` | Restored expected MCP recovery messages for cases such as an unknown archive revision, a missing CAD job, an unsupported CSV delimiter, invalid private-share input and a paper size specified for a non-PDF miter. Verified the messages through the actual stdio transport. |
| `4c92dcf4` | Identified the document location for 19 legacy source entries and added an assertion for every component source. Web catalogs use their existing direct page and reviewed date. The OpenFrame resources record their pinned version. |
| `ff57737a` | Expanded the Tube picker’s two source links to a 24 × 24 CSS pixel minimum. The main frame-panel axe audit had reported two target-size violations on both editions. The rerun passed through the actual built bundle and installed archive. |
| `09ecb8b3` | Made Rider close the study and clear its state in the same task as the close action. A late `close` event could otherwise close a newly reopened Rider palette. Added a regression to the equipment-panel smoke that reopens via the real Go to Task button before the event arrives. |
| `8391f0b6` | Restored safe validation for project tasks, mounting references, brake measurements, CAD build selections and tube-section checks. One section result previously risked including backend exception text. The result now gives a fixed reason. |

## Gate results

| Gate | Result |
| --- | --- |
| General | `verify-local.sh --browser-first` passed on `8391f0b6` in 2,417.67 s. Rust formatting, Clippy, all 119 Rust tests, 37 browser and comparison stages and the 100-iteration benchmark passed. Python 3.11 recorded 2,443 passed, 365 skipped and 14 subtests passed in 483.66 s. Python 3.12 with Rust recorded 2,597 passed, 211 skipped and 14 subtests passed in 676.44 s. The native and WebAssembly comparison covered 1,027 cases, 311 previews, 12 drawing sheets, 11 PDF pages, five raster images and three construction rows. |
| Online ordinary | Build `835161c4914b0a25a501` in 411.87 s. Verified 157 files and hashes, 41 bundle tests, four browser proofs, 444 host comparison responses and Wrangler 4.168.0 dry-run. The packaged wheel was verified independently against the final bundle. |
| Online with final privacy | Build `877af3cb02586212d35e` in 994.07 s, including serial browser wait. Verified 157 files and hashes, 41 bundle tests, four browser proofs, 444 matching host responses and the Wrangler dry-run. The final notice was updated and effective on 2026-11-30 UTC, with zero missing fields. Independent bundle, guide, installed-wheel and portable-link checks passed all 39 tests. |
| Self-hosted | The full `--no-publish` gate passed in 1,056.42 s against OrbStack. Three 1.3.1 archives installed from fresh unpacks with their pinned offline wheelhouses. Both local images passed Compose start, restart and backup restore. The macOS launcher reported the missing interpreter in English and exited with status 1. |
| CAD | The dedicated OCP environment uses `cadquery-ocp-novtk==8.0.1.1.0` in site-packages. The CLI child imported it, returned JSON for the initial export, refused the second write and kept the first file unchanged. The full suite uses SolidCraft CLI 0.48.1 and FreeCAD 1.1.4. The first pass took 1,980.68 s, with 2,785 passed, 17 skipped and one failure. A fake-backend timeout test captured an empty backend version and hash at submission. The worker then rejected the changed identity before reaching the simulated timeout. The focused replay passed in 4.92 s and the second full CAD run passed in 2,141.98 s with 2,786 passed, 17 skipped and zero failures, including all 48 OCP, 149 FreeCAD-named and 38 SolidCraft-named tests. The latest commit passed all 266 affected CAD and MCP tests with all integrations active. |
| Browser | 37/37 Online and 38/38 Self-hosted series passed at the gate viewports, counting the targeted repeats after fixes. Frame-panel, accessibility and quality sweeps caught the same two undersized tube source links. Both editions passed those sweeps after the CSS fix. The Self-hosted equipment smoke also passed after the Rider fix. |

The gate ran on macOS arm64 with Rust 1.93.0, Node 22.23.4, Playwright 1.62.1 and CPython 3.11.13 and 3.12.12. The runners used one browser at a time. Elapsed release times include that wait. The following commands use clean local checkouts and produce local artifacts. [General runner](../../scripts/verify-local.sh) · [Native CAD runner](../../scripts/verify-cad-local.sh) · [Online runner](../../scripts/release_online.py) · Self-hosted runner

```bash
sha=$(git rev-parse HEAD)
scripts/verify-local.sh --browser-first
python scripts/release_online.py --no-deploy --expect-commit "$sha"
python scripts/release_online.py --no-deploy --privacy-final --expect-commit "$sha"
python "$LEGACY_SELFHOST_RELEASE" --no-publish --expect-commit "$sha" --linux arm64 amd64
BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 BIKECRAFT_FREECAD_INTEGRATION=1 \
  scripts/verify-cad-local.sh "$sha" --full
```

The evidence directory is indexed by `bikecraft-1.3.1/gate/index.md` in Ghostex. The entries below identify files relative to that evidence directory. This repository links to the checked-in runners, tests and specifications.

The first general run on `379abe0f` reached the shared-archive browser smoke. Its 120-second child timer started before it had acquired the shared Playwright lock, while another browser runner held the lock. The repeat on `8391f0b6` acquired the browser in the gate wrapper before starting each Python archive smoke. All three archive smokes passed with their 120-second child timers intact.

## Self-hosted delivery

| Platform | Archive bytes | Local image bytes | STEP bytes | Reopened solids |
| --- | ---: | ---: | ---: | ---: |
| macOS arm64, CPython 3.12 | 85,405,511 | — | 146,977 | 9 |
| Linux arm64, CPython 3.11 | 84,139,756 | 724,313,468 | 146,964 | 9 |
| Linux amd64, CPython 3.11 | 89,826,191 | 835,451,319 | 146,789 | 9 |

MCP initialized with 161 tools and returned three safe domain errors in each of the three installed environments. The archive and Compose checks preserved the edited project revision and STEP hash after restore. The Linux checks also preserved the network password. An independent check reopened all three STEP files using OCP, matched the complete `SHA256SUMS` and checked five release assets in each wheel, including the English guide and the changed Rider, catalog and MCP files. The shared corresponding-source tar has 409 verified entries. The earlier delivery check matched 19 guide, privacy and favicon assets in all three wheels and both running images. Repacking the macOS archive with a configured offline `no-index` pip policy and `--wheelhouse` succeeded. [Archive quick start](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/docs/deploy/archive-quick-start.md) · [Packaging tests](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/tests/test_selfhost_packaging.py)

| Artifact | SHA-256 |
| --- | --- |
| Final Online manifest | `ba9ad98db6a9eeb415af00cd7752f77b1946ba24f7548a883b040e70e106517c` |
| Final Online core WASM | `1f736a83266238307f608aca158f7b2de8f2f323eafd71520b339d3af86b6ed7` |
| macOS arm64 archive | `02b6fdf14aa4d34417f06048319b553dd99dd6d0f0ac72c194418109774943a4` |
| Linux arm64 archive | `25f20c47cd5df05dbaeb761669ce00e2ba91f8be7ca037b06312f7ad02555cd8` |
| Linux amd64 archive | `9dad78bb5b588c829aa9c6a97288bd7cd76c6b048047222e57a9e644119d6716` |
| Corresponding-source tar | `4e72faacf9bc34dd4ef529e59d34222e3c9bfa9d349b01c7fd455ffcc208a220` |

Docker Desktop 4.43.2 built the arm64 image and archive, then left the archive smoke container and a minimal `uname` probe in `Created`. Its restart timed out and the Docker Desktop socket became unavailable. The installed OrbStack engine ran the same release command through both architectures. The Linux amd64 checks used emulation on the arm64 Mac. The original `desktop-linux` context was restored after the release containers were removed. The Desktop attempt and fallback are recorded in `prove/docker-restart.log` and `prove/selfhost-379abe0f-desktop-attempt.log`.

## Security and MCP

A network-enabled Self-hosted listener received six loopback HTTP exchanges with a generated dummy password, a Basic header and a session cookie. The probes returned an authentication challenge, an authenticated bootstrap, three synthetic failures and a successful project creation. The password, the full Basic header, its encoded value and the cookie were absent from all response headers, bodies and the local log. The separate Studio session token was present only in the authorized bootstrap and absent from the log. [Network tests](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/tests/test_selfhost.py) · [Studio tests](https://github.com/SebastianMalara/BikeCraft/blob/06291d9b1b360a26029d28c8083b7f934b150130/tests/test_studio.py)

| Fault injection | Status and stable code | Client recovery |
| --- | --- | --- |
| CSV importer raised `RuntimeError` | 500, `studio_csv_import_failed` | Retry CSV import and check the local server log if it fails again. |
| Project wizard raised `TypeError` | 500, `studio_project_wizard_failed` | Retry the project wizard and check the local server log if it fails again. |
| Archive list raised `OSError` | 500, `studio_archive_list_failed` | Retry listing archive revisions and check the local server log if it fails again. |

The log contained the three synthetic fault markers and three tracebacks, with credentials redacted. The responses contained zero fault markers and zero tracebacks. Evidence is in `prove/security-http-8391f0b6.log`.

The MCP tool inventory lists 161 tools. The audit exercised 140 tools with required arguments by omitting those arguments and including a private sentinel. Each returned an error without the sentinel. The other 21 signatures have no required arguments. An additional 33 stdio probes covered invalid values in each family, and 14 checked specific recovery messages, including the requirements for a CAD section, a brake measurement and a mounted project. A separate fault injection used a dummy password, Basic header and session cookie in malformed MCP input and a deliberately failing tool. Both replies and stderr contained zero credential echoes. The three Studio recovery codes resolve to distinct operation labels in all six interface languages. The unexpected-exception test checks that stdio output and stderr omit private argument and backend details. Native-core request and geometry rejections identify the recovery category. [MCP stdio tests](../../tests/test_mcp.py)

## Catalog and existing projects

The catalog contains 197 tubes, 60 components, 59 sources and 23 Columbus bent stays. Tube counts by source are 32 Columbus, 46 Dedacciai across four catalogs (6 steel 2025, 14 Zero steel, 17 aluminium and 9 titanium), 99 archival Reynolds and 20 generic nominal records. Every component has a source reference. The 60 component records have 70 source references spanning 51 sources. All 23 bent stays cite Columbus 2023 v4 as the primary source and Columbus 2021 as confirmation. Eight downloaded PDFs matched the recorded SHA-256 values. The schema and count assertions passed within the 94-test release cross-check. [Tube provenance tests](../../tests/test_catalog.py) · [Component schema tests](../../tests/test_catalog_schema.py) · [Bent-stay tests](../../tests/test_catalog_bent_stays.py)

| Record | PDF page | Verified dimensions and identification |
| --- | --- | --- |
| Columbus `SLFG11600` | 13 | OD 35 mm, 600 mm stock, walls 0.65 / 0.45 / 0.65 mm and stations 60 / 40 / 385 / 40 / 75 mm. [Columbus 2021](https://www.columbustubi.com/wp-content/uploads/2020/12/Columbus-2021-Steel-Catalogue-v2-web.pdf#page=13) |
| Dedacciai `MTO317A502` | 3 | OD 31.7 mm, 600 mm stock and walls 0.60 / 0.45 / 0.60 mm. [Dedacciai 2025](https://dedacciai.com/pub/media/wysiwyg/download/dedacciai-steel-tubes-catalog-2025.pdf#page=3) |
| Reynolds `SS3900` | 6 | OD 25.4 mm, 600 mm stock, walls 0.58 / 0.38 / 0.58 mm and stations 75 / 50 / 340 / 50 / 85 mm. [Reynolds 2019 archived list](https://www.torchandfile.com/assets/images/PARTS%20LIST%202019.pdf#page=6) |
| Deda Zero100 RHM bar | 112 | 400 mm outside-to-outside, 31.7 mm clamp, 75 mm reach and 130 mm drop. [Deda 2026 V1](https://dedaelementi.com/media/wysiwyg/download/2026_Deda_Elementi_Catalogue_hd_v1.pdf#page=112) |
| Deda Zero100 stem | 116 | 90 mm part `D100BOB090`, 82°, 40 mm clamp height, 31.7 mm bar and 28.6 mm steerer. [Deda 2026 V1](https://dedaelementi.com/media/wysiwyg/download/2026_Deda_Elementi_Catalogue_hd_v1.pdf#page=116) |
| Deda Zero100 seatpost | 118 | Part `D100BOB27`, 27.2 mm OD, 350 mm length and 12 mm setback. [Deda 2026 V1](https://dedaelementi.com/media/wysiwyg/download/2026_Deda_Elementi_Catalogue_hd_v1.pdf#page=118) |
| Columbus chainstay `ZON114V10425` | 22, 28 | 425 mm stock, 24 mm blank, 16 × 30 mm oval, 0.6 / 0.8 mm walls, 10° bend at 300 mm with 320 mm radius. [Columbus 2023 v4](https://columbustubi.com/wp-content/uploads/2023/06/Columbus-2023-Steel-Catalog-v4-web.pdf#page=28) |
| Columbus seatstay `XCR615560133CR` | 23, 29 | 560 mm stock, 16 mm OD, 0.5 mm wall, S bend with vertices at 210 and 335 mm, two 8° bends of 250 mm radius. [Columbus 2023 v4](https://columbustubi.com/wp-content/uploads/2023/06/Columbus-2023-Steel-Catalog-v4-web.pdf#page=29) |

Before the metadata correction, 15 legacy components had no explicit document locator. The correction added locators for 19 web, drawing and versioned asset sources and the strict check passed for all 60 components. The historical Paragon DR0079 drawing returned HTTP 404 on a fresh request. The historical reference records the 2024 drawing date and sheet number. The component dimensions cite the current Firsthand product specifications. Evidence is in `prove/catalog-provenance-audit.json`.

The numeric comparison used the matching catalog and native executable from each revision. All 53,502 values matched across 18 previews of six projects in the side, top and saddle-plane views. The three Albarda files, Mixte, Gravel and Longtail also gave byte-identical SVGs. `git diff --stat 49cc902f..HEAD -- examples` was empty. Evidence is in `prove/projects-native-comparison.json`.

A saved tubular frame containing both catalog stay pairs reopened with identical geometry. The selected 425 mm chainstays used 6.000 mm at the dropout cut, 391.548 mm in the fitted path and 27.452 mm at the far cut. The 560 mm seatstays used 17.000, 451.524 and 91.476 mm respectively. OCP independently reopened all 11 solids. Four custom fillet bodies correspond to the catalog stays. The suite also verifies an 8 mm short-stock warning and the bend-in-dropout zone. Evidence is in `prove/catalog-step.json`. [Stay fit and warnings](../../tests/test_catalog_bent_stays.py)

## UI acceptance and migration

The browser opened the exact 1.2.0 baseline, uploaded and saved the mounted Mixte, then moved and resized the Drivetrain card. The 1.3.1 editions received the exact 1.2.0 browser storage records and downloaded project bytes. All four edition-and-viewport combinations successfully opened the file with identical project contents and kept the card inside the viewport with zero horizontal overflow. The mobile card measured 374 × 414 CSS pixels. Evidence is in `migration/` and `prove/migration.log`.

On Online and Self-hosted builds, English and Italian startup names were `Blank / custom` and `Vuoto / personalizzato`. The drawing sheet downloaded as `sheet-side-view.svg` and `sheet-side-view.pdf` in English and `tavola-laterale.svg` and `tavola-laterale.pdf` in Italian. The four road topology descriptions cover the double triangle, low step-over, two rails and braced beam. Typing a decimal comma in an accessory dialog saved a front mudguard gap of −5.5 mm in IT, DE, FR, ES and PT. A 99° head angle showed its valid interval at the field (strictly between 45° and 90°). The recovery action named and focused the specific field. An English gap of −5 mm displayed `Tyre overlap (Front mudguard): clearance -5 mm` and focused the gap field from the Checks item. The Self-hosted schematic-yoke project refused STEP and the recovery button focused `field-chainstay_layout` while preserving `legacy_yoke`. Online excludes local STEP controls. On both editions the six phone drawing readings grew from 19 to 23 CSS pixels with Larger editor text and the SVG viewBox stayed identical. The chooser had 18 choices in four groups and opened the requested Chainstays panel at 390 × 844.

The two editions downloaded 24 miter files across English, Italian and both viewports. English used `miter-top-tube-head-tube` and Italian used `sgolatura-orizzontale-sterzo`, each with `.svg`, `-a4.pdf` and `.dxf`. All eight DXFs were byte-identical. At both viewports and on both editions, `Back to Head angle (°)` opened the geometry card and focused the head-angle field. Evidence is in `special-ui/` and `prove/ui-export-and-field-names.log`.

The three catalog pickers were exercised using keyboard entry and named accessibility-tree controls in all 24 edition, language and viewport combinations. The test chose Reynolds / 853 / BX2110L, FSA / Omega / 90 mm, and a Zona bent chainstay. All three cards stayed inside the viewport. In the mismatch smoke the FSA Omega 100 mm stem changed to 105 mm, appeared as modified and retained its original 100 mm snapshot after save and reopen. Restore returned the current stem to 100 mm even after the test removed that catalog row from the bootstrap.

The Online equipment-panel check ran three instrumented repetitions each on 1.3.0 and the original 1.3.1 candidate. Each passed at 1366 × 768, 390 × 844 and 1650 × 962. The original Self-hosted matrix timed out reopening Rider at 1366 × 768, and a traced repetition reproduced it at 1650 × 962. The trace records the Go to Task keystroke, the Rider button click, focus on its open palette and the palette closing when the previous study’s deferred `close` event ran. The separate robustness thread identified the same cause for the Online phone timeout and fixed it in `b7aa764b`. This gate kept `09ecb8b3`, the independently implemented fix already in its test builds. In the deterministic browser regression, both previous builds closed Rider at both viewports. The corrected Online bundle and unpacked Self-hosted archive kept it open in all four cases. Evidence is in `prove/equipment-retry/`, `prove/equipment-selfhost-original-3.log` and `prove/rider-close-race-served.log`.

The two 200% browser zoom runs halved the CSS viewport from 1750 × 1013 to 875 × 506 and doubled its device-pixel ratio from 1 to 2. Both editions still offered all 18 panels with 0 px horizontal overflow. The corrected axe audit covered 76 Online and 78 Self-hosted states with zero violations. The targeted quality rerun passed all 234 panel, locale and viewport combinations per edition with zero clipping and zero automated accessibility violations.

The action inventory exercised 530 commands per edition and viewport. The standalone Online UX runner used `--online` and completed the project round trip at both 1366 × 768 and 390 × 844 on the final-privacy bundle. Self-hosted also passed the full Studio UX smoke. The native handoff opened nine closed solids on desktop and phone. The real SolidCraft web editor `0.52.0-e3fc4947dc778688` also opened nine closed solids after its network was disabled and the local file was dropped into the page.

## Performance and preview

Three fresh Playwright Chromium contexts per version ran at 1650 × 962 over loopback, with one reload each and no artificial CPU or network limits. Figures are medians. The 1.3.1 measurements use final-privacy build `877af3cb02586212d35e`.

| Version and cache | First drawing | TTFB | FCP | LCP | CLS | Responses | Response body bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1.2.0 cold | 291.6 ms | 1.6 ms | 56 ms | 192 ms | 0.01464 | 112 | 9,822,014 |
| 1.3.1 cold | 308.7 ms | 1.6 ms | 60 ms | 200 ms | 0.01464 | 117 | 10,290,312 |
| 1.2.0 reload | 244.7 ms | 1.4 ms | 32 ms | 144 ms | 0.01464 | 112 | 9,822,014 |
| 1.3.1 reload | 253.6 ms | 1.2 ms | 32 ms | 148 ms | 0.01464 | 117 | 10,290,312 |

The catalog grew from 48 to 197 tubes and from 26 to 60 components. The cold first drawing took 17.1 ms longer (+5.9%). HTTP response bodies were 468,298 bytes larger (+4.8%). Manifest-listed bundle files increased from 19,324,318 to 19,795,078 bytes (+470,760 bytes, +2.4%). The core WASM grew by 240,151 bytes. The benchmark records requests and traces under `performance/`.

Both local previews returned HTTP 200 and `version.json` reported 1.3.1 at `8391f0b6802abe969347698436aae1beff4b1fb9`.

| Edition | Local preview | Build ID |
| --- | --- | --- |
| Online | `http://127.0.0.1:39880/` | `877af3cb02586212d35e`, with the final privacy notice |
| Self-hosted | `http://127.0.0.1:39881/` | `02b6fdf14aa4d34417f06048319b553dd99dd6d0f0ac72c194418109774943a4`, from the fresh macOS arm64 archive |

The Online preview served the verified privacy configuration byte for byte. The Self-hosted preview served Rider from the installed archive. The staging listeners were stopped. The two previews remain active.

## Coverage limits

Six optional LinuxCNC cases and independent `ezdxf` reopening were outside this gate. The CAD run additionally skipped eight Online bundle checks and two optional wheel checks because it ran against the source tree. The separate artifact runs covered bundle and wheel content. The pilot Leptos edition, manual screen-reader use, physical phones, native amd64 hardware and production load were outside scope. The picker and reflow evidence uses Chromium’s accessibility tree, actual browser zoom and mobile-sized viewports.
