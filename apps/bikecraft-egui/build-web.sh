#!/bin/sh
# Smoke build of the same shell for the browser into $CARGO_TARGET_DIR/web-dist.
# Needs wasm-bindgen-cli at the version in Cargo.lock (0.2.130).
set -e
cd "$(dirname "$0")"
: "${CARGO_TARGET_DIR:=target}"
cargo build -p bikecraft-egui --bin bikecraft --profile release-wasm --target wasm32-unknown-unknown
rm -rf "$CARGO_TARGET_DIR/web-dist" && mkdir -p "$CARGO_TARGET_DIR/web-dist"
wasm-bindgen --target web --no-typescript --out-dir "$CARGO_TARGET_DIR/web-dist" \
  --out-name bikecraft "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft.wasm"
cp web/index.html "$CARGO_TARGET_DIR/web-dist/"
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os -o "$CARGO_TARGET_DIR/web-dist/opt.wasm" "$CARGO_TARGET_DIR/web-dist/bikecraft_bg.wasm" \
    && mv "$CARGO_TARGET_DIR/web-dist/opt.wasm" "$CARGO_TARGET_DIR/web-dist/bikecraft_bg.wasm"
fi
