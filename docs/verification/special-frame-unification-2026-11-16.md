# Special-frame integration and unification — 2026-11-16

Worktree: `/Volumes/Workspace/Repos/BikeCraft-65d7aa71`.
Branch: `ghostex/completare-longtail-nel-wizard`.
Base: `1747e3e` is an ancestor of HEAD. No work was performed in the stale
checkout. No agents, Actions, issue comments, issue closures or pushes were used.
Only the two authorized merge commits were created. All #119 changes remain
uncommitted. Local audit servers were stopped after verifying their working
directories with `lsof`.

## Integration commits

| Merge | Parents | Resolution |
| --- | --- | --- |
| `e559ebf` — Tandem | `876ea2b`, `3fd36ca` | Conflicts in `project_wizard.py` and `the retired Online adapter`: retained longtail construction and wheel-specific minivelo defaults/sweep checks; selected the tandem-specific front templates only for tandem. Kept all Comparison cases from both sides. |
| `48ae40f` — Long-john drawings | `e559ebf`, `c8de89c` | Clean merge. Retained the resolved long-john members and all comparison witnesses. |

The tandem merge supplied nine new text keys in `messages.js`, with translations
inside that file. The merge commit also copied the German, Spanish, French and
Portuguese values into their explicit locale modules. All six catalogs therefore
contain the tandem text; none of the other thread's behavior or cases was dropped.

This integrates #117 and the tandem/minivelo work for #118 before #119.

## Gate completed before starting #119

Evidence: `build/special-integration/`.

| Check | Result | Evidence |
| --- | --- | --- |
| Combined Python regression, CAD integrations enabled | 225 passed, no skips | `python-regression.log` |
| Rust core | 61 passed | `rust-tests.log` |
| Full Online and Self-hosted comparison | 278 identical answers | `host-parity.log` |
| Wizard | Desktop, 390 px, 720 px passed | `studio_bike_wizard_smoke.log` |
| Longtail study and real wizard project | Desktop, 390 px, 720 px passed | `studio_longtail_smoke.log`, `studio_longtail_wizard_smoke.log` |
| Tandem wizard | Four variants, shifted stations, invalid recovery, save/reopen, unsupported guards passed at all three sizes | `studio_tandem_wizard_smoke.log` |
| Minivelo | 406/451 at all three sizes passed | `studio_minivelo_smoke.log` |
| Long john | Four variants and saved study passed | `studio_bakfiets_topology_smoke.log` |

Native and WASM binaries were rebuilt locally with one cargo job. The audit used
low optimization to limit contention with other builds.

## #119 implementation

- `src/bikecraft/data/special_frames.json` is the sole special-family/variant
  definition. Rust embeds it; the Python wizard reads the packaged resource;
  Studio and the online wizard consume the core catalog. Tandem-specific topology
  overrides live in that resource rather than in competing Python/JS templates.
- `project.special_frame.catalog`, `.apply` and `.resolve` are shared Rust
  operations. Both wizard and Topology call `.apply`. Python performs no separate
  geometry calculation. Contract schemas and the operation/proof inventory cover
  them; the inventory check also caught and corrected the missing payload schema
  for the existing `project.longtail.apply` operation.
- Application is a complete family preset replacement. Name and dimensions reset
  to its starting values unless explicitly supplied. The UI states this before
  Apply. One Undo restores the previous project; Redo restores the applied model.
  Assemblies and any frame/dimension lock refuse replacement atomically.
- Longtail reuses the existing material fixture, explicit tail nodes/members,
  attachments and analytic clearance solver. Its persisted configuration,
  workshop, drawing and frame export behavior remain intact.
- Tandem/long-john projects persist `special_frame` (family, variant and every
  resolved configuration input) beside the reference geometry. The native/WASM
  side renderer draws the full actual graph. Normalization and reopen validate
  the declaration against its reference topology and solve the family model.
- Family controls open with the saved configuration. **Apply configuration to
  project**, beside Calculate, commits solved edits through the same operation.
  Separate study saves and family CAD exporters remain available.
- Ordinary reference-frame controls, mounted-component attachment, generic frame
  CAD, workshop and sheets are guarded for applied tandem/long-john projects.
  They cannot silently act on only the reference frame. Ordinary frame documents
  retain their serialization. Existing study CAD compilers deliberately use the
  validated reference plus resolved family configuration.
- Topology's variant selector is local UI state: selecting it creates no geometry
  transaction. Apply is the single transaction. New UI copy and accessible family
  names update in all six languages.

Contract and capability details: [Special frame projects](../specs/special-frames.md).

## Wizard versus Topology comparison

“Exact” compares normalized project JSON, not just the picture. Every row was
created through both actual entry points, downloaded, reopened and compared again
with the same drawing. Both the Python-host edition and the actual online bundle
passed at 1366 px, 390 px and 720 px. The full matrix also passed with keyboard
activation and at actual Chrome 200% zoom.

| Family | Variant | Wizard | Topology | Documents | Download/reopen |
| --- | --- | --- | --- | --- | --- |
| Tandem | Diamond | Applied | Applied | Exact | Exact |
| Tandem | Step-through | Applied | Applied | Exact | Exact |
| Tandem | Mixte | Applied | Applied | Exact | Exact |
| Tandem | Branched | Applied | Applied | Exact | Exact |
| Long john | Diamond | Applied | Applied | Exact | Exact |
| Long john | Step-through | Applied | Applied | Exact | Exact |
| Long john | Mixte | Applied | Applied | Exact | Exact |
| Long john | Branched | Applied | Applied | Exact | Exact |
| Longtail | Diamond | Applied | Applied | Exact | Exact |
| Longtail | Step-through | Applied | Applied | Exact | Exact |
| Longtail | Mixte | Applied | Applied | Exact | Exact |
| Longtail | Branched | Applied | Applied | Exact | Exact |
| Beam | Study | Complete-frame choice disabled | Complete-frame Apply disabled | Same refusal/capability | Existing separate study workflow |
| Power unit | Study | Complete-frame choice disabled | Complete-frame Apply disabled | Same refusal/capability | Existing separate study workflow |

Beam supports explicit members/supports, separate study JSON and study CAD. It
has no complete bicycle preset or verified standard seatpost/dropout/wheel system.
Power unit supports housing, mounts and output studies, separate JSON and study
CAD. It does not build a complete frame. Neither is silently converted into a
normal diamond frame. Online CAD remains unavailable under the existing edition
capability declaration; local family CAD workflows remain supported.

## Topology images

These are screenshots of the active drawing immediately after Topology Apply,
with the inspector palettes closed. They are not images of the separate studies.

- [Tandem mixte](../../build/special-119/topology-proof/tandem-mixte-desktop.png)
- [Long john, step-through](../../build/special-119/topology-proof/long_john-step-through-desktop.png)
- [Longtail, diamond](../../build/special-119/topology-proof/longtail-diamond-desktop.png)

All twelve downloaded project inputs, reopened files and images are retained in
`build/special-119/topology-proof/`; the actual online edition has its own full
set in `build/special-119/topology-online/`.

## Final regression

Evidence root: `build/special-119/`.

| Check | Result | Evidence |
| --- | --- | --- |
| Combined Python, contracts, native engine comparisons and CAD/STEP regression | **340 passed, no skips** | `final-python-regression.log` |
| Additional existing Studio/model/assembly/topology/native-build tests | **145 passed, 29 integration tests skipped** | `studio-model-regression.log` |
| Whole Rust workspace | **71 tests passed**: core 61, presentation 7, PDF 3; CLI/WASM/doc targets also passed | `rust-workspace-tests.log` |
| Full host comparison | **405 answers identical** | `host-parity.log` |
| Full native and WASM comparison | **946 cases, 297 previews**, plus existing sheets/export coverage | `wasm-parity.log`, `wasm-parity-report.json` |
| Six existing requested browser smokes | All passed | `studio_*smoke.log` |
| New native-host UI matrix | All 12 × 3 sizes, actual file reopen, configuration Apply, locks/assembly refusal and locales passed | `topology-proof.log` |
| Actual online UI matrix | All 12 × 3 sizes; same persistence, edits, refusals and six-language accessible names passed | `topology-online.log` |
| Keyboard | All twelve entry-point comparisons, no selector transaction, Apply/Undo/Redo and file reopen passed | `topology-keyboard.log` |
| Actual Chrome 200% zoom | All twelve comparisons and reopen passed; inner width/pixel ratio verified | `topology-zoom.log` |
| Patch whitespace | Passed | `git diff --check` |

`tests/test_special_frames.py` checks the whole family/variant matrix, coordinate
projection of tandem spatial members, resolved long-john member presence/omission,
longtail connectivity, metadata validation, exact normalization/reopen, source
immutability, configuration edits, locks/assembly refusals, unknown inputs,
study-only refusals and family CAD-plan equivalence. The comparison also covers custom
shifted tandem stations, a configured long john and a 451 rear-wheel longtail.

The legacy/custom tandem tests retain their independent geometry witnesses.
Fixtures that deliberately edit a front topology now remove the new catalog
marker first: historical files and standalone custom studies did not contain that
declaration. Catalog-declared projects with mismatched topologies are separately
tested as refusals. Actual wizard-generated variants still run native/STEP
round-trip integration tests.

The main regression command used Python 3.12 with `PYTHONPATH=src`,
`BIKECRAFT_INTEGRATION=1`, `BIKECRAFT_FREECAD_INTEGRATION=1`,
`BIKECRAFT_SOLIDCRAFT_INTEGRATION=1`, `BIKECRAFT_RUST_INTEGRATION=1` and the installed
SolidCraft CLI. Rust used `CARGO_BUILD_JOBS=1`. Browser smokes used the provided
Playwright module path and free ports. There were no GitHub Actions.

## Limits and checks not performed

- Applied tandem and long-john projects currently expose the full **side SVG**.
  Their ordinary top/cockpit views, generic drawing sheets/DXF, ordinary workshop
  and generic frame CAD are deliberately unavailable; use the family study and
  its supported CAD exports. Longtail keeps ordinary material-frame workflows.
- Applying a special preset replaces a frame; it does not retrofit arbitrary
  existing geometry or mounted components. This is explained before applying,
  is undoable and refuses locked/mounted sources.
- The additional broad Studio/model run did not enable its 29 unrelated
  SolidCraft/FreeCAD integration cases. They were skipped, not claimed as passed.
  The dedicated combined regression above did enable its CAD integrations and
  passed all 340 tests, including actual tandem wizard native/STEP round trips.
- No screen-reader session or production deployment was tested. No physical frame
  or structural validation is implied by the nominal parametric studies.

No background build, test or browser remains running. #119 is ready for review
as an uncommitted patch on top of the two merge commits.
