# Local verification

Run the gate from a clean checkout of the candidate commit. Install the root
Rust toolchain (1.93.0 with Clippy, rustfmt and the WebAssembly target) and the
egui toolchain declared in `apps/bikecraft-egui/rust-toolchain.toml`. The
[Online build instructions](../deploy/online.md) list the browser and WASM
tools. Put wasm-bindgen-cli 0.2.130 and Node.js 22.12 or later on PATH. Set
`NODE_PATH` if Node resolves Playwright outside the checkout. Install
`.[dev,step-ocp]` for Python 3.11 and 3.12, plus the SolidCraft CLI and
headless FreeCAD runtime.

```sh
BIKECRAFT_PY311=/path/to/python3.11 \
BIKECRAFT_PY312=/path/to/python3.12 \
  scripts/verify-local.sh
```

The gate checks tool versions before building. It checks rustfmt, Clippy and
tests for both Rust workspaces, including WASM Clippy for egui (without
`--all-targets`, see `apps/bikecraft-egui/README.md`), then builds
and serves the production Online bundle locally. The Online stage checks
the startup Brotli budget, runs the Chromium smoke and dry-runs Wrangler.
The gate also runs both Python suites with the native STEP backend and
FreeCAD, SolidCraft and OCP checks enabled. The three known STEP failures
in #304 are recorded in the test reports. Logs and JUnit results live under
`build/local-verification/`. The `PASSED` marker identifies the verified
commit after all checks finish on the same clean checkout.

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

Both modes first run the Rust CAD build tests (`crates/bikecraft-host/tests/cad_build.rs`,
ignored ones included): each build tool's STEP is reopened by cadrum, SolidCraft
(`solidcraft-cli eval`) and FreeCAD, and its bodies match the Python SolidCraft
builds within 0.1 % (references in `crates/bikecraft-host/tests/fixtures/cad_build/`,
written by `make_cad_build_fixtures.py` next to the test). A missing tool fails.
