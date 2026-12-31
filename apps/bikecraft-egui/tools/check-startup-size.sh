#!/bin/sh
# Fail when the startup module is over the Online budget: the brotli copy of
# bikecraft_bg.wasm that build-web.sh writes, against 4 300 000 bytes (README,
# Measurements). Usage: tools/check-startup-size.sh [web-dist]
set -e
cd "$(dirname "$0")/.."
dist="${1:-${CARGO_TARGET_DIR:-target}/web-dist}"
budget=4300000
br="$dist/bikecraft_bg.wasm.br"
[ -f "$br" ] || { echo "check-startup-size.sh: $br is missing (build-web.sh needs brotli)" >&2; exit 1; }
# What left the startup module for the late one: the very file the snippet names, and the
# compressed copy of that file.
name=$(cat "$dist"/snippets/*/*.js 2>/dev/null | grep -o 'parts/drive_config_v1\.[0-9a-f]*\.json' | head -1)
{ [ -n "$name" ] && [ -f "$dist/$name" ] && brotli -dc "$dist/$name.br" 2>/dev/null | cmp -s - "$dist/$name"; } ||
  { echo "check-startup-size.sh: the drivetrain data the snippet names (${name:-none}) or its .br copy is missing or different" >&2; exit 1; }
size=$(wc -c < "$br" | tr -d ' ')
if [ "$size" -gt "$budget" ]; then
  echo "check-startup-size.sh: startup wasm is $size bytes brotli, $((size - budget)) over the $budget-byte budget" >&2
  exit 1
fi
echo "startup wasm: $size bytes brotli, $((budget - size)) under the $budget-byte budget"
