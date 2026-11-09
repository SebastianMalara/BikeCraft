"""Build pinned pilot WASM with the same wasm-bindgen version as BikeCraft."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
TARGET = 'wasm32-unknown-unknown'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out-dir', type=Path, default=ROOT/'build/leptos-pilot')
    parser.add_argument('--target-dir', type=Path,
                        default=ROOT / os.environ.get('CARGO_TARGET_DIR', 'pilot/leptos/target'))
    args = parser.parse_args()
    target = args.target_dir.resolve()
    output = args.out_dir.resolve()
    local = ROOT/'build/tools/bin/wasm-bindgen'
    cli = os.environ.get('BIKECRAFT_WASM_BINDGEN') or (str(local) if local.is_file() else shutil.which('wasm-bindgen'))
    if not cli or subprocess.check_output([cli, '--version'], text=True).strip() != 'wasm-bindgen 0.2.106':
        raise SystemExit('wasm-bindgen 0.2.106 required (BIKECRAFT_WASM_BINDGEN)')
    subprocess.run(['cargo', 'build', '--manifest-path', str(ROOT/'pilot/leptos/Cargo.toml'),
                    '--target-dir', str(target), '--target', TARGET, '--release', '--locked'],
                   cwd=ROOT, check=True)
    output.mkdir(parents=True, exist_ok=True)
    wasm = target/TARGET/'release/bikecraft_leptos_pilot.wasm'
    subprocess.run([cli, str(wasm), '--target', 'web', '--out-dir', str(output)], check=True)


if __name__ == '__main__':
    main()
