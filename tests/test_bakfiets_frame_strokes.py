"""The cargo study drawing follows the resolved long-john frame topology."""
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(shutil.which('node') is None, reason='Node is optional')


def test_long_john_strokes_follow_the_resolved_member_graph():
    run = subprocess.run(['node', 'scripts/test_bakfiets_frame_strokes.cjs'],
                         cwd=ROOT, text=True, capture_output=True, timeout=30)
    assert run.returncode == 0, run.stderr
    assert 'frame strokes ok' in run.stdout
