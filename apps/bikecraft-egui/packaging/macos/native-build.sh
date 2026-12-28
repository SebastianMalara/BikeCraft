# Sourced by build-app.sh. Run from the egui workspace with an absolute
# CARGO_TARGET_DIR and the macOS toolchain on PATH.
prepare_occt() {
  target="$1"
  archive_dir="$CARGO_TARGET_DIR/occt-source"
  archive_name="$(awk '{print $2}' "$here/occt-source.sha256")"
  archive="$archive_dir/$archive_name"
  mkdir -p "$archive_dir"
  if [ ! -f "$archive" ]; then
    download="$(mktemp -d "$archive_dir/download.XXXXXX")"
    (
      trap 'rm -rf "$download"' EXIT
      trap 'exit 1' HUP INT TERM
      curl --fail --location --retry 2 \
        "https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/$archive_name" \
        -o "$download/$archive_name" || exit 1
      (cd "$download" && shasum -a 256 -c "$here/occt-source.sha256") || exit 1
      mv "$download/$archive_name" "$archive"
    ) || return 1
  fi
  (cd "$archive_dir" && shasum -a 256 -c "$here/occt-source.sha256") || return 1

  # Fingerprint source, patch/build recipe, compiler, SDK and target options.
  CC="$(xcrun --find clang)"
  CXX="$(xcrun --find clang++)"
  SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
  export CC CXX SDKROOT
  # Match LSMinimumSystemVersion in Info.plist for both C++ and Rust.
  export MACOSX_DEPLOYMENT_TARGET=11.0
  unset CADRUM_BUNDLE_RUNTIME CADRUM_SOURCE_PATCHED
  export CADRUM_SOURCE_URL="file://$archive"
  # Stage metadata privately so simultaneous invocations cannot mix keys.
  cache_key="$(
    set -e
    inputs="$(mktemp "$archive_dir/inputs.XXXXXX")"
    trap 'rm -f "$inputs"' EXIT
    trap 'exit 1' HUP INT TERM
    {
      printf 'Target: %s\nSDK: %s\n' "$target" "$SDKROOT"
      xcrun --sdk macosx --show-sdk-build-version
      printf 'CC: %s\nCXX: %s\n' "$CC" "$CXX"
      "$CC" --version
      rustc -vV
      cmake --version
      env | LC_ALL=C sort | awk -F = '$1 ~ /^(CMAKE_|CARGO_TARGET_|CFLAGS|CXXFLAGS|CC_|CXX_|RUSTFLAGS$|CARGO_ENCODED_RUSTFLAGS$|MACOSX_DEPLOYMENT_TARGET$)/ && $1 != "CARGO_TARGET_DIR"'
      shasum -a 256 "$here/occt-source.sha256" "$root/Cargo.lock" \
        "$repo/vendor/cadrum/Cargo.toml" "$repo/vendor/cadrum/build.rs" \
        "$repo/vendor/cadrum/patches/"*.patch | awk '{print $1}'
    } > "$inputs"
    digest="$(shasum -a 256 "$inputs" | awk '{print $1}')"
    mv "$inputs" "$archive_dir/$target-$digest.txt"
    printf '%s\n' "$digest"
  )"
  build_inputs="$archive_dir/$target-$cache_key.txt"
  OCCT_ROOT="$archive_dir/$target-$cache_key"
  export OCCT_ROOT
  printf 'OCCT_ROOT=%s\n' "$OCCT_ROOT"
}

build_native() {
  prepare_occt "$1"
  # Keep checkout, registry and toolchain paths out of the executable (not in the OCCT key).
  CARGO_ENCODED_RUSTFLAGS="$(sh "$repo/scripts/rust-remap-flags.sh")" \
    cargo build --locked -p bikecraft-egui --bin bikecraft --release --features step-source --target "$target"
}

build_cli() {
  # Use a separate target dir since the app and CLI both build a bikecraft binary.
  CARGO_ENCODED_RUSTFLAGS="$(sh "$repo/scripts/rust-remap-flags.sh")" \
    cargo build --manifest-path "$repo/Cargo.toml" --locked --release \
      -p bikecraft-cli --features step-source --target "$1" --target-dir "$CARGO_TARGET_DIR/cli"
}
