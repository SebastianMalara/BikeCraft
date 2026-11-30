"""Independent CSV, geometry and CLI witnesses for construction exports."""
import csv
import io
import json
import math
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
    references = ['wheelbase_ground_mm', 'wheelbase_frame_mm', 'bb_drop_mm', 'rear_center_ground_mm',
                  'head_angle_ground_deg', 'head_angle_deg']
    assert list(rows[0]) == ['project', 'revision', *fields, *[f'{field}_reference' for field in references]]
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


# Columns whose value depends on the coordinate reference (#140).
FRAME = {'head_angle_deg', 'seat_angle_deg', 'rear_center_frame_mm', 'front_center_frame_mm', 'wheelbase_frame_mm'}
GROUND = {'reach_mm', 'stack_mm', 'effective_top_tube_mm', 'bb_drop_mm', 'bb_height_ground_mm', 'standover_ground_mm',
          'head_angle_ground_deg', 'trail_ground_mm', 'front_center_ground_mm', 'rear_center_ground_mm',
          'wheelbase_ground_mm', 'ground_pitch_deg'}


def pitched_unequal_tyres():
    document = fixture('road')
    document['geometry'].update(name='Pitched', front_tire_height=55.0, rear_tire_height=28.0, rear_bsd=584.0)
    return document


def test_reference_columns_state_the_basis_of_each_dependent_measure():
    catalog = native_runtime.construction_fields()['fields']
    assert {field['id'] for field in catalog if field['reference'] == 'frame'} == FRAME
    assert {field['id'] for field in catalog if field['reference'] == 'ground'} == GROUND
    assert all(field['reference'] is None for field in catalog if field['id'] not in FRAME | GROUND)
    # Every existing column keeps its name and position; the basis is appended.
    result = native_runtime.construction_table([fixture('road')])
    default = [field['id'] for field in result['fields']]
    header = next(csv.reader(io.StringIO(result['csv'], newline='')))
    assert header[:2 + len(default)] == ['project', 'revision', *default]
    appended = [field for field in default if field in FRAME | GROUND]
    assert header[2 + len(default):] == [f'{field}_reference' for field in appended]
    [row] = read(result)
    for field in appended:
        assert row[f'{field}_reference'] == ('frame' if field in FRAME else 'ground')
    assert [field['reference'] for field in result['fields']] == [
        'frame' if field in FRAME else 'ground' if field in GROUND else None for field in default]
    # Intrinsic lengths add no column.
    only = native_runtime.construction_table([fixture('road')], ['head_length_mm', 'fork_offset_mm'])
    assert next(csv.reader(io.StringIO(only['csv'], newline=''))) == ['project', 'revision', 'head_length_mm', 'fork_offset_mm']


def test_pitched_unequal_tyre_frame_reconstructs_both_references_without_studio():
    """A workshop rebuilds the frame and ground values from the CSV and the JSON alone."""
    document = pitched_unequal_tyres()
    spec = document['geometry']
    fields = ['head_angle_deg', 'head_angle_ground_deg', 'reach_mm', 'stack_mm', 'bb_drop_mm',
              'wheelbase_frame_mm', 'wheelbase_ground_mm', 'ground_pitch_deg']
    [row] = read(native_runtime.construction_table([document], fields))
    values = {field: float(row[field]) for field in fields}
    assert {row[f'{field}_reference'] for field in fields} <= {'frame', 'ground'}

    # The CSV pitch (six decimals) turns the frame axes into the ground axes; BB stays at the origin.
    pitch = math.radians(values['ground_pitch_deg'])
    assert abs(values['ground_pitch_deg']) > 0.5, 'the fixture must be visibly pitched'
    place = lambda x, z, a=pitch: (x * math.cos(a) - z * math.sin(a), x * math.sin(a) + z * math.cos(a))
    ground = native_runtime.preview(document)['ground_points']
    frame = {key: place(ground[key][0], ground[key][2], -pitch) for key in ('rear_axle', 'front_axle', 'head_top')}

    # Frame reference: the designed values of the JSON, BB at the origin.
    assert row['head_angle_deg_reference'] == row['wheelbase_frame_mm_reference'] == 'frame'
    assert values['head_angle_deg'] == pytest.approx(spec['head_angle'], abs=1e-6)
    assert frame['head_top'] == pytest.approx((spec['reach'], spec['stack']), abs=1e-4)
    assert values['wheelbase_frame_mm'] == pytest.approx(frame['front_axle'][0] - frame['rear_axle'][0], abs=1e-4)

    # Ground reference: both tyre envelopes touch one level line at their declared heights.
    rf = spec['front_bsd'] / 2 + spec['front_tire_height']
    rr = spec['rear_bsd'] / 2 + spec['rear_tire_height']
    (rx, rz), (fx, fz) = frame['rear_axle'], frame['front_axle']
    expected = math.asin((rf - rr) / math.hypot(fx - rx, fz - rz)) - math.atan2(fz - rz, fx - rx)
    assert pitch == pytest.approx(expected, abs=1e-6)
    (grx, grz), (gfx, gfz) = place(rx, rz), place(fx, fz)
    assert grz - rr == pytest.approx(gfz - rf, abs=1e-4), 'both tyres touch the same ground line'
    reach, stack = place(spec['reach'], spec['stack'])
    assert row['reach_mm_reference'] == row['stack_mm_reference'] == row['bb_drop_mm_reference'] == 'ground'
    assert values['reach_mm'] == pytest.approx(reach, abs=1e-4)
    assert values['stack_mm'] == pytest.approx(stack, abs=1e-4)
    assert values['bb_drop_mm'] == pytest.approx(grz, abs=1e-4)
    assert values['wheelbase_ground_mm'] == pytest.approx(gfx - grx, abs=1e-4)
    # The head tube axis leans back at the frame head angle; on the ground it turns by the pitch.
    hx, hz = place(-math.cos(math.radians(spec['head_angle'])), math.sin(math.radians(spec['head_angle'])))
    assert row['head_angle_ground_deg_reference'] == 'ground'
    assert values['head_angle_ground_deg'] == pytest.approx(math.degrees(math.atan2(hz, -hx)), abs=1e-4)
    assert abs(values['head_angle_ground_deg'] - values['head_angle_deg']) > 0.5
