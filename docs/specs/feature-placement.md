# Feature placement

Every frame feature uses one placement model: accessory bosses, cable guides,
stops, ports, clips and the hole types that follow. The core resolves the
placement against the solved member. That member can be a standard tube, a
curved or tapered standard host, a stay, or a custom tube override with oval,
rectangular, aero or blended sections. Code:
[`placement.rs`](../../crates/bikecraft-core/src/placement.rs).

```json
"placement": {
  "reference": "miter_end",
  "offset_mm": 25,
  "around": "angle",
  "angle_deg": 0
}
```

## Axial position

| `reference` | Station | Positive `offset_mm` |
| --- | --- | --- |
| `start` | 0 at the member start | Toward the end |
| `end` | The member length | Toward the start |
| `percent` | `percent` (0–100) of the resolved length | Toward the end |
| `joint` | The point on the centreline closest to the frame point `joint` (`bb`, `down_head_joint`, `top_head_joint`, `top_seat_joint`, `seat_stay_joint`, `head_top`, `head_bottom`, `seat_top`, …) | Toward the end |
| `miter_start` / `miter_end` | The outer edge of the miter cut at that end, at the feature's own angular position | Into the tube |

All stations follow the developed centreline. The start and end of each member
are the ones reported in the solved geometry: down tube, seat tube and head tube
start at the bottom, the top tube starts at the seat cluster and the stays start
at the frame. A joint more than 100 mm from the centreline is rejected.

A miter reference reads the existing zero-gap outer cut from the miter study.
These joints are used: `top_seat`, `top_head`, `down_bb_seat` (falling back to
`down_bb`), `down_head`, `chain_*_bb`, `chain_*_dropout`, `seat_*_seat` and
`seat_*_dropout`. The seat tube, head tube and fork blades have no mitered end,
so a miter reference on them is rejected. The miter study develops round,
elliptical and single linear round taper sources; on another section (a
rectangular custom tube, for example) a miter reference is refused with the
study's own message instead of guessing an edge. The report gives the joint, the cut
depth, the edge station, the study status and the `cut_basis`. The edge is the
joint method's resolved outer cut (#233): `zero_gap_outer_cut` while the joint
has no method or a zero gap, `method_outer_cut` once a fit-up gap changes the
cut. In a lug socket or sleeve the edge is the lug mouth or sleeve end
(`socket_mouth`, the cut profile's `socket_mark_mm`), where the visible tube
starts, at every angle. A feature measured from the miter edge then moves with
the cut.

## Angular position

![Angle convention](feature-placement-convention.svg)

- **`around: angle`**: `angle_deg` from −180 to 180. 0° is world up (+Z)
  projected onto the section plane, the *top seam*. Positive angles follow the
  right-hand rule around the member's start-to-end tangent `t`, so +90° points
  along `t × top`. On the down tube and top tube, which run forward, +90° is
  the drive side (−Y). On the seat tube and head tube, which run up and back,
  +90° is the left side (+Y). Within 1° of vertical, world up has no stable
  projection, so 0° becomes the projected forward direction (+X). The angle
  sets a ray from the section centre. The feature sits where that ray crosses
  the outer outline.
- **`around: perimeter`**: `perimeter_mm` is the developed length along the
  outer outline from the top seam, in the same positive sense. Values wrap
  modulo the perimeter. This is the coordinate a wrap template measures around
  the tube. Templates whose quarter mark runs the other way read
  `perimeter − perimeter_mm`.
- **`around: face`** (rectangular sections only): `face` is `top`, `bottom`,
  `left` or `right`, and `face_offset_mm` is measured from the face centre in
  the positive angular sense. `top` is the face whose outward normal is closest
  to the top seam direction. Of the two remaining side faces, `left` is the one
  toward world +Y. The offset has to stay on the flat part of the face.

Round and oval sections are exact ellipses with the width along the section
axis `u` (lateral before roll) and the height along `v = t × u`. Rectangular
sections are exact rounded rectangles. Aero and blended sections use the
sampled outline polygon, which has an error up to the section's
`outer_outline_error_bound_mm`.

## Bottom bracket shell host (#228)

`bb_shell` is a host for mounts and cable fittings: a straight round member of
the shell's width and outside diameter, from the drive side (start, −Y) to the
left side (end, +Y) through the BB. Its tangent is +Y, so 0° is the top, +90°
points forward (+X), 180° is underneath and −90° faces the rear wheel. The
offset from the shell's centre plane is `reference: joint`, `joint: bb` with a
positive `offset_mm` toward the left side; `percent: 50` gives the same plane.
The shell has no mitered end, and the legacy clock bases have no meaning
around its axis, so a feature on the shell needs a `placement`.

A feature on the shell reports `shell_footprints`: each mating tube (down tube,
seat tube, chainstays) whose end covers the hole, with `clearance_mm` from the
hole edge to the footprint edge (negative inside) and `inside` when the whole
hole is covered. The footprint is the tube's own cylinder, with its stock or
custom section, on the side of the shell the tube leaves from. A hole under a
tube is allowed (internal routing passes through it) but is reported.

## Resolved report

Each resolved mount and guide, and each boss of a mount, reports `placement`:

| Field | Meaning |
| --- | --- |
| `feature_id`, `host` | Feature (boss IDs are `<mount>_boss_<n>`) and member |
| `station_mm` | Developed station from the member start |
| `surface_mm` | Point on the outer surface |
| `tangent` | Local centreline tangent, start to end |
| `radial` | Unit vector from the section centre to the point |
| `normal` | True outward surface normal; on tapered hosts it tilts along `t` |
| `axis` | The feature axis used for the solid (see below) |
| `angle_deg`, `perimeter_mm` | Angle and developed position in the new convention, for every feature |
| `perimeter_length_mm` | Full outer perimeter at that station |
| `section_kind`, `face` | Section shape and, on flats of rectangular sections, the face |
| `reference` | The resolved axial reference (kind, joint, cut depth, edge station) |

On non-round sections `radial` and `normal` differ. New placements use the
normal as the boss and fitting axis. Legacy features keep the radial axis they
were saved with.

## Legacy fields and migration

`reference` (`start`/`end`), `distance_mm` and `clock_deg` still load. Each
keeps its own angular basis, so saved points do not move:

- Accessory mounts: 0° is the frame's left side (+Y) and +90° is `t × left`.
  Resolved mounts report `legacy_basis: mount_left_clock`.
- Cable guides: 0° is the drive side (−Y projected) and +90° the upper side.
  Resolved guides report `legacy_basis: guide_drive_clock`.

Legacy features also report `migrated_placement`, the equivalent placement with
the same station and the angle in the new convention, measured at the saved
station. Saving that object as `placement` (and dropping the three legacy
fields) gives the same surface point. A feature carries either `placement` or
non-default legacy fields, not both. When `placement` is present, the core
drops the legacy fields on load.

## Handoff example

[`tests/fixtures/feature_placement/handoff.json`](../../tests/fixtures/feature_placement/handoff.json)
shows the resolved `placement` of a legacy bottle mount, its migrated
equivalent, a joint-referenced boss, a miter-edge port and perimeter- and
face-mode features on the oval and rectangular overrides of
[`examples/advanced-tubing.json`](../../examples/advanced-tubing.json).

## CLI and MCP

`bikecraft accessories project.json mounts.json` and `bikecraft cables` accept
`placement` on each mount or guide. The MCP tools `assembly_accessories` and
`assembly_cables` accept it too, and they return the resolved `placement`. The
Python reference engine resolves only legacy positions. A document that uses
`placement` needs the native core.

[Tests](../../crates/bikecraft-core/src/placement.rs) ·
[CLI and MCP tests](../../tests/test_feature_placement.py)
