# K1 split plan: full-suspension kinematics

K1 follows Q104–Q109 and the [research proposal](full-suspension-kinematics.md).
It adds a geometry-only study to Project → Studies → Kinematics in egui.
The core ships first. The view and its registration follow the U4 work on
the shared app files. Anti-squat and anti-rise are optional follow-ups.
Loads, dynamics, pedal kickback, chassis pitch, CAD and six-bar closure are
outside K1.

## Scope

| Layout | K1 model |
| --- | --- |
| Direct single pivot | Axle and moving shock eye on the swingarm. |
| Rocker-driven single pivot | Four-bar actuation loop with the axle on the driven swingarm. Shock eyes may be on the frame or any moving body. |
| Horst-type four-bar | Axle on the coupler, behind the lower rear pivot. |
| Twin short-link virtual pivot | Same closure with short driver and rocker and the axle on the coupler. Pivot placement and the chosen assembly branch determine the link rotations. |
| High pivot | High physical or virtual pivot. The optional direct drive and idler routes use the same axle and shock solution. |

### View

Open a dedicated study window through the shared Studies panel and command
registry. Place the XZ linkage drawing beside the dimensions and below the
travel control on compact screens. Draw the main frame pivots, moving links,
axle, wheel outline when a project tyre radius is available, shock eyes and
optional drive tangents. Use an equal scale for X and Z. Mark top-out and the
end of the configured sweep. Draw the finite axle-carrier instant-centre
locus and the current centre, clipping centres far outside the drawing.
Break the trace at infinity and indicate the instant-centre direction there.

Use a keyboard-operable travel slider. Index it by wheel travel on an
increasing sampled sweep and by sweep position when the samples show
stationary or reversing wheel travel. Keep its cursor, the drawing and both plots on the same solved
pose. The axle path plots horizontal shift against vertical travel. The
leverage curve plots signed wheel mm per shock mm against wheel travel, with
gaps at unavailable samples. Include current travel, fore/aft shift,
compression, leverage and diagnostics. Show route length and change from
top-out when a drive is configured. A standalone preset can be edited before
attaching it to a project. Apply validates and creates one undo step.
Scrubbing makes no document edit.

### Saved format

Assembly version 1 gains an optional `suspension_kinematics` section. Its
self-contained `version: 1` object also serves as a portable study. A project
without the field retains its existing schema and serialized shape. Adding
a study to a frame-only project promotes it through the ordinary assembly
path. Older strict readers require a study-free copy. The apply operation
accepts explicit `null` to remove the field. An unsupported study version
fails validation so the caller can keep the source bytes. Undo/redo, save
and archive use the existing document transaction.

Coordinates are millimetres in the frame XZ plane, with the bottom bracket
at zero, X forward and Z up. Attachments store a body ID and a point in the
shared top-out coordinate system. The solver obtains body-local offsets by
subtracting that body's top-out origin. A single pivot specifies A, the fixed
driver pivot. A four-bar adds B (driver–coupler), C (coupler–rocker) and D
(rocker–frame). The signs encoded by those four positions select a closure
branch. Store the signed sweep angle in degrees relative to top-out, axle
and shock eyes, optional shock stroke limit, optional drive and optional
provenance text. The top-out eye-to-eye is derived from the two eyes.
Coordinates and pitch radii are explicit study inputs. A frame or gearing
edit leaves the study dimensions as authored. Reconcile datums explicitly
before using a changed project as a dimensional reference. See the portable
[Horst-type](../../crates/bikecraft-core/src/kinematics/fixtures/horst_four_bar.json)
and [twin short-link](../../crates/bikecraft-core/src/kinematics/fixtures/twin_short_link.json) fixtures.

The tensioned drive run goes from the BB ring pitch circle to the axle cog
pitch circle, optionally via one idler attached to any available body.
Each circle declares the side of the directed chain tangent on which its
contact radius lies. Use those sides to select continuous common tangents,
and include the idler's directed wrap (up to 180° in K1). Exclude terminal
wrap and the return run. Report a route diagnostic for overlap, obstruction,
unsupported wrap or missing top-out reference. This measures a side-plane
route in mm. It also reports BB-to-axle distance as a separate reading.

### Core contract

- `bikecraft_core::kinematics::Study` holds the v1 inputs.
  `Study::solve(sample_count)` returns a sweep with both endpoints.
  `Study::pose(fraction)` resolves one pose at a fraction in [0, 1].
- `kinematics.solve` takes `{study, sample_count?}` (default 101, range
  2–1001). `kinematics.pose` takes `{study, fraction}`.
  `project.kinematics.apply` takes `{document, study}` and returns
  `{document}`. Use `Engine::execute`, `Engine::operation` in egui,
  or `bikecraft_host::kinematics` on native. The sweep returns
  `poses`, `sampled_wheel_travel_increasing` and `progression_percent`.
  Each pose includes A or A–D in `pivots`, `axle`, `axle_shift_mm`,
  `shock_eyes`, `shock_length_mm`, `compression_mm`, `leverage_ratio`,
  `instant_centre`, `bb_to_axle_mm`, optional `drive` and `diagnostics`.
- The driver rotates analytically. The four-bar closes by intersecting the
  B-centred coupler circle with the D-centred rocker circle on the top-out
  side. Test endpoint and interior extrema of the B–D distance to reject
  unreachable intervals and toggles even between samples.
- For the coupler, intersect lines AB and DC by the Aronhold–Kennedy theorem.
  Frame-pinned bodies have fixed centres, except at a stationary rocker
  pose. Represent pure translation with a direction at infinity. Differentiate
  the closure to compute instantaneous axle and shock motion. Wheel travel is
  `Z_axle - Z_topout`; shock compression is
  `eye_to_eye_topout - eye_to_eye`. Leverage is `d(wheel travel)/d(compression)`.
  Report sample diagnostics for wheel/shock reversal, stationary shock, and
  overstroke. Calculate endpoint progression when both ratios are positive.

### References and verification

- Ingenlath, *Multibody Simulation Based Bicycle Design*, RWTH Aachen (2019),
  §4.1, classifies the single-pivot, rocker-driven, Horst-type and twin-link
  layouts. [Figure 4.2](https://publications.rwth-aachen.de/record/780159/files/780159.pdf#page=92).
- Damgaard et al., *Modelling and Dimensioning the Rear Suspension of a
  Mountain Bike*, Aalborg University (2009), §6.1, gives the four-bar
  position and velocity constraints used in the independent check. Fig. 7.1
  provides the Horst-type fixture. Its joint centres and shock eye are traced
  from the vector chart grid at millimetre resolution. The lower frame joint
  serves as a translated test origin. The test prescribes its own interval. [Kinematic model](https://kann.dk/files/53b_I6.pdf#page=26) · [Configuration A](https://kann.dk/files/53b_I6.pdf#page=76).
- CA3127688C claim 5 provides the second fixture, with dimensioned top-out
  pivots and axle for a twin short-link layout. The test prescribes its own
  shock mounts and sweep. Compare the two fixtures with independently solved
  closure and finite-difference leverage. [Claim 5](https://patents.google.com/patent/CA3127688C/en#claims).
- Sasaki and Ejvinsson, *Path Analysis*, §2.3 and Chapter 4 (2001), gives the Kennedy construction
  and compares the resulting paths for published layouts. [Instant centres](https://www.cykelkram.dk/wp-content/uploads/2023/09/Path-Analysis-A-Bicycle-Rear-Suspension-Analysis-Method.pdf#page=28) · [Layout studies](https://www.cykelkram.dk/wp-content/uploads/2023/09/Path-Analysis-A-Bicycle-Rear-Suspension-Analysis-Method.pdf#page=67).
- *Bicycle Idler Drivetrain Analysis*, BCIT, documents high-pivot routing.
  [Drivetrain study](https://repository.lib.bcit.ca/islandora/bicycle-idler-drivetrain-analysis-association-norco-bicycles).

## Rules for every package

Use a separate worktree and target directory. Run Cargo with the swarm build
lock and job cap. Keep U4's app files with U4 until its merge. UI text goes
through the six-language registry, with new labels in a study-specific file.
Reuse the U3 panel sizing, keyboard, light/dark and one-edit/one-undo checks.

## P0: Contract, solver and adapters

**Difficulty:** Hard (branch continuity and geometric derivatives).

**Goal.** Implement the study, assembly round trip and native/WASM operation.
Validate analytic cases, two literature fixtures, routing and malformed data.

**Owns:** `docs/planning/k1-plan.md`,
`crates/bikecraft-core/src/kinematics.rs` and `kinematics/`,
`crates/bikecraft-core/src/{assembly,lib}.rs`,
`crates/bikecraft-host/src/{kinematics,lib}.rs` and
`crates/bikecraft-wasm/src/lib.rs`.

**Must not touch:** `apps/bikecraft-egui/`, Studio or release packaging.

**Depends on:** U2 project contract and the merged research.

**Acceptance tests:** Hand-checked axle/IC/leverage/route geometry, literature
fixtures with provenance, both closure branches, invalid intervals, assembly
preservation through edits and save/reopen, operation parity and a WASM build.

## P1: Study view and editor

**Difficulty:** Hard (synchronized drawing, curves and controls).

**Goal.** Build the schematic, plotting, editor, preset data and slider.
Expose a study-window controller to P2.

**Owns** (under `apps/bikecraft-egui/`) `app/src/kinematics/`,
`app/assets/i18n/shell-kinematics.json` and `app/tests/kinematics.rs`.

**Must not touch:** The shared app registry/host files and core files.

**Depends on:** P0's contract. Can develop against its fixture payloads.

**Acceptance tests:** One index drives both plots and the drawing, including
an infinite centre, null leverage and ambiguous wheel travel. Idle edits and
scrubbing create no revisions. Validate compact and wide layouts in both themes.

## P2: Shared registry, project lifecycle and app gate

**Difficulty:** Medium.

**Goal.** Register the command and route activation/focus/save through the
shared U3 shell. Attach only validated inputs through the core transaction.

**Owns** (under `apps/bikecraft-egui/`) `app/src/{app,commands,form_ui,i18n}.rs`,
`app/src/forms/{mod,studi}.rs`, `app/tests/kinematics_shell.rs` and `README.md`.

**Must not touch:** P1 and P0 files.

**Depends on:** U4's shared-file merge, P0 and P1.

**Acceptance tests:** Command discoverable by keyboard, project save/reopen,
one Apply/undo/redo, failed Apply preserves bytes, native/WASM app checks and
headless web smoke.

## Order and merging

| Package | Deliverable | Landing order |
| --- | --- | --- |
| P0 | Plan, core, assembly, adapters and reference tests | First |
| P1 | Study drawing, editor and plots | After P0 |
| P2 | Shell registration, project lifecycle and app gate | After P1 and the U4 shared-file merge |
