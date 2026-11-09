"""Headless process contract and opt-in installed FreeCAD proof."""

import json
import os
import sys

import pytest

from bikecraft import freecad_runtime as runtime


@pytest.fixture
def fake_freecad_python(tmp_path, monkeypatch):
    library = tmp_path / 'FreeCAD module path'
    library.mkdir()
    (library / 'FreeCAD.py').write_text('GuiUp = 0\n')
    monkeypatch.setenv('BIKECRAFT_FREECAD_PYTHON', sys.executable)
    monkeypatch.setenv('BIKECRAFT_FREECAD_LIB_DIR', str(library))
    return library


def test_absent_runtime_is_typed_before_launch(tmp_path, monkeypatch):
    monkeypatch.delenv('BIKECRAFT_FREECAD_PYTHON', raising=False)
    monkeypatch.delenv('BIKECRAFT_FREECAD_LIB_DIR', raising=False)
    monkeypatch.setattr(runtime, '_macos_bundle_roots', lambda: ())
    with pytest.raises(runtime.FreeCADUnavailableError, match='BIKECRAFT_FREECAD_PYTHON'):
        runtime.run_freecad_script(tmp_path / 'worker.py', [])


def test_invalid_override_fails_without_falling_back(tmp_path, monkeypatch):
    monkeypatch.delenv('BIKECRAFT_FREECAD_LIB_DIR', raising=False)
    monkeypatch.setenv('BIKECRAFT_FREECAD_PYTHON', str(tmp_path / 'missing-interpreter'))
    with pytest.raises(runtime.FreeCADUnavailableError, match='not executable'):
        runtime.run_freecad_script(tmp_path / 'worker.py', [])


def test_invalid_library_override_is_actionable(tmp_path, monkeypatch):
    monkeypatch.setenv('BIKECRAFT_FREECAD_LIB_DIR', str(tmp_path / 'missing-library'))
    with pytest.raises(runtime.FreeCADUnavailableError, match='LIB_DIR is not a directory'):
        runtime.run_freecad_script(tmp_path / 'worker.py', [])


def test_abi_import_failure_is_unavailable(tmp_path, fake_freecad_python):
    (fake_freecad_python / 'FreeCAD.py').write_text("raise ImportError('simulated ABI mismatch')\n")
    worker = tmp_path / 'worker.py'
    worker.write_text("raise AssertionError('worker must not start')\n")
    with pytest.raises(runtime.FreeCADUnavailableError, match='simulated ABI mismatch'):
        runtime.run_freecad_script(worker, [])


def test_json_stdout_and_argv_survive_native_logging(tmp_path, fake_freecad_python, monkeypatch):
    monkeypatch.setenv('QT_QPA_PLATFORM', 'cocoa')
    monkeypatch.setenv('PYTHONHOME', '/absent/contaminating-python-home')
    worker = tmp_path / 'worker with spaces.py'
    worker.write_text(
        "import json, os, sys, FreeCAD\n"
        "os.write(1, b'native CAD log\\n')\n"
        "print(json.dumps({'args':sys.argv[1:], 'platform':os.environ['QT_QPA_PLATFORM'], "
        "'gui':FreeCAD.GuiUp}, ensure_ascii=False))\n"
    )
    arguments = ['geometry with spaces.json', 'disegno Città', '--literal']
    result = runtime.run_freecad_script(worker, arguments)
    assert result.returncode == 0
    assert json.loads(result.stdout) == {'args':arguments, 'platform':'offscreen', 'gui':0}
    assert result.stderr == 'native CAD log\n'


def test_failed_worker_preserves_diagnostics(tmp_path, fake_freecad_python):
    worker = tmp_path / 'worker.py'
    worker.write_text("raise ValueError('invalid test geometry')\n")
    with pytest.raises(runtime.FreeCADExecutionError, match='invalid test geometry') as failure:
        runtime.run_freecad_script(worker, [])
    assert failure.value.result.returncode == 1
    assert 'ValueError: invalid test geometry' in failure.value.result.stderr


def test_worker_timeout_is_typed(tmp_path, fake_freecad_python):
    worker = tmp_path / 'worker.py'
    worker.write_text('import time\ntime.sleep(10)\n')
    with pytest.raises(runtime.FreeCADTimeoutError, match='0.5 seconds'):
        runtime.run_freecad_script(worker, [], timeout_seconds=.5)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='requires installed FreeCAD')
def test_installed_headless_runtime_exports_step_and_returns_json(tmp_path):
    worker = tmp_path / 'worker.py'
    worker.write_text(
        "import json, sys, FreeCAD, Part\n"
        "document = FreeCAD.newDocument('Headless')\n"
        "body = document.addObject('PartDesign::Body', 'Body')\n"
        "feature = document.addObject('PartDesign::Feature', 'Probe')\n"
        "body.addObject(feature)\n"
        "feature.Shape = Part.makeCylinder(5, 8)\n"
        "document.recompute()\n"
        "body.Shape.exportStep(sys.argv[1])\n"
        "reopened = Part.read(sys.argv[1])\n"
        "print(json.dumps({'version':FreeCAD.Version()[:3], 'gui':FreeCAD.GuiUp, "
        "'valid':reopened.isValid(), 'volume':reopened.Volume}))\n"
    )
    step = tmp_path / 'headless.step'
    result = runtime.run_freecad_script(worker, [str(step)])
    report = json.loads(result.stdout)
    assert all(part.isdigit() for part in report['version'])
    assert report['gui'] == 0
    assert report['valid'] is True
    assert report['volume'] == pytest.approx(628.3185307179587, abs=1e-6)
    assert step.read_text().startswith('ISO-10303-21;')
