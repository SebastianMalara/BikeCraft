# Minivelo defaults and crank/pedal ground sweep

Scope: step 5 of the special-frame audit, part of
[#118](https://github.com/SebastianMalara/BikeCraft/issues/118).
Branch `ghostex/completare-longtail-nel-wizard`, based on `06164e7` (above
`1747e3e`). Session renamed to “Correggere geometria minivelo e pedali”.
No commit, push, issue comment, GitHub Actions run or delegated agent work.

## Result and dimensions

The wizard used to put 406 or 451 wheels on the unchanged neutral frame. The
before projects were generated and saved before changing product code; their
165.0169 and 187.5169 mm BB heights reproduce the reported defect. Both before
and after projects are now evaluated by the same new sweep operation.

The two new presets are `minivelo_406` and `minivelo_451`. Dimensions and the
50 mm offering floor have one packaged source:
`src/bikecraft/data/minivelo_presets.json`, read by Python and embedded in the
native/WASM Rust core. The wizard, `project.new`, preset discovery, New dialog
and older four-step wizard all use these presets. Ordinary preset dimensions
remain unchanged.

| Starting dimension | 406 | 451 |
| --- | --- | --- |
| Front/rear BSD | 406 mm | 451 mm |
| Tyre height/width | 35 mm | 35 mm |
| Reach / stack | 390 / 560 mm | 390 / 560 mm |
| Head angle | 72° | 72° |
| Head tube length | 330 mm | 280 mm |
| Fork length / offset | 300 / 35 mm | 325 / 35 mm |
| BB drop (negative means rise) | −35 mm | −15 mm |
| Chainstay / seat tube | 430 / 480 mm | 430 / 480 mm |

These are explicit starting assumptions, rather than measured bicycle geometry.
The long head tubes retain an adult-height front end with the smaller wheels.

## Clearance evidence

All dimensions below are millimetres. Cranks are the existing default 170 mm
with 25 × 15 mm arm boxes; pedal boxes are 90 × 90 × 18 mm. A negative result
means the model crosses level ground. “Free pedal” includes a full independent
rotation about the pedal spindle, rather than holding the pedal level.

| Wheel / geometry | BB height | Lowest spindle | Crank body sweep | Level pedal body | Free pedal body sweep |
| --- | ---: | ---: | ---: | ---: | ---: |
| 406 before | 165.02 | −4.98 | −5.44 | −14.30 | −50.87 |
| 406 after | 274.15 | 104.15 | 103.69 | 95.03 | **58.26** |
| 451 before | 187.52 | 17.52 | 17.06 | 8.20 | −28.37 |
| 451 after | 275.17 | 105.17 | 104.71 | 96.13 | **59.27** |

The new defaults exceed the **50 mm** minimum, including pedal-bearing rotation.
This floor is an explicit policy for illustrative starting geometry, not a
regulatory standard or a certification. All four wizard front topologies pass
for both wheel sizes. The proposed drivetrain is temporary: a default frame
remains a frame, and rider promotion does not silently add a drivetrain.

Evidence under `build/minivelo-defaults/`:

- `before-406.png` / `after-406.png` and `before-451.png` / `after-451.png`:
  annotated side views with mounted cranks, common level ground and the pedal
  at its full-sweep witness. Frame/crank rendering is native; pedal groups are
  rotated around their actual spindle positions by the analytic witness angle.
  The image footers disclose that pose transformation.
- `before-{406,451}-studio.png` / `after-{406,451}-studio.png`: actual reopened
  projects in Studio, with mounted cranks and the renderer's level pedal bodies.
- `before-after.html` and `*-grounded.svg`: reproducible vector figure sources.
- `before-*.json`, `after-*.json`: real frame/assembly documents with cranks
  mounted; `*-solve.json`, `*-sweep.json`, `clearances.json` and `baseline.log`
  retain the geometry, resolved primitives, exact numbers and original baseline.

## Implementation and gate

- `crates/bikecraft-core/src/crank_sweep.rs` implements the shared, read-only
  `project.crank_sweep` operation. It resolves the actual frame/effective mounted
  wheels, temporarily adds the default drivetrain only when absent, and computes
  the complete continuous minimum. Each crank-box vertex follows a circle;
  minimum ground height is BB height minus its radius. Pedal-centre revolution
  and independent pedal-bearing rotation have separable circular supports, so
  their exact minima add. No phase grid is used by the product calculation.
  It also reports the level-pedal result and reconstructible phase witnesses.
- `projects.rs` validates each minivelo before returning or listing a preset.
  `src/bikecraft/projects.py` reads the same geometry data and uses the shared
  check before returning or listing those defaults. Unsafe defaults fail closed.
- `project_wizard.py` and `the retired Online adapter` choose the wheel-specific
  preset and recheck the final wizard result. Customized geometry in the older
  wizard is checked again before review/confirmation. Invalid values preserve
  the valid draft and current project.
- `lib.rs`, `core_payloads.py`, `core-worker.js` and the operation inventory
  expose the check consistently. The Python reference adapter delegates this
  new operation to the shared core; it is not a second numerical implementation.
  Independent mathematical and dense-sampling witnesses live in the new tests.
- `bike-wizard.js` shows explicit BB height and minimum crank/pedal clearance.
  Preset labels, descriptions and assumptions are available in six languages.
  No extra controls or folding mechanism were added.

The excluded files `tandem.rs`, `tandem.js`, `bakfiets.js`, and the tandem/mixte
geometry templates were not changed. Longtail and issue #119 application/catalog
unification were not started or modified as part of this task.

## Local checks

All commands ran locally, with Cargo jobs limited to one. Native and WASM
correctness builds use optimization zero and wasm-bindgen 0.2.106 with path
remapping. This is not a performance measurement. No GitHub Actions were used.

| Check | Result | Evidence |
| --- | --- | --- |
| Minivelo defaults, wizard/projects and opted-in native contract witnesses | 138 passed | `targeted-tests.log` |
| Rust core library, including refusal of old small-wheel defaults | 59 passed | `rust-tests.log` |
| Existing core/readiness, lean/drivetrain, pedal height, longtail, topology and specification regression suites | 170 passed, 98 skipped in that run | `regression.log` |
| Native contract witnesses skipped in the broad run | Subsequently enabled; all 81 passed within the 138-test run | `targeted-tests.log` |
| Existing bike wizard smoke | Desktop/mobile/reflow passed | `existing-wizard-smoke.log` |
| New minivelo browser smoke | Desktop, 390 px, 720 px passed; both wheels, crank mounting/phase, JSON save/reopen, V1 unsafe-default recovery and six locales | `minivelo-smoke.log` |
| Same new smoke in packaged online edition | Desktop/mobile/reflow passed | `online-minivelo-smoke.log`, `online-proof/` |
| Real Chrome zoom 200%, isolated temporary profile | Passed | `zoom-smoke.log` |
| Online and Self-hosted comparison | 235 answers identical | `online-host-parity.log` |
| Full native and WASM comparison | 870 cases, 282 previews passed | `wasm-parity.log`, `wasm-parity-report.json` |
| Packaged online bundle checks | 9 passed | `static-bundle-tests.log` |
| Source boundary / whitespace checks | Clean | Scoped excluded-file diff and `git diff --check` |

The 23 new minivelo cases check all eight wheel/topology combinations, old unsafe
outputs, all preset entry points, strict floors, rider promotion, refusal after
a customized V1 geometry, a regressed Python preset, and a pedal-body collision
with positive spindle and crank clearance. Independent witnesses compare the
analytic result with 0.25° crank/pedal sampling on deliberately pitched geometry
and reconstruct each reported extremal pose from its vertices. The dense grid
is test evidence only; the shipping calculation is analytic.

Comparison cases cover both new `project.new` IDs, all eight v2 minivelo variants,
v1 default/error/recovery flows, the old unsafe geometry and mounted long-crank /
thick-pedal cases. They compare actual Python-host and browser/WASM answers.

Useful local commands:

```sh
PYTHONPATH=src BIKECRAFT_RUST_INTEGRATION=1 \
  /Volumes/Workspace/Repos/BikeCraft/.venv/bin/python -m pytest \
  tests/test_minivelo_defaults.py tests/test_project_wizard.py \
  tests/test_projects.py tests/test_rust_core.py -q

NODE_PATH=/Volumes/Workspace/Repos/wollomai/wollomai-web/node_modules \
  BIKECRAFT_PYTHON=/Volumes/Workspace/Repos/BikeCraft/.venv/bin/python PYTHONPATH=src \
  node scripts/online_host_parity.cjs --bundle build/minivelo-defaults/online
```

## Limits and handover

This is upright, level-ground clearance of declared rigid boxes and wheel
profiles. Lean, shoe/rider geometry, loaded tyre deformation, suspension motion,
obstacles and real component measurements were not verified. This change does
not certify frame construction, rider fit or handling. Minivelo CAD/STEP round
trips and screen-reader operation were not run. Optional CAD integrations left
skipped in the broad regression suite were not required for this task.

Ready for coordinator review/commit. No next task or shared Topology unification
work has started, and no issue was commented on or closed.
