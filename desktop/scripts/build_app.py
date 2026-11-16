#!/usr/bin/env python3
"""Build the native desktop application and assemble it with its runtime.

macOS: an unsigned ``BikeCraft.app`` (and optionally a disk image).
Linux and Windows: a portable folder with the executable beside ``runtime``.
Only the macOS arm64 result has been run; the other layouts are a scaffold.

The runtime must already be staged with ``build_runtime.py``. No signing
identity or secret is used: the result is for local use and testing.
"""
import argparse
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
NATIVE = ROOT / "desktop" / "native"
DEFAULT_RUNTIME = ROOT / "build" / "desktop" / "runtime"
DEFAULT_OUT = ROOT / "build" / "desktop" / "dist"
MACOS_DEPLOYMENT_TARGET = "11.0"
PRODUCT = "BikeCraft"


def run(command, **options):
    print("+", " ".join(str(part) for part in command), flush=True)
    return subprocess.run([str(part) for part in command], check=True, **options)


def package():
    return tomllib.loads((NATIVE / "Cargo.toml").read_text(encoding="utf-8"))["package"]


def identifier():
    """The identifier compiled into the application, so the two cannot differ."""
    source = (NATIVE / "src" / "paths.rs").read_text(encoding="utf-8")
    return re.search(r'pub const IDENTIFIER: &str = "([^"]+)";', source).group(1)


def build_executable(target_dir):
    environment = dict(os.environ)
    if sys.platform == "darwin":
        environment["MACOSX_DEPLOYMENT_TARGET"] = MACOS_DEPLOYMENT_TARGET
    run(["cargo", "build", "--release", "--locked", "--target-dir", target_dir], cwd=NATIVE, env=environment)
    name = package()["name"] + (".exe" if sys.platform == "win32" else "")
    return Path(target_dir) / "release" / name


def info_plist(version):
    return {
        "CFBundleName": PRODUCT,
        "CFBundleDisplayName": PRODUCT,
        "CFBundleIdentifier": identifier(),
        "CFBundleExecutable": PRODUCT,
        "CFBundleIconFile": "icon.icns",
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": MACOS_DEPLOYMENT_TARGET,
        "LSApplicationCategoryType": "public.app-category.graphics-design",
        "NSHighResolutionCapable": True,
        "NSSupportsAutomaticGraphicsSwitching": True,
    }


def copy_runtime(runtime, destination):
    manifest = json.loads((runtime / "runtime.json").read_text(encoding="utf-8"))
    links = [path for path in runtime.rglob("*") if path.is_symlink()]
    if links:
        raise SystemExit(f"The staged runtime contains symbolic links: {links[:3]}")
    shutil.copytree(runtime, destination)
    return manifest


def assemble_macos(executable, runtime, out):
    bundle = out / f"{PRODUCT}.app"
    if bundle.exists():
        shutil.rmtree(bundle)
    contents = bundle / "Contents"
    (contents / "MacOS").mkdir(parents=True)
    (contents / "Resources").mkdir()
    shutil.copy2(executable, contents / "MacOS" / PRODUCT)
    shutil.copy2(NATIVE / "icons" / "icon.icns", contents / "Resources" / "icon.icns")
    with (contents / "Info.plist").open("wb") as stream:
        plistlib.dump(info_plist(package()["version"]), stream)
    manifest = copy_runtime(runtime, contents / "Resources" / "runtime")
    return bundle, contents / "MacOS" / PRODUCT, manifest


def assemble_portable(executable, runtime, out):
    folder = out / PRODUCT
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    target = folder / executable.name
    shutil.copy2(executable, target)
    shutil.copy2(NATIVE / "icons" / "icon.png", folder / "icon.png")
    manifest = copy_runtime(runtime, folder / "runtime")
    return folder, target, manifest


def check(executable):
    """The assembled application finds its own runtime and the core answers."""
    environment = {key: value for key, value in os.environ.items() if not key.startswith(("BIKECRAFT_", "PYTHON"))}
    version = subprocess.check_output([str(executable), "--version"], text=True, env=environment).strip()
    # Scratch folders: a build must not create the user's application folders.
    with tempfile.TemporaryDirectory(prefix="bikecraft-app-check-") as scratch:
        for name in ("DATA", "CONFIG", "LOG"):
            environment[f"BIKECRAFT_DESKTOP_{name}_DIR"] = str(Path(scratch) / name.lower())
        output = subprocess.check_output([str(executable), "probe"], text=True, env=environment, cwd=scratch)
    report = json.loads(output)
    if report["native_core"]["status"] != "available":
        raise SystemExit(f"The assembled application cannot use its native core: {report['native_core']}")
    print(f"  {version}; core {report['native_core']['engine_version']}; "
          + "; ".join(f"{name} {report[name]['status']}" for name in ("step_ocp", "solidcraft", "freecad")))


def disk_image(bundle, out):
    image = out / f"{PRODUCT}.dmg"
    staging = out / "dmg"
    if staging.exists():
        shutil.rmtree(staging)
    staging.mkdir()
    shutil.copytree(bundle, staging / bundle.name)
    (staging / "Applications").symlink_to("/Applications")
    image.unlink(missing_ok=True)
    run(["hdiutil", "create", "-volname", PRODUCT, "-srcfolder", staging, "-ov", "-format", "UDZO", image])
    shutil.rmtree(staging)
    return image


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runtime", type=Path, default=DEFAULT_RUNTIME, help="Runtime staged by build_runtime.py")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--cargo-target-dir", type=Path, default=ROOT / "build" / "desktop" / "cargo-native")
    parser.add_argument("--dmg", action="store_true", help="macOS: also write an unsigned disk image")
    args = parser.parse_args()
    runtime = args.runtime.resolve()
    if not (runtime / "runtime.json").is_file():
        parser.error(f"no staged runtime in {runtime}: run desktop/scripts/build_runtime.py first")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    executable = build_executable(args.cargo_target_dir.resolve())
    if sys.platform == "darwin":
        result, launcher, manifest = assemble_macos(executable, runtime, out)
    else:
        result, launcher, manifest = assemble_portable(executable, runtime, out)
    check(launcher)
    size = sum(path.stat().st_size for path in result.rglob("*") if path.is_file())
    print(f"Application: {result} ({size / 1e6:.0f} MB, runtime {manifest['target']}, "
          f"Python {manifest['python_version']}, engines {manifest['wheel_mode']})")
    if args.dmg:
        if sys.platform != "darwin":
            parser.error("--dmg is available on macOS only")
        print(f"Disk image: {disk_image(result, out)}")


if __name__ == "__main__":
    main()
