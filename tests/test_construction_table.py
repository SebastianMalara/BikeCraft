"""Independent CSV, geometry and CLI witnesses for construction exports."""
import csv
import io
import json
from pathlib import Path
import subprocess
import sys

import pytest

from bikecraft import native_runtime

FIXTURES = Path('tests/fixtures/core_contract/v1')


def fixture(name):
    return json.loads((FIXTURES / f'{name}.json').read_text())


def read(result):
    return list(csv.DictReader(io.StringIO(result['csv'], newline='')))


def test_geometry_revisions_and_explicit_field_order():
    documents = [fixture('road'), fixture('gravel')]
    fields = ['wheelbase_ground_mm', 'wheelbase_frame_mm', 'bb_drop_mm',
              'rear_center_ground_mm', 'chainstay_direct_mm', 'head_angle_ground_deg', 'head_angle_deg']
    result = native_runtime.construction_table(documents, fields)
    rows = read(result)
    assert list(rows[0]) == ['project', 'revision', *fields]
    assert [row['project'] for row in rows] == ['Strada', 'Gravel']
    assert [float(row['bb_drop_mm']) for row in rows] == pytest.approx([70.653742, 76.165190], abs=1e-6)
    for document, row in zip(documents, rows):
        assert row['revision'] == native_runtime.drawing_sheet(document)['sheet']['revision']
        measures = {key: float(row[key]) for key in fields}
        rear = measures['rear_center_ground_mm']
        drop = measures['bb_drop_mm']
        assert rear ** 2 + drop ** 2 == pytest.approx(measures['chainstay_direct_mm'] ** 2, abs=.001)
        assert measures['wheelbase_ground_mm'] > measures['wheelbase_frame_mm']
        assert measures['head_angle_ground_deg'] != measures['head_angle_deg']


def test_legacy_document_unknown_measure_and_safe_project_name():
    legacy = fixture('road')['geometry']
    legacy.update(name=' =HYPERLINK("https://example.test","a,b")', rear_tire_width=None)
    result = native_runtime.construction_table([legacy], ['rear_tire_width_mm', 'stack_mm'])
    [row] = read(result)
    assert row['project'] == "'" + legacy['name']
    assert row['rear_tire_width_mm'] == ''
    assert result['rows'][0]['values'] == [None, round(native_runtime.preview(legacy)['ground_controls']['stack'],6)]


def test_assembly_ground_wheelbase_matches_contact_projection():
    document = json.loads(Path('examples/albarda-custom-assembly.json').read_text())
    result = native_runtime.construction_table([document], ['wheelbase_ground_mm', 'head_angle_ground_deg'])
    preview = native_runtime.preview(document)
    assert result['rows'][0]['values'] == pytest.approx(
        [preview['ground']['wheelbase_mm'], preview['ground']['effective_head_angle_deg']], abs=1e-6)


def test_invalid_columns_and_documents_report_positions():
    doc = fixture('road')
    for fields, path in [([], '/payload/fields'),
                         (['stack_mm', 'stack_mm'], '/payload/fields/1'),
                         (['no_such_field'], '/payload/fields/0')]:
        with pytest.raises(native_runtime.NativeCoreError) as error:
            native_runtime.construction_table([doc], fields)
        assert error.value.errors[0]['path'] == path
    with pytest.raises(native_runtime.NativeCoreError, match='Progetto 2') as error:
        native_runtime.construction_table([doc, {'geometry': {'reach': -1}}])
    assert error.value.errors[0]['path'].startswith('/payload/documents/1')
    for docs in ([], [doc] * 1001):
        with pytest.raises(native_runtime.NativeCoreError):
            native_runtime.construction_table(docs)


def test_cli_folder_order_and_catalog(tmp_path):
    for file, project in [('b-strada.JSON', 'road'), ('A-gravel.json', 'gravel')]:
        (tmp_path / file).write_text(json.dumps(fixture(project)))
    (tmp_path / 'readme.txt').write_text('skip')
    cli = [sys.executable, '-m', 'bikecraft.cli', 'construction']
    columns = ['bb_drop_mm', 'reach_mm']
    raw = subprocess.check_output([*cli, str(tmp_path), '--fields', ','.join(columns)])
    assert b'\r\n' in raw
    expected = native_runtime.construction_table([fixture('gravel'), fixture('road')], columns)
    assert raw == expected['csv'].encode()
    catalog = json.loads(subprocess.check_output([*cli, '--list-fields']))
    assert catalog == native_runtime.construction_fields()
    assert catalog['max_documents'] == 1000
    assert [field['id'] for field in catalog['fields'] if field['default']] == [
        field['id'] for field in native_runtime.construction_table([fixture('road')])['fields']]
