"""Packaging decisions of the desktop runtime builder that need no build."""
import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]


def load():
    path = ROOT / "desktop" / "scripts" / "build_runtime.py"
    spec = importlib.util.spec_from_file_location("bikecraft_build_runtime", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


builder = load()


@pytest.mark.parametrize("system, machine", [("darwin", "arm64"), ("linux", "aarch64")])
def test_supported_hosts_get_the_wheel_with_integrity_hashes(system, machine):
    assert builder.wheel_mode("auto", system, machine) == "platform"
    assert builder.wheel_mode("platform", system, machine) == "platform"
    assert builder.wheel_mode("overlay", system, machine) == "overlay"


@pytest.mark.parametrize("system, machine", [("linux", "x86_64"), ("win32", "AMD64"), ("darwin", "x86_64")])
def test_other_hosts_never_lose_the_integrity_check_without_being_asked(system, machine):
    for requested in ("auto", "platform"):
        with pytest.raises(SystemExit, match="integrity"):
            builder.wheel_mode(requested, system, machine)
    assert builder.wheel_mode("overlay", system, machine) == "overlay"


def test_python_layout_and_engine_name_follow_the_platform(tmp_path):
    interpreter, library, site = builder.python_layout(tmp_path, "3.12.12", "darwin")
    assert interpreter == tmp_path / "bin" / "python3.12"
    assert site == tmp_path / "lib" / "python3.12" / "site-packages" and library == site.parent
    interpreter, library, site = builder.python_layout(tmp_path, "3.12.12", "win32")
    assert interpreter == tmp_path / "python.exe" and site == tmp_path / "Lib" / "site-packages"
    assert builder.native_name("win32") == "bikecraft-core-cli.exe"
    assert builder.native_name("linux") == "bikecraft-core-cli"


def test_pruning_keeps_the_interpreter_and_leaves_no_links(tmp_path):
    prefix = tmp_path / "python"
    library = prefix / "lib" / "python3.12"
    for folder in ("bin", "include", "share/man", "lib/tcl9.0", "lib/pkgconfig", "lib/python3.12/test",
                   "lib/python3.12/tkinter", "lib/python3.12/json/__pycache__", "lib/python3.12/site-packages/pip",
                   "lib/python3.12/config-3.12-darwin"):
        (prefix / folder).mkdir(parents=True)
    for file in ("bin/python3.12", "bin/pip3", "bin/python3.12-config", "lib/libpython3.12.dylib",
                 "lib/libtcl9.0.dylib", "lib/python3.12/threading.py", "lib/python3.12/json/__init__.py",
                 "lib/python3.12/EXTERNALLY-MANAGED", "lib/python3.12/config-3.12-darwin/libpython3.12.a"):
        (prefix / file).write_text("")
    (prefix / "bin" / "python3").symlink_to("python3.12")
    builder.prune_python(prefix, "3.12.12", "darwin")
    remaining = sorted(path.relative_to(prefix).as_posix() for path in prefix.rglob("*") if path.is_file())
    assert remaining == ["bin/python3.12", "lib/libpython3.12.dylib", "lib/python3.12/json/__init__.py",
                         "lib/python3.12/threading.py"]
    assert not any(path.is_symlink() for path in prefix.rglob("*"))
    assert not (library / "site-packages" / "pip").exists() and not (prefix / "include").exists()


def test_pruning_on_windows_does_not_touch_the_standard_library(tmp_path):
    # On a case-insensitive volume "lib" is "Lib": the standard library itself.
    prefix = tmp_path / "python"
    for folder in ("Lib/site-packages", "Lib/tkinter", "Scripts", "tcl/tk8.6"):
        (prefix / folder).mkdir(parents=True)
    for file in ("python.exe", "Lib/threading.py", "Lib/tkinter/__init__.py", "Scripts/pip.exe", "tcl/tk8.6/tk.tcl"):
        (prefix / file).write_text("")
    builder.prune_python(prefix, "3.12.12", "win32")
    assert (prefix / "Lib" / "threading.py").is_file() and (prefix / "python.exe").is_file()
    assert not (prefix / "Scripts" / "pip.exe").exists() and not (prefix / "Lib" / "tkinter").exists()
