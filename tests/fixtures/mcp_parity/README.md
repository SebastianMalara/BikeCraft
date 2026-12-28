# MCP parity fixtures

Build both release binaries and run the live Python and Rust stdio tests.

```sh
cargo build --release --locked -p bikecraft-cli -p bikecraft-core-cli
BIKECRAFT_RUST_INTEGRATION=1 python -m pytest tests/test_rust_mcp.py
```

Add each case at `<python-tool>/<case>.json` with an `arguments` object and a `mode`. A value of the form `{"$file": "examples/example.json"}` loads an existing JSON input at a path relative to the repository root. Shared request snapshots live in `inputs/`. The Python server supplies the expected result at test time.

Add a `"$path"` array of object keys or zero-based indices to select a value inside that file.

- `exact` compares the complete response, using the existing absolute roundoff allowances for geometry and other numeric results.
- `contract` compares JSON types, object keys, array lengths and element shapes. Scalar values can differ.
- `tolerance` checks the same shape and compares selected CAD measurements. Add `metrics` with paths to volumes and bounding boxes, such as `[["volume_mm3"], ["bbox_mm"]]`. Paths can contain object keys and zero-based array indices. Boxes named `bbox_mm` or `bbox` have two XYZ corners. Each extent must agree within 0.1% of the corresponding Python extent, and each corner must be within 0.1% of the Python box diagonal. Other numeric metrics must agree within 0.1% of their Python values.

Use `rust_tool` or `rust_arguments` when the Rust call needs a different name or a complete replacement argument map. Set `error` to `true` for a case that expects both servers to return an MCP tool error.

The port ledger is keyed by Python tool name. `target` is the Rust MCP tool name for a port or merge and is null for a retirement. `lane` assigns responsibility and `status` starts at `pending`. The two retirements without a dedicated lane in the plan belong to L14, which removes the Python server. The sixteen brake checks are merges into `brake_mount_check`. A completed port or merge needs a published Rust target and at least one fixture calling that target. Completed same-name ports also compare the published Python and Rust schemas.
