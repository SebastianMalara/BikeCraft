# BikeCraft 1.6.1 release verification

**The release gate is red.** SolidCraft CLI 0.59.0 reproduces the three known STEP reopen failures. The same candidate STEP assemblies reopen as valid closed solids in both FreeCAD and OCP.

The candidate is `0673dd5db3aec80c7859d6e6aa104d37106996c2` and the 1.6.0 baseline is `9fe4ed4f`. This gate used a clean local checkout and the [1.6.0 verification](release-1.6.0.md) as the comparison. The Online driver ran with `--no-deploy --privacy-final` and the Self-hosted driver ran with `--no-publish --linux arm64 amd64`. No release, deploy, push or issue mutation was made. Bulk evidence paths below are relative to the `ghostex-prove/gate-1.6.1` archive. Screenshots are in the Ghostex evidence folder `bikecraft-1.6.1`.

## Automated checks

The [local gate](../../scripts/verify-local.sh) ran with `--browser-first` on macOS arm64. Rust 1.93.0 formatting and Clippy passed. All 160 workspace tests passed. Native and WASM builds completed using at most four Cargo jobs and niceness 10 for heavy host steps.

The independent browser WASM parity run passed 1,170 cases, 328 previews, 15 sheets, 13 PDF pages and five raster images. The Online release driver verified 520 matching host responses, the complete 170-file manifest inventory including the manifest itself, and the Wrangler dry run. The bundle suite passed 43 tests with one conditional skip. The browser network witness saw 139 same-origin GET requests and zero API or external requests. The Studio editing and reopening smoke, all six languages, the guide and the privacy page passed. Evidence is in `verify-local.log`, `wasm-parity-report.json` and `release-online.log`.

| Suite | Collected | Passed | Skipped | Failed |
| --- | ---: | ---: | ---: | ---: |
| Python 3.11.13 | 3,140 | 2,787 | 348 | 5 |
| Python 3.12.12 with Rust, FreeCAD and SolidCraft integrations enabled | 3,140 | 3,122 | 9 | 9 |

The table shows raw results before focused replays. Each Python suite ran in two parts with separate output directories. The archived JUnit check counted exactly 3,140 unique cases per interpreter. OCP was installed in both environments. Runtime-dependent tests deferred by the standard 3.11 configuration ran under 3.12. The browser-first driver completed its 36 Studio and archive stages and repeated the same WASM parity proof. Independent Python runs supply the suite results, so the wrapper has no single `PASSED` marker.

- Four cases in `test_verify_local_order.py` failed in both interpreters. The fixture starts a fake Studio that stays silent while the wrapper waits for the child's loopback URL. The wrapper and fixture are byte-identical to 1.6.0, which returned the same four failures on replay. The real wrapper reported readiness and ran its browser stages.
- The privacy notice assertion initially compared the final Online bundle with the source template. It passed under both interpreters with the independently rendered final configuration, and passed in the Online release driver.
- The 3.12 mock job timeout returned the expected timeout code but did so before the fake backend created its marker. It passed all three isolated candidate replays, paired with three passes on 1.6.0. The full-run failure is retained in the raw results.
- The other three 3.12 failures are the known SolidCraft STEP reopen failures below. No additional product regression was reproduced.

The focused catalog, drivetrain and Online live-check retry tests passed all 97 cases. The stale fingerprint check ran locally and the retry test controlled the sequence of HTTP 404 responses.

## Catalog and source checks

Both SQLite snapshots passed `PRAGMA integrity_check` and `PRAGMA foreign_key_check`. Every row in the five tables matched a fresh projection of the committed JSON, including the manifest, source links and dimensions. Each snapshot contains 1,887 component records, 197 tubes, 775 sources, 3,011 component-to-source links and 3,749 dimensions. The candidate contains 355 cassettes and 824 chainring sets.

The change adds three cassette records and 422 chainring sets and removes one cassette with conflicting manufacturer specifications. Every added tooth specification links to a catalog source marked official. The following six values were cross-checked against the cited manufacturer material.

| New record | Teeth | Manufacturer source |
| --- | --- | --- |
| Campagnolo Ekar CS21-EK13 10–44T | 10, 11, 12, 13, 14, 15, 17, 19, 22, 26, 32, 38, 44 | [Spare parts catalogue, printed p. 44](https://media.campagnolo.com/seecommerce/original/C-CS-EKAR-1X13S-SP1) |
| Praxis CS-1140 10-speed 11–40T | 11, 13, 15, 17, 19, 21, 24, 28, 34, 40 | [Archived Praxis product page](https://web.archive.org/web/20190214133226/https://praxiscycles.com/product/10sp-wide-range-cassette/) |
| SRAM PG-990 9-speed 11–32T | 11, 12, 14, 16, 18, 21, 24, 28, 32 | [2010 SRAM Technical Manual, printed p. 68](https://web.archive.org/web/20101205123410/http://www.sram.com/_media/pdf/sram/dealers/MY10-SRAM-Tech-Manual-Rev-A.pdf) |
| absoluteBLACK oval 104 BCD Shimano HG+ | 36T | [Size specification](https://absoluteblack.cc/oval-chainring-104bcd-for-12spd-shimano-hyperglide-hg-plus-chain/) |
| Race Face Cinch direct mount SHI 12 | 34T | [Ring Size options](https://www.raceface.com/products/1x-chainring-cinch-direct-mount-shi-12) |
| Wolf Tooth Aero 110 BCD asymmetric GRX | 52T | [Tooth Count and Tech Specs](https://www.wolftoothcomponents.com/products/aero-110-bcd-asymmetric-4-bolt-chainrings-for-shimano-grx-cranks) |

The `examples/` tree is byte-identical to 1.6.0 (`3b967033171a298a9110ba84aca3602ad560637f`). A replay of the 1.6.0 neutral-names scan found zero competitor software names in the README, public documentation prose and Studio labels. The raw scan retains the internal import format identifiers, HTML attributes and command references for audit.

## Browser witnesses

Playwright 1.62.1 ran the Studio checks over loopback. The Online checks used the exact fingerprinted release bundle. The Self-hosted checks used the macOS arm64 release archive, whose hash was checked before extraction. Desktop evidence covers 1,650 × 962 and the 1.6.0 comparison viewport of 1,366 × 768. Mobile emulation covered 390 × 844 portrait with the rotate prompt and 844 × 390 landscape.

| Edition | Viewport | Chainring picker | Cassette picker | Rear derailleur picker |
| --- | --- | ---: | ---: | ---: |
| Online | 1,650 × 962 | 40.6 ms | 145.3 ms | 116.7 ms |
| Online | 1,366 × 768 | 51.6 ms | 134.9 ms | 81.0 ms |
| Online | 844 × 390 | 93.7 ms | 132.9 ms | 75.0 ms |
| Online | Chrome 200% | 44.3 ms | 135.4 ms | 137.9 ms |
| Self-hosted | 1,650 × 962 | 120.0 ms | 127.7 ms | 118.7 ms |
| Self-hosted | 1,366 × 768 | 116.8 ms | 137.6 ms | 96.9 ms |
| Self-hosted | 844 × 390 | 131.6 ms | 143.6 ms | 85.4 ms |
| Self-hosted | Chrome 200% | 124.4 ms | 269.8 ms | 155.3 ms |

These are single gate witnesses under shared host load. Each picker became enabled with populated options within 500 ms. At the two 1.6.0 comparison sizes the 1.6.1 cassette picker measured 134.9–137.6 ms on desktop, and 132.9–143.6 ms on the landscape phone. The 1.6.0 record at those sizes was 101–128 ms Online and 103–109 ms Self-hosted. The native witness covered all 355 cassettes and the 159 rear derailleur candidates.

Both editions offered 344 standard derailleur cassettes in six speed groups. Eleven further catalog cassettes use the separate Powershift choice. Chainrings with a printed speed list such as 10/11/12 have their own group. With 40/24T rings and 10-speed 11–36T gearing, both editions retained 14 of 159 rear derailleurs. The workflow exercised incompatible choices, apply, undo, redo and reopen. A project saved with the retired cassette retained its binding and all ten original tooth counts.

At real 200% Chrome zoom, the CSS width changed from 1,800 to 900 pixels and the device pixel ratio doubled from 2 to 4. Axe reported zero violations in five scoped states in each edition. The audit covered the drawing disclosure, dimension lane, Alfine lab, cassette picker and rear derailleur picker. Evidence is under `browser/online/` and `browser/selfhost/`.

The general Studio smoke passed on Online with its edition-specific editing and reopen workflow at 1,366 × 768 and desktop-class 390 × 844. Self-hosted passed the full Studio UX smoke at desktop, 390-pixel mobile and a 720-pixel reflow viewport with a CLI drawing comparison from the same installed wheel. The dedicated Self-hosted browser witness built and downloaded real FreeCAD FCStd outputs at desktop, landscape phone and Chrome 200%. The SolidCraft launch and download smoke used the real CLI and reopened nine closed bodies.

## Online bundle and cold loading

The exact 1.6.1 Online bundle (`61bb294fbd12c2e36a4c`) is 25,531,472 bytes across 169 files, excluding the manifest. The archived 1.6.0 Online bundle (`2d608d615f73b03c978e`) is 24,550,151 bytes under the same count. The increase is 981,321 bytes (+4.0%). The catalog-bearing `static-demo-config.json` grew by 988,051 bytes. The two WASM binaries shrank by 7,204 bytes in total. The 1.6.0 bundle was built from `33aeaadc`. Its product source matches the 1.6.0 baseline `9fe4ed4f`.

Seven alternating cold-load pairs at 1,366 × 768 used fresh Chrome contexts and the same loopback host implementation. Median time to the first drawing was 1,548.5 ms on 1.6.0 and 1,580.6 ms on 1.6.1 (+32.1 ms, +2.1%). The first pair transferred 6,990,121 versus 7,978,646 bytes cold and 3,253,019 versus 4,241,070 bytes on reload. These timings describe this shared-host run. Both WASM files served the expected MIME type with immutable one-year caching. The superseded fingerprint returned 404 on the candidate. The raw samples are in `browser/online/results.json`.

## CAD round trips

FreeCAD 1.1.4, SolidCraft CLI 0.59.0 and OCP 8.0.1.1 ran on macOS arm64. Three SolidCraft integration failures remain active and reproduced on the candidate. Their matching failure on 1.5.0 and 1.6.0 is documented in the [1.6.0 verification](release-1.6.0.md) and [upstream reproducer](reproducers/solidcraft-step-reopen.md).

| Active test | SolidCraft bodies marked open after STEP reopen | Valid closed solids in both FreeCAD and OCP |
| --- | --- | ---: |
| `test_miter_jobs_verify_exports_revisions_and_option_snapshot` | `top_tube` in the custom round-stock two-cut case | 9 |
| `test_oval_cuts_survive_native_and_step_reopen[down]` | `down_tube` | 9 |
| `test_custom_frame_three_sections_two_bends_and_native_revision` | `seat_tube_CUSTOM`, `top_tube` | 10 |

The native SolidCraft reopens closed in all three cases. FreeCAD and OCP validated the unmodified candidate STEP files. The standalone oval-loft witness also reproduced the loss of two faces in SolidCraft (six faces and one closed shell native, four faces and two open shells on STEP reopen). FreeCAD and OCP each found six faces and one valid closed solid in that same STEP. The candidate artifacts and per-body measurements are in `cad/` and the test traceback is in `pytest-cad-reopen.log`.

OCP checked 18 metal starter STEP files. FreeCAD and SolidCraft also checked all six medium models. The endurance road and city diamond frames each reopened with 9 closed solids and the aluminium gravel, hardtail, bikepacking and touring frames each reopened with 11. The authored-section tests passed with all three runtimes, including independent section measurements on FreeCAD and direct OCP STEP exports. The archived starter fixture report is `cad/metal/results.json`.

## Self-hosted packaging

The shipped launcher installed the exact macOS arm64 archive in a clean environment. Both Linux archives installed from their bundled wheels with networking disabled. The Linux smoke runs used the corresponding arm64 and amd64 images under OrbStack. Each platform passed the installed CLI, MCP, Studio edit and save, SVG and real OCP STEP export, and backup and restore checks.

| Platform | Archive bytes |
| --- | ---: |
| macOS arm64, CPython 3.12 | 86,538,465 |
| Linux arm64, CPython 3.11 | 85,298,611 |
| Linux amd64, CPython 3.11 | 90,987,295 |

Fresh and copied 1.6.0 stores passed in single-user and multi-user mode on all three platforms. The 12 runs included six multi-user cases that exercised two accounts and private project isolation. All three archive checksums passed independently. The final SHA-256 manifest checked 11 release files, including the corresponding-source bundle. The final manifest, SHA-256 files, corresponding-source bundle, installation logs and smoke results are under `selfhost-artifacts/` and `selfhost-smoke/`.

The first package build reached archive assembly with an unseeded builder virtual environment. Installing pip supplied the existing packager's dependency downloader. The clean replay used the committed source archive and the locked wheel inventory. The nine packaged-asset checks and the guide comparison passed against the wheel extracted from the macOS archive. The optional independent DXF verification passed after installing its reader and binding the CLI subprocess to the checkout.


## Verification boundaries

Online was tested on loopback with a Wrangler dry run. Production Cloudflare routing and live asset propagation were outside the gate. Phone checks used browser emulation. Packaging and restore covered macOS arm64, Linux arm64 and Linux amd64. Other hosts, physical phones and the optional LinuxCNC witnesses were outside this run.
