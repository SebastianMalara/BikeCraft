# BikeCraft for macOS arm64

Start from a clean commit on Apple Silicon with the arm64 Rust toolchain,
Xcode command line tools, CMake and `rsvg-convert` (Homebrew `librsvg`).
Run this command from `apps/bikecraft-egui`.

```sh
packaging/macos/build-app.sh --dmg
```

Find `BikeCraft.app` and `BikeCraft-<version>-macos-arm64.dmg` under
`${CARGO_TARGET_DIR:-target}/macos/`. The disk image contains the ad-hoc
signed app and an Applications shortcut. Licences, notices and corresponding
source are in `BikeCraft.app/Contents/Resources/`. See [RELINK.md](RELINK.md).

## First launch

Mount the DMG and drag BikeCraft to Applications. This development build
has no Developer ID signature or notarization. If macOS blocks an app from
a source you trust, see [Apple's Gatekeeper guide](https://support.apple.com/en-us/102445).

## Developer ID signing and notarization

Use `package_bundle` in [build-app.sh](build-app.sh) for future distribution.
Sign the app with a Developer ID Application certificate, the hardened runtime
and a secure timestamp. After `hdiutil create`, sign the DMG with the same
identity and a timestamp. Submit it with `xcrun notarytool submit` using
`--keychain-profile` and `--wait`. Once accepted, apply and verify the ticket
with `xcrun stapler staple` and `xcrun stapler validate` before moving the
image to its final destination. See [Apple's macOS distribution guide](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution).
