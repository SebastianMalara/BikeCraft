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

BikeCraft addition to the upstream source: `Solid::distance` (`shape_distance`
in `src/ffi.*`, OCCT `BRepExtrema_DistShapeShape`), the exact minimum distance
the clearance checks of `bikecraft-host::cad_tasks` report. Keep it on upgrade.

BikeCraft addition: `Solid::is_closed` (`shape_is_closed_solid`): every shell
closed and `BRepCheck_Analyzer` valid. The STEP reader's orphan-face recovery
wraps an open sewn shell in a solid, so the supplied-STEP and section checks of
`bikecraft-host::cad_tasks` use this instead of the solid count. Keep it on upgrade.

BikeCraft addition: `Solid::volume_by_spans` (`shape_volume_by_spans`, OCCT
`BRepGProp::VolumePropertiesGK` with spans on B-spline faces). `Solid::volume`
uses a fixed Gauss order and is up to 20 % low on a loft through many sections
(a saddle of 193 ellipses); the native STEP validation measures such a solid
with this. Keep it on upgrade.
