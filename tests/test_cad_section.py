"""Run the same pure browser section helper in Node."""
from pathlib import Path
import shutil
import subprocess

import pytest


def test_section_helper_geometry():
    node = shutil.which('node')
    if not node:
        pytest.skip('Node is required to test the browser section helper')
    subprocess.run([node, str(Path('scripts/test_cad_section.cjs'))], check=True, timeout=20)
