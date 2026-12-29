# Relink BikeCraft against a modified Open CASCADE Technology

Copy the contents of `usr/share/doc/bikecraft/OCCT` from the Debian package
or the AppImage's extracted AppDir to a writable directory. Use Linux x86_64
with a C/C++ toolchain, CMake, Ninja and the pinned Rust toolchain. The
`build-inputs-x86_64-unknown-linux-gnu.txt` file records the original build
inputs. The archives include the patched OCCT 8.0.2 tree and the corresponding
BikeCraft source with locked Cargo dependencies and source replacement files.

```sh
kit="$PWD"
mkdir bikecraft-source occt-edit
tar -xzf "$kit/BikeCraft-source.tar.gz" -C bikecraft-source
tar -xzf "$kit/OCCT-source.tar.gz" -C occt-edit
```

Edit files in `occt-edit/OCCT-8_0_2`, then repack the tree and build the Linux
launcher. Use a fresh `OCCT_ROOT` and Cargo target directory for each modified
build.

```sh
tar -czf "$kit/OCCT-modified.tar.gz" -C "$kit/occt-edit" OCCT-8_0_2
cd "$kit/bikecraft-source/apps/bikecraft-egui"
target=x86_64-unknown-linux-gnu
CADRUM_SOURCE_URL="file://$kit/OCCT-modified.tar.gz" CADRUM_SOURCE_PATCHED=1 \
OCCT_ROOT="$kit/occt-relinked" CARGO_TARGET_DIR="$kit/target-relinked" \
CMAKE_GENERATOR=Ninja CARGO_BUILD_JOBS=4 CMAKE_BUILD_PARALLEL_LEVEL=4 \
  cargo build --offline --locked --release --features linux-package --target "$target" \
    -p bikecraft-egui --bin bikecraft-linux
OCCT_ROOT="$kit/occt-relinked" \
  cargo build --manifest-path "$kit/bikecraft-source/Cargo.toml" --offline --locked --release \
    -p bikecraft-cli --bin bikecraft-cli --features step-source --target "$target" --target-dir "$kit/target-relinked/cli"
```

If you have an ABI-compatible OCCT installation in the layout used by
cadrum, point `OCCT_ROOT` to it and omit `CADRUM_SOURCE_URL` and
`CADRUM_SOURCE_PATCHED`. Copy the resulting
`target-relinked/<target>/release/bikecraft-linux` to `usr/bin/bikecraft`
and `target-relinked/cli/<target>/release/bikecraft-cli` to `usr/bin/bikecraft-cli`
in a writable extracted package. Run the app, open a project and export a STEP
file to exercise the rebuilt library.
