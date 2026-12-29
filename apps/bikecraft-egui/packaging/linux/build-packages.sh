#!/bin/bash
# Build unsigned amd64 packages from a clean checkout.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
workspace=$(cd "$here/../.." && pwd)
repo=$(cd "$workspace/../.." && pwd)
macos="$here/../macos"
target=x86_64-unknown-linux-gnu
cd "$workspace"

if [[ $# != 1 || $(rustc -vV | sed -n 's/^host: //p') != "$target" ]]; then
    echo "Usage on x86_64 Linux: $0 OUTPUT_DIRECTORY" >&2
    exit 2
fi
: "${APPIMAGE_RUNTIME:?Set APPIMAGE_RUNTIME to the x86_64 type 2 runtime file}"
appimagetool=$(command -v "${APPIMAGETOOL:-appimagetool}")
runtime=$(realpath -e "$APPIMAGE_RUNTIME")
work=${BIKECRAFT_BUILD_DIR:-"$workspace/target/linux-package"}
mkdir -p "$work/occt-source" "$1"
work=$(realpath "$work")
output=$(realpath "$1")
export CARGO_TARGET_DIR="$work/target"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-4}
export CMAKE_BUILD_PARALLEL_LEVEL=${CMAKE_BUILD_PARALLEL_LEVEL:-$CARGO_BUILD_JOBS}
export CMAKE_GENERATOR=${CMAKE_GENERATOR:-Ninja}

exec 9>"$work/build.lock"
flock 9
revision=$(git rev-parse HEAD)
check_checkout() {
    if [[ $(git rev-parse HEAD) != "$revision" || -n $(git status --porcelain) ]]; then
        echo "Build from a clean commit so the bundled sources match the binary." >&2
        exit 1
    fi
}
check_checkout
stage=$(mktemp -d "$output/.bikecraft.XXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM

# Reuse the pinned upstream source used by the macOS packages.
archive_name=$(awk '{print $2}' "$macos/occt-source.sha256")
archive_dir="$work/occt-source"
archive="$archive_dir/$archive_name"
if [[ ! -f $archive ]]; then
    mkdir "$stage/download"
    curl --fail --location --retry 2 \
        "https://github.com/Open-Cascade-SAS/OCCT/archive/refs/tags/$archive_name" \
        -o "$stage/download/$archive_name"
    (cd "$stage/download" && sha256sum --check "$macos/occt-source.sha256")
    mv "$stage/download/$archive_name" "$archive"
fi
(cd "$archive_dir" && sha256sum --check "$macos/occt-source.sha256")

unset CADRUM_BUNDLE_RUNTIME CADRUM_SOURCE_PATCHED
export CADRUM_SOURCE_URL="file://$archive"
inputs="$stage/build-inputs-$target.txt"
{
    rustc -vV
    cmake --version
    "${CC_x86_64_unknown_linux_gnu:-${CC:-cc}}" --version
    "${CXX_x86_64_unknown_linux_gnu:-${CXX:-c++}}" --version
    getconf GNU_LIBC_VERSION
    env | LC_ALL=C sort | awk -F = '$1 ~ /^(CMAKE_|CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_|CC$|CC_|CXX$|CXX_|AR$|AR_|CFLAGS|CXXFLAGS|RUSTFLAGS$|CARGO_ENCODED_RUSTFLAGS$)/'
    (cd "$repo" && sha256sum apps/bikecraft-egui/{Cargo.lock,packaging/macos/occt-source.sha256} \
        vendor/cadrum/{Cargo.toml,build.rs,patches/*.patch})
} > "$inputs"
fingerprint=$(sha256sum "$inputs" | cut -d ' ' -f1)
export OCCT_ROOT="$archive_dir/$fingerprint"

# Keep checkout, registry and toolchain paths out of the executable (not in the OCCT key).
CARGO_ENCODED_RUSTFLAGS="$(sh "$repo/scripts/rust-remap-flags.sh")" \
    cargo build --locked --release --features linux-package --target "$target" -p bikecraft-egui --bin bikecraft-linux
CARGO_ENCODED_RUSTFLAGS="$(sh "$repo/scripts/rust-remap-flags.sh")" \
    cargo build --manifest-path "$repo/Cargo.toml" --locked --release \
        -p bikecraft-cli --bin bikecraft-cli --features step-source --target "$target" --target-dir "$CARGO_TARGET_DIR/cli"
check_checkout

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
package="$stage/BikeCraft.AppDir"
binary="$package/usr/bin/bikecraft"
cli="$package/usr/bin/bikecraft-cli"
install -Dm755 "$CARGO_TARGET_DIR/$target/release/bikecraft-linux" "$binary"
install -Dm755 "$CARGO_TARGET_DIR/cli/$target/release/bikecraft-cli" "$cli"
strip --strip-unneeded "$binary" "$cli"
sh "$here/../icon/build-icons.sh" hicolor "$package/usr/share/icons/hicolor"
install -Dm644 "$here/bikecraft.desktop" "$package/usr/share/applications/bikecraft.desktop"
install -Dm644 "$here/bikecraft.xml" "$package/usr/share/mime/packages/bikecraft.xml"
desktop-file-validate "$package/usr/share/applications/bikecraft.desktop"

# Bundle corresponding source and notices for the statically linked OCCT.
doc="$package/usr/share/doc/bikecraft"
kit="$doc/OCCT"
mkdir -p "$kit" "$stage/project"
source_tree="$OCCT_ROOT/OCCT-8_0_2"
cp "$source_tree/LICENSE_LGPL_21.txt" "$source_tree/OCCT_LGPL_EXCEPTION.txt" "$kit/"
cp "$repo/vendor/cadrum/LICENSE" "$kit/cadrum-LICENSE.txt"
cp "$macos/occt-source.sha256" "$kit/OCCT-source-upstream.sha256"
cp "$inputs" "$here/RELINK.md" "$kit/"
tar -czf "$kit/OCCT-source.tar.gz" -C "$OCCT_ROOT" "${source_tree##*/}"
git -C "$repo" archive --format=tar "$revision" | tar -xf - -C "$stage/project"
(
    cd "$stage/project"
    mkdir -p .cargo
    cargo vendor --locked --sync apps/bikecraft-egui/Cargo.toml --versioned-dirs vendor/registry > .cargo/config.toml
)
tar -czf "$kit/BikeCraft-source.tar.gz" -C "$stage/project" .
printf '%s\n' "$revision" > "$kit/BikeCraft-revision.txt"
cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" \
    "$repo/docs/deploy/THIRD-PARTY-NOTICES.txt" \
    "$repo/src/bikecraft/data/licenses/DejaVuSans.txt" \
    "$workspace/kit/assets/icons/LICENSE-lucide.txt" \
    "$workspace/kit/assets/fonts/OFL-IBMPlexSans.txt" "$doc/"
{ cat "$macos/OCCT-NOTICE.txt"; printf '\n'; cat "$repo/NOTICE"; } > "$doc/NOTICE.txt"
cp "$repo/LICENSE-MIT" "$doc/copyright"

# Let dpkg derive minimum versions for the linked system libraries.
mkdir -p "$stage/debian" "$package/DEBIAN"
printf 'Source: bikecraft\n\nPackage: bikecraft\nArchitecture: amd64\n' > "$stage/debian/control"
depends=$(cd "$stage" && dpkg-shlibdeps -O -e "$binary" -e "$cli")
depends=${depends#shlibs:Depends=}
cat > "$package/DEBIAN/control" <<CONTROL
Package: bikecraft
Version: $version
Architecture: amd64
Section: graphics
Priority: optional
Maintainer: BikeCraft contributors
Homepage: https://github.com/SebastianMalara/BikeCraft
Installed-Size: $(du -sk "$package/usr" | cut -f1)
Depends: $depends, libxkbcommon0, libwayland-client0, libwayland-cursor0,
 libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon-x11-0, libvulkan1,
 xdg-desktop-portal, xdg-desktop-portal-gtk | xdg-desktop-portal-backend
Recommends: mesa-vulkan-drivers
Description: Bicycle frame design and workshop plans
 Design frames and export drawings, tube wrap templates, and STEP models.
CONTROL

deb="bikecraft_${version}_amd64.deb"
appimage="BikeCraft-${version}-x86_64.AppImage"
dpkg-deb --root-owner-group --build "$package" "$stage/$deb"
rm -r "$package/DEBIAN"
ln -s usr/bin/bikecraft "$package/AppRun"
ln -s usr/share/applications/bikecraft.desktop "$package/bikecraft.desktop"
ln -s "$icon_path" "$package/bikecraft.png"
ln -s bikecraft.png "$package/.DirIcon"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$appimagetool" --no-appstream \
    --runtime-file "$runtime" --mksquashfs-opt -processors --mksquashfs-opt "$CARGO_BUILD_JOBS" \
    "$package" "$stage/$appimage"

check_package() {
    BIKECRAFT_PACKAGE_ROOT="$1" BIKECRAFT_PACKAGE_VERSION="$2" "${BIKECRAFT_PACKAGE_PYTHON:-python3}" \
        -m pytest -q -p no:cacheprovider "$repo/tests/test_egui_release_gate.py::test_packaged_cli_mcp"
}
mkdir -p "$stage/check-deb" "$stage/check-appimage"
dpkg-deb -x "$stage/$deb" "$stage/check-deb"
check_package "$stage/check-deb" "$(dpkg-deb -f "$stage/$deb" Version)"
(
    cd "$stage/check-appimage"
    "$stage/$appimage" --appimage-extract >/dev/null
    test "$(readlink squashfs-root/AppRun)" = usr/bin/bikecraft
    check_package "$PWD/squashfs-root" "$version"
)

mv "$stage/$deb" "$stage/$appimage" "$output/"
ls -lh "$output/$deb" "$output/$appimage"
