#!/usr/bin/env bash
# Verify the Rust workspaces and the Online production bundle from a clean commit.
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

revision=$(git rev-parse HEAD)
python=${BIKECRAFT_PYTHON:-python3}
mkdir -p build/local-verification
logs=$(mktemp -d "$PWD/build/local-verification/${revision:0:12}.XXXXXX")
echo "Verifying $revision. Logs at $logs"

{
  cargo +1.93.0 fmt --all -- --check
  cargo +1.93.0 clippy --workspace --all-targets --locked -- -D warnings
  cargo +1.93.0 test --workspace --locked
  cargo +1.93.0 build -p bikecraft-core --lib --target wasm32-unknown-unknown --locked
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
BIKECRAFT_UX_ARTIFACTS="$logs/egui-ux" "$python" scripts/release_online.py \
  --no-deploy --expect-commit "$revision" 2>&1 | tee "$logs/online-stage.log"

if [[ "$(git rev-parse HEAD)" != "$revision" || -n "$(git status --porcelain)" ]]; then
  echo "The checkout changed during verification. See $logs." >&2
  exit 1
fi
printf '%s\n' "$revision" > "$logs/PASSED"
echo "Verified $revision. Logs at $logs."
