# Develop BikeCraft

## Rust CLI and MCP

Build from the checkout with the pinned Rust toolchain:

```sh
cargo build --release --locked -p bikecraft-core-cli -p bikecraft-cli --features bikecraft-core-cli/step,bikecraft-cli/step
target/release/bikecraft-cli solve examples/albarda-m.json
target/release/bikecraft-cli interfaces examples/albarda-m.json
target/release/bikecraft-cli mcp
```

The [MCP guide](docs/MCP.md) has the client configuration and file permissions.
Use `tools/list` for argument schemas. A rear-triangle workflow uses
`project_rear_triangle` and `assembly_solve`. Use `core_execute` for a versioned
core request and structured errors. The MCP client configuration belongs to the user.

Edit the project JSON and rebuild to change geometry. The STEP artifact is a
checked geometry export. Keep the saved JSON for further parametric edits.

## Python development and catalogue

Python 3.11 or later is required for the retained Python CLI and test harness.
The legacy Python CAD tests also require a compatible external CAD backend.

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install -e '.[dev]'
```

The editable source is `src/bikecraft/data/catalog.json`. A prebuilt SQLite
snapshot is available at `data/components-v0.2.sqlite`. The retained Python CLI
can export a separate snapshot without overwriting an existing file:

```sh
.venv/bin/bikecraft export-db build/components.sqlite
```

The snapshot has manifest, components, sources, component_sources and
dimensions tables. Dimensions carry units. Details, conditions and conflicts
remain in the JSON records.

```sql
SELECT c.id, d.value, d.unit
FROM components c JOIN dimensions d ON c.id=d.component_id
WHERE c.kind='tube' AND d.name='od' AND d.value>=35;
```

Follow the [catalogue curation procedure](docs/CATALOGO.md) when adding
components. Source records carry document names, pages or URLs, and hashes
or review dates where available.

## Verification

```sh
BIKECRAFT_RUST_INTEGRATION=1 .venv/bin/python -m pytest -q
PYTHONPATH=src .venv/bin/python scripts/mcp_smoke.py --rust-cli target/release/bikecraft-cli
```

The tests cover geometry, tube profiles and cut lengths, import, native CLI
commands and the real MCP protocol. See the [local verification guide](docs/planning/LOCAL-VERIFICATION.md)
for independent CAD measurements and integration prerequisites.

## Shared core contract

The [v1 JSON contract](docs/specs/core-contract-v1.md) defines versioned
operations, metadata and errors. Use `bikecraft-cli core-run request.json` to
run a request in the native engine. The [core roadmap](docs/specs/bikecraft-core.md)
describes the contract and compatibility harness. For deployment, see the
[Online build instructions](docs/deploy/online.md).
