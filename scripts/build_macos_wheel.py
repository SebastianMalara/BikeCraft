#!/usr/bin/env python3
"""Build the local macOS arm64 wheel with matching release native and web cores."""
import argparse
from importlib.util import find_spec
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

from build_wasm import ROOT, build_wasm

NATIVE_TARGET = "aarch64-apple-darwin"
DEPLOYMENT_TARGET = "11.0"


def check_native(binary):
    architecture = subprocess.check_output(["lipo", "-archs", binary], text=True).strip()
    if architecture != "arm64":
        raise SystemExit(f"Expected arm64 native core, got {architecture}")
    load_commands = subprocess.check_output(["otool", "-l", binary], text=True)
    for block in load_commands.split("Load command "):
        fields = [line.strip().split() for line in block.splitlines()[1:] if line.strip()]
        if ["cmd", "LC_BUILD_VERSION"] in fields:
            if ["platform", "1"] in fields and ["minos", DEPLOYMENT_TARGET] in fields:
                return
            break
    raise SystemExit(f"Expected a macOS {DEPLOYMENT_TARGET} native deployment target")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "dist")
    parser.add_argument('--runtime-only', action='store_true',
                        help='Build from a committed snapshot without the Python reference adapter')
    parser.add_argument('--with-leptos', action='store_true',
                        help='Build the opt-in Leptos pilot from this checkout and include it in the wheel')
    args = parser.parse_args()
    if sys.platform != "darwin" or platform.machine() != "arm64":
        parser.error("this build requires a native macOS arm64 host")
    if find_spec("hatchling") is None:
        parser.error("install hatchling in the Python environment running this script")

    if args.with_leptos and args.runtime_only:
        parser.error('--with-leptos requires the standard runtime wheel')
    if args.with_leptos and (args.out_dir.resolve() == (ROOT / 'dist').resolve()
                            or any(args.out_dir.glob('bikecraft-*.whl'))):
        parser.error('--with-leptos requires a separate --out-dir without an existing BikeCraft wheel')

    if args.runtime_only:
        if args.out_dir.resolve() == (ROOT / 'dist').resolve():
            parser.error('--runtime-only requires a separate --out-dir')
        from runtime_only_wheel import build_runtime_only

        build_runtime_only(ROOT, args.out_dir, NATIVE_TARGET, check_native,
                           native_env={**os.environ, 'MACOSX_DEPLOYMENT_TARGET':DEPLOYMENT_TARGET})
        return

    with tempfile.TemporaryDirectory(prefix="bikecraft-wheel-") as directory:
        workspace = Path(directory)
        # Cargo releases its build lock before the caller stages the output.
        # Private output paths prevent another checkout from replacing it then.
        target = workspace / "target"
        staging = workspace / "runtime"
        staging.mkdir()
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", NATIVE_TARGET,
                        "--target-dir", str(target), "-p", "bikecraft-core-cli"], cwd=ROOT, check=True,
                       env={**os.environ, "MACOSX_DEPLOYMENT_TARGET": DEPLOYMENT_TARGET})
        binary = target / NATIVE_TARGET / "release" / "bikecraft-core-cli"
        check_native(binary)
        shutil.copy2(binary, staging)
        build_wasm(staging, target_dir=target)
        wheel_env = {**os.environ, "HATCH_BUILD_HOOK_ENABLE_CUSTOM": "true",
                     "BIKECRAFT_WHEEL_RUNTIME": str(staging)}
        wheel_env.pop("BIKECRAFT_WHEEL_LEPTOS", None)
        if args.with_leptos:
            pilot = workspace / "pilot"
            subprocess.run([sys.executable, str(ROOT / "pilot/leptos/build.py"),
                            "--target-dir", str(workspace / "pilot-target"), "--out-dir", str(pilot)],
                           cwd=ROOT, check=True)
            wheel_env["BIKECRAFT_WHEEL_LEPTOS"] = str(pilot)
        subprocess.run([sys.executable, "-m", "hatchling", "build", "-t", "wheel",
                        "-d", str(args.out_dir.resolve())], cwd=ROOT, check=True, env=wheel_env)


if __name__ == "__main__":
    main()
