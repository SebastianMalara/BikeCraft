"""BikeCraft: deterministic bicycle geometry, source-backed parts and CAD plans."""
from importlib.metadata import version
from pathlib import Path
import tomllib

# A source checkout can coexist with a different installed wheel.
_manifest = Path(__file__).resolve().parents[2] / "Cargo.toml"
if Path(__file__).resolve().parent.parent.name == "src" and _manifest.is_file():
    __version__ = tomllib.loads(_manifest.read_text())["workspace"]["package"]["version"]
else:
    __version__ = version("bikecraft")
