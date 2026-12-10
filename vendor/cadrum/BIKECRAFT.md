# cadrum 0.9.3 for BikeCraft

The Rust and C++ source and OCCT patches are from the crates.io package
`cadrum-0.9.3.crate` (SHA-256
`8d25d0d8f2fcd2f86064379c799ba260c82cf873a248b916282ea952282acc9e`).
See `.cargo_vcs_info.json` for the upstream Git revision and `LICENSE` for
the upstream MIT terms.

BikeCraft vendors the library, build script and OCCT patches so a normal
Cargo invocation can verify a prebuilt archive before extraction. On an
upgrade, refresh the upstream source and check every target's digest against
the new release. Keep checksum verification and the isolated verified cache,
and keep the complete patched source tree for native release packaging and
relinking. See the [native STEP build guide](../../docs/deploy/native-step-occt.md).
