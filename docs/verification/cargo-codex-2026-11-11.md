# Cargo Studio completion — 2026-11-11

## Scope and interaction

A Studio user enters **Topologia del telaio → Studi di telai speciali** to open Tandem,
Long John or Longtail. Frame presets remain a separate group. Opening a study never
changes the project. In the static web demo Tandem and Long John entries are disabled
with an explicit local-copy explanation; Longtail runs through the real WASM Worker.

Longtail starts with the documented 559/406 frame and its rear deck. Wheels and deck
are primary controls; frame geometry, optional load envelope and file operations are
separate disclosures, initially closed. Units are mm and degrees. The frame and deck
limits follow the core. Geometry edits call `project.geometry` on the study frame;
`project.longtail` supplies the drawing, ground dimensions and clearance. Errors keep
the last valid drawing; the error control is reachable and valid results can be saved,
reopened and exported as SVG. No CAD or structural verification is claimed.

## Recovery and additional fixes

The inherited UI/docs and four untracked files were transferred from HEAD `af3543a`
(parent `9230f45`) into a new independent clone. The source's tracked diff was compared
byte-for-byte with the transferred patch and remained unchanged. No source edits,
BikeCAD use, upload, push or publication were performed. One owner completed the work.

Additional fixes made during verification:

- Scope the old Tandem UX selectors to the cockpit now that Topologia also has a Tandem button.
- Re-enable longtail fields and reveal their disclosure before focusing a core-rejected field.
- Record the CLI-selected `--wasm-bindgen` in static bundle provenance.
- Allow one CSS pixel of anchor rounding in the guide's active-index threshold.
- Add four longtail WASM/native parity fixtures and SVG/real-zoom browser coverage.

## Verification and evidence

The run directory delivered with the handover contains `logs/`, `artifacts/`,
`inherited.patch`, `transfer.json` and the generated `web-demo/` bundle. Native and WASM
were rebuilt from this candidate, using wasm-bindgen 0.2.106. The static build applies
the pinned path-remapping flags and scans all output files for private path markers.

| Evidence | Result |
| --- | --- |
| Inherited `logs/inherited-regress/pytest.log` | 145 passed, 14 optional tests skipped; original targeted Python suites |
| Inherited `logs/inherited-regress/cargo-test.log` | 58 Rust core tests passed; Rust core unchanged in the transferred UI completion |
| Inherited node/topology/palette/wizard/profile/language logs | All green; retained rather than repeating completed work |
| `logs/native-build.log`, `logs/wasm-build.log`, `logs/static-build.log` | Candidate native/WASM rebuilds and self-contained static build |
| `logs/local-longtail.log`, `logs/web-longtail.log` | Desktop 1366×768, mobile 390×844, reflow 720×500 passed on both demos |
| `logs/local-zoom200.log`, `logs/web-zoom200.log` | Real Chrome zoom 200%, 1440/2 → 720/4 viewport/DPR, passed on both demos |
| `logs/ux-smoke.log` | Complete Studio UX regression passed desktop/mobile/reflow |
| `logs/wasm-parity.log`, `build/wasm/parity-report.json` | 697 cases and 282 previews passed; longtail preset, overlap, long-john rejection and invalid-length rejection compared with native |
| `logs/web-bundle.log` | Real wizard, body profile, JSON round trip, browser archive and explicit unsupported host operations passed |
| `logs/web-guide.log`, `artifacts/guide/guide-verification.json` | Aiuto, guide anchors, active index, keyboard, mobile/reflow, no-JS and local-only requests passed |
| `logs/web-tests.log` | 22 passed, no skips, including manifest hashes/provenance, private-path scan, HTTP security/MIME and guide integration |

The longtail smoke exercises keyboard entry and focus restoration, 559/406 preset
(1401 mm wheelbase, 549.9 mm deck height at the rear axle, 19 mm clearance), wheel/deck
and chainstay recalculation, invalid input recovery, last-valid drawing, tyre overlap,
JSON save/reopen, invalid-file refusal, SVG download, unchanged project preview and
absence of external requests. Screenshots include the complete dialog and its drawing
at each tested viewport and zoom. Files are read with the browser File API; no upload
is required. Test fixture file selection is local browser automation.

Screen-reader behavior was not manually audited. The 720 px run is a reflow proxy;
the separate Chrome run verifies real 200% zoom. The privacy page remains the existing
draft and the bundle is supplied only for local review.
