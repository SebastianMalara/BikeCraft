# BikeCraft for Windows x64

Build from a clean Linux checkout with Rust 1.100.0, MinGW-w64 (POSIX GCC,
G++ and binutils), curl, GNU tar, zip and unzip. With Wine on PATH,
the build runs a CLI smoke test using Python 3 with pytest. Set
`BIKECRAFT_PACKAGE_PYTHON` to select that Python interpreter. NSIS 3 with the amd64 Unicode stub
adds the current-user installer. For tools extracted from Debian or Ubuntu
packages into a private prefix, put the prefix's usr/bin on PATH, expose the
gcc and g++ commands without their -posix suffix, and set TOOLCHAIN_DOCS
and NSISDIR to the prefix's usr/share/doc and usr/share/nsis respectively.

```sh
cd apps/bikecraft-egui
rustup target add x86_64-pc-windows-gnu
packaging/windows/build.sh
```

Look in target/windows (or $CARGO_TARGET_DIR/windows). Use a dedicated
target directory. The script reuses cadrum's SHA-256 verified prebuilt
OCCT cache and packages the checksum-verified source with the patcher.
These are unsigned development builds. To sign later, use the Authenticode
hook marked in build.sh with a Windows code signing identity and timestamp
service. Sign the app before packaging, the uninstaller via NSIS
!uninstfinalize and the installer after makensis.

Extract the whole ZIP and start BikeCraft.exe, or run the setup executable
and start BikeCraft from Start. Setup installs in the user's local Programs
folder. Close BikeCraft before updating or uninstalling. FreeCAD and
SolidCraft are optional. To smoke-test, edit reach on a reference frame,
save and reopen the project JSON, export a miter template as PDF and
generate a frame STEP. BCAD files use the separate import command.
