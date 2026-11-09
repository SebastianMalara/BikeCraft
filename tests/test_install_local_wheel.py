"""Safety and evidence boundaries for a local, separate wheel installation."""
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

import pytest


SPEC = importlib.util.spec_from_file_location('install_local_wheel', Path(__file__).resolve().parents[1]/'scripts/install_local_wheel.py')
installer = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(installer)


def set_host(monkeypatch, system, machine):
    host = SimpleNamespace(platform=system, executable=sys.executable, stderr=sys.stderr)
    monkeypatch.setattr(installer, 'sys', host)
    monkeypatch.setattr(installer, 'platform', SimpleNamespace(machine=lambda: machine))


@pytest.fixture(autouse=True)
def mac_host(monkeypatch):
    set_host(monkeypatch, 'darwin', 'arm64')


def setup_inputs(tmp_path, tag='macosx_11_0_arm64'):
    wheel = tmp_path/f'bikecraft-0.1.0-py3-none-{tag}.whl'
    wheel.write_bytes(b'verified-wheel')
    wheelhouse = tmp_path/'wheelhouse'
    wheelhouse.mkdir()
    return wheel, wheelhouse, hashlib.sha256(wheel.read_bytes()).hexdigest()


def test_hash_and_existing_destination_rejected_before_install(tmp_path, monkeypatch):
    wheel, wheelhouse, digest = setup_inputs(tmp_path)
    destination = tmp_path/'existing'
    destination.mkdir()
    saved = destination/'keep.json'
    saved.write_text('project')
    monkeypatch.setattr(installer.subprocess, 'run', lambda *a, **k: pytest.fail('Must not install'))
    with pytest.raises(ValueError, match='already exists'):
        installer.install(wheel, digest, wheelhouse, destination)
    assert saved.read_text() == 'project'
    with pytest.raises(ValueError, match='SHA-256 differs'):
        installer.install(wheel, '0'*64, wheelhouse, tmp_path/'new')
    assert not (tmp_path/'new').exists()


@pytest.mark.parametrize(('system', 'machine', 'tag'), [
    ('darwin', 'arm64', 'macosx_11_0_arm64'),
    ('linux', 'aarch64', 'linux_aarch64'),
])
def test_success_uses_offline_snapshot_and_only_writes_completed_marker(tmp_path, monkeypatch, system, machine, tag):
    set_host(monkeypatch, system, machine)
    wheel, wheelhouse, digest = setup_inputs(tmp_path, tag)
    destination = tmp_path/'new'
    project = tmp_path/'project.json'
    project.write_text('{"geometry":{"reach":385}}')
    commands = []
    def run(command, **kwargs):
        commands.append(command)
        assert kwargs['env']['PIP_CONFIG_FILE'] == '/dev/null'
        assert 'PYTHONPATH' not in kwargs['env']
        if 'pip' in command:
            assert '--no-index' in command and '--only-binary=:all:' in command
            assert str(wheel) not in command
            assert Path(command[-1]).read_bytes() == wheel.read_bytes()
        return subprocess.CompletedProcess(command, 0)
    monkeypatch.setattr(installer.subprocess, 'run', run)
    def normalize(command, **kwargs):
        snapshot = Path(command[-1])
        assert snapshot != project
        assert snapshot.read_bytes() == project.read_bytes()
        return snapshot.read_bytes()
    monkeypatch.setattr(installer.subprocess, 'check_output', normalize)
    result = installer.install(wheel, digest, wheelhouse, destination, project)
    assert len(commands) == 3 and result['project_checked'] is True
    assert json.loads((destination/'BIKECRAFT-INSTALL-VERIFIED.json').read_text()) == result
    assert project.read_text() == '{"geometry":{"reach":385}}'


def test_failed_project_check_never_writes_success_marker(tmp_path, monkeypatch):
    wheel, wheelhouse, digest = setup_inputs(tmp_path)
    destination = tmp_path/'new'
    project = tmp_path/'project.json'
    project.write_text('{"geometry":{"reach":385}}')
    monkeypatch.setattr(installer.subprocess, 'run', lambda *a, **k: subprocess.CompletedProcess(a, 0))
    monkeypatch.setattr(installer.subprocess, 'check_output', lambda *a, **k: b'{"geometry":{"reach":390}}')
    with pytest.raises(ValueError, match='normalization changed'):
        installer.install(wheel, digest, wheelhouse, destination, project)
    assert not (destination/'BIKECRAFT-INSTALL-VERIFIED.json').exists()
    assert json.loads(project.read_text())['geometry']['reach'] == 385

@pytest.mark.parametrize(('system', 'machine', 'tag', 'message'), [
    ('darwin', 'arm64', 'linux_aarch64', 'matching this host platform'),
    ('linux', 'aarch64', 'macosx_11_0_arm64', 'matching this host platform'),
    ('linux', 'x86_64', 'linux_aarch64', 'supports macOS arm64 and Linux aarch64'),
])
def test_foreign_platform_leaves_the_destination_uncreated(tmp_path, monkeypatch, system, machine, tag, message):
    set_host(monkeypatch, system, machine)
    wheel, wheelhouse, digest = setup_inputs(tmp_path, tag)
    destination = tmp_path/'new'
    monkeypatch.setattr(installer.subprocess, 'run', lambda *a, **k: pytest.fail('Must not install'))
    with pytest.raises(ValueError, match=message):
        installer.install(wheel, digest, wheelhouse, destination)
    assert not destination.exists()
