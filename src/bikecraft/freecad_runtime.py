"""Run a local FreeCAD Python worker without launching the desktop application."""

import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
from typing import Sequence


class FreeCADRuntimeError(RuntimeError):
    """The FreeCAD worker could not be run successfully."""


class FreeCADUnavailableError(FreeCADRuntimeError):
    """The configured FreeCAD Python runtime is missing or cannot load FreeCAD."""


class FreeCADTimeoutError(FreeCADRuntimeError):
    """The worker exceeded its allotted time."""


class FreeCADExecutionError(FreeCADRuntimeError):
    """The worker ran, but exited unsuccessfully."""

    def __init__(self, result: subprocess.CompletedProcess[str]):
        self.result = result
        detail = result.stderr.strip().splitlines()
        suffix = f": {detail[-1]}" if detail else ""
        super().__init__(f"FreeCAD worker exited with status {result.returncode}{suffix}")


_IMPORT_FAILURE = "BikeCraft FreeCAD import failed: "
_IMPORT_EXIT = 72
_BOOTSTRAP = r"""
import os
from pathlib import Path
import runpy
import sys

library, script, marker, exit_code, *arguments = sys.argv[1:]
if library:
    sys.path.insert(0, library)
# Native CAD code can print progress directly to descriptor 1. Preserve a
# separate stdout stream for the Python worker's machine-readable result.
sys.stdout = os.fdopen(os.dup(1), "w", encoding="utf-8", buffering=1)
os.dup2(2, 1)
try:
    import FreeCAD
except (ImportError, OSError) as error:
    print(marker + str(error), file=sys.stderr)
    raise SystemExit(int(exit_code))
sys.path.insert(0, str(Path(script).parent))
sys.argv = [script, *arguments]
runpy.run_path(script, run_name="__main__")
"""


def _macos_bundle_roots() -> tuple[Path, ...]:
    return (
        Path("/Applications/FreeCAD.app/Contents/Resources"),
        Path.home() / "Applications/FreeCAD.app/Contents/Resources",
    )


def _freecad_python() -> tuple[Path, Path | None]:
    override = os.environ.get("BIKECRAFT_FREECAD_PYTHON")
    library_override = os.environ.get("BIKECRAFT_FREECAD_LIB_DIR")
    library = Path(library_override).expanduser().resolve() if library_override else None
    if library is not None and not library.is_dir():
        raise FreeCADUnavailableError(f"BIKECRAFT_FREECAD_LIB_DIR is not a directory: {library}")

    if override:
        executable = shutil.which(str(Path(override).expanduser()))
        if executable is None:
            raise FreeCADUnavailableError(f"BIKECRAFT_FREECAD_PYTHON is not executable: {override}")
        python = Path(executable).absolute()
        # Explicit bundled interpreter paths need the same module search path.
        bundled_library = python.parent.parent / "lib"
        if library is None and (bundled_library / "FreeCAD.so").is_file():
            library = bundled_library
        return python, library

    if sys.platform == "darwin":
        for resources in _macos_bundle_roots():
            python = resources / "bin/python"
            bundle_library = resources / "lib"
            if shutil.which(str(python)) and (library or (bundle_library / "FreeCAD.so").is_file()):
                return python, library or bundle_library

    raise FreeCADUnavailableError(
        "FreeCAD Python was not found. Install FreeCAD or set BIKECRAFT_FREECAD_PYTHON "
        "to a compatible interpreter and BIKECRAFT_FREECAD_LIB_DIR if its modules are separate."
    )


def run_freecad_script(
    script: Path, arguments: Sequence[str], *, timeout_seconds: float = 120
) -> subprocess.CompletedProcess[str]:
    """Execute a trusted Python worker with headless FreeCAD and capture UTF-8 output.

    The worker writes its structured result via Python stdout. Native CAD
    diagnostics written to descriptor 1 are captured in stderr.
    """
    if not math.isfinite(timeout_seconds) or timeout_seconds <= 0:
        raise ValueError("FreeCAD timeout must be finite and positive")
    python, library = _freecad_python()
    script = script.resolve(strict=True)
    environment = {**os.environ, "QT_QPA_PLATFORM": "offscreen"}
    command = [
        str(python), "-I", "-X", "utf8", "-c", _BOOTSTRAP,
        str(library) if library else "", str(script), _IMPORT_FAILURE, str(_IMPORT_EXIT), *arguments,
    ]
    try:
        result = subprocess.run(
            command, env=environment, capture_output=True, encoding="utf-8",
            errors="replace", timeout=timeout_seconds, check=False,
        )
    except OSError as exc:
        raise FreeCADUnavailableError(f"Cannot start FreeCAD Python at {python}: {exc}") from exc
    except subprocess.TimeoutExpired as exc:
        raise FreeCADTimeoutError(f"FreeCAD worker timed out after {timeout_seconds:g} seconds") from exc

    if result.returncode == _IMPORT_EXIT:
        for line in result.stderr.splitlines():
            if line.startswith(_IMPORT_FAILURE):
                raise FreeCADUnavailableError(
                    f"{line} (interpreter {python}; verify BIKECRAFT_FREECAD_PYTHON "
                    "and BIKECRAFT_FREECAD_LIB_DIR)"
                )
    if result.returncode != 0:
        raise FreeCADExecutionError(result)
    return result
