# Native STEP and OCCT

BikeCraft's native STEP exporter uses `cadrum = "=0.9.3"` and Open CASCADE
Technology (OCCT) 8.0.2. Enable `bikecraft-host/step` for the native application
and use `bikecraft_host::export_step(document, space, body_name, resources)`.
The call returns STEP text and a validation report. `body_name: None` exports the
whole plan. Pass the exact CAD plan body name to export one solid. The
`project.cad_step` core operation takes `{document, space?, body_name?}` and
returns `{step, report}`. Space defaults to ground, as for `project.cad_plan`.
Save the returned `step` text as the `.step` download and serialise `report`
as JSON for the validation-report download.
The native feature and its source variant are target-gated at the CAD crate.
The web application can use the pure-Rust CAD plan and preview mesh.

## Geometry and validation

The exporter builds the nominal body plan in millimetres. It checks for one
B-rep per selected body, measures volumes before writing, and reopens the
named STEP to check volume, bounds, and solid count. Reference volumes come
from the meridian's radial moment, section areas integrated along swept or
lofted spans, plate area minus bores, or the hollow box dimensions. The fitted
tube uses the volume and bounds supplied by the fitted-tube calculation.
Section lofts cross-check their supplied volume against independent outline
area and centroid integration. Spline sweeps and lofts measure signed volume
from a fine OCCT tessellation, using the plan-derived volume as reference.
The runtime report records the measurement method and tolerances for each body.
The independent OCP acceptance suite checks B-rep validity and bounding boxes.
Each solid and assembly total must match `step_ocp` within 0.1% by both
tessellated volume and at least one of the Gaussian and adaptive integrators.
The two integrators can disagree on lofted and revolved splines.

cadrum 0.9.3 has no analytic ellipse edge. The exporter interpolates 96
uniformly spaced points on each ellipse with a periodic cubic B-spline, using
the same seam at +u on every loft plane. The material volume and fit are checked
against the analytic geometry. A CAD consumer sees spline edges on these
ovals, which affects workflows that select analytic ellipse entities.

Each body name is stored in its `MANIFOLD_SOLID_BREP` entity in plan order.
The post-writer checks the number of entities it names and escapes Part 21
strings. CAD readers choose how to present representation item names. The
export preserves separately shaped nominal bodies, so overlapping parts still
overlap. The validation report covers the solids and their STEP round-trip.

Run the parity gate from the repository root with the project's Python
environment and its OCP extra installed. The output directory must be new.

```sh
cargo build --locked --release -p bikecraft-cad --features step --example step_export
.venv/bin/python crates/bikecraft-cad/tests/step_parity.py \
  "${CARGO_TARGET_DIR:-target}/release/examples/step_export" target/step-parity-results
```

## Development and release build routes

Plain native `cargo build` and `cargo test` in the egui workspace use cadrum's
prebuilt OCCT 8.0.2. The first build for a target checks the compressed archive
against the pinned SHA-256 before extraction and fails with the expected and
actual digests if they differ. Subsequent builds reuse the verified install in
the Cargo target directory. The [digest list](../../vendor/cadrum/occt-prebuilt.sha256)
records the [cadrum rev0 release assets](https://github.com/lzpel/cadrum/releases/tag/occt-8_0_2_rev0).
An explicit `OCCT_ROOT` selects a caller-supplied install. A
`CADRUM_PREBUILT_URL` mirror used on a cache miss must serve the pinned bytes.

```sh
cd apps/bikecraft-egui
cargo build --locked
cargo test --locked
```

The macOS native artifact recipe, `packaging/macos/build-app.sh`, builds OCCT
from source for each architecture, including both slices of `--universal`.
It verifies the [OCCT V8_0_2 source archive](../../apps/bikecraft-egui/packaging/macos/occt-source.sha256)
on download and on cache reuse. It sets `OCCT_ROOT` to a source-only install
and builds BikeCraft with `step-source`. The cache lives in
`${CARGO_TARGET_DIR}/occt-source` and keys OCCT installs by target, source
digest, cadrum recipe and patches, Cargo lockfile, compiler, SDK and build
settings. Keep this directory between builds to reuse the compiled library.
The native release route requires a C++ toolchain and CMake in addition to
the app's macOS packaging tools. Online and the existing Self-hosted package
use their own build paths.

To exercise the release compile and the native app's STEP tests without
assembling the bundle, use the same recipe's verification mode.

```sh
cd apps/bikecraft-egui
CARGO_TARGET_DIR=/absolute/path/to/target CARGO_BUILD_JOBS=3 \
  packaging/macos/build-app.sh --verify-step
```

## Build measurements

Measured on Apple M1 Pro (arm64 macOS) with Rust 1.93.0, Apple Clang 21.0.0,
CMake 4.4.3, and three build jobs. Wall times include contention from other
work on the machine. The prebuilt build used a fresh Cargo target and built
the release core CLI, host library, and CAD verification example. The CLI
is the linked native host for this measurement.

| Measure | Prebuilt OCCT | OCCT built from source |
| --- | ---: | ---: |
| Cold build | 3m 41s for the native release host and example, including the OCCT download | 23m 49s for the OCCT source bootstrap and cadrum bridge |
| Installed OCCT cache | 146.6 MiB | 146.2 MiB |
| Linked release CAD example | 20.84 MiB | 20.90 MiB |

The source-cache measurement covers cadrum's original pruned install. The
release recipe now also retains the complete patched OCCT source tree.

The source build used about 1.6 GiB across its temporary target and install
directories. The CMake phase accounted for about 22m 33s of the source
bootstrap. Building the CAD example against the installed source build took
21.09s. The prebuilt native release CLI is 35.4 MiB and links OCCT
statically. Its dynamic dependencies are the macOS system C++, system runtime,
and iconv libraries.

The release `wasm32-unknown-unknown` build of `bikecraft-wasm` completed
in 58.37s with the strongest STEP feature (`bikecraft-core/step-source`)
explicitly selected. That build pulled in neither cadrum nor OCCT.

## Verification

The prebuilt route passed all 11 prototype plans and all 107 solids against
fresh `step_ocp` output. Both exports had the same solid count and order,
and every B-rep was valid. The exported names matched the plans.
The maximum per-body mesh volume difference was 0.0347%, and the maximum
difference on the closer of the two analytic integrators was 0.00872%.
The maximum bounds difference was 0.00000760 mm. The fitted-frame supplement
(10 solids, including a fitted tube) and single oval-body export also passed.
With OCCT built from source, all 11 prototype exports and the single-body
export were byte-identical to the prebuilt route. The source-built fitted-frame
export also passed the same independent OCP checks.

The native Rust workspace passed 213 tests with STEP enabled. FreeCAD reopened
the new advanced-tubing STEP as nine valid solids, and SolidCraft reopened it
as nine named, closed bodies. The broader Python CAD suite ran all 184 tests,
with 183 passing. Its separate SolidCraft authoring pipeline failed
`test_custom_frame_three_sections_two_bends_and_native_revision` on its own
STEP reopen. A focused rerun reproduced it and reported the custom seat tube
and top tube as open.

## Release obligations

The macOS bundle places its OCCT credit in `Contents/Resources/NOTICE.txt`
and the LGPL 2.1 text, Open CASCADE exception and cadrum MIT licence in
`Contents/Resources/OCCT/`. That directory also contains the complete patched
OCCT source, per-target build inputs, the BikeCraft revision and sources with
locked Cargo dependencies, and [relink instructions](../../apps/bikecraft-egui/packaging/macos/RELINK.md).
The recipe takes BikeCraft's source archive from the same commit it builds.
The delivery and signing steps must preserve these resources. A distributor
must verify relinking and STEP export from the materials in the final artifact
and ensure recipients have equivalent access to the materials at the same
distribution location if they are offered separately.

Apply this checklist to every distributed native artifact that links OCCT,
including a self-hosted archive or image. Both measured routes link OCCT
statically. The current Python Self-hosted release links its own OCP/OCCT
libraries and is covered by [its corresponding-source recipe](licenses.md).

- Include a prominent notice that the product uses OCCT under LGPL 2.1.
  Include both the LGPL 2.1 text and the Open CASCADE exception with each
  copy. Where the product displays copyright notices, include OCCT's
  copyright notice and tell users where to find the licence.
- Keep the matching cadrum MIT copyright and licence and the required notices
  for other redistributed third-party code.
- For the LGPL 2.1 §6(a) route, provide complete corresponding OCCT source
  with the patches, generated stubs, build scripts, and other inputs used to
  build the distributed libraries. Supply the complete application-side
  source and build inputs or relinkable object code, with instructions for
  linking against a recipient's modified OCCT. Verify the relink from the
  actual release inputs. For downloads, provide equivalent access to the
  source and relink materials from the distribution location under §6(d).
- Distribution terms need to permit recipients to modify the work for their
  own use and reverse engineer it to debug those modifications under §6.
  The Open CASCADE exception concerns material from OCCT headers, with a
  prominent credit requirement. The statically linked OCCT library code is
  subject to the applicable LGPL distribution requirements.

Primary references are [OCCT's LGPL 2.1 text at V8_0_2](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V8_0_2/LICENSE_LGPL_21.txt),
[the exception at V8_0_2](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V8_0_2/OCCT_LGPL_EXCEPTION.txt),
and [cadrum 0.9.3](https://docs.rs/crate/cadrum/0.9.3).
