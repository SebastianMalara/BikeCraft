#!/bin/sh
# Builds the same shell for the browser into $CARGO_TARGET_DIR/web-dist.
# Needs wasm-bindgen-cli at the version in Cargo.lock (0.2.130); runs wasm-opt
# (binaryen) when it is installed and writes .gz/.br copies for a static host.
# Without wasm-opt the module is much larger: it warns, and fails when
# BIKECRAFT_REQUIRE_WASM_OPT=1 (the release gate, scripts/verify-local.sh).
# BIKECRAFT_NO_WASM_OPT=1 skips wasm-opt (to compare sizes).
# U5: the file encoders build as a second module (export-wasm) that
# export-worker.js loads on the first export, into export/; the DejaVu faces
# they and the Disegno sheet display share go to fonts/.
set -e
cd "$(dirname "$0")"
if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && ! command -v wasm-opt >/dev/null; then
  echo "build-web.sh: WARNING: wasm-opt (binaryen) is not installed; the modules are NOT optimised and much larger. Do not publish this build." >&2
  [ -z "$BIKECRAFT_REQUIRE_WASM_OPT" ] || { echo "build-web.sh: BIKECRAFT_REQUIRE_WASM_OPT is set; stopping." >&2; exit 1; }
fi
: "${CARGO_TARGET_DIR:=target}"
out="$CARGO_TARGET_DIR/web-dist"
# Cargo's JSON messages name the build script's OUT_DIR, where build.rs writes the
# language files fetched on demand (web-i18n/lang.<code>.json).
msgs=$(mktemp)
cargo build --locked -p bikecraft-egui --bin bikecraft --profile release-wasm --target wasm32-unknown-unknown \
  --message-format=json-render-diagnostics > "$msgs"
gen=$(sed -n 's/.*"reason":"build-script-executed".*#bikecraft-egui@[^"]*".*"out_dir":"\([^"]*\)".*/\1/p' "$msgs" | tail -1)
rm -f "$msgs"
# Built on its own so its features (no embedded fonts) stay apart from the app's.
cargo build --locked -p bikecraft-export-wasm --lib --profile release-wasm --target wasm32-unknown-unknown
[ -d "$gen/web-i18n" ] || { echo "build-web.sh: no web-i18n in the build output ($gen)" >&2; exit 1; }
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  --out-name bikecraft "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft.wasm"
wasm-bindgen --target web --no-typescript --out-dir "$out/export" \
  --out-name bikecraft_export "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft_export_wasm.wasm"
cp web/index.html web/export-worker.js web/a11y-bridge.js "$out/"
# The component catalogue stays out of the startup module: index.html fetches it
# beside the module while the module downloads (app/src/engine.rs).
cp ../../src/bikecraft/data/catalog.json "$out/"
mkdir -p "$out/fonts"
cp app/assets/fonts/DejaVuSans-subset.ttf ../../crates/bikecraft-sheet-pdf/assets/DejaVuSans.ttf ../../crates/bikecraft-sheet-pdf/assets/DejaVuSansMono.ttf "$out/fonts/"
# One file per language, i18n/lang.<code>.json (merged shell table and Studio's
# table): the page fetches the active one at start, the others on demand. See
# app/src/i18n.rs.
mkdir -p "$out/i18n"
cp "$gen"/web-i18n/lang.*.json "$out/i18n/"
wasm="$out/bikecraft_bg.wasm"
export_wasm="$out/export/bikecraft_export_bg.wasm"
if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && command -v wasm-opt >/dev/null; then
  optimize() {
    module="$1"
    shift
    # The features rustc enables by default for wasm32-unknown-unknown.
    wasm-opt -Oz "$@" --strip-debug --strip-producers \
      --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
      --enable-mutable-globals --enable-reference-types --enable-multivalue \
      -o "$out/opt.wasm" "$module"
    mv "$out/opt.wasm" "$module"
  }
  # Iterate the size passes on the module downloaded at startup.
  optimize "$wasm" --converge
  optimize "$export_wasm"
fi
for f in "$wasm" "$out/bikecraft.js" "$out/catalog.json" "$out"/i18n/*.json "$export_wasm" "$out/export/bikecraft_export.js" \
  "$out/export-worker.js" "$out/a11y-bridge.js" "$out"/fonts/*.ttf "$out"/snippets/*/*.js; do
  [ -f "$f" ] || continue
  gzip -9 -k -f "$f"
  if command -v brotli >/dev/null; then brotli -f -q 11 -k "$f"; fi
done
raw=$(wc -c < "$wasm"); gz=$(wc -c < "$wasm.gz")
br=$( [ -f "$wasm.br" ] && wc -c < "$wasm.br" || echo -)
echo "wasm: $raw bytes, gzip $gz, brotli $br"
size() { [ -f "$1.br" ] && wc -c < "$1.br" || echo -; }
echo "export wasm: $(wc -c < "$export_wasm") bytes, brotli $(size "$export_wasm")"
echo "fonts: brotli $(size "$out/fonts/DejaVuSans.ttf") + $(size "$out/fonts/DejaVuSansMono.ttf")"
echo "catalog: brotli $(size "$out/catalog.json"); English texts: brotli $(size "$out/i18n/lang.en.json")"
