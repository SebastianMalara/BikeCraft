#!/usr/bin/env bash
# Run CAD integration on a dedicated, unchanged release checkout.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $# != 2 || ( "$2" != --smoke && "$2" != --full ) ]]; then
  echo "Usage: $0 <candidate-commit> --smoke|--full" >&2
  exit 2
fi
: "${BIKECRAFT_PY312:?Set BIKECRAFT_PY312 to a Python 3.12 environment with BikeCraft dev dependencies}"
python="$BIKECRAFT_PY312"
revision=$(git rev-parse --verify "$1^{commit}")
mode=${2#--}

check_checkout() {
  if [[ "$(git rev-parse HEAD)" != "$revision" || -n "$(git status --porcelain)" ]]; then
    echo "Use a clean, isolated checkout at $revision and leave it unchanged throughout verification." >&2
    exit 2
  fi
}

check_checkout
if [[ "$("$python" -c 'import sys; print(".".join(map(str,sys.version_info[:2])))')" != 3.12 ||
      "$(rustc --version | cut -d' ' -f2)" != 1.93.0 ]]; then
  echo "Expected Python 3.12 and Rust 1.93.0." >&2
  exit 2
fi
solidcraft=$(command -v "${BIKECRAFT_SOLIDCRAFT_CLI:-solidcraft-cli}") || {
  echo "Install SolidCraft CLI or set BIKECRAFT_SOLIDCRAFT_CLI to its executable." >&2
  exit 2
}
solidcraft=$("$python" -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve(strict=True))' "$solidcraft")

mkdir -p build/local-cad-verification
logs=$(mktemp -d "$PWD/build/local-cad-verification/${revision:0:12}.$mode.XXXXXX")
echo "Verifying $revision ($mode). Logs at $logs"
export PYTHONPATH="$PWD/src"
export BIKECRAFT_SOLIDCRAFT_CLI="$solidcraft"
export BIKECRAFT_OUTPUT_DIR="$logs/output"
export BIKECRAFT_PRESET_DIR="$logs/output/presets"
export TMPDIR="$logs/tmp"
export BIKECRAFT_INTEGRATION=1 BIKECRAFT_RUST_INTEGRATION=1
export BIKECRAFT_SOLIDCRAFT_INTEGRATION=1 BIKECRAFT_FREECAD_INTEGRATION=1
export CARGO_TARGET_DIR="$logs/cargo"
export BIKECRAFT_CORE_BINARY="$CARGO_TARGET_DIR/release/bikecraft-core-cli"
unset BIKECRAFT_BUILD_TIMEOUT_SECONDS BIKECRAFT_TEST_WHEEL PYTEST_ADDOPTS PYTEST_PLUGINS
mkdir -p "$BIKECRAFT_OUTPUT_DIR" "$TMPDIR"

hash_file() {
  "$python" -c 'import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"
}

solidcraft_hash=$(hash_file "$solidcraft")
{
  printf 'commit=%s\ntree=%s\nmode=%s\n' "$revision" "$(git rev-parse 'HEAD^{tree}')" "$mode"
  uname -srm
  rustc --version
  cargo --version
  "$python" --version
  "$python" -m pytest --version
  "$solidcraft" --version
  printf 'solidcraft_path=%s\nsolidcraft_sha256=%s\n' "$solidcraft" "$solidcraft_hash"
  printf 'BIKECRAFT_INTEGRATION=1\nBIKECRAFT_RUST_INTEGRATION=1\n'
} > "$logs/environment.txt"

if ! "$python" - > "$logs/loopback.log" 2>&1 <<'PY'
import socket

with socket.socket() as listener:
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(5)
    with socket.create_connection(listener.getsockname(), timeout=5), listener.accept()[0]:
        print("Local IPv4 loopback bind, connect and accept passed")
PY
then
  cat "$logs/loopback.log" >&2
  echo "This check requires local 127.0.0.1 socket permissions. See $logs." >&2
  exit 2
fi

packages=(-p bikecraft-core-cli -p bikecraft-cli)
if ! cargo build --release --locked "${packages[@]}" --features bikecraft-core-cli/step,bikecraft-cli/step > "$logs/rust.log" 2>&1; then
  tail -50 "$logs/rust.log" >&2
  echo "Exact native build failed. See $logs." >&2
  exit 1
fi
check_checkout

# The shared Rust CAD build (#363): every STEP reopened by cadrum, SolidCraft and
# FreeCAD and compared with the Python SolidCraft builds. Its ignored witness must run.
cad_build_witness=gate::solidcraft_freecad_and_python_agree_with_every_build
if ! cargo test --release --locked -p bikecraft-host --features step --test cad_build -- --include-ignored --show-output \
    > "$logs/rust-cad-build.log" 2>&1 || ! grep -q "^test $cad_build_witness \.\.\. ok$" "$logs/rust-cad-build.log"; then
  tail -50 "$logs/rust-cad-build.log" >&2
  echo "Rust CAD build verification failed. See $logs." >&2
  exit 1
fi
grep -E "^test result|max volume delta" "$logs/rust-cad-build.log"
check_checkout

# Persistent CAD jobs (#364): start, idempotent restart, cancel, retry, a killed
# worker, the artifact hash check, the timeout, two servers on one root and a
# stalled publication, through MCP and detached workers.
cad_jobs_ok=1
cargo test --release --locked -p bikecraft-cli --features bikecraft-core-cli/step,bikecraft-cli/worker-hold \
  --test cad_jobs > "$logs/rust-cad-jobs.log" 2>&1 || cad_jobs_ok=0
for witness in job_lifecycle_through_mcp_and_detached_workers a_running_build_stops_at_its_timeout \
  cancel_during_kernel_step_write_ends_the_worker_without_publishing \
  two_servers_share_one_output_root publication_keeps_the_deadline_and_never_blocks_cancel; do
  grep -q "^test $witness \.\.\. ok$" "$logs/rust-cad-jobs.log" || cad_jobs_ok=0
done
if [ "$cad_jobs_ok" -ne 1 ]; then
  tail -50 "$logs/rust-cad-jobs.log" >&2
  echo "Rust CAD job verification failed. See $logs." >&2
  exit 1
fi
grep -E "^test result" "$logs/rust-cad-jobs.log"
# Rebuild the release binary without the test barrier for the packaged tests.
if ! cargo build --release --locked -p bikecraft-cli --features step >> "$logs/rust.log" 2>&1; then
  tail -50 "$logs/rust.log" >&2
  echo "Exact native CLI rebuild failed. See $logs." >&2
  exit 1
fi
check_checkout

# The step-only unit tests: atomic publish, the Windows rename name bound and
# the all-or-none miter selection.
if ! cargo test --release --locked -p bikecraft-host -p bikecraft-cli \
    --features bikecraft-core-cli/step,bikecraft-host/step,bikecraft-cli/step --lib --bins \
    > "$logs/rust-step-units.log" 2>&1; then
  tail -50 "$logs/rust-step-units.log" >&2
  echo "Rust STEP unit tests failed. See $logs." >&2
  exit 1
fi
for witness in incomplete_builds_and_existing_destinations_are_preserved \
    windows_rename_name_reserves_a_utf16_terminator miter_selection_is_all_or_none; do
  grep -q "^test .*::$witness \.\.\. ok$" "$logs/rust-step-units.log" || {
    echo "Rust STEP unit witness $witness did not pass. See $logs." >&2
    exit 1
  }
done
grep -E "^test result" "$logs/rust-step-units.log"
check_checkout
# The STEP tasks on cadrum (#365): every study STEP reopened by SolidCraft and FreeCAD,
# every result compared with Python's SolidCraft scripts. Its ignored witness must run.
cad_tasks_witness=gate::solidcraft_freecad_and_python_agree_with_every_task
if ! cargo test --release --locked -p bikecraft-host --features step --test cad_tasks -- --include-ignored --show-output \
    > "$logs/rust-cad-tasks.log" 2>&1 || ! grep -q "^test $cad_tasks_witness \.\.\. ok$" "$logs/rust-cad-tasks.log"; then
  tail -50 "$logs/rust-cad-tasks.log" >&2
  echo "Rust CAD task verification failed. See $logs." >&2
  exit 1
fi
grep -E "^test result|reference volume delta|sections match|measurement matches" "$logs/rust-cad-tasks.log"
check_checkout
export BIKECRAFT_CAD_CLI="$CARGO_TARGET_DIR/release/bikecraft-cli"
native_hash=$(hash_file "$BIKECRAFT_CORE_BINARY")
if [[ "$mode" == full ]]; then
  cli="$BIKECRAFT_CAD_CLI"
  cli_hash=$(hash_file "$cli")
  printf 'cli_path=%s\ncli_sha256=%s\n' "$cli" "$cli_hash" >> "$logs/environment.txt"
fi
printf 'native_path=%s\nnative_sha256=%s\n' "$BIKECRAFT_CORE_BINARY" "$native_hash" >> "$logs/environment.txt"
"$BIKECRAFT_CORE_BINARY" --capabilities > "$logs/native-capabilities.json"

smoke=(
  tests/test_solidcraft_integration.py::test_wheel_assembly_exports_six_separate_bodies
  tests/test_freecad_runtime.py::test_installed_headless_runtime_exports_step_and_returns_json
  tests/test_step_ocp.py::test_step_export_drills_both_stays_at_port_centres
  tests/test_cables.py::test_five_nominal_housings_are_reopened_in_solidcraft_and_step
  tests/test_rust_mcp.py::test_packaged_cad_tools_match_python_solidcraft_fixtures
  tests/test_rust_mcp.py::test_packaged_build_tools_match_python_responses_and_errors
  tests/test_rust_mcp.py::test_packaged_cad_jobs_match_python_solidcraft_fixtures
  tests/test_rust_mcp.py::test_packaged_cad_tasks_match_python_solidcraft_fixtures
)
selection=( "${smoke[@]}" )
if [[ "$mode" == full ]]; then
  selection=( tests )
fi
printf '%s\n' "${selection[@]}" > "$logs/selection.txt"
test_status=0
"$python" -m pytest -v -ra -p no:cacheprovider --basetemp "$logs/pytest-tmp" \
  --junitxml "$logs/results.xml" "${selection[@]}" > "$logs/pytest.log" 2>&1 || test_status=$?
tail -12 "$logs/pytest.log"

check_checkout
if [[ ( "$mode" == full && "$(hash_file "$cli")" != "$cli_hash" ) ||
      "$(hash_file "$BIKECRAFT_CORE_BINARY")" != "$native_hash" ||
      "$(hash_file "$solidcraft")" != "$solidcraft_hash" ]]; then
  echo "A verified executable changed during the run. See $logs." >&2
  exit 2
fi
if [[ "$test_status" != 0 ]]; then
  echo "CAD verification failed. See $logs." >&2
  exit "$test_status"
fi

# Neither mode qualifies if the actual CAD smoke witnesses were skipped.
"$python" - "$logs/results.xml" "${smoke[@]}" <<'PY'
from pathlib import Path
import sys
from xml.etree import ElementTree

cases = ElementTree.parse(Path(sys.argv[1])).findall(".//testcase")
passed = {
    (case.attrib["classname"], case.attrib["name"])
    for case in cases
    if all(case.find(outcome) is None for outcome in ("skipped", "failure", "error"))
}
required = {
    (module.removesuffix(".py").replace("/", "."), name)
    for module, name in (node.split("::", 1) for node in sys.argv[2:])
}
if missing := sorted(required - passed):
    raise SystemExit(f"Required CAD witnesses did not pass: {missing}")
PY

printf '%s\n' "$revision" > "$logs/PASSED"
echo "Verified $revision ($mode). Logs at $logs."
