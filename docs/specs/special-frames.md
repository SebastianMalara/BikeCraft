# Special frame projects

Issue [#119](https://github.com/SebastianMalara/BikeCraft/issues/119).

`src/bikecraft/data/special_frames.json` is the family/variant catalog. Rust embeds
this exact resource and exposes `project.special_frame.catalog`; the Python wizard
reads the packaged resource, and both Studio entry points consume the core catalog.
The online adapter derives its wizard choices and topology templates from it.
There are no separate special-family templates in the UI.

| Family | Variants | Active project | Supported workflow |
| --- | --- | --- | --- |
| Tandem | Diamond, step-through, mixte, branched | Material rear BB, captain BB shell and two seat tubes | Editable main drawing, side and plan, workshop, frame CAD/STEP |
| Front cargo (low bed and over-wheel rack) | Diamond, step-through, mixte, branched | Two material families with editable topology | Main drawing, workshop and neutral linkage; CAD unavailable pending pivot interfaces. [Layouts](front-cargo.md) |
| Longtail | Diamond, step-through, mixte, branched | Material frame with persisted `geometry.longtail`, declared tail nodes and members | Ordinary frame views, workshop and frame CAD/STEP |
| Beam | Study | No complete-frame replacement | Explicit member/support study, study JSON and study CAD; no complete bicycle preset |
| Power unit | Study | No complete-frame replacement | Housing, mounts and output study, study JSON and study CAD; no complete bicycle preset |
| Seat-tube-less | Study | Explicit geometry with partial CAD | The document supplies the saddle support and rear interfaces |
| Free graph | Study | Arbitrary CLI/MCP member graph | Wheel axes are optional |
| Folding | Unavailable in wizard | No folding frame preset | Hinge geometry and folding motion are missing |

## Tandem and longtail in the drawing

The tandem wizard and Topology use the same four inputs: horizontal BB spacing,
rear seat tube length, rear seat angle, and rear BB height relative to the front
BB. The ordinary BB and rear stays belong to the rear rider. The captain's shell
and seat tube are material topology members. Reach and stack are referenced to
the rear BB. Historical drivetrain studies open from their own document.

The longtail starts with deck length, height above the axle, forward projection
from the axle and width. Moving a front corner lengthwise translates the deck relative to the axle.
Moving a rear corner lengthwise changes the deck length at a fixed front station. Moving it sideways changes the width about the centre plane,
and moving it vertically changes the height of the whole platform. These changes
update the deck declaration and the four joints together, including in mounted
projects. The rear wheel clearance check uses the resulting envelope. The brace
attachments can slide along their respective stay and rail.

## Canonical application

`project.special_frame.apply` accepts `family`, optional `variant`, `document`,
`configuration`, numeric `geometry` dimensions and `name`. An omitted or `null`
variant is the loaded `document`’s own when it already is the requested family,
and the family’s default otherwise. It validates and solves the result before
returning a new document. It never modifies the supplied document.

When `document` already is the requested family and variant (the marker of a long
john or tandem), only what is given changes: `configuration` is a patch on the
saved one, and hand edits stay. A Long-tail is updated on its own frame with
`project.longtail.apply`; this operation builds its topology anew.

To rebuild a marked frame, name another `variant`, leave `document` out, or, for
a long john, name one of the material deck dimensions in `configuration`
(`deck_length_mm`, `deck_height_mm`, `front_bsd`, `head_angle`). Another family
or variant, or a call without `document`, builds the frame anew from the
defaults.

Wizard creation uses the family’s starting preset. A call supplying a source
document on this path requires an unlocked, unmounted frame.

Studio’s Topology panel passes `change_type: true`, the source `document`,
and the destination `family` and `variant` to this operation. The `ordinary`
family selects one of the four front-frame topologies. The core returns a solved
`document`, the fields or component groups that would be `reset`, and
`kept_components`. The panel asks for confirmation when declared data would
change. Cancel leaves the source in place. One Undo restores the complete
previous project, including its locks, attachments and mounted components.
Tandem and long john store a standalone frame. Their confirmation lists mounted
components that the destination cannot carry.

Legacy tandem and long-john study projects retain `schema_version: 1` and add:

```json
"special_frame": {
  "family": "tandem",
  "variant": "mixte",
  "configuration": { "…": "all resolved family inputs" }
}
```

`project.special_frame.resolve` validates the declaration, checks its reference
topology against the catalog, and returns the resolved full family geometry and
reference geometry. It also resolves material longtail projects. Normalizing and
reopening a project validates and preserves the declaration. Old ordinary frame
and assembly documents retain their serialization.

The legacy tandem and long-john study side view uses the resolved graph, including relocated
rear members for a tandem and the cargo extension for a long john. Reference
frame dimensions remain visible but locked. Ordinary frame edits, attachment of
ordinary components, ordinary workshop/sheets/DXF and generic frame CAD refuse
rather than operating on the reference frame alone. Side SVG is available;
other views use the existing family study workflows. Family dialogs open with the
persisted configuration, and **Apply configuration to project** applies solved
changes through the same operation. Separate study saves and CAD exports remain
available. Longtail retains its ordinary frame tools and clearance guards.

Native and WASM execute the same Rust catalog, validation, application, resolution
and SVG code. Python performs no competing geometry implementation. Host routes
`/api/special-frame-catalog` and `/api/special-frame` provide the same contract in
the Python host and the online adapter.

## Verification

- `tests/test_special_frames.py`: full matrix, graph/projection witnesses,
  normalization, save/reopen, configuration editing, atomic refusals and CAD-plan
  equivalence.
- `scripts/studio_special_frames_smoke.cjs`: actual wizard versus Topology and
  downloaded-file reopen for the matrix at desktop, 390 px and 720 px; Undo/Redo,
  family configuration apply and six-language labels.
- `scripts/online_host_parity.cjs`: full variant matrix and refusals in both hosts.
- `scripts/wasm_cases.py` / `scripts/wasm_parity.cjs`: native/WASM application,
  resolution, normalization, refusals and full active side drawings.
