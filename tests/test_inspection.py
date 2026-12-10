"""Finished-frame inspection records (#242): Python and the native core accept the
same documents, and the workshop report lists the readings with their deviation."""
from copy import deepcopy
import csv
import io
import json
from pathlib import Path

import pytest

from bikecraft import native_runtime
from bikecraft.assembly import load_project
from bikecraft.specifications import compare_documents, load_document

FIXTURES = Path('tests/fixtures/core_contract/v1')
REVISION = 'b' * 64


def road():
    return json.loads((FIXTURES / 'road.json').read_text())


def reading(id, unit, design, measured, tolerance):
    return {'id': id, 'unit': unit, 'design': design, 'measured': measured, 'tolerance': tolerance}


def inspected(*readings):
    doc = road()
    doc['inspection'] = {'records': [{'id': 'm1', 'revision': REVISION, 'measured_on': '2026-12-10',
                                      'readings': list(readings)}]}
    return doc


def native_accepts(doc):
    try:
        native_runtime.run('document.normalize', {'document': doc})
        return True
    except Exception:
        return False


def python_accepts(doc):
    try:
        load_document(doc)
        return True
    except ValueError:
        return False


def test_inspection_round_trips_and_reaches_the_workshop_csv():
    doc = inspected(reading('rear_left', 'mm', 65, 64.6, 0.5), reading('rear_right', 'mm', 65, 65.9, 0.5))
    assert load_document(doc).model_dump()['inspection'] == doc['inspection']
    native = native_runtime.run('document.normalize', {'document': doc})['document']
    assert native['inspection'] == doc['inspection']
    result = native_runtime.run('frame.workshop', {'document': native})
    rows = list(csv.DictReader(io.StringIO(result['inspection_csv'])))
    assert [(r['reading'], r['deviation'], r['within']) for r in rows] == [
        ('rear_left', '-0.400000', 'true'), ('rear_right', '0.900000', 'false')]
    assert {r['revision'] for r in rows} == {REVISION}
    design = {r['id']: r['value'] for r in result['inspection']['design']}
    geometry = doc['geometry']
    assert design['reach'] == pytest.approx(geometry['reach'])
    assert design['rear_left'] == design['rear_right'] == pytest.approx(geometry['rear_old'] / 2)
    cleared = deepcopy(doc)
    del cleared['inspection']
    assert compare_documents(doc, cleared)['inspection_changed'] is True
    assert native_runtime.run('document.compare', {'before': doc, 'after': cleared})['inspection_changed'] is True
    assert 'inspection' not in load_document(cleared).model_dump()


@pytest.mark.parametrize('bad', [
    {'records': [], 'extra': 1},
    {'records': [{'id': 'm1', 'revision': 'B' * 64, 'readings': [reading('reach', 'mm', 1, 1, 1)]}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'readings': []}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'readings': [reading('reach', 'deg', 1, 1, 1)]}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'readings': [reading('reach', 'mm', 1, 1, -1)]}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'readings': [reading('reach', 'mm', 1, '1', 1)]}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'note': 'a\nb', 'readings': [reading('reach', 'mm', 1, 1, 1)]}]},
    {'records': [{'id': 'm1', 'revision': REVISION, 'readings': [reading('reach', 'mm', 1, 1, 1)] * 2}]},
])
def test_python_and_native_reject_the_same_records(bad):
    doc = road()
    doc['inspection'] = bad
    assert not python_accepts(doc)
    assert not native_accepts(doc)


def test_assembly_frames_keep_their_inspection():
    project = json.loads(Path('examples/gravel-mass.json').read_text())
    project['frame']['inspection'] = inspected(reading('bb_drop', 'mm', 70, 71.25, 1))['inspection']
    assert load_project(project).frame.inspection.records[0].readings[0].measured == 71.25
    result = native_runtime.run('frame.workshop', {'document': project})
    assert result['inspection']['records'][0]['readings'][0]['deviation'] == pytest.approx(1.25)


def test_cli_and_mcp_export_the_inspection_csv(tmp_path):
    import subprocess
    import sys
    from bikecraft.server import frame_workshop
    doc = inspected(reading('reach', 'mm', 380, 381.5, 1))
    path = tmp_path / 'frame.json'
    path.write_text(json.dumps(doc))
    out = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'workshop', str(path), '--format', 'inspection-csv'],
                         capture_output=True, text=True, check=True).stdout
    assert out.splitlines()[1].endswith('"reach","mm","380.000000","381.500000","1.500000","1.000000","false"')
    exported = frame_workshop(doc, output='inspection_csv')
    assert exported['filename'] == 'inspection.csv' and exported['csv'].replace('\r\n', '\n') == out
    report = frame_workshop(doc)
    assert 'inspection_csv' not in report and report['inspection']['records'][0]['id'] == 'm1'
