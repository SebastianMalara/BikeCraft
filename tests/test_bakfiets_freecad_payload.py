"""The cargo FreeCAD action must carry the saved bucket thickness."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(shutil.which('node') is None, reason='Node is optional')


def test_studio_cargo_freecad_payload_carries_bucket_wall():
    run = subprocess.run(['node', 'scripts/test_bakfiets_freecad_payload.cjs'],
                         cwd=ROOT, text=True, capture_output=True, timeout=30)
    assert run.returncode == 0, run.stderr
    assert 'payload ok' in run.stdout
