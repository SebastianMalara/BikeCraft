"""Exercise the unpacked launchers without installing third-party wheels."""
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys

import pytest


LAUNCHERS = Path(__file__).resolve().parents[1] / 'deploy/selfhost'


@pytest.fixture
def package(tmp_path):
    version = f'{sys.version_info.major}.{sys.version_info.minor}'
    for name in ('start.sh', 'start.py'):
        shutil.copy2(LAUNCHERS / name, tmp_path)
    (tmp_path / 'PYTHON_VERSION').write_text(version + '\n')
    wheel = 'wheelhouse/bikecraft.whl'
    (tmp_path / 'wheelhouse').mkdir()
    (tmp_path / wheel).write_bytes(b'test wheel')
    (tmp_path / 'package.json').write_text(json.dumps({
        'host': [sys.platform, platform.machine(), version],
        'wheel': wheel,
        'sha256': {wheel: hashlib.sha256(b'test wheel').hexdigest()},
        'runtime_check': 'pass',
    }))
    return tmp_path


@pytest.mark.parametrize(('override', 'message'), [
    ('', 'was not found. Install CPython'),
    ('missing-python', 'Set it to an executable CPython'),
])
def test_archive_reports_missing_interpreter(package, override, message):
    result = subprocess.run(['/bin/sh', './start.sh'], cwd=package, capture_output=True, text=True,
                            env={'PATH': str(package / 'empty-path'), 'BIKECRAFT_PYTHON': override})
    assert result.returncode == 1
    assert message in result.stderr
    assert 'BIKECRAFT_PYTHON' in result.stderr


@pytest.mark.parametrize(('filename', 'contents', 'message'), [
    ('PYTHON_VERSION', None, 'BikeCraft package is incomplete'),
    ('start.py', None, 'missing start.py'),
    ('package.json', None, 'cannot read a valid package.json'),
    ('package.json', b'not JSON', 'cannot read a valid package.json'),
    ('wheelhouse/bikecraft.whl', None, 'cannot read wheelhouse/bikecraft.whl'),
    ('wheelhouse/bikecraft.whl', b'bad wheel', 'checksum mismatch'),
])
def test_archive_reports_corruption(package, filename, contents, message):
    path = package / filename
    if contents is None:
        path.unlink()
    else:
        path.write_bytes(contents)
    result = subprocess.run(['/bin/sh', './start.sh'], cwd=package, capture_output=True, text=True,
                            env={'BIKECRAFT_PYTHON': sys.executable})
    assert result.returncode == 1
    assert message in result.stderr
    assert 'Verify the archive checksum and extract it again' in result.stderr
    assert 'Traceback' not in result.stderr
