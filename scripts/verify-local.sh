#!/usr/bin/env bash
# Run the release gate on an isolated, clean checkout of the candidate commit.
set -euo pipefail
cd "$(dirname "$0")/.."
browser_first=0
with_leptos=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --browser-first) browser_first=1 ;;
    --with-leptos) with_leptos=1 ;;
    *) echo "Usage: $0 [--browser-first] [--with-leptos]" >&2; exit 2 ;;
  esac
  shift
done
: "${BIKECRAFT_PY311:?Set BIKECRAFT_PY311 to a Python 3.11 environment with BikeCraft dev dependencies}"
: "${BIKECRAFT_PY312:?Set BIKECRAFT_PY312 to a Python 3.12 environment with BikeCraft dev dependencies}"
node_bin=${BIKECRAFT_NODE:-node}
port=${BIKECRAFT_VERIFY_PORT:-8773}
if [[ -n "$(git status --porcelain)" ]]; then
  echo "Use a clean checkout for verification." >&2
  exit 2
fi
if [[ "$("$BIKECRAFT_PY311" -c 'import sys; print(".".join(map(str,sys.version_info[:2])))')" != 3.11 ||
      "$("$BIKECRAFT_PY312" -c 'import sys; print(".".join(map(str,sys.version_info[:2])))')" != 3.12 ||
      "$("$node_bin" -p 'process.versions.node.split(".")[0]')" != 22 ||
      "$(rustc --version | cut -d' ' -f2)" != 1.93.0 ||
      "$("$node_bin" -p "require('playwright/package.json').version")" != 1.62.1 ]]; then
  echo "Expected Python 3.11/3.12, Node 22, Rust 1.93.0 and Playwright 1.62.1." >&2
  exit 2
fi
revision=$(git rev-parse HEAD)
mkdir -p build/local-verification
logs=$(mktemp -d "$PWD/build/local-verification/${revision:0:12}.XXXXXX")
export PYTHONPATH="$PWD/src"
export BIKECRAFT_PYTHON="$BIKECRAFT_PY312"
export BIKECRAFT_OUTPUT_DIR="$logs/output"
export BIKECRAFT_STUDIO_URL="http://127.0.0.1:$port"
export BIKECRAFT_UX_ARTIFACTS="$logs/ux"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export BIKECRAFT_CORE_BINARY="$CARGO_TARGET_DIR/release/bikecraft-core-cli"
unset BIKECRAFT_INTEGRATION BIKECRAFT_RUST_INTEGRATION
mkdir -p "$BIKECRAFT_UX_ARTIFACTS"
echo "Verifying $revision. Logs at $logs"
{
  git rev-parse HEAD 'HEAD^{tree}'
  uname -srm
  rustc --version
  "$BIKECRAFT_PY311" --version
  "$BIKECRAFT_PY312" --version
  "$node_bin" --version
  printf 'with_leptos=%s\n' "$with_leptos"
} > "$logs/environment.txt"

{
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  cargo build --release --locked
  cargo build -p bikecraft-core --lib --target wasm32-unknown-unknown --locked
  "$BIKECRAFT_PY312" scripts/build_wasm.py
  if (( with_leptos )); then
    "$BIKECRAFT_PY312" pilot/leptos/build.py --target-dir "$PWD/target/leptos-pilot" --out-dir "$PWD/build/leptos-pilot"
  fi
} 2>&1 | tee "$logs/rust.log"

# The egui app (the Online edition) is its own workspace with a pinned toolchain:
# format, clippy native and wasm, tests, the web build with wasm-opt, and the
# startup module against its brotli budget.
(
  cd apps/bikecraft-egui
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo clippy --workspace --locked --target wasm32-unknown-unknown -- -D warnings
  cargo test --workspace --locked
) 2>&1 | tee "$logs/egui.log"
BIKECRAFT_UX_ARTIFACTS="$logs/egui-ux" "$BIKECRAFT_PY312" scripts/release_online.py \
  --no-deploy --expect-commit "$revision" 2>&1 | tee "$logs/online-stage.log"

verify() {
  local name=$1
  shift
  local log="$logs/$name.log"
  echo "Running $name"
  if ! "$@" > "$log" 2>&1; then
    tail -50 "$log"
    echo "Verification failed. See $logs." >&2
    exit 1
  fi
  tail -4 "$log"
}

# Keep suites sequential. Build-job timing and browser startup compete for the
# same resources on a developer machine.
verify_browser() {
"$BIKECRAFT_PY312" -u -m bikecraft.cli studio --port "$port" > "$logs/studio.log" 2>&1 &
studio=$!
trap 'kill "$studio" 2>/dev/null || true' EXIT
for attempt in {1..30}; do
  if ! kill -0 "$studio" 2>/dev/null; then
    cat "$logs/studio.log" >&2
    exit 1
  fi
  if [[ $(<"$logs/studio.log") == *"$BIKECRAFT_STUDIO_URL"* ]] &&
      curl --fail --silent "$BIKECRAFT_STUDIO_URL/" > /dev/null; then break; fi
  sleep 1
done
[[ $(<"$logs/studio.log") == *"$BIKECRAFT_STUDIO_URL"* ]]
curl --fail --silent "$BIKECRAFT_STUDIO_URL/" > /dev/null

verify studio-ux "$node_bin" scripts/studio_ux_smoke.cjs
verify direct-edit "$node_bin" scripts/studio_direct_edit_smoke.cjs
verify drawing-display "$node_bin" scripts/studio_drawing_display_smoke.cjs
verify component-edit "$node_bin" scripts/studio_component_edit_smoke.cjs
if command -v "${BIKECRAFT_SOLIDCRAFT_CLI:-solidcraft-cli}" >/dev/null; then
  verify solidcraft-web "$node_bin" scripts/studio_solidcraft_web_smoke.cjs
else
  echo "Skipped SolidCraft web smoke: SolidCraft CLI unavailable." | tee "$logs/solidcraft-web.log"
fi
verify drivetrain-grid "$node_bin" scripts/studio_drivetrain_grid_smoke.cjs
verify mounted-panels "$node_bin" scripts/studio_mounted_panels_smoke.cjs
verify tandem-front "$node_bin" scripts/studio_tandem_front_frame_smoke.cjs
verify freecad-studio "$node_bin" scripts/studio_freecad_smoke.cjs
verify rear-review "$node_bin" scripts/studio_rear_review_smoke.cjs
verify suspension-library "$node_bin" scripts/studio_suspension_library_smoke.cjs
verify frame-bag-library "$node_bin" scripts/studio_frame_bag_library_smoke.cjs
verify dropout-library "$node_bin" scripts/studio_dropout_library_smoke.cjs
verify bridge-library "$node_bin" scripts/studio_bridge_library_smoke.cjs
verify sleeve-library "$node_bin" scripts/studio_sleeve_library_smoke.cjs
verify bb-shell-library "$node_bin" scripts/studio_bb_shell_library_smoke.cjs
verify bottle-library "$node_bin" scripts/studio_bottle_library_smoke.cjs
verify cage-library "$node_bin" scripts/studio_cage_library_smoke.cjs
verify boss-library "$node_bin" scripts/studio_boss_library_smoke.cjs
verify caliper-library "$node_bin" scripts/studio_caliper_library_smoke.cjs
verify crank-library "$node_bin" scripts/studio_crank_library_smoke.cjs
verify chainring-library "$node_bin" scripts/studio_chainring_library_smoke.cjs
verify bag-pdf "$node_bin" scripts/studio_bag_pdf_smoke.cjs
verify cable-guide-library "$node_bin" scripts/studio_cable_guide_library_smoke.cjs
verify cable-port-library "$node_bin" scripts/studio_cable_port_library_smoke.cjs
verify cable-stop-library "$node_bin" scripts/studio_cable_stop_library_smoke.cjs
verify rack-load-library "$node_bin" scripts/studio_rack_load_library_smoke.cjs
verify vendor-references "$node_bin" scripts/studio_vendor_reference_smoke.cjs
verify detached-drawing "$node_bin" scripts/studio_detached_drawing_smoke.cjs
verify worker-recovery "$node_bin" scripts/studio_worker_recovery.cjs
verify guarded-transaction "$node_bin" scripts/guarded_transaction_smoke.cjs
verify studio-encrypted-share "$node_bin" scripts/studio_encrypted_share.cjs
verify archive-encrypted-share "$node_bin" scripts/studio_archive_share_smoke.cjs
verify project-templates "$node_bin" scripts/studio_project_templates_smoke.cjs
verify shared-archive "$BIKECRAFT_PY312" scripts/studio_shared_archive_smoke.py
verify public-archive "$BIKECRAFT_PY312" scripts/studio_public_archive_smoke.py
verify public-archive-management "$BIKECRAFT_PY312" scripts/studio_public_manage_smoke.py
verify wasm-parity "$node_bin" scripts/wasm_parity.cjs
kill "$studio" 2>/dev/null || true
wait "$studio" 2>/dev/null || true
trap - EXIT
if (( with_leptos )); then
  # The ordinary suite above always uses the ordinary Studio server. Start the
  # explicitly opted-in pilot separately only after the ordinary server exits.
  "$BIKECRAFT_PY312" pilot/leptos/serve.py --port "$port" > "$logs/leptos-server.log" 2>&1 &
  studio=$!
  trap 'kill "$studio" 2>/dev/null || true' EXIT
  for attempt in {1..30}; do
    if ! kill -0 "$studio" 2>/dev/null; then break; fi
    if grep -Fq 'BikeCraft Leptos' "$logs/leptos-server.log" &&
       curl --fail --silent "$BIKECRAFT_STUDIO_URL/pilot" > /dev/null; then break; fi
    sleep 1
  done
  if ! kill -0 "$studio" 2>/dev/null || ! grep -Fq 'BikeCraft Leptos' "$logs/leptos-server.log" ||
     ! curl --fail --silent "$BIKECRAFT_STUDIO_URL/pilot" > /dev/null; then
    echo "Leptos pilot server unavailable. See $logs/leptos-server.log." >&2
    exit 1
  fi
  export BIKECRAFT_PILOT_URL="$BIKECRAFT_STUDIO_URL"
  verify leptos-accessibility "$node_bin" pilot/leptos/host-experiment/accessibility.cjs
  verify leptos-locales "$node_bin" pilot/leptos/host-experiment/studio-locales.cjs
  verify leptos-studio "$node_bin" pilot/leptos/host-experiment/studio-browser.cjs
  verify leptos-both-sleeves "$node_bin" pilot/leptos/host-experiment/both-sleeves.cjs
  verify leptos-fallback "$node_bin" pilot/leptos/host-experiment/studio-fallback.cjs
  kill "$studio" 2>/dev/null || true
  wait "$studio" 2>/dev/null || true
  trap - EXIT
fi
}
verify_python() {
  verify python311 "$BIKECRAFT_PY311" -m pytest -q
  BIKECRAFT_RUST_INTEGRATION=1 verify python312 "$BIKECRAFT_PY312" -m pytest -q
  verify benchmark "$BIKECRAFT_PY312" scripts/benchmark_rust.py --iterations 100 --output "$logs/rust-baseline.json"
}
if (( browser_first )); then
  verify_browser
  verify_python
else
  verify_python
  verify_browser
fi
if [[ "$(git rev-parse HEAD)" != "$revision" || -n "$(git status --porcelain)" ]]; then
  echo "Verification failed. See $logs." >&2
  exit 1
fi
printf '%s\n' "$revision" > "$logs/PASSED"
echo "Verified $revision. Logs at $logs."
