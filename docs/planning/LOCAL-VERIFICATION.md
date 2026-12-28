# Local verification

Run the gate from a clean checkout of the candidate commit. Install the root
Rust toolchain (1.93.0 with Clippy, rustfmt and the WebAssembly target) and the
egui toolchain declared in `apps/bikecraft-egui/rust-toolchain.toml`. The
[Online build instructions](../deploy/online.md) list the browser and WASM
tools. Set `NODE_PATH` if Node resolves Playwright outside the checkout.

```sh
BIKECRAFT_PYTHON=/path/to/python-with-pytest scripts/verify-local.sh
```

The gate checks rustfmt, Clippy and tests for both Rust workspaces, including
WASM Clippy for egui. It builds and serves the production Online bundle locally,
checks the startup Brotli budget, runs the Chromium smoke and dry-runs Wrangler.
Logs live under `build/local-verification/`. A `PASSED` marker identifies the
verified commit after all checks finish on the same clean checkout.

## Python and CAD integration

The remaining CLI, MCP and reference tests require Python 3.11 and 3.12. Install
`.[dev,step-ocp]` in each environment and install the SolidCraft CLI and
headless FreeCAD runtime. Use `BIKECRAFT_FREECAD_PYTHON` for a custom FreeCAD
interpreter and `BIKECRAFT_SOLIDCRAFT_CLI` for a custom CLI path.

```sh
BIKECRAFT_PY312=/path/to/python/bin/python \
  scripts/verify-cad-local.sh <candidate-commit> --full
```

The Python executable selected by `BIKECRAFT_PY312` must be 3.12. Full mode
enables native, SolidCraft and FreeCAD integration and records skipped and
failed tests in JUnit XML. The smoke mode runs representative SolidCraft,
FreeCAD and OCP exports and checks they all ran and passed.
