# Joining methods

How each joint of the frame is made: one frame default and one optional override per joint (#232, part of #238). In the Studio, open **Tubes → Workshop → Joints**. The panel shows the frame default, one joint at a time and a table of every joint with its method, where the method comes from and its parameters. Changing a method applies at once; typed parameters apply with **Apply**. Each change is one undo step.

This record is fabrication guidance. It does not move any geometry. Gap and socket cuts (#233), fillet bodies and filler mass (#234), cut lengths (#235) and the joint sheet (#236) read the effective values described here.

## Document

The optional `joining` field of the frame geometry (`frame.geometry.joining` in an assembly) holds:

- `default`: the frame default, a *setting*;
- `joints`: overrides by stable joint id, each a *setting*.

A setting has an optional `method` and the parameters that apply to that method. Every field is optional. Without `joining`, a project opens as before, every joint reads **Method not set**, and its geometry, cuts and exports are unchanged.

```json
"joining": {
  "default": {"method": "tig", "gap_mm": 0.1},
  "joints": {
    "top_head": {"method": "fillet_brazed", "fillet_radius_mm": 8},
    "down_head": {"gap_mm": 0.2}
  }
}
```

### Joint ids

The ids are the ones the miter studies already use:

| Joint | Present when |
| --- | --- |
| `top_head`, `top_seat` | The frame has a top tube (`top_seat` also needs a seat tube) |
| `down_head`, `down_bb_seat` | The frame has a down tube. `down_bb_seat` is the down tube at the BB shell and seat tube; the miter variant `down_bb` uses the same method |
| `seat_left_seat`, `seat_drive_seat`, `chain_left_bb`, `chain_drive_bb` | The project declares a rear triangle |
| `seat_left_dropout`, `seat_drive_dropout`, `chain_left_dropout`, `chain_drive_dropout` | That stay has a dropout flange, or its side has a dropout hood |
| `chain_bridge_drive`, `chain_bridge_left`, `seat_bridge_drive`, `seat_bridge_left` | The bridge is declared |
| `extra:<tube>:start`, `extra:<tube>:end` | A fitted extra tube (one with a material) |

An override for a joint the frame does not have (for example after removing the rear triangle) stays in the document and is listed as inactive. It applies again when the joint returns. Joints without a stable id, such as the seat tube at the BB shell, follow the frame default when later issues model them.

### Inheritance

Inheritance is resolved in one place, the core module `joining.rs`:

1. Method: the joint's `method`, else the frame default's, else **not set**.
2. Each parameter of that method: the joint's value, else the frame default's value when the default has the same method, else the method default in the table below.
3. Filler alloy default: the method's alloy for the joint's tube material (TIG on titanium takes ERTi-2), see below.

Each effective value reports its source: `joint`, `frame` or `method`. A parameter-only override (no `method`) keeps the inherited method.

## Methods and parameters

All lengths are millimetres. Limits are inclusive. Values outside them, and parameters that do not apply to the method, are rejected.

| Method (`method`) | Parameter | Default | Limits | Basis |
| --- | --- | --- | --- | --- |
| TIG welding (`tig`) | `gap_mm` fit-up gap | 0 | 0–0.5 | Thin-wall TIG wants a tight, gap-free fit-up. The 0.5 mm maximum is a BikeCraft bound, not a standard |
| | `fillet_radius_mm` nominal bead radius | 2 | 0–6 | BikeCraft nominal for the bead body of #234. 0 omits the body |
| | `filler_alloy` | by tube material | see fillers | Filler classification must match the base metal |
| Fillet brazing (`fillet_brazed`) | `gap_mm` fit-up gap | 0 | 0–0.5 | Bronze fillets bridge small gaps. The bound is a BikeCraft limit |
| | `fillet_radius_mm` fillet radius | 6 | 0–15 | BikeCraft nominal for a shaped fillet. 0 omits the fillet body |
| | `filler_alloy` | `brass` | brass, nickel silver, silver | AWS A5.27 / A5.8 classifications below |
| Lugged brazing (`lugged_brazed`) | `gap_mm` radial clearance | 0.05 | 0.02–0.15 | Capillary brazing clearance. AWS Brazing Handbook tables give about 0.025–0.125 mm for silver (BAg) and 0.05–0.125 mm for copper–zinc (RBCuZn) fillers |
| | `socket_depth_mm` lug socket depth | 20 | 5–60 | Typical steel lug sockets. Use the lug maker's figure when known |
| | `filler_alloy` | `silver_56` | silver, brass | Silver or brass, as the issue specifies |
| | `socket_cut` | `square` | `square`, `partial` | How the tube end is cut in the lug (#233): square, or square with a partial miter against a tube inside the lug |
| Bonded lugs (`bonded`) | `adhesive_gap_mm` bondline | 0.15 | 0.05–0.5 | Structural epoxy data sheets usually ask for a bondline of about 0.1–0.2 mm. The outer bounds are BikeCraft limits |
| | `socket_depth_mm` lug socket depth | 30 | 10–80 | Bonded sockets are deeper than brazed ones. BikeCraft nominal |
| | `lug_material` | `aluminium` | `aluminium`, `carbon` | Carbon or aluminium lugs |
| | `socket_cut` | `square` | `square`, `partial` | As for lugged brazing |
| Sleeve or overlap (`sleeved`) | `gap_mm` radial gap | 0.1 | 0–1 | Same meaning as the seat sleeve's `radial_gap_mm` |
| | `overlap_mm` overlap length | 40 | 10–150 | BikeCraft bound. The seat sleeve's own length stays in `seat_sleeve` |

### Filler alloys

| `filler_alloy` | Classification | Methods | Base metal |
| --- | --- | --- | --- |
| `er70s_2` | AWS A5.18 ER70S-2 | TIG | Steel |
| `er4043` | AWS A5.10 ER4043 | TIG | Aluminium |
| `er5356` | AWS A5.10 ER5356 | TIG | Aluminium |
| `erti_2` | AWS A5.16 ERTi-2 | TIG | Titanium |
| `brass` | AWS A5.27 RBCuZn-C (low-fuming bronze) | Fillet and lugged brazing | Steel |
| `nickel_silver` | AWS A5.27 RBCuZn-D | Fillet brazing | Steel |
| `silver_56` | AWS A5.8 BAg-7 (56 % silver) | Fillet and lugged brazing | Steel |

### Fillet and filler (#234)

`bikecraft_core::fillet::beads(spec, resources, rows)` gives one nominal fillet per TIG or fillet-brazed joint whose `fillet_radius_mm` is above 0. A radius of 0 omits it. Lugged, bonded and sleeved joints have none: their filler stays inside the socket.

The fillet is the region a ball of the fillet radius `r` cannot reach while it rolls along both tubes, clear of them. The ball centre runs where the two tubes, each grown by `r`, meet: one point on each source generator, found from the tube side. The miter curve is the joint's outer cut (after the #233 gap).

The volume is integrated in the source tube's cylindrical coordinates: on each line along the tube at a radius up to `2r` beyond its surface, the fillet runs from the mating surface to the first point within `r` of a possible ball centre (the ball-centre curve, or a grown tube surface outside the other grown tube). 240 generators and 32 rings, closer together at the tube where the fillet height falls off as a square root.

Section sweeps (an area times the path of its centroid) overlap where the ball turns around an acute long point, and overestimated a 45° joint by 20 % or more, so the volume does not use them. Oval source tubes and incomplete miters are listed as `unsupported`.

Each fillet row gives `volume_mm3`, `curve_length_mm` (the miter curve), and every 8 samples the corner, ball centre and the two contact points with the opening angle between the surfaces (the body outline for the CAD step), and `filler` with `alloy`, `density_g_cm3`, `density_basis` and `mass_g` = volume × density.

| `filler_alloy` | Density g/cm³ | Basis |
| --- | --- | --- |
| `er70s_2` | 7.85 | Carbon steel wire, AWS A5.18 ER70S-2 |
| `er4043` | 2.68 | Aluminium–silicon wire AA 4043 |
| `er5356` | 2.64 | Aluminium–magnesium wire AA 5356 |
| `erti_2` | 4.51 | Commercially pure titanium, grade 2 |
| `brass` | 8.44 | Low-fuming bronze, UNS C68100 (RBCuZn-C) |
| `nickel_silver` | 8.69 | Nickel silver, UNS C77300 (RBCuZn-D) |
| `silver_56` | 9.40 | 56 % silver brazing alloy, BAg-7 |

The densities are typical values of each alloy class from supplier data sheets; a particular wire or rod may differ by about 1 %.

Volume tolerance: within 3 % of the rolling-ball fillet of the nominal radius on round tubes. The [tests](../../crates/bikecraft-core/src/fillet.rs) check a tube on a plane against the exact Pappus ring (within 0.2 %) and seven tube-on-tube joints from 45° to 120°, with radii of 2–8 mm, against an independent Monte Carlo of the rolling ball ([script](../../scripts/fillet_rolling_ball_reference.py)); all agree within 1.5 %. The fillet is a nominal body: a real bead or fillet differs from it more than this, so the volume and mass are estimates for planning, not a weighed value.

#### Where the fillet appears (native builds)

The web build leaves the fillet geometry out of its startup module (decision Q170): the web shows no fillets, filler or fillet bodies. Native builds (app, CLI, MCP) add:

- **CAD body.** `project.cad_plan`, `project.cad_mesh` and the native `project.cad_step` add a `joint_fillet` body `fillet_<joint>` per modelled fillet ([CAD body](step-ocp.md#joint-fillets-in-the-native-plan-234)). The plan's `study.joint_fillets` lists each fillet's joint, radius, `status` and `body`.
- **Drawing.** The side view outlines each brazed fillet in the drawing plane, above and below its joint, with its radius (part **Joint fillets**). TIG beads, a few tenths of a millimetre on a 1:10 sheet, are left out.
- **Filler mass.** `frame.workshop` with `"fillers": true` adds `fillers`: each fillet row (above, without its geometry) and the total `mass_g`. The CLI `workshop` command and the MCP `frame_workshop` tool ask for it; the app asks only for the tube purchase list, which ends with one line per filler alloy (its joints, the alloy and its mass). The volume integral takes about a second per frame, so the app's checks, joint sheet and 3D view, which rebuild on every edit, do not compute it, and the mass panel does not include the filler.

`fillet::outlines` gives the same rows and sections as `beads` without the volume and filler, in a few milliseconds: the drawing and the CAD plan use it. The sections (about every 3° round the joint) run from the corner along the source tube to the ball's contact, round the ball to its contact on the mating tube, and back to the corner on that tube's surface. A fillet whose ball does not reach round the whole joint has no closed ring and stays `unsupported` in the plan.

## Materials and incompatible pairs

The joint's materials are the known materials of its members:

- a custom top, down or seat tube with a declared `material`;
- a catalogue top or down tube, by its catalogue source: Dedacciai AEGIS and FIRE are aluminium, Dedacciai K-19 is titanium, the nominal round tubes have no material, and the Columbus, Reynolds and Dedacciai steel ranges are steel;
- a catalogue stay, by its source in the same way;
- a fitted extra tube's `material`.

Head tube, BB shell, dropouts, bridges and declared seat tubes without a material are not counted.

| Diagnostic | When |
| --- | --- |
| `incompatible_material` | The method cannot join one of the materials. TIG and sleeves join steel, aluminium and titanium. Fillet and lugged brazing join only steel: brass and silver brazing is not used on titanium or aluminium frames. Bonded lugs join all four, carbon included. Carbon accepts only bonding |
| `dissimilar_metals` | TIG between two different metals, which cannot be fusion-welded together |
| `filler_mismatch` | A TIG filler whose base metal differs from the tube material |

An edit that introduces one of these is rejected with the diagnostic's message. That covers a joining edit and any geometry edit, such as giving a brazed top tube a titanium catalogue tube. A project that already has the combination, for example an imported one, still opens. The joining report and the Joints panel then list each diagnostic. Heat-treatment, back-purge, torch-access and thin-wall guidance stays advisory: see [Joint sheet](#joint-sheet-236).

## Joint sheet (#236)

`frame.workshop` reports `joints`: the joint sheet the workshop window shows (**Tubes → Workshop → Cut list**, view **Joint sheet**) and exports as an A4 PDF through the export worker. It is fabrication guidance: the report's `basis` and the first line of the sheet say that no value is a structural assessment, and every note the app shows ends with "fabrication note".

`joints.joints` has one row per joint of `resolve`, in the same order: the joining report's row (`id`, `members`, `materials`, `source`, `method`, `parameters` and `diagnostics`, the hard material diagnostics above), then:

- `angle_deg`: the acute angle between the tube's axis and the axis it meets, from the miter study (the smallest when several cuts share the joint), and `wall_mm`, the tube wall at the joint (the first wall station from the joint centre);
- `notes`: advisory fabrication notes, each with `code` and `value`.

| Note | When | Basis |
| --- | --- | --- |
| `heat_treatment` | TIG on an aluminium tube | 6000- and 7000-series frame tubes lose their temper beside the weld; the tube maker specifies the post-weld solution treatment and ageing |
| `back_purge` | TIG on a titanium tube | Titanium welds need an argon purge inside the tube and a shield until they cool |
| `torch_access` | TIG or fillet brazing with less than 30° between the tube axes (`value` is the angle); dropout joints are skipped, as a stay enters its dropout along the dropout's axis | BikeCraft guidance bound, not a standard |
| `thin_wall` | TIG or fillet brazing with a wall at the joint under 0.6 mm (steel and unknown materials), 0.7 mm (titanium) or 1.0 mm (aluminium), the strictest material at the joint applying (`value` is the wall) | BikeCraft guidance bounds, not a standard |

Lugged, bonded and sleeved joints get neither the torch nor the wall note: the lug or sleeve spreads the joint and its heat. The sheet adds a jig note for each method in use (tack in the jig and weld in alternating passes for TIG, pin the lugs and braze out of the jig, hold a bonded joint in the jig until it cures, and so on).

**Project checks** list the same diagnostics (as failures) and notes (as advisories) when the project sets joining. The **technical sheet** of the side view lists every joint of such a project beside the drawing: the stable joint id, the method, the gap (or bondline), the fillet radius and the socket depth (or overlap) in the sheet's units, as `resolve` gives them. Projects without joining print the sheet as before. [Tests](../../crates/bikecraft-core/src/joint_sheet.rs) trigger each note and check a case that does not.

## Operation, CLI and MCP

`project.joining` takes `document` and an optional `changes`:

- without `changes`, it returns the document unchanged and the report;
- `changes.default` replaces the frame default; `null` clears it;
- `changes.joints.<id>` replaces that joint's override; `null` clears it.

Empty settings are dropped. When nothing is left, `joining` and its evidence entry are removed.

The result holds `document` and `joining`, the report, with these fields:

- `default` and `overrides`: the stored settings;
- `joints`: every present joint with `id`, `members`, `materials`, `source` (`unset`, `frame` or `joint`), `method`, `parameters` (each `{value, source}`) and `diagnostics`;
- `inactive_overrides`;
- `diagnostics`: every diagnostic from all joints;
- `catalog`: methods with their materials and parameter limits, fillers and lug materials.

```sh
bikecraft joining project.json                         # report
bikecraft joining project.json --changes joints.json   # updated project
```

The MCP tool is `project_joining(document, changes=None)`. A geometry edit through `project.geometry` may also replace the whole `joining` field. It is validated the same way.

## Handoff

Later issues read `bikecraft_core::joining::resolve(spec, resources)`. It returns one `Effective` row per joint: `id`, `members`, `materials`, `source`, `method` (`None` when not set) and `parameters`. `Effective::number("gap_mm")` gives one numeric value.

- #229 reads the method for its heat-related vent advisory. Unset or bonded joints add no heat.
- #233 treats a joint with no method, or `gap_mm` 0, as today's zero-gap miter. It reads `joining::cut_rule(spec, joint)`, which resolves the method, gap, socket depth or overlap and socket cut without the materials, and publishes the resolved cut as the miter study's `cut_profile` ([Joint method cuts](miter-templates.md#joint-method-cuts-233)).
- #234 reads `fillet_radius_mm` and `filler_alloy` through `fillet::beads` ([Fillet and filler](#fillet-and-filler-234)).
- #236 uses the whole row ([Joint sheet](#joint-sheet-236)).
