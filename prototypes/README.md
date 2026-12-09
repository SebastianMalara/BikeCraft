# Phase 0 prototypes

Throw-away prototypes for Phase 0 of `docs/planning/full-rust-native.md`.
Nothing here is part of the product: the root workspace does not include these
crates, and nothing outside `prototypes/` was changed. Build outputs, logs and
most screenshots live outside the repository, in
`/Volumes/Workspace/Archivio/ghostex-prove/rust-prototypes/`.

| Folder | What | Verdict |
| --- | --- | --- |
| `egui/` | (a) native macOS app and (b) the same code built to WebAssembly, as the future Online | (a) GO; (b) not yet: works, but no accessibility on the web, unusable at 390 px, 2.96 MB brotli. See `egui/README.md` |
| `cadrum-step/` | (c) STEP export with cadrum (Rust over Open CASCADE 8.0.2) compared with `step_ocp` | GO with five conditions, see `cadrum-step/README.md` |
| `gpui/` | First native prototype with GPUI; stopped when the plan chose egui for everything | dropped, kept for reference |

## Shared adapter

`gpui/adapter` (crate `proto-adapter`) turns the engine's side view
(`bikecraft-presentation`) into plain paths and one editable dimension, and
writes dimension and reach changes back through `side_dimensions::change`.
The egui prototype uses it through `../gpui/adapter`, so the folder stays even
though GPUI was dropped. Test: `cargo test -p proto-adapter` from `gpui/`.

## GPUI, in two lines

On macOS the GPUI prototype (`gpui-pre =0.3.16`, Zed `344bcda0`) did all that
was asked: drawing, live dimension drag, number field, menus, native
open/save, Italian/English, light/dark; release binary 37.2 MB, cold debug
build 85 s. Its web build compiled (36.6 MB raw, 9.6 MB gzip) but `gpui_web`
has no file dialogs or menus, and snapshots change weekly; the plan now uses
egui for both editions.

## Pinned versions

- Rust 1.100.0 (`rust-toolchain.toml` in `egui/` and `gpui/`); `cadrum-step/`
  builds on stable.
- egui / eframe `=0.38.0`; cadrum `=0.9.3` (prebuilt OCCT 8.0.2);
  gpui-pre `=0.3.16`, gpui-component `=0.13.0`.
