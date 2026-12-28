#!/usr/bin/env bash
# Verify Rust, Python and the Online production bundle from a clean commit.
set -euo pipefail
cd "$(dirname "$0")/.."

if (( $# != 0 )); then
  echo "Usage: $0" >&2
  exit 2
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Use a clean checkout for verification." >&2
  exit 2
fi

if [[ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen 0.2.130" ]]; then
  echo "Install wasm-bindgen-cli 0.2.130 and put it on PATH." >&2
  exit 2
fi
if ! node -e 'const [major, minor] = process.versions.node.split(".").map(Number); process.exit(major > 22 || (major === 22 && minor >= 12) ? 0 : 1)' >/dev/null 2>&1; then
  echo "Node.js 22.12 or later is required." >&2
  exit 2
fi
: "${BIKECRAFT_PY311:?Set BIKECRAFT_PY311 to a Python 3.11 environment with BikeCraft test dependencies}"
: "${BIKECRAFT_PY312:?Set BIKECRAFT_PY312 to a Python 3.12 environment with BikeCraft test dependencies}"
"$BIKECRAFT_PY311" -c 'import sys; assert sys.version_info[:2] == (3, 11); import OCP, pytest'
"$BIKECRAFT_PY312" -c 'import sys; assert sys.version_info[:2] == (3, 12); import OCP, pytest'
command -v "${BIKECRAFT_SOLIDCRAFT_CLI:-solidcraft-cli}" >/dev/null

revision=$(git rev-parse HEAD)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
mkdir -p "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR="$(cd "$CARGO_TARGET_DIR" && pwd)"
mkdir -p build/local-verification
logs=$(mktemp -d "$PWD/build/local-verification/${revision:0:12}.XXXXXX")
echo "Verifying $revision. Logs at $logs"

{
  cargo +1.93.0 fmt --all -- --check
  cargo +1.93.0 clippy --workspace --all-targets --locked -- -D warnings
  cargo +1.93.0 test --workspace --locked
  cargo +1.93.0 build -p bikecraft-core --lib --target wasm32-unknown-unknown --locked
  cargo +1.93.0 build --release --locked -p bikecraft-core-cli -p bikecraft-cli --features bikecraft-core-cli/step
} 2>&1 | tee "$logs/rust.log"

(
  cd apps/bikecraft-egui
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo clippy --workspace --locked --target wasm32-unknown-unknown -- -D warnings
  cargo test --workspace --locked
) 2>&1 | tee "$logs/egui.log"

# The release driver builds the WASM, checks its Brotli size and smokes the
# production bundle through local Wrangler and Chromium.
BIKECRAFT_UX_ARTIFACTS="$logs/egui-ux" "$BIKECRAFT_PY312" scripts/release_online.py \
  --no-deploy --expect-commit "$revision" 2>&1 | tee "$logs/online-stage.log"

unset PYTEST_ADDOPTS PYTEST_PLUGINS
export BIKECRAFT_INTEGRATION=1 BIKECRAFT_RUST_INTEGRATION=1
export BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 BIKECRAFT_FREECAD_INTEGRATION=1
export BIKECRAFT_CORE_BINARY="$CARGO_TARGET_DIR/release/bikecraft-core-cli"
export PYTHONPATH="$PWD/src"
verify_python() {
  local name=$1 python=$2
  local code=0
  BIKECRAFT_OUTPUT_DIR="$logs/$name-output" BIKECRAFT_PRESET_DIR="$logs/$name-presets" \
    "$python" -m pytest -q -ra --junitxml "$logs/$name.xml" 2>&1 | tee "$logs/$name.log" || code=$?
  if (( code > 1 )); then
    return "$code"
  fi
  "$python" scripts/check_python_gate.py "$logs/$name.xml"
}
verify_python python311 "$BIKECRAFT_PY311"
verify_python python312 "$BIKECRAFT_PY312"

if [[ "$(git rev-parse HEAD)" != "$revision" || -n "$(git status --porcelain)" ]]; then
  echo "The checkout changed during verification. See $logs." >&2
  exit 1
fi
printf '%s\n' "$revision" > "$logs/PASSED"
echo "Verified $revision. Logs at $logs."
