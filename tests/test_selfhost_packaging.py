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
SCRIPTS = LAUNCHERS.parents[1] / 'scripts'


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


@pytest.mark.parametrize(('offline', 'failed_phase'), [(False, 0), (True, 0), (False, 1), (False, 2)])
def test_dependency_collection_is_hash_pinned_then_resolved_offline(tmp_path, monkeypatch, offline, failed_phase):
    monkeypatch.syspath_prepend(str(SCRIPTS))
    from package_selfhost import collect_dependencies

    host = ['darwin', 'arm64', '3.12']
    pins = SCRIPTS.parent / 'docs/deploy/selfhost-runtime-inputs.json'
    expected = json.loads(pins.read_text())['wheels']['-'.join(host)]
    wheelhouse = tmp_path / 'collected wheels'
    wheelhouse.mkdir()
    mirror = tmp_path / 'mirror'
    overrides = {'PIP_INDEX_URL': 'https://mirror.example/simple',
                 'PIP_EXTRA_INDEX_URL': 'https://extra.example/simple',
                 'PIP_CONFIG_FILE': str(tmp_path / 'pip.conf')}
    for key, value in overrides.items():
        monkeypatch.setenv(key, value)
    phases = []

    def pip(args, *, env):
        phases.append(args)
        if len(phases) == 1:
            assert '--require-hashes' in args and '--no-deps' in args
            requirements = Path(args[args.index('-r') + 1]).read_text().splitlines()
            assert len(requirements) == len(expected)
            assert f'cryptography==50.0.2 --hash=sha256:{next(digest for name, digest in expected.items() if name.startswith("cryptography-"))}' in requirements
            if offline:
                assert args[args.index('--find-links') + 1] == str(mirror)
                assert '--no-index' in args and 'PIP_INDEX_URL' not in env
            else:
                assert '--no-index' not in args
                assert all(env[key] == value for key, value in overrides.items())
        else:
            assert '--no-index' in args and '-c' in args
            assert 'PIP_INDEX_URL' not in env and 'PIP_EXTRA_INDEX_URL' not in env
            assert env['PIP_CONFIG_FILE'] != overrides['PIP_CONFIG_FILE']
            for name in expected:
                (wheelhouse / name).touch()
        return subprocess.CompletedProcess(args, int(len(phases) == failed_phase))

    monkeypatch.setattr(subprocess, 'run', pip)
    wheel = tmp_path / 'bikecraft.whl'
    if failed_phase:
        message = 'Could not collect' if failed_phase == 1 else 'Could not resolve'
        with pytest.raises(SystemExit, match=message):
            collect_dependencies(wheel, wheelhouse, mirror if offline else None, host)
        assert len(phases) == failed_phase
    else:
        collect_dependencies(wheel, wheelhouse, mirror if offline else None, host)
        assert len(phases) == 2
