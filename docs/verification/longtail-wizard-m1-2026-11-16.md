# Longtail wizard — milestone 1

Issue: [#117](https://github.com/SebastianMalara/BikeCraft/issues/117).
Base: `1747e3e`; worktree branch `ghostex/completare-longtail-nel-wizard`.
No commit, push, issue comment, publication or delegated agent work was performed.

## Delivered slice

The wizard enables Longtail and creates an active frame project from the existing
559/406 fixture. Wheels/deck are primary controls; frame geometry and optional
load are closed disclosures. Inputs persist when going back, a fresh wizard
resets to the fixture, and an invalid deck clearance leaves the project unchanged
and returns focus to the deck-height field. Labels are available in six languages.

`project.longtail.apply` is the shared Rust operation used by the Python host and
online adapter. `geometry.longtail` stores the deck configuration. The frame has
four declared rear stays, two dropout plates, four deck joints, two deck rails,
two cross-members and two support braces. Rear stay starts and dropout endpoints
are explicitly connected; the braces reference material members. The six tail
members fit with all four existing front-topology choices. Longtail mixte rails
reference declared stays instead of an abstract axle. Ordinary/tandem topology
templates were not edited.

The shared model rejects a persisted longtail whose generated tail members are
missing or inconsistent with its deck declaration. Existing documents without
the optional longtail field retain their previous normalization. The existing
read-only longtail operation supplies the clearance calculation without changes
to its formulas or fixture.

The active drawing and saved JSON contain the members. JSON reopening preserves
the project, including rider promotion to an assembly. The saved fixture is
`examples/longtail-wizard-project.json`. Members and interfaces are nominal;
there is no claim about welds, fatigue, strength or production suitability.

## Local verification

All evidence below is under `build/longtail-m1/`, except the copied WASM report's
original location `build/wasm/parity-report.json`. No GitHub Actions were used.
Cargo jobs were limited to one. Native core/presentation/CLI and WASM audit builds
used optimization level zero; this is correctness evidence, not a performance test.
WASM used wasm-bindgen 0.2.106 and remapped home/worktree paths. The bundle scan
finds no `/Users/`, `/Volumes/` or `/private/tmp` strings in compiled assets.

| Check | Result | Evidence |
| --- | --- | --- |
| New project suite, final fixture and strict configuration checks | 14 passed | `new-tests-final.log`, `tests/test_longtail_project.py` |
| Existing wizard, projects, specifications, topology, rear triangle, connectivity, core contract/readiness and longtail suites | 239 passed, 11 optional tests skipped | `regression.log` |
| Rust core library tests | 58 passed | `rust-tests.log` |
| Existing topology preset unit script | Passed | `topology-unit.log` |
| Existing bike wizard smoke | Desktop/mobile/reflow passed | `existing-wizard-smoke.log` |
| Existing longtail study smoke | Desktop/mobile/reflow passed | `longtail-study-smoke.log` |
| New active-project wizard smoke | Desktop/mobile/reflow passed, six languages, error recovery and JSON round-trip | `wizard-smoke.log` |
| Real Chrome 200% zoom, isolated profile | Passed | `zoom-smoke.log` |
| Packaged online wizard smoke | Desktop/mobile/reflow passed, creation and JSON round-trip | `online-wizard-smoke.log` |
| Online and Self-hosted comparison | 171 answers identical | `online-host-parity.log` |
| Full native and WASM comparison | 855 cases and 282 previews passed | `wasm-parity.log`, `wasm-parity-report.json` |
| Online bundle tests | 9 passed | `static-bundle-tests.log` |
| Whitespace and forbidden parallel-thread files | Clean; tandem.rs, tandem.js and bakfiets.js unchanged | `git diff --check` and file-scoped diff |

The new tests independently check deck corner coordinates, both brace endpoints,
member uniqueness, material host declarations, one connected nominal component,
all four front topologies, project normalization, rider promotion, invalid inputs,
tampered declarations and Python/Rust type refusal. The comparison suites add longtail
creation/customization/refusal cases; host comparison additionally covers all four
front topologies, rider promotion, draft resume and switching away from Longtail.

Screenshots include:

- `longtail-wizard-side-desktop.png`, `longtail-wizard-side-mobile.png`,
  `longtail-wizard-side-reflow.png`, `longtail-wizard-side-zoom200.png`.
- `longtail-wizard-inputs-desktop.png` and `longtail-wizard-language-{it,en,de,es,fr,pt}.png`.
- `online-proof/longtail-wizard-side-{desktop,mobile,reflow}.png`.

## Next milestone; not completed here

- Verify CAD/STEP reopening and workshop/export member correspondence for these
  generated projects. JSON and active side-view persistence are verified here;
  this milestone does not claim actual CAD export/reopening.
- Complete clearance recovery/checks when an existing longtail project is edited
  through general wheel/geometry controls after creation, and verify the related
  drawing/export results.
- Keep minivelo corrections and shared wizard/Topology catalog/application out of
  this issue's current milestone, as requested. The separate Topology study still
  opens a study; this milestone does not implement #119.

This milestone is ready for the coordinator's review and commit. Further work
waits for the coordinator's instruction.
