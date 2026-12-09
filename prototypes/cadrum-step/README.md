# cadrum STEP prototype (Phase 0 (c))

Question: can the Rust crate **cadrum** 0.9.3 (Rust API over a statically linked,
prebuilt Open CASCADE 8.0.2) replace the Python OCP STEP exporter
(`src/bikecraft/step_ocp.py`) that BikeCraft ships today?

Plan context: `docs/planning/full-rust-native.md`, section 2.4 and Phase 0 (c).
Nothing outside this folder was touched. Bulky outputs (STEP files, logs, venv, build
target) live in `/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes/` (the
"archive"), not in the repository.

## Recommendation: GO, with five conditions

Geometry parity is proven on every body kind that BikeCraft can produce today except
one (`fitted_tube`, implemented but never exercised, see Coverage). 11 plans, 107 solids,
all within 0.1 % per solid and in total, same solid count, all solids valid. Build and
runtime numbers are fine. The licence does not block the plan, but it adds real release
obligations. Conditions:

1. **Build OCCT ourselves for signed releases** (cadrum `source` feature, or `OCCT_ROOT`
   plus a pinned archive) instead of trusting the prebuilt tarball from a single
   maintainer's GitHub release: `build.rs` downloads it over HTTPS with no checksum, and
   the "source" inside it is incomplete (see Licence). Pin `cadrum = "=0.9.3"` (done) and
   keep the patched OCCT sources in our own release assets.
2. **Do not use `Solid::volume()` as an acceptance check on lofted B-spline bodies**:
   it was off by +0.36 % on a lofted oval tube, and OCCT's adaptive integrator was off
   by +0.12 % on a revolved oval bend. step_ocp's analytic checks must be ported
   (analytic expectation per body), or a mesh-based arbiter used as here.
3. **Ellipses are approximations**: cadrum has no ellipse edge, so oval sections become
   periodic cubic B-splines through 96 exact points (volume error below 0.01 %; the
   STEP file has 0 `ELLIPSE` entities against 10 in the OCP reference). Fine for
   volume and fit, a regression for CAD users who select analytic edges. Fix upstream
   (or ask for `Edge::ellipse`) before 1.0 of the native app if it matters.
4. **Solid names need a workaround**: cadrum 0.9.3 cannot name solids. The prototype
   patches `MANIFOLD_SOLID_BREP('',` in the written text. step_ocp itself writes no names,
   so this is an improvement over today, but it is a hack to replace (upstream request, or
   our own tiny STEP post-writer).
5. **Complete the LGPL obligations before the first signed binary** (list below).

## How to run

Prerequisites: repo checkout, Rust stable (1.93 used), a C++ toolchain
(Xcode CLT), `/opt/homebrew/opt/python@3.12/bin/python3.12`.

```sh
ARCHIVE=/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes
export CARGO_TARGET_DIR=$ARCHIVE/target-cadrum CARGO_BUILD_JOBS=4

# 1. Python side (never `pip install -e` the repo): fresh venv with OCP + runtime deps
/opt/homebrew/opt/python@3.12/bin/python3.12 -m venv $ARCHIVE/cadrum/venv
$ARCHIVE/cadrum/venv/bin/pip install cadquery-ocp-novtk==8.0.1.1.0 mcp==1.30.0 \
    'pydantic>=2.12,<3' 'cryptography>=45' pytest     # pytest only for extra_documents.py

# 2. The repo's native core (the Python plan resolver calls it); own target dir
CARGO_TARGET_DIR=$ARCHIVE/target-core cargo build --release --locked -p bikecraft-core-cli
export BIKECRAFT_CORE_BINARY=$ARCHIVE/target-core/release/bikecraft-core-cli

# 3. The Rust prototype (downloads the prebuilt OCCT on first build)
cd prototypes/cadrum-step && cargo build --release --locked

# 4a. Re-run from the committed plans (no Python needed for the Rust side)
$CARGO_TARGET_DIR/release/cadrum-step fixtures/advanced-tubing.plan.json out.step --report out.json

# 4b. Full pipeline for every case: document -> plan -> step_ocp STEP -> cadrum STEP -> OCP comparison
$ARCHIVE/cadrum/venv/bin/python -I extra_documents.py $ARCHIVE/cadrum/docs   # writes the 5 non-example documents
./run_all.sh            # logs: $ARCHIVE/cadrum/run_all.log, outputs in $ARCHIVE/cadrum/plans/
python3 bench.py -n 5 advanced-tubing albarda-custom-m pressed-stay-dimple
```

Files:

| File | Role |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Own `[workspace]`; `cadrum = "=0.9.3"` with `default-features = false` (drops the PNG preview) |
| `src/main.rs` | Plan JSON to cadrum solids to one STEP, per-body volume and timing, cadrum re-import check, `--report` JSON |
| `dump_plan.py` | Imports `bikecraft`, resolves a document with `step_ocp.plan_from_document` (the adapter step_ocp uses), writes the plan JSON, optionally the reference STEP |
| `extra_documents.py` | Builds documents with the repo's own test helpers to reach body kinds that `examples/` never produces (pressed stay, constant bends) |
| `compare_step.py` | Re-reads both STEP files with OCP: solid count, BRepCheck validity, per-solid and total volume (three measures), bounding box |
| `run_case.sh`, `run_all.sh`, `bench.py` | Drivers |
| `fixtures/*.plan.json` | The 11 resolved body plans (564 KB) needed to rerun the Rust side |

## What the prototype builds (same construction as step_ocp)

| Body kind | cadrum construction |
| --- | --- |
| `revolution`, `bb_shell` | `Edge::polygon` profile, `Solid::revolve` 2 pi about the body axis |
| `bent_tube`, `custom_fillet` | per segment: annulus loops (circle, or B-spline ellipse) with `Solid::extrude` (line) or `Solid::revolve` (arc), segments fused, `clean()` |
| `oval_loft` | `Solid::loft(..., ruled = true)` of the outer and the inner ellipses, boolean cut |
| `section_loft` | per piece: `ruled`/`smooth` = outer loft minus inner loft; `revolve` = `Solid::revolve` of outer + inner outline loops; pieces fused. Outline edges: line, `arc_3pts`, ellipse and closed spline as B-splines |
| `dropout_plate`, `mounting_plate` | polygon `extrude`, holes by boolean cut with cylinders (as step_ocp) |
| `open_bucket` | cube minus cube |
| `fitted_tube` | revolution minus cylinder/cone cutters (implemented, **not exercised**) |

Differences from step_ocp, all deliberate: `section_loft` uses solid lofts and booleans
for every mode (step_ocp sews faces to avoid slow booleans on B-splines; here the same
pressed stay cost 7.4 s in both); step_ocp validates every body against an independent
analytic expectation before writing and again after reopening, the prototype does not
(that comparison is done afterwards by `compare_step.py`).

## Results

Machine: M1 Pro 8 cores, 16 GB, **under heavy parallel load during all timings**
(load average 40 to 94 on 8 cores), so wall times are noisy; CPU time is the more
reliable column.

### Volume parity (OCP re-read of both files, pass = at most 0.1 %)

Volume is measured three ways because no single OCCT measure is reliable on every
B-spline body: `gauss` (default `BRepGProp`), `adapt` (eps 1e-7) and `mesh` (signed
tetrahedra over a 0.01 mm / 0.1 rad tessellation). A solid passes if the mesh agrees
and at least one integrator agrees.

| Body kind | Solids | Max abs dV gauss | Max abs dV adapt | Max abs dV mesh | Verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| revolution | 59 | 1e-12 % | 1e-12 % | 3e-11 % | pass |
| bb_shell | 10 | 0 | 0 | 0 | pass |
| bent_tube (line/arc/line) | 16 | 1e-10 % | 1e-10 % | 0.0006 % | pass |
| custom_fillet (round and oval, bends) | 6 | 0.0086 % | **0.123 %** | 0.035 % | pass (adapt integrator unreliable, mesh and gauss agree) |
| oval_loft | 4 | **0.364 %** | 0.0087 % | 0.027 % | pass (gauss integrator unreliable, mesh and adapt agree) |
| section_loft: ruled | 4 | 2e-5 % | 4e-6 % | 4e-4 % | pass |
| section_loft: smooth (pressed stay, tapered bend) | included above | | | | pass |
| section_loft: revolve (constant rectangle on a bend) | included above | | | | pass |
| dropout_plate | 6 | 0 | 0 | 0 | pass |
| mounting_plate | 1 | 0 | 0 | 0 | pass |
| open_bucket | 1 | 0 | 0 | 0 | pass |
| fitted_tube | 0 | n/a | n/a | n/a | **not tested** (no example or test document produces it) |

Per plan (solids, total dV by gauss / adapt / mesh; all pass, validity true for all
solids of both files, bounding boxes identical to under 1e-5 mm):

| Plan | Solids | Total dV gauss | adapt | mesh |
| --- | ---: | ---: | ---: | ---: |
| advanced-tubing (example; top tube oval, down tube rectangular loft, seat tube bends) | 9 | +0.0569 % | +0.0014 % | -0.0021 % |
| albarda-custom-m (example) | 9 | 0 | 0 | +0.0001 % |
| rear-chain-braced-study (example, dropouts) | 11 | 0 | 0 | 0 |
| mixte-curved-host-study (example, custom_fillet + dropouts) | 13 | 0 | 0 | +0.0001 % |
| bakfiets-bucket-study-document (example, open bucket) | 17 | 0 | 0 | 0 |
| power-unit-mount-interface-study (example, plate with holes) | 1 | 0 | 0 | 0 |
| pressed-stay-dimple (test helper, smooth section_loft) | 11 | -1e-6 % | -3e-7 % | +1e-5 % |
| constant-fillet-frame (test helper, round and oval bends) | 9 | +0.0011 % | +0.0163 % | -0.0096 % |
| custom-profile-frame (test helper, oval loft) | 9 | +0.0529 % | +0.0005 % | +0.0046 % |
| rect-bend (modified advanced-tubing, revolve pieces) | 9 | +0.0592 % | +0.0014 % | -0.0022 % |
| rect-taper-bend (modified advanced-tubing, smooth bend) | 9 | +0.0568 % | +0.0014 % | -0.0020 % |

Primary frame, advanced-tubing, per solid (gauss measure; step_ocp reference vs cadrum):

| Solid | Kind | step_ocp mm3 | cadrum mm3 | dV |
| --- | --- | ---: | ---: | ---: |
| seat_tube | custom_fillet | 63382.862 | 63382.862 | 0 |
| top_tube | oval_loft | 67755.034 | 68001.343 | +0.364 % (gauss artefact; adapt +0.009 %, mesh -0.013 %) |
| down_tube | section_loft | 124245.115 | 124245.115 | 0 |
| head_tube | revolution | 85471.426 | 85471.426 | 0 |
| bb_shell | bb_shell | 16235.751 | 16235.751 | 0 |
| chainstay_left | bent_tube | 20360.173 | 20360.173 | 0 |
| seatstay_left | revolution | 17630.334 | 17630.334 | 0 |
| chainstay_drive | bent_tube | 20360.173 | 20360.173 | 0 |
| seatstay_drive | revolution | 17630.334 | 17630.334 | 0 |
| **Total** | | 433071.203 | 433317.512 | +0.057 % gauss, +0.001 % adapt, -0.002 % mesh |

Other checks: the cadrum STEP re-imports in cadrum with identical solid count and
volume (all cases); solid order equals plan order in both files (bounding boxes match
pairwise); solid names written and read back (via the text patch). Output is
deterministic (cadrum writes a fixed 1979 timestamp, OCP writes the clock).
The cadrum file is 1.8 times larger (524 KB vs 286 KB for advanced-tubing) because the
B-spline ellipses carry more data.

### Coverage

Covered and passing: `revolution`, `bb_shell`, `bent_tube`, `custom_fillet`,
`oval_loft`, `section_loft` (ruled, smooth, revolve pieces), `dropout_plate`,
`mounting_plate`, `open_bucket`.
Not covered: `fitted_tube` (code path written, needs the `frame.miter` extras that no
example produces). Plans that step_ocp itself refuses (e.g. `albarda-m.json`, legacy
yoke) are out of scope by construction.

### Build and runtime measurements (aarch64-apple-darwin, 4 jobs)

| Measure | Value |
| --- | --- |
| Cold build (empty target dir, includes OCCT download and the C++ bridge) | 50 s, 55 s, 72 s in three runs (load varies) |
| Incremental build, touch `src/main.rs` | 2.6 s (occasionally cadrum's C++ bridge rebuilds: 16 s) |
| Prebuilt OCCT download | 17.75 MB (`occt-8_0_2_rev0-aarch64_apple_darwin.tar.xz`), 146 MB unpacked (41 MB headers, 105 MB static libs) |
| Release binary | 20.58 MB (18.6 MB after `strip -x`); links only libc++ and libSystem |
| Whole target dir after a build | 538 MB |
| Dependency crates | 107 packages in Cargo.lock; 1 build-time-only HTTP/TLS stack (minreq, rustls) to fetch OCCT |
| Export, advanced-tubing (CPU median of 5, loaded machine) | cadrum 1.36 s vs `python -m bikecraft.step_ocp` 2.53 s (wall min 3.0 s vs 6.5 s) |
| Export, albarda-custom-m | cadrum 0.39 s vs step_ocp 1.71 s (wall min 0.43 s vs 2.4 s) |
| Export, pressed-stay-dimple (smooth loft) | cadrum 8.2 s vs step_ocp 9.1 s CPU |
| Export, constant-fillet-frame | cadrum 0.61 s vs step_ocp 1.94 s |
| Unloaded in-process builds (earlier runs) | cadrum 1.1 s vs step_ocp 1.9 s on advanced-tubing; 0.30 s vs 1.4 s on albarda-custom-m |

Caveat: step_ocp's time includes Python start, importing OCP, its analytic validation
and a reopen-and-match verification of the file; cadrum's does not (it writes, then
re-imports once). The comparison favours cadrum by roughly the cost of that
verification, and the smooth-loft case shows both are boolean-bound at about 7 s.

## Licence findings

Sources read (copies in the archive under `cadrum/licence-fetch/`):

- OCCT licence texts at tag `V8_0_2`:
  [LICENSE_LGPL_21.txt](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V8_0_2/LICENSE_LGPL_21.txt),
  [OCCT_LGPL_EXCEPTION.txt](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V8_0_2/OCCT_LGPL_EXCEPTION.txt),
  [README.md](https://raw.githubusercontent.com/Open-Cascade-SAS/OCCT/V8_0_2/README.md).
  The copies inside cadrum's prebuilt tarball (`share/doc/opencascade/`) are byte
  identical (same SHA-256: `e237fa56...` and `04580a88...`).
- cadrum `LICENSE`: MIT, "Copyright (c) 2026 cadrum Contributors". Its README: "Compiled
  binaries include OpenCASCADE Technology (OCCT), which is licensed under the LGPL 2.1.
  Users who distribute applications built with cadrum must comply with the LGPL 2.1
  terms."
- OCCT README: "free software; you can redistribute it and/or modify it under the terms
  of the GNU Lesser General Public License version 2.1 ..., with a special exception
  defined in the file `OCCT_LGPL_EXCEPTION.txt`." It can alternatively be used under the
  Open CASCADE commercial licence.

The exception, quoted in full (Open CASCADE exception 1.0 to LGPL 2.1):

> The object code (i.e. not a source) form of a "work that uses the Library" can
> incorporate material from a header file that is part of the Library. As a special
> exception to the GNU Lesser General Public License version 2.1, you may distribute such
> object code incorporating material from header files provided with the Open CASCADE
> Technology libraries (including code of CDL generic classes) under terms of your
> choice, provided that you give prominent notice in supporting documentation to this
> code that it makes use of or is based on facilities provided by the Open CASCADE
> Technology software.

What it does and does not do: it only lets object code that merely incorporates
**header material** (templates, inline code, macros) be distributed under our own terms,
if we credit OCCT prominently. It does **not** cover the compiled OCCT library code that
a static link copies into our executable. That part is governed by LGPL 2.1 section 5
("linking a 'work that uses the Library' with the Library creates an executable that is
a derivative of the Library ... The executable is therefore covered by this License.
Section 6 states terms for distribution of such executables.") and section 6.

Where the prebuilt binaries come from: `build.rs` downloads
`https://github.com/lzpel/cadrum/releases/download/occt-8_0_2_rev0/<target>.tar.xz`
(third-party, one maintainer, GitHub Releases) over HTTPS with **no checksum or signature
check**. The tarball holds headers, static libs, the two licence files and an
`OCCT-8_0_2/` tree with only 26 patched source files. Those files are
**not** the full corresponding source and 21 of them are body-stubbed (`// Stubbed by cadrum
build.rs ... method bodies stubbed`: OSD POSIX, XCAF material, StackTrace, STEP AP203
context), i.e. the OCCT inside the binary is a modified OCCT. The reproducible recipe is
public: upstream tag `V8_0_2` + `patches/pr1..3.patch` + the programmatic stubs in
cadrum's `build.rs` (`--features source` rebuilds everything with CMake), plus
`docker/Dockerfile_*` for the cross builds. Everything needed is in the MIT crate and
upstream, but nothing in the tarball alone satisfies "complete corresponding source".

Planned use: BikeCraft (MIT OR Apache-2.0, public source) ships signed macOS, Windows and
Linux binaries and possibly a WASM build that statically link OCCT.

Verdict: **permitted, does not block the plan**, because section 6 lets us distribute the
combined work "under terms of your choice, provided that the terms permit modification of
the work for the customer's own use and reverse engineering for debugging such
modifications". MIT and Apache-2.0 do. LGPL 2.1 has no anti-tivoization clause (that is
GPLv3), so code signing is not a violation; a user relinking will simply produce an
unsigned binary. Concrete obligations for every distributed binary or WASM bundle:

1. **Prominent notice** with each copy that OCCT is used and that it and its use are
   covered by LGPL 2.1 (section 6), and the exception's own condition: prominent notice
   in the supporting documentation that the code "makes use of or is based on facilities
   provided by the Open CASCADE Technology software". Put it in the app's About screen,
   the README, the installer text and the WASM page.
2. **Supply a copy of the licence**: `LICENSE_LGPL_21.txt` plus `OCCT_LGPL_EXCEPTION.txt`
   in the bundle (and in third-party notices of every installer or archive).
3. **Copyright notice at run time**: "If the work during execution displays copyright
   notices, you must include the copyright notice for the Library among them, as well as
   a reference directing the user to the copy of this License." (About dialog.)
4. **One of 6a-6e for the source and relinkability**. Cleanest: 6a plus 6d. Accompany or
   host next to the download (same place, 6d) the complete corresponding machine-readable
   source of the Library **including the changes used**: i.e. upstream `V8_0_2` plus the
   cadrum patch set and stubs (publish our own source tarball or a tagged fork, not just
   a link to a third party), and "the complete machine-readable work that uses the
   Library, as object code and/or source code, so that the user can modify the Library
   and then relink". Our public BikeCraft source repository at the release tag, with
   build instructions that use `OCCT_ROOT`, meets "source code" for the app part. The
   alternative 6c (written offer valid at least three years) is the fallback. 6b (shared
   library) is unavailable with cadrum's static build; a dynamic OCCT build would be a
   different integration.
5. **"Data and utility programs needed for reproducing the executable"**: document the
   exact build (toolchain versions, `CARGO_*`, the cadrum `source` feature command line).
6. **No terms that forbid modification or reverse engineering for debugging** in any
   BikeCraft EULA or store terms. Mac App Store, Microsoft Store and similar terms can
   conflict; outside the plan's signed direct downloads.
7. **WASM**: the `.wasm` is a distribution of the combined work, so the same notice,
   licence text and source offer must be reachable from the page that serves it. cadrum's
   WASM target is Docker-built; the source offer must cover that toolchain image recipe.
8. Keep the cadrum MIT notice (copyright "2026 cadrum Contributors") and the notices of
   its other dependencies (glam, cxx and so on, MIT/Apache) in third-party notices.

Not verified: I did not audit third-party snippets inside the OCCT source tree itself, nor
the licences of the 107 Cargo.lock crates beyond cadrum and its direct dependencies; I am
not a lawyer, a legal check of items 4 to 6 before the first signed release is prudent
(the plan already says so). Also unverified: the Windows MSVC and Linux prebuilts, the WASM
build (Docker, not run here), and cadrum's behaviour on x86_64.

## Findings and limits

- No pure kernel gap on volume: every body matches. The three real gaps are analytic
  ellipses, solid names and the integrator reliability described above.
- cadrum is pre-1.0 (0.9.3, published 2026-12-04, about 17 000 downloads, a release
  roughly every two weeks) with one main maintainer; pinning with `=` is required, and an
  upstream fork plan is prudent.
- Booleans on B-spline lofts are slow in OCCT regardless of binding (pressed stay 7 s);
  step_ocp avoids them by sewing, which cadrum exposes (`Solid::sew`) but this prototype
  did not use.
- `section_loft` pieces are fused by boolean here; a plan with many pieces on pressed
  outlines may need the sew route.
- Only macOS arm64 was built and run. Linux, Windows and WASM are documented by the
  cadrum README as supported but were not tried.
