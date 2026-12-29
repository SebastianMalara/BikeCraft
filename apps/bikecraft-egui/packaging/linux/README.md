# BikeCraft on Ubuntu x86_64

Build both unsigned packages from a clean Git checkout. Use the pinned Rust
toolchain, a C/C++ toolchain, CMake, Ninja, `curl`, `binutils`, `dpkg-dev`,
`desktop-file-utils`, `util-linux`, `rsvg-convert` (Ubuntu’s `librsvg2-bin`)
the [AppImage packaging tools], and Python 3 with pytest. Set
`BIKECRAFT_PACKAGE_PYTHON` to select the interpreter used to check the
packaged CLI. Set
`APPIMAGETOOL` to the `appimagetool` executable (or leave it on `PATH`) and
`APPIMAGE_RUNTIME` to the x86_64 type 2 runtime file. Check both downloads
against the digests from their respective releases.

```sh
export APPIMAGETOOL=/path/to/appimagetool
export APPIMAGE_RUNTIME=/path/to/runtime-x86_64
packaging/linux/build-packages.sh "$HOME/bikecraft-native"
```

Run the command from `apps/bikecraft-egui`. Set `BIKECRAFT_BUILD_DIR` to reuse
the Cargo and source-built OCCT caches. It defaults to `target/linux-package`.
The packages include their complete corresponding source and relink materials
under `usr/share/doc/bikecraft/OCCT/`.

The packages use the host's Linux graphics stack, C/C++ runtime and desktop
portal. Build on the oldest Ubuntu release you intend to support to avoid
picking up newer system library requirements. The AppImage uses the same
binary as the `.deb`. The `.deb` also installs the menu entry and registers
`.bcad` files for import. BikeCraft saves its own projects
as JSON. Both builds export STEP without FreeCAD or SolidCraft.

Run the AppImage as an executable. On a host without FUSE call the same file
with `--appimage-extract-and-run`. To inspect the Debian package as a regular
user, extract it with `dpkg-deb -x` into an empty directory and launch its
`usr/bin/bikecraft`. The machine owner can install it system-wide with
`sudo apt install ./bikecraft_<version>_amd64.deb`.

## Signing

Add the release key ID to the AppImage packaging command in
`build-packages.sh` using `--sign --sign-key <key-id>`. For APT distribution,
sign the repository's `InRelease` metadata with the release key. Preserve the
corresponding-source files when signing or publishing either package.

[AppImage packaging tools]: https://docs.appimage.org/introduction/software-overview.html
