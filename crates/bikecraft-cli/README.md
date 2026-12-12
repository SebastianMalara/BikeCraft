# BikeCraft Rust CLI and MCP

Build the first Phase 2 slice and try the commands below.

```sh
cargo build --release --locked -p bikecraft-cli
target/release/bikecraft --help
target/release/bikecraft solve tests/fixtures/core_contract/v1/road.json
target/release/bikecraft mcp
```

Use `target/release/bikecraft mcp` as the MCP subprocess command. Self-hosted
packages keep the Python `bikecraft` and `bikecraft-mcp` launchers and bundle
only `bikecraft-core-cli` as their native executable. `bikecraft tools`
prints the same metadata as MCP discovery. `bikecraft call TOOL [JSON_FILE]`
runs any listed tool with identical argument and result JSON. It reads from
stdin when the filename is omitted or is `-`. Named CLI commands follow their
Python command's input and output conventions. `core-run REQUEST.json` prints
the versioned envelope and exits with status 2 when the core rejects the request.

The binary embeds the repository catalog and uses Rust in-process for geometry,
solve, presentation, and geometry-calculator file and link import. Use
`--catalog-file FILE` to select an alternate catalog. For `core_execute` and
`core-run`, the catalog source in the envelope is the selected path or
`embedded:catalog.json`. Catalog searches, sources, manifest and coverage
operate on that same catalog.

## Transport and tool registry

A synchronous JSON-RPC adapter implements the MCP stdio lifecycle, ping, tool
discovery and tool calls. The transport is a line-oriented wrapper around the
existing synchronous native engine and requires no MCP SDK or async runtime.
Each input frame is bounded to 4 MiB; an oversized line is drained and rejected
with a JSON-RPC `-32600` error without closing the session.
Protocol output stays on stdout. Tool errors use MCP error results, with the
same text content representation as FastMCP. The transport targets MCP
2025-11-25 and negotiates earlier versions with the same tool methods.

`src/tools.json` is the single table for discovery, argument validation and
dispatch. Input schemas mirror FastMCP's advertised JSON schemas. Shared
definitions are stored once and restored to the tools that reference them.
Runtime validation uses those schemas and the Rust core domain checks.

The `bikecraft-core-cli` library target exposes the existing presentation
dispatcher so the versioned native host and `bikecraft mcp` use the same
SVG, DXF, PDF and raster encoders.

## Phase 1 and Phase 3 dependencies

The local Python FastMCP server lists 170 tools. This slice registers 83.
`project_connectivity` supports frame and assembly inputs with an explicit
study kind, and saved general graphs. Its portable study-document variants
need the Phase 1 study loaders.

| Phase | Tools | Required work |
| --- | --- | --- |
| 1 | `project_archive_save`, `project_archive_list`, `project_archive_get` | Portable revision storage, listing and archive validation. |
| 1 | `project_share_export`, `project_share_open`, `project_share_publish`, `project_share_fetch`, `project_share_revoke`, `project_share_index`, `project_share_unindex`, `project_share_search`, `project_share_grant`, `project_share_grants`, `project_share_revoke_grant`, `project_public_publish`, `project_public_list`, `project_public_open`, `project_public_unpublish` | Share packages, encryption and relay client, public archive, credential handling. Multi-user MCP also needs its authenticated archive bridge. |
| 1 | `power_unit_document_create`, `power_unit_document_load`, `power_unit_document_solve`, `power_unit_document_apply_battery`, `power_unit_document_apply_housing`, `tandem_document_create`, `tandem_document_load`, `tandem_document_solve`, `beam_document_create`, `beam_document_load`, `beam_document_solve`, `bakfiets_document_create`, `bakfiets_document_load`, `bakfiets_document_solve` | Versioned portable study documents and validation before invoking the relevant solver. |
| 1 | `project_wizard`, `frame_to_graph` | Wizard draft transitions, and frame-to-graph conversion with representability checks. |
| 1 | `geometry_import_bcad`, `geometry_import_csv`, `geometry_import_preset`, `import_preset_save`, `import_preset_list` | Import parsers, mappings, provenance and preset persistence. |
| 1 | `catalog_validate`, `catalog_source_verify`, `catalog_export_database` | Full candidate catalog validation, supplied-source digest checks and SQLite snapshot export. |
| 1 | `brake_boss_spacing_check`, `brake_paul_racer_reach_check`, `brake_bolt_projection_check`, `brake_post_mount_thread_check`, `brake_rear_flat_mount_height`, `brake_rear_flat_mount_thickness`, `brake_rear_flat_mount_lateral`, `brake_front_flat_thru_slots`, `brake_front_flat_mount_bracket`, `brake_rear_flat_mount_report`, `brake_is_rear_mount_report`, `brake_is_fork_hole_check`, `brake_is_fork_thickness_check`, `brake_is_fork_axle_check`, `brake_post_mount_lateral_check`, `brake_zipp_rotor_seat_check` | The Python measurement models, source-specific evidence tables and report logic. |
| 1 + 3 | `build_job_start`, `build_job_status`, `build_job_bodies`, `build_job_body_step`, `build_job_cancel`, `build_job_retry`, `project_task_change_stem`, `project_task_check_cage`, `project_task_import_yoke`, `project_task_mount_supplied_yoke`, `project_task_mount_supplied_accessory`, `project_task_mount_catalog_reference`, `project_task_get` | Persistent jobs and task revisions with verified CAD artifact storage and retrieval. |
| 3 | `power_unit_build`, `tandem_build`, `tandem_document_build`, `beam_document_build`, `bakfiets_document_build`, `bakfiets_build`, `freecad_build`, `freecad_step`, `assembly_build`, `frame_plan`, `frame_build`, `document_build` | CAD body plans, isolated builds and STEP verification. Portable-study builds also use Phase 1 loaders. |
| 3 | `component_asset_verify`, `tube_interior_check`, `tube_interior_check_stations` | STEP byte/unit checks and measurements from verified native and STEP geometry. |

## Golden tests

```sh
cargo build --release --locked -p bikecraft-cli -p bikecraft-core-cli
BIKECRAFT_RUST_INTEGRATION=1 python -m pytest tests/test_rust_mcp.py
```

The test starts the original local Python FastMCP server and the Rust server
over stdio. It compares discovery metadata and invokes every registered tool
with identical JSON arguments. It checks JSON scalars with the tolerances in
`tests/test_rust_core.py` and compares strings, including encoded exports,
exactly. CLI witnesses also exercise the binary with its embedded catalog.

## Size families

Both CLIs accept `bikecraft size-run request.json`. The MCP tool
`project_size_run` accepts the same JSON object. The native host operation
is `project.size_run`. Neither command writes files.

```sh
bikecraft new --preset metal_endurance_road_l > base.json
jq '{document:.,action:"preview",rules:{height:1756,height_step:50,group:"male",clearance:50}}' base.json > request.json
bikecraft size-run request.json > preview.json
jq --slurpfile preview preview.json '. + {action:"apply",expected:$preview[0].expected,selected:[-2,-1,1,2]}' request.json > apply.json
bikecraft size-run apply.json | jq .document > family.json
```

The example keeps L active with S, M, XL and XXL. Signed member IDs stay
fixed when labels change. Send `action:"activate"` with `document` and
`id` to switch, or `action:"single"` for a standalone active document.
Preview again after editing. Apply checks the project and member revisions
and recomputes from the current base. Excluding a member preserves its
existing document. A selected unsolved member prevents the whole apply.

- Use `rules.base` for the label, and `smaller` and `larger` for counts
  (0–12 each, default 2). A metal starter supplies its family and label.
  Other drawings need a label and `source` such as `endurance_road`, or
  `down` and `up` increments in [stack, reach, seat length] order. A positive
  down increment is subtracted. All lengths are in mm and angles in degrees.
- Use `rules.rows` keyed by signed ID, e.g.
  `{"-2":{"label":"50","wheel_bsd":584,"inseam":770,"upper":1700}}`.
  Row overrides include stack, reach, seat_length, head_angle, seat_angle,
  front_tire_height, rear_tire_height, lower, upper, torso, arm and foot.
  Send `reset:["reach"]` to restore one rule while retaining other manual
  edits. Stack, reach, seat length, either angle, wheel BSD and individual
  tyre heights can reset separately. Resetting BSD restores the base pair,
  including different front and rear sizes. Use null to clear a rider value.
- Optional rider estimates require an explicit male or female reference
  group. Clearance and toe results describe model checks only. Inspect
  missing data, provisional steps, sample limits and workshop warnings
  before releasing drawings or cutting stock.
- Optional `rows[id].fit` contains direct contact targets in mm from the BB.
  Use `saddle_height`, `saddle_x` and `saddle_z`, `bar_x` and `bar_z`, or
  `hands_x` and `hands_z`. The proposals use Assisted fit independently.
  Applying the family leaves the contact targets as references. Review and
  apply a specific target in Assisted fit on the chosen member.
- `post` reports the extension and saddle envelope of the specified post.
  Without a declared free depth the geometric range is provisional.
  `tube_intersection` names the two sampled outer envelopes and witness
  points. Overlap requires review, especially for tapered or oval sections.
  Nominal joints have separate cut and joining checks. Neither these checks
  nor the rider reference establishes structural or load suitability.
- `rules.head_angle_limit` and `rules.seat_angle_limit` optionally limit
  absolute deviations in degrees from the drawn base. Exceeding one adds
  an `angle_limit` warning and leaves the chosen geometry intact.
