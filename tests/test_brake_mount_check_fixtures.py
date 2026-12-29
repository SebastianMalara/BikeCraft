"""The Rust `brake_mount_check` goldens must still be what the Python tools return."""
import importlib.util
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts' / 'brake_mount_check_fixtures.py'


def test_goldens_match_the_python_tools():
    spec = importlib.util.spec_from_file_location('brake_mount_check_fixtures', SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    assert module.main(['--check']) == 0
