# BikeCraft 0.2.0 release verification

**Green under the agreed exceptions. macOS DMG GUI smoke pending, Mac locked.**

Local checks on Apple Silicon, 13 December 2026. Candidate
`479965b7fdfd676176a9e5dea3d11663ec56f159` on `ghostex/release-0.x`.
The verification note is the only subsequent change. No push, tags, release,
registry writes or deployment.

## Gate results

| Check | Result |
| --- | --- |
| Root, Rust 1.93.0 | Format check, Clippy on all targets with warnings denied and 406 tests passed. |
| egui, Rust 1.100.0 | Format check, native all-target Clippy and wasm32-unknown-unknown Clippy with warnings denied. All 456 native workspace tests passed. Web tests ran in Chromium. |
| Python 3.11.13 | 3,282 passed, 17 optional skips, 3 accepted SolidCraft failures (#304). |
| Python 3.12.12 | 3,282 passed, 17 optional skips, 3 accepted SolidCraft failures (#304). |
| Startup WASM | 15,527,584 bytes raw, 4,219,024 Brotli. Headroom 80,976 bytes against 4,300,000. Export worker WASM 2,290,776 Brotli. |
| Online | `scripts/release_online.py --no-deploy --privacy-final --expect-commit 479965b7` passed. Version 0.2.0, build `16c83d518e4487b8c1cb`, 47 files verified, 33 gate tests passed. |
| Browser | Local Wrangler, Chromium 1650 × 962. All seven headers, both WASM files, ten retired redirects, privacy route, Road edit, JSON save/reopen, first PDF (45,071 bytes), failed startup and reload recovery passed. Wrangler dry run passed. |
| Exports | `app/tests/export-web.cjs` matched all 34 SHA-256 fixtures (17 light, 17 dark) on that local bundle. Zero errors or mismatches. First frames at 651, 644 and 640 ms, zero lazy requests at startup. |
| Examples | Tree `3b967033171a298a9110ba84aca3602ad560637f` identical to `18174649`. |
| Neutral labels | No competitor names in visible values across 29 egui locale files, 29 staged text files and 10 packaging files. Raw matches in JSON keys are internal identifiers. The README and MCP guide use the generic phrase “geometry calculator” and the MCP command identifier. |

Both Python environments used the merged release builds of `bikecraft-core-cli`
with `step` and the adjacent `bikecraft` CLI, OCP 8.0.1.1.0, and the installed
FreeCAD and SolidCraft CLI. The full suites ran with `BIKECRAFT_INTEGRATION`,
`BIKECRAFT_SOLIDCRAFT_INTEGRATION`, `BIKECRAFT_FREECAD_INTEGRATION` and
`BIKECRAFT_RUST_INTEGRATION` all set to 1.

Each interpreter collected 3,302 cases. The initial runs stopped after
3,199 cases. Of these, 3,163 had passed. A second run covered all 103
remaining cases and repeated the 36 without a pass, using the same build.
The 16 Rust MCP fixtures initially looked in the default target directory.
Setting `CARGO_TARGET_DIR` to the STEP build directory resolved all 16.
The 139-case runs each returned 119 passes, 17 skips and three failures.
The union of the first passes and the second run matched the collected
test IDs for each interpreter, without double counting.

No FreeCAD, SolidCraft or OCP tests were skipped. The skips cover LinuxCNC
(6), the legacy static bundle (8), wheel checks (2) and optional ezdxf (1).
The only failures are the SolidCraft CLI 0.59.0 STEP reopen cases from
[closed issue #304](https://github.com/SebastianMalara/BikeCraft/issues/304).

- `test_miter_jobs_verify_exports_revisions_and_option_snapshot`
- `test_oval_cuts_survive_native_and_step_reopen[down]`
- `test_custom_frame_three_sections_two_bends_and_native_revision`

## Desktop packages

- **macOS arm64**. Built `BikeCraft-0.2.0-macos-arm64.dmg` with
  `packaging/macos/build-app.sh --dmg` from the clean candidate. Size
  191,543,167 bytes. SHA-256
  `94b67cdd1c2f782443d678c045db990dd50b672034e417e151b59fdbd97901f0`.
  Verified the disk image, mounted read-only and copied the app to a test
  folder. Both copies passed strict signature checks (ad hoc only). Checked
  arm64, both version fields, system dependencies, the Applications shortcut,
  OCCT notices, source archives, offline Cargo configuration, lockfile and
  source revision. The extracted app created a 1650 × 994 window and stayed
  running for over five minutes. A separate 30-second launch of its executable
  with isolated data and the work screen selected produced no stdout or
  stderr and was stopped by the harness. All 44 additional release-mode
  `step-source` tests passed (17 export, 20 generation, 7 project), covering
  edit/save/reopen, PDF and STEP logic. **DMG GUI smoke pending, Mac locked.**
  The locked session prevented interacting with the window and file dialogs.
  These tests do not establish that the packaged GUI completed those actions.
- **Linux and Windows**. Bash syntax and ShellCheck passed for both build
  scripts. Their version extraction returned 0.2.0. The Linux host guard
  rejected macOS as expected. Checked the Linux Cargo feature, XML, MIME
  association and desktop entry. A disposable Debian 13 container validated
  the desktop file, confirmed `dpkg --compare-versions 0.2.0 gt 0.1.0`
  and compiled the NSIS script with a dummy payload and generated removal
  list. This checks installer syntax only.
- **Not verified**. No AppImage, .deb, Windows ZIP or actual Windows installer
  rebuild, native Linux/Windows launch, installation, upgrade or uninstall.
  No Developer ID, notarization or Authenticode. No live cutover, real phones,
  Safari, Firefox or legacy Self-hosted packaging.

## Integration and review

The candidate descends from `18174649`. All six two-parent merges were clean.
In order, their second parents are Online `889ff87f`, macOS `44bcf9b3`, Linux
`1dc25d8c`, Windows `cf264ee7`, roadmap `c7b5911f` and parts study `e8f0e603`.
The Linux launcher requires `linux-package`, which implies `step-source`.
The macOS script uses `step-source` directly. Windows uses the pinned
prebuilt OCCT. No shared feature or ignore rule needed a conflict resolution.

### ponytail-review of origin/main..HEAD

Online serves egui and redirects the retired Studio
and preview. Native builds package the same app with STEP export. Review
assumed one clean packaging checkout per target and one user per app session.

**Must fix (resolved)**

1. **Linux exposed a non-neutral format label** in `packaging/linux/bikecraft.xml`.
   A file manager could display a product name that Studio had removed.
   The English and Italian labels now use the .bcad extension. The MIME
   identifier matches the desktop entry. Checked the XML, glob and association.
2. **The release check accepted different product versions** in
   `scripts/release_online.py`. The two Cargo workspaces had independent
   versions, so a valid inventory could still ship different Online and
   native numbers. The driver now compares both manifests with version.json
   and the Online inventory. Regression tests cover both mismatches.

**Should fix (resolved)**

3. **Distribution instructions disagreed** in the README, roadmap and parts
   study. A builder could follow the old Self-hosted deployment instructions
   for the new app. The docs separate the legacy stack, link the unsigned
   packages and leave CLI/MCP bundling as follow-up work.

**Verdict.** The review findings are resolved. Interactive testing of the
packaged Mac app and native Linux/Windows rebuilds remain unverified.

## Existing 1.x publications

Read-only inventory on 13 December 2026. No publication or cleanup on remote
services was part of this gate.

| Git tag (local and origin) | Commit | GitHub release | Public GHCR tags under `ghcr.io/sebastianmalara/bikecraft` |
| --- | --- | --- | --- |
| `v1.6.0` | `33aeaadc` | [12 assets](https://github.com/SebastianMalara/BikeCraft/releases/tag/v1.6.0) | `1.6.0`, `1.6.0-amd64`, `1.6.0-arm64` |
| `v1.6.1` | `0673dd5d` | [12 assets, latest](https://github.com/SebastianMalara/BikeCraft/releases/tag/v1.6.1) | `1.6.1`, `1.6.1-amd64`, `1.6.1-arm64` |

Both releases were published on 9 December. The [container package](https://github.com/users/SebastianMalara/packages/container/package/bikecraft)
also lists two untagged versions. The [production version file](https://bikecraft-online.jebysblog.workers.dev/version.json)
returned `1.6.1`, Studio `egui`, build `d00bec94468e2ba24f86` from `fd46c556`.
See [the earlier cutover](online-waves-4-6.md).
