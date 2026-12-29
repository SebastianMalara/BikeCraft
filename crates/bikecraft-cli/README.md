# BikeCraft Rust CLI and MCP

Build the Rust CLI and try the commands below.

```sh
cargo build --release --locked -p bikecraft-cli
target/release/bikecraft-cli --help
target/release/bikecraft-cli solve tests/fixtures/core_contract/v1/road.json
target/release/bikecraft-cli mcp
```

Use `target/release/bikecraft-cli mcp` as the MCP subprocess command.
`bikecraft-cli tools` prints the same metadata as MCP discovery.
`bikecraft-cli call TOOL [JSON_FILE]` runs tools that do not need a path grant
with the same argument and result JSON. It reads from stdin when the filename
is omitted or is `-`. The `--allow-path` option belongs to `mcp`.
Start MCP with this option for tools that write files. Named CLI commands follow their
Python command's input and output conventions. `core-run REQUEST.json` prints
the versioned envelope and exits with status 2 when the core rejects the request.
The deprecated Rust alias `bikecraft` keeps stderr reserved for JSON diagnostics
on `rider --save-configuration` and `rider --remove`.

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
The normal input frame limit is 4 MiB. Source and component-asset verification
can also carry Base64 for up to 16 MiB of supplied bytes. The server drains and
rejects an oversized line with a JSON-RPC `-32600` error and keeps the session open.
Protocol output stays on stdout. Tool errors use MCP error results, with the
same text content representation as FastMCP. The transport targets MCP
2025-11-25 and negotiates earlier versions with the same tool methods.

`src/tools.json` is the single table for discovery, argument validation and
dispatch. Input schemas mirror FastMCP's advertised JSON schemas. Shared
definitions are stored once and restored to the tools that reference them.
Runtime validation uses those schemas and the Rust core domain checks.

The `bikecraft-core-cli` library target exposes the existing presentation
dispatcher so the versioned native host and `bikecraft-cli mcp` use the same
SVG, DXF, PDF and raster encoders.

See the [MCP guide](../../docs/MCP.md) for setup, tool names, STEP support and
migration from the Python server.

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

The Rust CLI accepts `bikecraft-cli size-run request.json`. The Rust MCP server also implements
`project_size_run` with the same JSON object. The native host operation
is `project.size_run`. Neither command writes files.

```sh
bikecraft-cli new --preset metal_endurance_road_l > base.json
jq '{document:.,action:"preview",rules:{height:1756,height_step:50,group:"male",clearance:50}}' base.json > request.json
bikecraft-cli size-run request.json > preview.json
jq --slurpfile preview preview.json '. + {action:"apply",expected:$preview[0].expected,selected:[-2,-1,1,2]}' request.json > apply.json
bikecraft-cli size-run apply.json | jq .document > family.json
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
