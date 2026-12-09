#!/bin/sh
# Build the web edition into $CARGO_TARGET_DIR/web-dist (needs wasm-bindgen-cli 0.2.130, same as Cargo.lock).
set -e
cd "$(dirname "$0")"
: "${CARGO_TARGET_DIR:=target}"
cargo build --profile release-wasm --target wasm32-unknown-unknown
rm -rf "$CARGO_TARGET_DIR/web-dist" && mkdir -p "$CARGO_TARGET_DIR/web-dist"
wasm-bindgen --target web --no-typescript --out-dir "$CARGO_TARGET_DIR/web-dist" \
  --out-name bikecraft_egui_proto "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release-wasm/bikecraft-egui-proto.wasm"
cp web/index.html "$CARGO_TARGET_DIR/web-dist/"
if command -v wasm-opt >/dev/null; then
  wasm-opt -Os -o "$CARGO_TARGET_DIR/web-dist/opt.wasm" "$CARGO_TARGET_DIR/web-dist/bikecraft_egui_proto_bg.wasm" \
    && mv "$CARGO_TARGET_DIR/web-dist/opt.wasm" "$CARGO_TARGET_DIR/web-dist/bikecraft_egui_proto_bg.wasm"
fi
