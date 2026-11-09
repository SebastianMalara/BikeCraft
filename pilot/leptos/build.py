"""Build pinned pilot WASM with the same wasm-bindgen version as BikeCraft."""
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
manifest = ROOT/'pilot/leptos/Cargo.toml'
output = ROOT/'build/leptos-pilot'
cli = os.environ.get('BIKECRAFT_WASM_BINDGEN') or shutil.which('wasm-bindgen')
if not cli or subprocess.check_output([cli,'--version'],text=True).strip() != 'wasm-bindgen 0.2.106':
    raise SystemExit('wasm-bindgen 0.2.106 required (BIKECRAFT_WASM_BINDGEN)')
subprocess.run(['cargo','build','--manifest-path',str(manifest),'--target','wasm32-unknown-unknown','--release','--locked'],cwd=ROOT,check=True)
output.mkdir(parents=True,exist_ok=True)
wasm = ROOT/'pilot/leptos/target/wasm32-unknown-unknown/release/bikecraft_leptos_pilot.wasm'
subprocess.run([cli,str(wasm),'--target','web','--out-dir',str(output)],check=True)
