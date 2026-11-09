#!/usr/bin/env python3
"""Compare package footprint for installed reference and macOS arm64 wheels."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import tempfile
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "tests/fixtures/core_contract/v1/road.json"
RUNTIME_FILES = {
    "bikecraft/_native/bikecraft-core-cli",
    "bikecraft/studio_assets/wasm/bikecraft_wasm.js",
    "bikecraft/studio_assets/wasm/bikecraft_wasm_bg.wasm",
    "bikecraft/studio_assets/wasm/bikecraft_sheet_pdf.js",
    "bikecraft/studio_assets/wasm/bikecraft_sheet_pdf_bg.wasm",
}
INSTALLED_PACKAGE = """
import hashlib, json, platform, sys
from pathlib import Path
import bikecraft
package = Path(bikecraft.__file__).resolve().parent
if sys.prefix == sys.base_prefix or not package.is_relative_to(Path(sys.prefix).resolve()):
    raise SystemExit("Expected BikeCraft installed in a virtual environment")
files = {}
for path in sorted(package.rglob("*")):
    if path.is_file() and "__pycache__" not in path.parts and path.suffix != ".pyc":
        data = path.read_bytes()
        key = path.relative_to(package.parent).as_posix()
        files[key] = [len(data), hashlib.sha256(data).hexdigest()]
print(json.dumps({"python": platform.python_version(), "prefix": sys.prefix, "files": files}))
"""


def inspect_wheel(wheel, python, tag, working, env):
    with ZipFile(wheel) as archive:
        metadata, = (name for name in archive.namelist() if name.endswith(".dist-info/WHEEL"))
        if f"Tag: {tag}" not in archive.read(metadata).decode().splitlines():
            raise ValueError(f"Expected wheel tag {tag}: {wheel}")
        files = {}
        for name in archive.namelist():
            if name.startswith("bikecraft/") and not name.endswith("/"):
                data = archive.read(name)
                files[name] = [len(data), hashlib.sha256(data).hexdigest()]
    installed = json.loads(subprocess.check_output(
        [python, "-I", "-c", INSTALLED_PACKAGE], cwd=working, env=env, text=True, timeout=30))
    if installed["files"] != files:
        raise ValueError(f"Installed package files do not match {wheel}")
    report = {
        "wheel": wheel.name,
        "archive_sha256": hashlib.sha256(wheel.read_bytes()).hexdigest(),
        "archive_bytes": wheel.stat().st_size,
        "installed_package_files": len(files),
        "installed_package_bytes": sum(size for size, _ in files.values()),
    }
    return files, installed, report


def solve(python, request_file, working, env, *, reference):
    command = [python, "-I", "-m", "bikecraft.cli", "core-run", request_file]
    if reference:
        command.append("--reference")
    response = json.loads(subprocess.check_output(command, cwd=working, env=env, text=True, timeout=30))
    engine = "python-reference" if reference else "rust-native"
    if not response["ok"] or response["engine"]["id"] != engine or response["request_id"] != "wheel-footprint":
        raise ValueError(f"Expected a successful {engine} solve")
    return response


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for role in ("reference", "runtime"):
        parser.add_argument(f"--{role}-wheel", type=Path, required=True)
        parser.add_argument(f"--{role}-python", type=Path, required=True)
    args = parser.parse_args()
    env = {key: value for key, value in os.environ.items()
           if key not in {"PYTHONPATH", "PYTHONHOME", "BIKECRAFT_CORE_BINARY"}}
    # Preserve the virtual-environment interpreter path if it is a symlink.
    reference_python, runtime_python = args.reference_python.absolute(), args.runtime_python.absolute()
    raw = FIXTURE.read_bytes()
    with tempfile.TemporaryDirectory(prefix="bikecraft-footprint-") as directory:
        working = Path(directory)
        reference_files, reference_install, reference = inspect_wheel(
            args.reference_wheel.absolute(), reference_python, "py3-none-any", working, env)
        runtime_files, runtime_install, runtime = inspect_wheel(
            args.runtime_wheel.absolute(), runtime_python, "py3-none-macosx_11_0_arm64", working, env)
        if (reference_install["prefix"] == runtime_install["prefix"]
                or reference_install["python"] != runtime_install["python"]):
            raise ValueError("Use separate virtual environments with the same Python version")
        if set(runtime_files) - set(reference_files) != RUNTIME_FILES or any(
            runtime_files.get(name) != info for name, info in reference_files.items()
        ):
            raise ValueError("The wheels must have identical common package files and differ only by the bundled runtime")
        request_file = working / "request.json"
        request_file.write_text(json.dumps({
            "contract_version": 1, "operation": "frame.solve", "request_id": "wheel-footprint",
            "payload": {"document": json.loads(raw)},
        }), encoding="utf-8")
        reference_solve = solve(reference_python, request_file, working, env, reference=True)
        runtime_solve = solve(runtime_python, request_file, working, env, reference=False)
    catalog = reference_solve["host_adapter"]["catalog_sha256"]
    reference_wheelbase, runtime_wheelbase = (
        result["result"]["wheelbase_frame_coordinates"] for result in (reference_solve, runtime_solve))
    if (runtime_solve["host_adapter"]["catalog_sha256"] != catalog
            or not math.isclose(reference_wheelbase, runtime_wheelbase, abs_tol=1e-6, rel_tol=0)):
        raise ValueError("The installed solves disagree on the catalog or the road wheelbase")
    print(json.dumps({
        "version": 1,
        "environment": {"platform": platform.platform(), "python": runtime_install["python"]},
        "reference": {**reference, "engine": reference_solve["engine"]},
        "runtime": {**runtime, "engine": runtime_solve["engine"]},
        "runtime_addition": {
            "archive_bytes": runtime["archive_bytes"] - reference["archive_bytes"],
            "installed_package_bytes": runtime["installed_package_bytes"] - reference["installed_package_bytes"],
            "installed_files_bytes": {name: runtime_files[name][0] for name in sorted(RUNTIME_FILES)},
        },
        "fixture": {"sha256": hashlib.sha256(raw).hexdigest(), "catalog_sha256": catalog,
                    "reference_wheelbase_mm": reference_wheelbase, "runtime_wheelbase_mm": runtime_wheelbase},
        "scope": ("Archive bytes include wheel metadata. Installed logical bytes count only files under "
                  "bikecraft, excluding Python bytecode, dependency packages and filesystem allocation."),
    }, indent=2))


if __name__ == "__main__":
    main()
