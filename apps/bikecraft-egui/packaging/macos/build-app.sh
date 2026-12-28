#!/bin/sh
# Builds an ad-hoc signed BikeCraft.app in $CARGO_TARGET_DIR/macos, with an optional DMG.
# Needs: Xcode command line tools (iconutil), rsvg-convert (brew install librsvg) for the icon.
# Usage: packaging/macos/build-app.sh [--dmg | --universal | --verify-step]
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
repo="$(cd "$root/../.." && pwd)"
cd "$root"
: "${CARGO_TARGET_DIR:=$root/target}"
mkdir -p "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR="$(cd "$CARGO_TARGET_DIR" && pwd)"
export CARGO_TARGET_DIR
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
export CMAKE_BUILD_PARALLEL_LEVEL="${CMAKE_BUILD_PARALLEL_LEVEL:-$CARGO_BUILD_JOBS}"
. "$here/native-build.sh"

case "$#:${1:-}" in
  0:|1:--dmg|1:--universal|1:--verify-step) ;;
  *) echo "Usage: $0 [--dmg | --universal | --verify-step]" >&2; exit 2 ;;
esac
host="$(rustc -vV | sed -n 's/^host: //p')"
case "$host" in
  aarch64-apple-darwin) arch=arm64 ;;
  x86_64-apple-darwin) arch=x86_64 ;;
  *) echo "macOS Rust toolchain required, found $host" >&2; exit 2 ;;
esac

if [ "${1:-}" = "--verify-step" ]; then
  build_native "$host"
  cargo test --locked -p bikecraft-egui --release --features step-source --target "$host" --test genera
  exit
fi

revision="$(git -C "$repo" rev-parse HEAD)"
check_source_snapshot() {
  if [ "$(git -C "$repo" rev-parse HEAD)" != "$revision" ] ||
     [ -n "$(git -C "$repo" status --porcelain)" ]; then
    echo "Package from a clean commit so the corresponding source matches the binary." >&2
    exit 1
  fi
}
check_source_snapshot
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
mkdir -p "$CARGO_TARGET_DIR/macos"
staging="$(mktemp -d "$CARGO_TARGET_DIR/macos/bundle.XXXXXX")"
trap 'rm -rf "$staging"' EXIT
trap 'exit 1' HUP INT TERM
payload="$staging/payload"
app="$payload/BikeCraft.app"
resources="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$resources"
. "$here/relink-kit.sh"

if [ "${1:-}" = "--universal" ]; then
  rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
  build_native aarch64-apple-darwin
  build_cli aarch64-apple-darwin
  stage_occt_source "$resources/OCCT"
  build_native x86_64-apple-darwin
  build_cli x86_64-apple-darwin
  stage_occt_source "$resources/OCCT"
  bin="$staging/bikecraft-universal"
  lipo -create -output "$bin" \
    "$CARGO_TARGET_DIR/aarch64-apple-darwin/release/bikecraft" "$CARGO_TARGET_DIR/x86_64-apple-darwin/release/bikecraft"
  cli="$staging/bikecraft-cli-universal"
  lipo -create -output "$cli" \
    "$CARGO_TARGET_DIR/cli/aarch64-apple-darwin/release/bikecraft-cli" "$CARGO_TARGET_DIR/cli/x86_64-apple-darwin/release/bikecraft-cli"
else
  build_native "$host"
  build_cli "$host"
  stage_occt_source "$resources/OCCT"
  bin="$CARGO_TARGET_DIR/$host/release/bikecraft"
  cli="$CARGO_TARGET_DIR/cli/$host/release/bikecraft-cli"
fi
check_source_snapshot
stage_application_source "$resources/OCCT" "$revision"
stage_notices "$resources"
cp "$bin" "$app/Contents/MacOS/BikeCraft"
cp "$cli" "$app/Contents/MacOS/bikecraft-cli"
strip -x "$app/Contents/MacOS/BikeCraft" 2>/dev/null || true
strip -x "$app/Contents/MacOS/bikecraft-cli" 2>/dev/null || true
sed "s/@VERSION@/$version/g" "$here/Info.plist" > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"

sh "$here/../icon/build-icons.sh" icns "$resources/BikeCraft.icns"

# Developer ID signing and notarization hook. See README.md in this directory.
package_bundle() {
  # The linker can leave an ad-hoc signature on the staged executable.
  if codesign -d "$app/Contents/MacOS/BikeCraft" 2>/dev/null; then
    codesign --remove-signature "$app/Contents/MacOS/BikeCraft"
  fi
  codesign --force --sign - "$app/Contents/MacOS/bikecraft-cli"
  codesign --sign - "$app"
  codesign --verify --deep --strict "$app"
  if [ -n "$dmg_name" ]; then
    ln -s /Applications "$payload/Applications"
    hdiutil create -fs HFS+ -format UDZO -volname BikeCraft \
      -srcfolder "$payload" "$staging/$dmg_name"
  fi
}

dmg_name=
if [ "${1:-}" = "--dmg" ]; then
  dmg_name="BikeCraft-$version-macos-$arch.dmg"
fi
verify_package() (
  package_root="$payload"
  if [ -n "$dmg_name" ]; then
    mount="$(mktemp -d /private/tmp/bikecraft-package.XXXXXX)"
    if ! hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$staging/$dmg_name"; then
      rmdir "$mount"
      exit 1
    fi
    trap 'hdiutil detach "$mount" >/dev/null && rmdir "$mount"' EXIT
    package_root="$mount"
  fi
  BIKECRAFT_PACKAGE_ROOT="$package_root" "${BIKECRAFT_PACKAGE_PYTHON:-python3}" \
    -m pytest -q -p no:cacheprovider "$repo/tests/test_egui_release_gate.py::test_packaged_cli_mcp"
)

touch "$app"
package_bundle
verify_package
destination="$CARGO_TARGET_DIR/macos/BikeCraft.app"
rm -rf "$destination"
mv "$app" "$destination"
echo "$destination ($(du -sh "$destination" | cut -f1))"
if [ -n "$dmg_name" ]; then
  dmg="$CARGO_TARGET_DIR/macos/$dmg_name"
  mv -f "$staging/$dmg_name" "$dmg"
  echo "$dmg ($(du -sh "$dmg" | cut -f1))"
fi
