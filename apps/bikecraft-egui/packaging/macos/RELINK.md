# Relink BikeCraft against a modified Open CASCADE Technology

Copy the contents of `BikeCraft.app/Contents/Resources/OCCT` to a writable
working directory. Use a macOS machine with the Xcode command line tools,
CMake, and the Rust toolchain and target shown in
`build-inputs-<target>.txt`. The app uses Rust 1.100.0. For a universal bundle,
build once per listed target and combine the binaries with `lipo -create`.

```sh
kit="$PWD"
mkdir bikecraft-source occt-edit
tar -xzf "$kit/BikeCraft-source.tar.gz" -C bikecraft-source
tar -xzf "$kit/OCCT-source.tar.gz" -C occt-edit
```

Edit files inside `occt-edit/OCCT-8_0_2`. This is the complete patched source
tree, including the cadrum patches and generated stubs. Repack it and
build the app. Use a fresh `occt-relinked` and Cargo target directory for
each modified build and target.

```sh
tar -czf "$kit/OCCT-modified.tar.gz" -C "$kit/occt-edit" OCCT-8_0_2
cd "$kit/bikecraft-source/apps/bikecraft-egui"
target=aarch64-apple-darwin # use x86_64-apple-darwin for the Intel slice
CC="$(xcrun --find clang)" CXX="$(xcrun --find clang++)" \
SDKROOT="$(xcrun --sdk macosx --show-sdk-path)" MACOSX_DEPLOYMENT_TARGET=11.0 \
CADRUM_SOURCE_URL="file://$kit/OCCT-modified.tar.gz" CADRUM_SOURCE_PATCHED=1 \
OCCT_ROOT="$kit/occt-relinked-$target" CARGO_TARGET_DIR="$kit/target-relinked" \
CARGO_BUILD_JOBS=3 CMAKE_BUILD_PARALLEL_LEVEL=3 \
  cargo build --offline --locked --release --features step-source --target "$target" \
    -p bikecraft-egui --bin bikecraft
MACOSX_DEPLOYMENT_TARGET=11.0 OCCT_ROOT="$kit/occt-relinked-$target" \
  cargo build --manifest-path "$kit/bikecraft-source/Cargo.toml" --offline --locked --release \
    -p bikecraft-cli --bin bikecraft-cli --features step-source --target "$target" --target-dir "$kit/target-relinked/cli"
```

If you already built an ABI-compatible OCCT using the same cadrum install
layout, set `OCCT_ROOT` to that install and omit `CADRUM_SOURCE_URL` and
`CADRUM_SOURCE_PATCHED`. The app will link the libraries in that install.

Copy `target-relinked/<target>/release/bikecraft` to `Contents/MacOS/BikeCraft`
and `target-relinked/cli/<target>/release/bikecraft-cli` to `Contents/MacOS/bikecraft-cli`
in a writable copy of the app bundle. Sign `Contents/MacOS/bikecraft-cli` locally
with `codesign --force --sign -`, then sign the app bundle the same way.
Open a model and export a STEP to exercise your rebuilt library.
