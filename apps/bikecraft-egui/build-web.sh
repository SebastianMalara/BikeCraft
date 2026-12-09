#!/bin/sh
# Builds the same shell for the browser into $CARGO_TARGET_DIR/web-dist.
# Needs wasm-bindgen-cli at the version in Cargo.lock (0.2.130); runs wasm-opt
# (binaryen) when it is installed and writes .gz/.br copies for a static host.
# BIKECRAFT_NO_WASM_OPT=1 skips wasm-opt (to compare sizes).
set -e
cd "$(dirname "$0")"
: "${CARGO_TARGET_DIR:=target}"
out="$CARGO_TARGET_DIR/web-dist"
cargo build -p bikecraft-egui --bin bikecraft --profile release-wasm --target wasm32-unknown-unknown
rm -rf "$out" && mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  --out-name bikecraft "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft.wasm"
cp web/index.html "$out/"
# The wasm embeds Italian and English; the other languages are fetched next to the page
# when the user picks one: the shell tables (shell*.json, all languages, fetched once)
# and that language's Studio table (studio.<code>.json). See app/src/i18n.rs.
mkdir -p "$out/i18n"
for l in de es fr pt; do cp "app/assets/i18n/studio.$l.json" "$out/i18n/"; done
cp app/assets/i18n/shell*.json "$out/i18n/"
wasm="$out/bikecraft_bg.wasm"
if [ -z "$BIKECRAFT_NO_WASM_OPT" ] && command -v wasm-opt >/dev/null; then
  # The features rustc enables by default for wasm32-unknown-unknown.
  wasm-opt -Oz --strip-debug --strip-producers \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    -o "$out/opt.wasm" "$wasm"
  mv "$out/opt.wasm" "$wasm"
fi
for f in "$wasm" "$out/bikecraft.js" "$out"/i18n/*.json; do
  gzip -9 -k -f "$f"
  if command -v brotli >/dev/null; then brotli -f -q 11 -k "$f"; fi
done
raw=$(wc -c < "$wasm"); gz=$(wc -c < "$wasm.gz")
br=$( [ -f "$wasm.br" ] && wc -c < "$wasm.br" || echo -)
echo "wasm: $raw bytes, gzip $gz, brotli $br"
