#!/bin/bash
# Unsigned development packages from a clean checkout on Linux.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
repo=$(cd "$root/../.." && pwd)
cd "$root"
target=x86_64-pc-windows-gnu
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
name="BikeCraft-$version-windows-x64"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
mkdir -p "$CARGO_TARGET_DIR/macos" "$CARGO_TARGET_DIR/windows"
CARGO_TARGET_DIR=$(realpath "$CARGO_TARGET_DIR")
out="$CARGO_TARGET_DIR/windows"
stage=$(mktemp -d "$out/build.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/BikeCraft"
kit="$app/OCCT"
mkdir -p "$kit"

revision=$(git rev-parse HEAD)
check_snapshot() {
    if [[ $(git rev-parse HEAD) != "$revision" || -n $(git status --porcelain) ]]; then
        echo 'Package from a clean commit so the supplied sources match the executable.' >&2
        exit 1
    fi
}
check_snapshot
unset OCCT_ROOT CADRUM_BUNDLE_RUNTIME
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
# Encoded flags override the per-target ones, so the static-link flags go in with the path remaps.
unset CARGO_ENCODED_RUSTFLAGS
CARGO_ENCODED_RUSTFLAGS=$(RUSTFLAGS='-C link-arg=-static -C link-arg=-Wl,--allow-multiple-definition -C strip=symbols' \
    sh "$repo/scripts/rust-remap-flags.sh")
export CARGO_ENCODED_RUSTFLAGS
export CARGO_PROFILE_RELEASE_LTO=off
cargo build --locked --release --target "$target" -p bikecraft-egui --bin bikecraft
cargo build --manifest-path "$repo/Cargo.toml" --locked --release -p bikecraft-cli --bin bikecraft-cli \
    --features step --target "$target" --target-dir "$CARGO_TARGET_DIR/cli"
check_snapshot
cp "$CARGO_TARGET_DIR/$target/release/bikecraft.exe" "$app/BikeCraft.exe"
cp "$CARGO_TARGET_DIR/cli/$target/release/bikecraft-cli.exe" "$app/bikecraft-cli.exe"
x86_64-w64-mingw32-objdump -p "$app/BikeCraft.exe" "$app/bikecraft-cli.exe" |
    awk '/DLL Name:/{print $3}' | sort -u > "$kit/imports.txt"
if grep -Ei '^(libgcc|libstdc|libwinpthread|libssp|libTK|TK)' "$kit/imports.txt"; then
    echo 'Unexpected non-system DLLs in portable build' >&2
    exit 1
fi

# The prebuilt archive contains only a subset of the source tree. Ship
# upstream source and the exact cadrum patcher (in BikeCraft-source.tar.gz).
cp "$here/../macos/occt-source.sha256" "$kit/"
archive=$(awk '{print $2}' "$kit/occt-source.sha256")
curl -fsSL --retry 2 "https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/$archive" -o "$kit/$archive"
(
    cd "$kit"
    sha256sum -c occt-source.sha256
    tar -xzf "$archive" --strip-components=1 OCCT-8_0_2/{LICENSE_LGPL_21.txt,OCCT_LGPL_EXCEPTION.txt}
    cp "$repo/vendor/cadrum/LICENSE" cadrum-LICENSE.txt
    grep 'x86_64_pc_windows_gnu.tar.xz$' "$repo/vendor/cadrum/occt-prebuilt.sha256" > occt-prebuilt.sha256
    { rustc -vV; x86_64-w64-mingw32-g++ --version; } > build-inputs.txt
)
# The shared application-source helper uses a scratch directory under target/macos.
source "$here/../macos/relink-kit.sh"
stage_application_source "$kit" "$revision"
stage_notices "$app"
docs="${TOOLCHAIN_DOCS:-/usr/share/doc}"
cp "$docs/mingw-w64-common/copyright" "$app/MinGW-w64.txt"
cp "$docs/gcc-mingw-w64-base/copyright" "$app/GCC.txt"

# Future Authenticode hook: sign BikeCraft.exe here, then the finished installer.
cd "$stage"
zip -q -r -n .gz "$name.zip" BikeCraft
if command -v makensis >/dev/null; then
    # Delete only the shipped files on uninstall, preserving user projects.
    for file in BikeCraft/* BikeCraft/OCCT/*; do
        if [[ -f $file ]]; then
            path=${file#BikeCraft/}
            printf 'Delete "$INSTDIR\\%s"\n' "${path//\//\\}"
        fi
    done > remove.nsh
    makensis -V2 -NOCD -DVERSION="$version" -DOUTPUT="$name-setup.exe" -DICON="$here/../icon/bikecraft.ico" \
        "$here/installer.nsi"
fi
unzip -q "$name.zip" -d "$stage/check"
test -f "$stage/check/BikeCraft/BikeCraft.exe"
test -f "$stage/check/BikeCraft/bikecraft-cli.exe"
if command -v wine >/dev/null; then
    BIKECRAFT_PACKAGE_ROOT="$stage/check/BikeCraft" BIKECRAFT_PACKAGE_VERSION="$version" \
        "${BIKECRAFT_PACKAGE_PYTHON:-python3}" -m pytest -q -p no:cacheprovider \
        "$repo/tests/test_egui_release_gate.py::test_packaged_cli_mcp"
fi

mv "$name"* "$out/"
echo "Packages in $out"
