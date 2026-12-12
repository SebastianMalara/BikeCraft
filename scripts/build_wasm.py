#!/usr/bin/env python3
"""Build the browser engine and its matching wasm-bindgen web glue."""
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.2.106"


def build_wasm(output, *, target_dir=None, source_root=None, env=None):
    candidate = os.environ.get("BIKECRAFT_WASM_BINDGEN")
    if not candidate:
        local = ROOT / "build" / "tools" / "bin" / "wasm-bindgen"
        candidate = str(local) if local.is_file() else shutil.which("wasm-bindgen")
    if not candidate:
        raise SystemExit("wasm-bindgen 0.2.106 is required (set BIKECRAFT_WASM_BINDGEN)")
    version = subprocess.check_output([candidate, "--version"], text=True).strip()
    if version != f"wasm-bindgen {VERSION}":
        raise SystemExit(f"Expected wasm-bindgen {VERSION}, got {version}")
    command = ["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown",
               "-p", "bikecraft-wasm", "-p", "bikecraft-sheet-pdf-wasm"]
    target = ROOT / (target_dir if target_dir is not None else Path(os.environ.get("CARGO_TARGET_DIR", "target")))
    if target_dir is not None:
        command.extend(["--target-dir", str(target)])
    subprocess.run(command, cwd=source_root or ROOT, check=True, env=env)
    output.mkdir(parents=True, exist_ok=True)
    for name in ("bikecraft_wasm", "bikecraft_sheet_pdf"):
        binary = target / "wasm32-unknown-unknown" / "release" / f"{name}.wasm"
        subprocess.run([candidate, "--target", "web", "--out-dir", str(output),
                        "--out-name", name, str(binary)], cwd=ROOT, check=True, env=env)


if __name__ == "__main__":
    build_wasm(ROOT / "src" / "bikecraft" / "studio_assets" / "wasm")
