#!/usr/bin/env python3
"""Build the browser engine and its matching wasm-bindgen web glue."""
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
VERSION = "0.2.106"


def main():
    candidate = os.environ.get("BIKECRAFT_WASM_BINDGEN")
    if not candidate:
        local = ROOT / "build" / "tools" / "bin" / "wasm-bindgen"
        candidate = str(local) if local.is_file() else shutil.which("wasm-bindgen")
    if not candidate:
        raise SystemExit("wasm-bindgen 0.2.106 is required (set BIKECRAFT_WASM_BINDGEN)")
    version = subprocess.check_output([candidate, "--version"], text=True).strip()
    if version != f"wasm-bindgen {VERSION}":
        raise SystemExit(f"Expected wasm-bindgen {VERSION}, got {version}")
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "bikecraft-wasm"], cwd=ROOT, check=True)
    output = ROOT / "src" / "bikecraft" / "studio_assets" / "wasm"
    output.mkdir(parents=True, exist_ok=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    if not target.is_absolute():
        target = ROOT / target
    subprocess.run([candidate, "--target", "web", "--out-dir", str(output), "--out-name", "bikecraft_wasm", str(target / "wasm32-unknown-unknown" / "release" / "bikecraft_wasm.wasm")], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()
