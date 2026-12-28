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

packages=(-p bikecraft-core-cli)
if [[ "$mode" == full ]]; then
  packages+=(-p bikecraft-cli)
fi
if ! cargo build --release --locked "${packages[@]}" --features bikecraft-core-cli/step > "$logs/rust.log" 2>&1; then
  tail -50 "$logs/rust.log" >&2
  echo "Exact native build failed. See $logs." >&2
  exit 1
fi
check_checkout
native_hash=$(hash_file "$BIKECRAFT_CORE_BINARY")
if [[ "$mode" == full ]]; then
  cli="$CARGO_TARGET_DIR/release/bikecraft"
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
