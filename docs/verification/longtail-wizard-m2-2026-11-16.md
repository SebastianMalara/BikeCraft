# Longtail wizard — milestone 2

Issue: [#117](https://github.com/SebastianMalara/BikeCraft/issues/117).
Branch: `ghostex/completare-longtail-nel-wizard`; parent `4d8840e`, on `1747e3e`.
This completes the approved second slice: general-edit clearance checks,
workshop/export correspondence, and real CAD/STEP round trips. No commit, push,
GitHub issue comment, GitHub Actions run or delegated agent work was performed.

## Changes

- `crates/bikecraft-core/src/geometry.rs` calls the longtail guard after resolving
  the real rear triangle and extra members. The guard in `longtail.rs` reuses
  the existing analytic tyre/deck study on that resolved frame. Ordinary frames
  have no additional calculation. Frame geometry edits and effective assembly
  wheel overrides use the same guard; overlap, clearance below the configured
  minimum, and a deck moved ahead of the BB are refused atomically. Drawings,
  workshop and both CAD compilers also refuse unsafe externally edited projects.
- `longtail.rs` draws declared rear stays and all extra members in its read-only
  study, rather than duplicating them with legacy rear proxies. A valid saved
  project can still be used to explore an overlapping study envelope; the study
  does not mutate the project or relax the saved-project guard.
- `workshop.rs` adds twelve tail endpoint datums, including brace attachments,
  to JSON and fixture CSV. They follow the selected fixture origin and tilt.
  The six tail tube lengths already flowed into the stock/cut list and CSV;
  regression witnesses now check their identifiers and independent lengths.
- `src/bikecraft/solidcraft.py` omits point-like side projections from the
  reference sketch. Actual builds exposed a zero-length `sketch.line` for each
  transverse deck member; the fix keeps both complete transverse 3D solids.
- `studio.js` and the five message modules supply clearance/position recovery
  messages in Italian, English, German, Spanish, French and Portuguese. Existing
  recovery preserves the valid drawing/document, reaches a field after its
  panel is closed, and accepts a corrected edit. The wizard smoke now covers
  these paths for frame and rider-promoted assembly projects and JSON reopening.
- `scripts/online_host_parity.cjs` adds valid/refused longtail general geometry
  and mounted-wheel cases. Refusal cases also assert the intended error, so an
  unrelated fixture error cannot masquerade as a successful clearance check.
  `scripts/wasm_cases.py` adds general edits, workshop and persisted study drawing.

No edits were made to `tandem.rs`, `tandem.js`, `bakfiets.js` or `project_wizard.py`.
Issues #118 and #119, minivelo, and shared wizard/Topology application remain
outside this milestone.

## Local verification

Evidence directory: `build/longtail-m2/` (gitignored). All checks ran locally.
Cargo jobs were limited to one. Native/WASM audit builds used optimization zero
and wasm-bindgen 0.2.106 with home/worktree path remapping. These are correctness
checks, not performance measurements.

| Check | Result | Evidence |
| --- | --- | --- |
| Longtail suite including all real CAD integrations | 35 passed | `tests-longtail-final.log`, `tests/test_longtail_project.py` |
| Existing wizard, longtail, project/specification, topology, rear/connectivity, core contract/readiness, workshop, FreeCAD and drawing suites | 275 passed, 19 optional integrations skipped | `regression.log` |
| Existing SolidCraft boundary/unit suites | 5 passed, 9 optional integrations skipped | `solidcraft-regression.log` |
| Existing ordinary-frame real SolidCraft builds | 4 passed, 5 unrelated integrations deselected | `solidcraft-existing-real.log` |
| Rust core library | 58 passed | `rust-tests.log` |
| Longtail wizard, general frame edits and mounted-wheel edits | Desktop, 390 px, 720 px passed; keyboard recovery, six locales, JSON round trips | `wizard-smoke.log` |
| Packaged online edition, same wizard/edit scenarios | Desktop, 390 px, 720 px passed | `online-wizard-smoke.log`, `online-proof/` |
| Real Chrome zoom 200%, isolated temporary profile | Passed; frame and mounted-wheel recovery and reopening | `zoom-smoke.log` |
| Existing longtail study browser smoke | Desktop/mobile/reflow passed | `longtail-study-smoke.log` |
| Online and Self-hosted comparison | 177 answers identical | `online-host-parity.log` |
| Full native and WASM comparison | 860 cases, 282 previews passed | `wasm-parity.log`, `wasm-parity-report.json` |
| Packaged online bundle tests | 9 passed | `static-bundle-tests.log` |
| Whitespace and excluded-file boundaries | Clean | `git diff --check`, scoped `git diff --name-only` |

The longtail tests include independent tail/brace endpoint coordinates, member
lengths, fixture rotation/translation, all four front variants, overlapping and
below-minimum clearances, invalid deck position after a chainstay edit, assembly
wheel overrides, atomic refusal, valid correction, externally damaged project
refusal in drawing/workshop/CAD, and read-only overlapping study compatibility.

### CAD evidence

Actual headless FreeCAD 1.1.4 and the installed SolidCraft CLI were used, rather
than just inspecting command plans. Native files were saved and reopened, STEP
was exported and reimported in millimetres, and body closure, counts, dimensions
and volumes were checked by the existing backend validators. SolidCraft also
retains the complete normalized BikeCraft JSON in its artifact bundle.

| Wizard longtail front | FreeCAD native / STEP solids | SolidCraft native / STEP bodies | Workshop tube rows |
| --- | --- | --- | --- |
| Diamond | 17 / 17 | 17 / 17 | 15 |
| Step-through | 16 / 16 | 16 / 16 | 14 |
| Mixte | 18 / 18 | 18 / 18 | 16 |
| Branched | 17 / 17 | 17 / 17 | 15 |

The six tail tubes and four stays are present in every variant. The two dropout
plates are CAD solids, rather than tube-cut rows. Four-variant CAD integration
artifacts are preserved in `integration-artifacts/test_real_longtail_*`. Those
cases use a custom 900 mm deck at 330 mm. The default fixture was also built:
`baseline.FCStd`, `baseline.step`, `baseline-cad-report.json` and
`solidcraft/frame-_290wsl1/{frame.solidcraft,frame.step,validation.json}`.

Useful commands (Python path is the supplied Python 3.12 environment):

```sh
PYTHONPATH=src BIKECRAFT_FREECAD_INTEGRATION=1 \
  BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 \
  BIKECRAFT_SOLIDCRAFT_CLI=/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli \
  /Volumes/Workspace/Repos/BikeCraft/.venv/bin/python -m pytest tests/test_longtail_project.py -q

NODE_PATH=/Volumes/Workspace/Repos/wollomai/wollomai-web/node_modules \
  BIKECRAFT_PYTHON=/Volumes/Workspace/Repos/BikeCraft/.venv/bin/python PYTHONPATH=src \
  node scripts/online_host_parity.cjs --bundle build/longtail-m2/online
```

### Drawings, workshop and browser evidence

`exports/{diamond,step-through,mixte,branched}/` each contains the real wizard
project, side/top SVG, PNG and DXF, a two-page PDF, PDF metadata, workshop JSON,
fixture CSV and cut-list CSV (48 artifacts total). Side and top images were
visually inspected; tail rails and braces appear in side view, and both cross
members and rail spacing are visible in top view.

- `longtail-wizard-side-desktop.png`: actual wizard-created custom branched frame,
  with the extended tail and braces in the active drawing.
- `longtail-wizard-side-{mobile,reflow,zoom200}.png`: the same creation path.
- `longtail-edit-field-rear_bsd-{desktop,mobile,reflow,zoom200}.png`: rejected
  general wheel edit with recovery. The smoke closes the palette, reaches the
  invalid field by keyboard, restores and then saves/reopens a valid tyre edit.
- `longtail-edit-field-chainstay-*.png`: deck position refusal after a frame edit.
- `longtail-mounted-*.json`: rider-promoted wizard longtail after a valid mounted
  tyre edit, downloaded and reopened in the browser.
- `online-proof/`: equivalent online wizard/edit images and saved projects.

## Limits and handover

The guard checks the declared circular tyre/deck envelope using the existing
analytic solver. It does not certify every tyre/stay/accessory clearance or a
real component. The tail remains nominal intersecting tubes and generic dropout
plates; there is no deck sheet, weld, fastener, strength, fatigue or manufacturing
qualification. Screen-reader operation was not tested. Optional integrations
listed as skipped above were not all run; the specifically listed real CAD
checks were run successfully.

The milestone is ready for the coordinator's commit and review. No next task,
minivelo change or shared Topology catalog work has started.
