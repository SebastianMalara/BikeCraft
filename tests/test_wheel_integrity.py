"""Release wheel provenance and failure boundaries without a compiled bundle."""
import base64
import hashlib
from importlib.metadata import PathDistribution
from pathlib import Path
from types import SimpleNamespace

import pytest

from bikecraft import native_runtime, wheel_integrity


@pytest.fixture
def installed(tmp_path, monkeypatch):
    package = tmp_path / "bikecraft"
    bundle = package / "_native"
    bundle.mkdir(parents=True)
    binary = bundle / ("bikecraft-core-cli.exe" if native_runtime.os.name == "nt" else "bikecraft-core-cli")
    binary.write_bytes(b"original")
    metadata = tmp_path / "bikecraft-0.1.0.dist-info"
    metadata.mkdir()
    (metadata / "WHEEL").write_text("Wheel-Version: 1.0\nRoot-Is-Purelib: false\n")
    relative = binary.relative_to(package).as_posix()
    digest = base64.urlsafe_b64encode(hashlib.sha256(b"original").digest()).rstrip(b"=").decode("ascii")
    (metadata / "RECORD").write_text(f"bikecraft/{relative},sha256={digest},8\n")
    monkeypatch.setattr(wheel_integrity, "distribution", lambda _: PathDistribution(metadata))
    monkeypatch.setattr(wheel_integrity, "PACKAGE", package)
    monkeypatch.setattr(native_runtime, "__file__", str(package / "native_runtime.py"))
    monkeypatch.delenv("BIKECRAFT_CORE_BINARY", raising=False)
    wheel_integrity.installed_record.cache_clear()
    yield binary, metadata, relative
    wheel_integrity.installed_record.cache_clear()


def test_bundled_native_rejects_replacement_or_missing_file_before_execution(installed, monkeypatch):
    binary, _, _ = installed
    calls = []

    def native(*args, **kwargs):
        calls.append(args)
        return SimpleNamespace(returncode=1)

    monkeypatch.setattr(native_runtime.subprocess, "run", native)
    request = {"contract_version": 1, "operation": "project.presets", "payload": {}}
    binary.write_bytes(b"old wheel binary")
    with pytest.raises(native_runtime.NativeCoreUnavailable, match="pacchetto"):
        native_runtime.execute(request)
    binary.unlink()
    assert native_runtime.binary_path() == binary
    with pytest.raises(native_runtime.NativeCoreUnavailable, match="pacchetto"):
        native_runtime.execute(request)
    assert calls == []

    binary.write_bytes(b"original")
    with pytest.raises(native_runtime.NativeCoreUnavailable, match="interrotto"):
        native_runtime.execute(request)
    assert len(calls) == 1
    binary.write_bytes(b"explicit override")
    monkeypatch.setenv("BIKECRAFT_CORE_BINARY", str(binary))
    with pytest.raises(native_runtime.NativeCoreUnavailable, match="interrotto"):
        native_runtime.execute(request)
    assert len(calls) == 2


def test_record_is_required_only_for_the_owned_platform_wheel(installed, monkeypatch, tmp_path):
    _, metadata, relative = installed
    (metadata / "RECORD").unlink()
    with pytest.raises(wheel_integrity.WheelIntegrityError, match="Missing"):
        wheel_integrity.verify(relative)

    (metadata / "WHEEL").write_text("Wheel-Version: 1.0\nRoot-Is-Purelib: true\n")
    wheel_integrity.installed_record.cache_clear()
    wheel_integrity.verify(relative)

    (metadata / "WHEEL").write_text("Wheel-Version: 1.0\nRoot-Is-Purelib: false\n")
    wheel_integrity.installed_record.cache_clear()
    monkeypatch.setattr(wheel_integrity, "PACKAGE", Path(tmp_path) / "source" / "bikecraft")
    wheel_integrity.verify(relative)


def test_engine_is_hashed_once_while_the_bundled_file_is_unchanged(installed, monkeypatch):
    binary, _, relative = installed
    hashes = []
    real_file_digest = hashlib.file_digest

    def counting(stream, algorithm):
        hashes.append(stream.name)
        return real_file_digest(stream, algorithm)

    monkeypatch.setattr(hashlib, "file_digest", counting)
    wheel_integrity.verify(relative)
    wheel_integrity.verify(relative)
    assert hashes == [str(binary)]
    binary.write_bytes(b"replacement")
    with pytest.raises(wheel_integrity.WheelIntegrityError):
        wheel_integrity.verify(relative)
    assert len(hashes) == 2
