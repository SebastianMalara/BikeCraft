#!/bin/sh
# Builds an unsigned BikeCraft.app for macOS into $CARGO_TARGET_DIR/macos/BikeCraft.app.
# Needs: Xcode command line tools (iconutil), rsvg-convert (brew install librsvg) for the icon.
# Usage: packaging/macos/build-app.sh [--universal]
set -e
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
cd "$root"
: "${CARGO_TARGET_DIR:=$root/target}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

if [ "$1" = "--universal" ]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  cargo build -p bikecraft-egui --bin bikecraft --release --target aarch64-apple-darwin
  cargo build -p bikecraft-egui --bin bikecraft --release --target x86_64-apple-darwin
  bin="$CARGO_TARGET_DIR/macos/bikecraft-universal"
  mkdir -p "$CARGO_TARGET_DIR/macos"
  lipo -create -output "$bin" \
    "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/bikecraft" "$CARGO_TARGET_DIR/x86_64-apple-darwin/release/bikecraft"
else
  cargo build -p bikecraft-egui --bin bikecraft --release
  bin="$CARGO_TARGET_DIR/release/bikecraft"
fi

app="$CARGO_TARGET_DIR/macos/BikeCraft.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/BikeCraft"
strip -x "$app/Contents/MacOS/BikeCraft" 2>/dev/null || true
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"

# Placeholder icon from icon.svg.
set_dir="$CARGO_TARGET_DIR/macos/BikeCraft.iconset"
rm -rf "$set_dir" && mkdir -p "$set_dir"
for s in 16 32 128 256 512; do
  rsvg-convert -w $s -h $s "$here/icon.svg" -o "$set_dir/icon_${s}x${s}.png"
  rsvg-convert -w $((s * 2)) -h $((s * 2)) "$here/icon.svg" -o "$set_dir/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$set_dir" -o "$app/Contents/Resources/BikeCraft.icns"
rm -rf "$set_dir"

# Unsigned on purpose; an ad-hoc signature only keeps Apple Silicon from refusing to start it.
codesign --force --sign - "$app" >/dev/null 2>&1 || true
touch "$app"
echo "$app ($(du -sh "$app" | cut -f1))"
