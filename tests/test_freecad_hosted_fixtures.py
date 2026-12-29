"""Compare CAD output for the hosted beam and mixte fixtures."""
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime
from bikecraft.beam_study import load_beam_document
from bikecraft.freecad_export import build_freecad, build_freecad_step
from bikecraft.freecad_plan import _explicit_rear_stay, make_freecad_plan
from bikecraft.solidcraft import decode_result

ROOT = Path(__file__).resolve().parents[1]
BEAM = ROOT / 'examples/beam-hosted-joint-study.json'
MIXTE = ROOT / 'examples/mixte-hosted-joint-study.json'
CURVED = ROOT / 'examples/mixte-curved-host-study.json'


def document(path):
    return json.loads(path.read_text())


def test_beam_hosted_inventory_and_resolved_endpoints():
    doc = document(BEAM)
    _, beam = load_beam_document(doc)
    plan = make_freecad_plan(doc)
    assert plan['profile'] == 'explicit-beam-graph-rear-v1'
    assert len(plan['bodies']) == 9
    names = {body['name'] for body in plan['bodies']}
    assert names == set(beam['modeled_bodies']) - {'beam_rear_axle'}
    assert 'beam_rear_axle' not in names
    by_name = {body['name']: body for body in plan['bodies']}
    for member in beam['members']:
        body = by_name['extra_tube_' + member['id'].replace('-', '_')]
        assert body['start'] == member['start']
        assert body['end'] == member['end']


def test_mixte_hosted_inventory_and_resolved_endpoints():
    doc = document(MIXTE)
    plan = make_freecad_plan(doc)
    assert plan['profile'] == 'frame'
    assert len(plan['bodies']) == 13
    names = {body['name'] for body in plan['bodies']}
    assert {'extra_longherone-left', 'extra_longherone-drive', 'extra_cross-left',
            'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive',
            'rear_dropout_left', 'rear_dropout_drive'} == names & {
                'extra_longherone-left', 'extra_longherone-drive', 'extra_cross-left',
                'rear_chain_left', 'rear_chain_drive', 'rear_seat_left', 'rear_seat_drive',
                'rear_dropout_left', 'rear_dropout_drive'}
    solved = native_runtime.run('frame.solve', {'document': doc, 'space':'ground'})
    by_name = {body['name']: body for body in plan['bodies']}
    for member in solved['extra_tubes']:
        body = by_name['extra_' + member['id']]
        assert body['start'] == member['start']
        assert body['end'] == member['end']
    for side in ('left', 'drive'):
        stay = solved['rear_triangle']['stays']['chain_' + side]
        body = by_name['rear_chain_' + side]
        assert body['start'] == stay['start_mm']
        assert body['end'] == stay['end_mm']


def test_curved_rear_host_keeps_the_exact_declared_arc_sweep():
    doc = document(CURVED)
    solved = native_runtime.run('frame.solve', {'document': doc, 'space':'ground'})
    stay = solved['rear_triangle']['stays']['chain_left']
    arc = stay['segments'][1]
    plan = make_freecad_plan(doc)
    assert len(plan['bodies']) == 13
    body = next(body for body in plan['bodies'] if body['name'] == 'rear_chain_left')
    assert body['kind'] == 'custom_fillet' and body['major'] is None
    assert [segment['kind'] for segment in body['segments']] == ['line', 'arc', 'line']
    assert body['segments'][1]['center_mm'] == arc['center_mm']
    assert body['segments'][1]['radius_mm'] == arc['radius_mm'] == 60
    assert body['segments'][1]['angle_rad'] == arc['angle_rad']
    assert body['segments'][1]['start_mm'] == arc['start_mm']
    assert body['segments'][1]['end_mm'] == arc['end_mm']
    expected = math.pi * stay['wall_mm'] * (stay['diameter_mm'] - stay['wall_mm']) * stay['length_mm']
    assert body['volume_mm3'] == pytest.approx(expected)


@pytest.mark.parametrize("role", ["chain_left", "seat_left"])
def test_stay_s_bend_preserves_both_arcs_and_the_swept_section(role):
    from bikecraft.step_ocp import validate_plan

    doc = document(CURVED)
    stays = doc['rear_triangle']['stays']
    stays[role]['bends'] = [
        {'fraction': .35, 'offset_y_mm': 12, 'offset_z_mm': 4, 'radius_mm': 60},
        {'fraction': .75, 'offset_y_mm': -8, 'offset_z_mm': 0, 'radius_mm': 65},
    ]
    plan = make_freecad_plan(doc)
    body = next(body for body in plan['bodies'] if body['name'] == 'rear_' + role)
    assert [segment['kind'] for segment in body['segments']] == ['line', 'arc', 'line', 'arc', 'line']
    assert [arc['radius_mm'] for arc in body['segments'][1::2]] == [60, 65]
    verified = next(spec for spec in validate_plan(plan) if spec.name == body['name'])
    assert verified.volume_mm3 == pytest.approx(body['volume_mm3'])


def test_unsupported_rear_arc_patterns_are_rejected_clearly():
    stay = {'diameter_mm': 19, 'wall_mm': .9, 'length_mm': 10,
            'segments': [{'kind': 'arc'}, {'kind': 'arc'}]}
    with pytest.raises(ValueError, match='alternating tangent lines and arcs'):
        _explicit_rear_stay('rear_chain_left', stay)
    stay = {'diameter_mm': 19, 'wall_mm': .9, 'length_mm': 10,
            'segments': [{'kind': 'line'}, {'kind': 'arc', 'radius_mm': 60,
                                            'angle_rad': math.pi}, {'kind': 'line'}],
            'sections': [{ 's_mm': 0, 'origin_mm': [0, 0, 0],
                           'tangent': [1, 0, 0]}]}
    with pytest.raises(ValueError, match='angle in'):
        _explicit_rear_stay('rear_chain_left', stay)


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
def test_real_hosted_beam_and_mixte_fcstd_step(tmp_path):
    for label, path, count, profile in (
            ('beam', BEAM, 9, 'explicit-beam-graph-rear-v1'),
            ('mixte', MIXTE, 13, 'frame'),
            ('curved', CURVED, 13, 'frame')):
        doc = document(path)
        native = build_freecad(doc, tmp_path / f'{label}.FCStd')
        assert native['profile'] == profile and len(native['bodies']) == count
        step = build_freecad_step(doc, tmp_path / f'{label}.step')
        assert step['solid_count'] == step['validated_bodies'] == count
        assert step['matching'] == 'geometry_multiset'
        assert step['sha256'] == hashlib.sha256((tmp_path / f'{label}.step').read_bytes()).hexdigest()
    curved = document(CURVED)
    solved = native_runtime.run('frame.solve', {'document': curved})
    stay = solved['rear_triangle']['stays']['chain_left']
    expected = math.pi * stay['wall_mm'] * (stay['diameter_mm'] - stay['wall_mm']) * stay['length_mm']
    assert native['bodies']['rear_chain_left']['volume_mm3'] == pytest.approx(expected)
    assert native['bodies']['rear_chain_left']['volume_mm3'] / (
        math.pi * stay['wall_mm'] * (stay['diameter_mm'] - stay['wall_mm'])) == pytest.approx(stay['length_mm'])


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1',
                    reason='Requires a local FreeCAD Python runtime')
@pytest.mark.asyncio
async def test_real_hosted_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(ROOT / 'src')}
    for label, path, count in (('beam', BEAM, 9), ('mixte', MIXTE, 13), ('curved', CURVED, 13)):
        report = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-build', str(path),
             str(tmp_path / f'{label}.FCStd')], env=env, text=True, timeout=120))
        assert len(report['bodies']) == count
        step = json.loads(subprocess.check_output(
            [sys.executable, '-m', 'bikecraft.cli', 'freecad-step', str(path),
             str(tmp_path / f'{label}.step')], env=env, text=True, timeout=120))
        assert step['solid_count'] == count
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for path, count in ((BEAM, 9), (MIXTE, 13), (CURVED, 13)):
            reply = await session.call_tool('freecad_build', {'document': document(path)})
            assert not reply.isError and len(decode_result(reply)['bodies']) == count
            step_reply = await session.call_tool('freecad_step', {'document': document(path)})
            assert not step_reply.isError and decode_result(step_reply)['solid_count'] == count


@pytest.mark.skipif(os.environ.get('BIKECRAFT_FREECAD_INTEGRATION') != '1', reason='Requires local FreeCAD runtime')
@pytest.mark.parametrize(('fixture', 'profile'), [
    ('tests/fixtures/core_contract/v1/road.json', 'frame'),
    ('tests/fixtures/core_contract/v1/assembly_flat.json', 'frame_wheels_and_front_end'),
    ('examples/bakfiets-study-document.json', 'nominal-long-john-v1'),
    ('examples/bakfiets-bucket-study-document.json', 'nominal-long-john-bucket-v1'),
    ('examples/beam-seatless-export-study.json', 'explicit-beam-graph-v1'),
    ('examples/beam-plate-path-study.json', 'explicit-beam-graph-rear-v1'),
    ('examples/tandem-study-document.json', 'nominal-planar-tandem-v1'),
])
@pytest.mark.parametrize('export_format', ['fcstd', 'step'])
def test_real_freecad_exports_legacy_project_formats(tmp_path, fixture, profile, export_format):
    doc = document(ROOT / fixture)
    if export_format == 'step':
        path = tmp_path / 'model.step'
        report = build_freecad_step(doc, path)
        data = path.read_bytes()
        assert data.startswith(b'ISO-10303-21;')
        assert b'SI_UNIT(.MILLI.,.METRE.)' in data
    else:
        path = tmp_path / 'model.FCStd'
        report = build_freecad(doc, path)
        data = path.read_bytes()
        assert data.startswith(b'PK')
    assert report['profile'] == profile
    assert report['sha256'] == hashlib.sha256(data).hexdigest()
