#!/usr/bin/env python3
"""Stage the self-contained host runtime that the desktop application bundles.

The runtime is a relocatable CPython with the BikeCraft wheel, its pinned
dependencies, the release native core, the Studio WebAssembly assets and the
desktop host launcher. The user needs no Python installation.

Requires uv, Rust with the wasm32-unknown-unknown target and wasm-bindgen
(see scripts/build_wasm.py). Network access is needed to fetch CPython and
the dependency wheels.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
DESKTOP = ROOT / "desktop"
LAUNCHER = DESKTOP / "host" / "bikecraft_desktop_host.py"
DEFAULT_OUT = ROOT / "build" / "desktop" / "runtime"
MANIFEST = "runtime.json"
MACOS_DEPLOYMENT_TARGET = "11.0"
WASM_FILES = tuple(f"{name}{suffix}" for name in ("bikecraft_wasm", "bikecraft_sheet_pdf")
                   for suffix in (".js", "_bg.wasm"))
# Platforms for which hatch_build.py can tag a wheel that carries the native
# core and WebAssembly under its own RECORD hashes.
PLATFORM_WHEEL_HOSTS = {("darwin", "arm64"), ("linux", "aarch64")}
# Parts of the standard distribution the host never loads.
PRUNE_TOP = ("include", "share", "BUILD")
PRUNE_STDLIB = ("test", "idlelib", "tkinter", "turtledemo", "ensurepip", "lib2to3")
PRUNE_LIB_PREFIXES = ("tcl", "tk", "itcl", "thread", "libtcl", "pkgconfig")
PRUNE_BIN_PREFIXES = ("2to3", "idle", "pip", "pydoc")

sys.path.insert(0, str(ROOT / "scripts"))


def run(command, **options):
    print("+", " ".join(str(part).split("\n", 1)[0][:120] for part in command), flush=True)
    return subprocess.run([str(part) for part in command], check=True, **options)


def host_triple():
    for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines():
        if line.startswith("host: "):
            return line.split(": ", 1)[1]
    raise SystemExit("rustc did not report a host target")


def wheel_mode(requested, system=sys.platform, machine=None):
    """Choose how the engines enter the runtime; never weaken it implicitly.

    "platform" builds the wheel that carries the native core and WebAssembly
    under its own RECORD hashes, which the host checks before every use.
    "overlay" installs the pure wheel and copies the engines in: the host then
    has no hashes to check them against. It must be requested by name.
    """
    machine = platform.machine() if machine is None else machine
    supported = (system, machine) in PLATFORM_WHEEL_HOSTS
    if requested in ("auto", "platform") and not supported:
        raise SystemExit(
            f"hatch_build.py cannot tag a runtime wheel for {system}/{machine}, so the bundled engines would "
            "not be covered by the wheel integrity check. Extend hatch_build.py, or pass --wheel-mode overlay "
            "to accept an unchecked copy of the engines.")
    return "platform" if requested == "auto" else requested


def native_name(system=sys.platform):
    return "bikecraft-core-cli.exe" if system == "win32" else "bikecraft-core-cli"


def python_layout(prefix, version, system=sys.platform):
    """Return (interpreter, standard library, site-packages) inside a CPython prefix."""
    prefix = Path(prefix)
    if system == "win32":
        return prefix / "python.exe", prefix / "Lib", prefix / "Lib" / "site-packages"
    major_minor = ".".join(version.split(".")[:2])
    library = prefix / "lib" / f"python{major_minor}"
    return prefix / "bin" / f"python{major_minor}", library, library / "site-packages"


def sha256(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def source_revision():
    try:
        commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        dirty = bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT, text=True).strip())
    except (OSError, subprocess.CalledProcessError):
        return None, None
    return commit, dirty


def stage_engines(staging, cargo_target, triple):
    """Build the release native core and matching WebAssembly into staging."""
    from build_wasm import build_wasm

    environment = dict(os.environ)
    if sys.platform == "darwin":
        environment["MACOSX_DEPLOYMENT_TARGET"] = MACOS_DEPLOYMENT_TARGET
    # A private target directory: another checkout cannot replace the outputs
    # between the build and the copy.
    run(["cargo", "build", "--locked", "--release", "--target", triple, "--target-dir", cargo_target,
         "-p", "bikecraft-core-cli"], cwd=ROOT, env=environment)
    shutil.copy2(cargo_target / triple / "release" / native_name(), staging)
    build_wasm(staging, target_dir=cargo_target)


def build_wheel(staging, destination, mode):
    environment = dict(os.environ)
    environment.pop("BIKECRAFT_WHEEL_LEPTOS", None)
    if mode == "platform":
        environment.update(HATCH_BUILD_HOOK_ENABLE_CUSTOM="true", BIKECRAFT_WHEEL_RUNTIME=str(staging))
    else:
        environment.pop("HATCH_BUILD_HOOK_ENABLE_CUSTOM", None)
    run(["uv", "build", "--wheel", "--out-dir", destination, ROOT], env=environment)
    wheels = list(destination.glob("bikecraft-*.whl"))
    if len(wheels) != 1:
        raise SystemExit("Expected exactly one BikeCraft wheel")
    return wheels[0]


def install_python(version, workspace):
    """Fetch a relocatable CPython and return (prefix, exact version)."""
    store = workspace / "python-store"
    run(["uv", "python", "install", version, "--install-dir", store])
    prefixes = [path for path in store.iterdir()
                if path.is_dir() and not path.is_symlink() and path.name.startswith("cpython-")]
    if len(prefixes) != 1:
        raise SystemExit("Expected exactly one downloaded CPython")
    return prefixes[0], prefixes[0].name.split("-")[1]


def prune_python(prefix, version, system=sys.platform):
    """Drop development files, Tk, tests and installers; leave no symlinks."""
    prefix = Path(prefix)
    _, library, site_packages = python_layout(prefix, version, system)
    for name in PRUNE_TOP:
        _remove(prefix / name)
    for name in PRUNE_STDLIB:
        _remove(library / name)
    _remove(library / "EXTERNALLY-MANAGED")
    for entry in site_packages.glob("pip*"):
        _remove(entry)
    if system == "win32":
        # "lib" is the standard library itself on a case-insensitive volume.
        folders = ((prefix / "Scripts", PRUNE_BIN_PREFIXES), (prefix / "tcl", ("",)))
    else:
        folders = ((prefix / "lib", PRUNE_LIB_PREFIXES), (prefix / "bin", PRUNE_BIN_PREFIXES))
    for folder, prefixes in folders:
        if folder.is_dir() and not folder.is_symlink():
            for entry in list(folder.iterdir()):
                if entry.name.startswith(prefixes) or entry.name.endswith("-config"):
                    _remove(entry)
    for path in list(prefix.rglob("*")):
        if path.is_symlink():
            path.unlink()  # Aliases only; installers and archives must not need links.
        elif path.is_file() and path.suffix == ".a":
            path.unlink()
    for cache in list(prefix.rglob("__pycache__")):
        _remove(cache)


def _remove(path):
    if path.is_symlink() or path.is_file():
        path.unlink()
    elif path.is_dir():
        shutil.rmtree(path)


def install_packages(interpreter, wheel, extras):
    command = ["uv", "pip", "install", "--python", interpreter, "--break-system-packages",
               "--only-binary", ":all:", "--constraint", ROOT / "requirements-dev.lock", wheel, *extras]
    run(command, env={key: value for key, value in os.environ.items() if key != "VIRTUAL_ENV"})


def overlay_engines(staging, site_packages):
    package = site_packages / "bikecraft"
    (package / "_native").mkdir(exist_ok=True)
    shutil.copy2(staging / native_name(), package / "_native" / native_name())
    (package / "studio_assets" / "wasm").mkdir(exist_ok=True)
    for name in WASM_FILES:
        shutil.copy2(staging / name, package / "studio_assets" / "wasm" / name)


RUNTIME_CHECK = r"""
import importlib.util, json, pathlib, sys
from bikecraft import native_runtime, wheel_integrity
import bikecraft.cli, bikecraft.server, bikecraft.studio
package = pathlib.Path(native_runtime.__file__).resolve().parent
assert package.is_relative_to(pathlib.Path(sys.prefix).resolve()), package
record = wheel_integrity.installed_record()
assert (record is not None) == (sys.argv[1] == "platform"), "wheel record does not match the build mode"
binary = native_runtime.binary_path()
assert binary.parent == package / "_native" and binary.is_file(), binary
for name in sys.argv[3:]:
    assert (package / "studio_assets" / "wasm" / name).is_file(), name
    wheel_integrity.verify(f"studio_assets/wasm/{name}")
wheel_integrity.verify(f"_native/{binary.name}")
assert native_runtime.run("project.new", {"preset": "road"})["document"]
assert (importlib.util.find_spec("OCP") is not None) == (sys.argv[2] == "1"), "OCP presence differs from the request"
if sys.argv[2] == "1":
    from bikecraft import step_ocp
    assert step_ocp.backend_available()
print(json.dumps({"python": sys.version.split()[0], "package": str(package)}))
"""


def python_command(interpreter):
    """The isolated, write-free interpreter invocation the shell also uses."""
    return [str(interpreter), "-I", "-B", "-X", "utf8"]


def verify_runtime(out, manifest):
    interpreter = out / manifest["python"]
    environment = {key: value for key, value in os.environ.items()
                   if not key.startswith(("PYTHON", "BIKECRAFT_", "VIRTUAL_ENV"))}
    with tempfile.TemporaryDirectory(prefix="bikecraft-runtime-check-") as scratch:
        run([*python_command(interpreter), "-c", RUNTIME_CHECK, manifest["wheel_mode"],
             "1" if manifest["step_ocp"] else "0", *WASM_FILES], cwd=scratch, env=environment)
        probe = subprocess.check_output(
            [*python_command(interpreter), str(out / manifest["launcher"]), "probe",
             "--data-dir", str(Path(scratch) / "data"), "--config-dir", str(Path(scratch) / "config")],
            cwd=scratch, env=environment, text=True)
    report = json.loads(probe)
    if report["native_core"]["status"] != "available":
        raise SystemExit(f"Staged native core is not usable: {report['native_core']}")
    for name in ("native_core", "step_ocp", "solidcraft", "freecad"):
        print(f"  {name}: {report[name]['status']}")
    leftovers = [path for path in out.rglob("*") if path.is_symlink()]
    if leftovers:
        raise SystemExit(f"Runtime still contains symbolic links: {leftovers[:3]}")


def build(out, python_version, requested_mode, with_step_ocp, cargo_target):
    out = Path(out).resolve()
    mode = wheel_mode(requested_mode)
    triple = host_triple()
    project = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    extras = project["optional-dependencies"]["step-ocp"] if with_step_ocp else []
    with tempfile.TemporaryDirectory(prefix="bikecraft-desktop-runtime-") as directory:
        workspace = Path(directory)
        staging = workspace / "engines"
        staging.mkdir()
        stage_engines(staging, Path(cargo_target).resolve(), triple)
        wheel = build_wheel(staging, workspace / "wheel", mode)
        source, exact = install_python(python_version, workspace)
        prefix = workspace / "runtime" / "python"
        shutil.copytree(source, prefix, symlinks=True)
        prune_python(prefix, exact)
        interpreter, library, site_packages = python_layout(prefix, exact)
        install_packages(interpreter, wheel, extras)
        if mode == "overlay":
            overlay_engines(staging, site_packages)
        # Entry-point scripts embed the build path; the shell starts modules instead.
        for folder in (prefix / "bin", prefix / "Scripts"):
            if folder.is_dir():
                for entry in list(folder.iterdir()):
                    if entry.name != interpreter.name and not entry.name.startswith(("python", "vcruntime")) \
                            and entry.suffix not in (".dll", ".pyd"):
                        _remove(entry)
        for cache in list(prefix.rglob("__pycache__")):
            _remove(cache)
        # Hash-based caches stay valid when an installer changes file times;
        # the shell runs Python with -B so the installed runtime is never written.
        compiled = subprocess.run(
            [*python_command(interpreter), "-m", "compileall", "-q", "--invalidation-mode", "unchecked-hash",
             "-j", "0", str(library)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
        if compiled.returncode:
            # Some packages ship sources for other interpreters; those stay uncompiled.
            print("  note: some modules were not precompiled", flush=True)
        runtime = workspace / "runtime"
        (runtime / "host").mkdir()
        shutil.copy2(LAUNCHER, runtime / "host" / LAUNCHER.name)
        commit, dirty = source_revision()
        manifest = {
            "schema": 1,
            "python": interpreter.relative_to(runtime).as_posix(),
            "launcher": f"host/{LAUNCHER.name}",
            "python_version": exact,
            "target": triple,
            "package_version": project["version"],
            "wheel_mode": mode,
            "step_ocp": bool(extras),
            "native_core_sha256": sha256(site_packages / "bikecraft" / "_native" / native_name()),
            "source_commit": commit,
            "source_dirty": dirty,
        }
        (runtime / MANIFEST).write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        verify_runtime(runtime, manifest)
        if out.exists():
            shutil.rmtree(out)
        out.parent.mkdir(parents=True, exist_ok=True)
        shutil.move(str(runtime), str(out))
    size = sum(path.stat().st_size for path in out.rglob("*") if path.is_file())
    print(f"Runtime staged in {out} ({size / 1e6:.0f} MB, wheel mode {mode}, Python {exact})")
    return manifest


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--python", default="3.12", help="CPython version to bundle (default: 3.12)")
    parser.add_argument("--wheel-mode", choices=("auto", "platform", "overlay"), default="auto",
                        help="platform (default where supported: macOS arm64, Linux aarch64): engines inside "
                             "the wheel, under its integrity hashes; overlay: engines copied in without that "
                             "check, only when asked for by name")
    parser.add_argument("--without-step-ocp", action="store_true",
                        help="Leave out the direct STEP backend (about 200 MB installed)")
    parser.add_argument("--cargo-target-dir", type=Path, default=ROOT / "build" / "desktop" / "cargo-runtime")
    parser.add_argument("--launcher-only", action="store_true",
                        help="Only copy the current host launcher into an already staged runtime")
    args = parser.parse_args()
    if args.launcher_only:
        manifest = json.loads((args.out / MANIFEST).read_text(encoding="utf-8"))
        shutil.copy2(LAUNCHER, args.out / manifest["launcher"])
        verify_runtime(args.out.resolve(), manifest)
        return
    for tool in ("uv", "cargo", "rustc"):
        if shutil.which(tool) is None:
            parser.error(f"{tool} is required")
    build(args.out, args.python, args.wheel_mode, not args.without_step_ocp, args.cargo_target_dir)


if __name__ == "__main__":
    main()
