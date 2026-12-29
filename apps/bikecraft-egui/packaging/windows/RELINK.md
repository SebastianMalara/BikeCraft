# Relink BikeCraft for Windows x64

Copy this OCCT folder to a writable Linux directory. Use the Rust and
MinGW-w64 POSIX versions in build-inputs.txt, the x86_64-pc-windows-gnu
Rust target, CMake and Ninja. Start in the copied directory.

```sh
kit=$PWD
sha256sum -c occt-source.sha256
mkdir bikecraft-source
tar xzf BikeCraft-source.tar.gz -C bikecraft-source
tar xzf V8_0_2.tar.gz
```

Edit OCCT-8_0_2, then repack it. The source build applies the patches and
generates stubs using bikecraft-source/vendor/cadrum/build.rs. To change
those steps, edit that file or its patches directory. Use fresh Cargo and
OCCT directories for every modified build.

```sh
tar czf OCCT-modified.tar.gz OCCT-8_0_2
cd bikecraft-source/apps/bikecraft-egui
export CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc
export CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS='-C link-arg=-static -C link-arg=-Wl,--allow-multiple-definition -C strip=symbols'
export CARGO_PROFILE_RELEASE_LTO=off CMAKE_GENERATOR=Ninja
export CARGO_TARGET_DIR="$kit/target-relinked" OCCT_ROOT="$kit/occt-relinked"
export CADRUM_SOURCE_URL="file://$kit/OCCT-modified.tar.gz"
unset CADRUM_SOURCE_PATCHED CADRUM_BUNDLE_RUNTIME
cargo build --offline --locked --release --features step-source \
  --target x86_64-pc-windows-gnu -p bikecraft-egui --bin bikecraft
cargo build --manifest-path "$kit/bikecraft-source/Cargo.toml" --offline --locked --release \
  -p bikecraft-cli --bin bikecraft-cli --features step-source --target x86_64-pc-windows-gnu --target-dir "$kit/target-relinked/cli"
```

Replace `BikeCraft.exe` in a writable copy of the portable folder with
`target-relinked/x86_64-pc-windows-gnu/release/bikecraft.exe` and `bikecraft-cli.exe`
with `target-relinked/cli/x86_64-pc-windows-gnu/release/bikecraft-cli.exe`. Open a frame
and export a STEP to exercise your rebuilt library.
